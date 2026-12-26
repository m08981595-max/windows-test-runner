package main

import (
	"encoding/json"
	"strings"
	"testing"
)

func TestBlockerConstants(t *testing.T) {
	for _, id := range []string{chromeBlockerID, edgeBlockerID} {
		if len(id) != 32 {
			t.Fatalf("extension ID %q length %d, want 32", id, len(id))
		}
		for _, c := range id {
			if c < 'a' || c > 'p' {
				t.Fatalf("extension ID %q has non a-p char %q", id, c)
			}
		}
	}
	if !strings.HasSuffix(chromeStoreURL, chromeBlockerID) {
		t.Fatal("chrome store URL must end with the Lite ID")
	}
	if !strings.HasSuffix(edgeStoreURL, edgeBlockerID) {
		t.Fatal("edge store URL must end with the uBO ID")
	}
	if !strings.HasPrefix(firefoxStoreURL, "https://addons.mozilla.org/") {
		t.Fatal("firefox store URL must be Mozilla Add-ons")
	}
	for _, b := range chromiumBlockers() {
		if b.policyValue() != b.ExtID+";"+b.UpdateURL {
			t.Fatalf("bad policy value %q", b.policyValue())
		}
		if !strings.Contains(b.Key, "ExtensionInstallForcelist") {
			t.Fatalf("bad policy key %q", b.Key)
		}
	}
	if dnsPresets[adblockDNSPreset][0] != "94.140.14.14" {
		t.Fatal("adblock DNS preset must be AdGuard")
	}
}

func TestMergeForcelist(t *testing.T) {
	// Empty list: takes slot 1 and writes.
	if name, write := mergeForcelist(map[string]string{}, chromeBlockerID); name != "1" || !write {
		t.Fatalf("empty: got %s,%v", name, write)
	}
	// Other extensions present: next free slot, others untouched.
	existing := map[string]string{"1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;https://x", "3": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}
	if name, write := mergeForcelist(existing, chromeBlockerID); name != "2" || !write {
		t.Fatalf("gap: got %s,%v", name, write)
	}
	// Already ours: no write, reports its slot.
	existing["2"] = chromeBlockerID + ";" + chromeUpdateURL
	if name, write := mergeForcelist(existing, chromeBlockerID); name != "2" || write {
		t.Fatalf("already: got %s,%v", name, write)
	}
}

func TestForcelistRemovalOnlyOurs(t *testing.T) {
	existing := map[string]string{
		"1": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;https://x",
		"2": chromeBlockerID + ";" + chromeUpdateURL,
		"3": edgeBlockerID + ";" + edgeUpdateURL,
	}
	got := forcelistRemovalNames(existing, chromeBlockerID)
	if len(got) != 1 || got[0] != "2" {
		t.Fatalf("removal = %v, want [2] only", got)
	}
	if got := forcelistRemovalNames(existing, "cccccccccccccccccccccccccccccccc"); len(got) != 0 {
		t.Fatalf("removal for absent ID = %v, want none", got)
	}
}

func TestParseRegQueryValues(t *testing.T) {
	out := "\r\nHKEY_CURRENT_USER\\Software\\Policies\\Google\\Chrome\\ExtensionInstallForcelist\r\n" +
		"    1    REG_SZ    " + chromeBlockerID + ";" + chromeUpdateURL + "\r\n" +
		"    2    REG_SZ    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n"
	vals := parseRegQueryValues(out)
	if vals["1"] != chromeBlockerID+";"+chromeUpdateURL || vals["2"] != "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" {
		t.Fatalf("parsed %v", vals)
	}
}

func TestDNSCommandsApplyAndRestore(t *testing.T) {
	apply := dnsApplyCommands([]string{"Wi-Fi"}, adblockDNSPreset)
	if len(apply) != 2 || apply[0][6] != "94.140.14.14" || apply[1][5] != "94.140.15.15" {
		t.Fatalf("apply cmds %v", apply)
	}
	// Restore: DHCP adapter goes back to dhcp, static adapter gets its
	// exact prior servers in order.
	restore := dnsRestoreCommands(map[string]adapterDNS{
		"Ethernet": {DHCP: true},
		"Wi-Fi":    {Servers: []string{"62.240.110.197", "62.240.110.198"}},
	})
	joined := ""
	for _, c := range restore {
		joined += strings.Join(c, " ") + "\n"
	}
	for _, want := range []string{
		"name=Ethernet dhcp",
		"name=Wi-Fi static 62.240.110.197",
		"name=Wi-Fi 62.240.110.198 index=2",
	} {
		if !strings.Contains(joined, want) {
			t.Fatalf("restore missing %q in:\n%s", want, joined)
		}
	}
}

func TestAdBlockStateRoundTrip(t *testing.T) {
	in := adBlockState{
		On: true, DNSApplied: true,
		DNS: map[string]adapterDNS{
			"Wi-Fi":    {DHCP: true},
			"Ethernet": {Servers: []string{"1.1.1.1"}},
		},
		Browsers: []string{"Chrome (uBlock Origin Lite)"},
	}
	b, err := json.Marshal(in)
	if err != nil {
		t.Fatal(err)
	}
	var out adBlockState
	if err := json.Unmarshal(b, &out); err != nil {
		t.Fatal(err)
	}
	if !out.DNS["Wi-Fi"].DHCP || out.DNS["Ethernet"].Servers[0] != "1.1.1.1" || !out.DNSApplied {
		t.Fatalf("round trip %+v", out)
	}
}

func TestNetshCommandValidation(t *testing.T) {
	good := [][]string{
		{"interface", "ip", "set", "dns", "name=Local Area Connection", "static", "94.140.14.14"},
		{"interface", "ip", "add", "dns", "name=Wi-Fi", "94.140.15.15", "index=2"},
		{"interface", "ip", "set", "dns", "name=Ethernet", "dhcp"},
	}
	encoded, err := encodeNetshCommands(good)
	if err != nil {
		t.Fatal(err)
	}
	if err := validateNetshCommands(encoded); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(encoded, "name=Local Area Connection\tstatic\t94.140.14.14") {
		t.Fatalf("encoded = %q", encoded)
	}
	bad := [][][]string{
		{{"interface", "ip", "set", "dns", "name=Wi-Fi", "static", "94.140.14.14", "&", "calc"}},
		{{"interface", "ip", "set", "dns", "name=Wi-Fi&calc", "dhcp"}},
		{{"interface", "ip", "set", "dns", "name=Wi-Fi", "static", "not-an-ip"}},
		{{"interface", "ip", "delete", "dns", "name=Wi-Fi", "dhcp"}},
		{{"advfirewall", "set", "allprofiles", "state", "off"}},
		{{"interface", "ip", "add", "dns", "name=Wi-Fi", "1.1.1.1", "index=99"}},
		{},
	}
	for _, cmds := range bad {
		if _, err := encodeNetshCommands(cmds); err == nil {
			t.Fatalf("accepted bad netsh batch %v", cmds)
		}
	}
	if err := validateNetshCommands("interface\tip\tset\tdns\tname=X\tdhcp\ncalc.exe"); err == nil {
		t.Fatal("validateNetshCommands accepted injected line")
	}
}

// Stop/restore audit (device evidence 2026-12-25: after stopping, the open
// browser still showed the US Tor exit): restore must notify browsers, and
// stop must kill orphan tor.exe even with no child handle.
func TestRestoreSnapshotNotifiesBrowsers(t *testing.T) {
	calls := 0
	old := proxyRefreshFn
	proxyRefreshFn = func() { calls++ }
	defer func() { proxyRefreshFn = old }()
	restoreSnapshot(&netSnapshot{DNSByAdapter: map[string][]string{}})
	if calls != 1 {
		t.Fatalf("proxy refresh called %d times, want 1", calls)
	}
	restoreSnapshot(nil)
	if calls != 1 {
		t.Fatalf("nil snapshot must not notify, calls=%d", calls)
	}
}

func TestStopTorKillsOrphanTor(t *testing.T) {
	kills := 0
	oldKill, oldRefresh := killTorProcessesFn, proxyRefreshFn
	killTorProcessesFn = func() { kills++ }
	proxyRefreshFn = func() {}
	defer func() { killTorProcessesFn, proxyRefreshFn = oldKill, oldRefresh }()
	torCmd = nil // orphan scenario: this process never started Tor
	if err := stopTor(); err != nil {
		t.Fatal(err)
	}
	if kills != 1 {
		t.Fatalf("orphan tor.exe sweep called %d times, want 1", kills)
	}
}

func TestCountryMatchesGate(t *testing.T) {
	if !countryMatches("us", "us") || !countryMatches("", "eg") {
		t.Fatal("matching/any country must pass")
	}
	if countryMatches("us", "eg") || countryMatches("us", "") {
		t.Fatal("chosen US with Egypt/unverified exit must fail the claim gate")
	}
}

func TestParseProxySettings(t *testing.T) {
	en, srv := parseProxySettings(
		"    ProxyEnable    REG_DWORD    0x1",
		"    ProxyServer    REG_SZ    socks=127.0.0.1:9050")
	if !en || srv != "socks=127.0.0.1:9050" {
		t.Fatalf("got %v %q", en, srv)
	}
	en, _ = parseProxySettings("    ProxyEnable    REG_DWORD    0x0", "")
	if en {
		t.Fatal("disabled proxy parsed as enabled")
	}
}
