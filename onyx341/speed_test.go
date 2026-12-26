package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func TestStreamingBypassList(t *testing.T) {
	off := proxyBypassListValue(false)
	if off != "<local>" {
		t.Fatalf("bypass off list = %q, want <local> only", off)
	}
	on := proxyBypassListValue(true)
	for _, want := range []string{"<local>", "*.youtube.com", "*.googlevideo.com", "*.ytimg.com", "*.youtube-nocookie.com"} {
		if !strings.Contains(on, want) {
			t.Fatalf("bypass on list %q missing %q", on, want)
		}
	}
	if systemProxyOverrideValue(true) != on || systemProxyOverrideValue(false) != off {
		t.Fatal("WinINET override must mirror the policy bypass list")
	}
	// Policy values carry the list exactly; off = no streaming domains.
	if v := torBrowserProxyValuesFor(false); strings.Contains(v["ProxyBypassList"], "youtube") {
		t.Fatalf("privacy default must not bypass YouTube: %q", v["ProxyBypassList"])
	}
	if v := torBrowserProxyValuesFor(true); !strings.Contains(v["ProxyBypassList"], "*.googlevideo.com") {
		t.Fatalf("bypass policy missing googlevideo: %q", v["ProxyBypassList"])
	}
	if v := torBrowserProxyValuesFor(true); v["ProxyServer"] != "socks5://127.0.0.1:9050" {
		t.Fatalf("proxy server changed: %q", v["ProxyServer"])
	}
}

// Bypass apply/restore exactness through the existing policy snapshot:
// pin with bypass, then restore must return the prior policy byte-exact.
func TestBypassPolicyApplyRestoreExact(t *testing.T) {
	store := newMockRegStore()
	chrome := browserPolicyKeys[0]
	_ = store.Set(chrome, "ProxyBypassList", "REG_SZ", "intranet.example")
	names := []string{"ProxyMode", "ProxyServer", "ProxyBypassList"}
	snap, err := takePolicySnapshot(store, browserPolicyKeys, names)
	if err != nil {
		t.Fatal(err)
	}
	if err := applyPolicyValues(store, browserPolicyKeys, torBrowserProxyValuesFor(true)); err != nil {
		t.Fatal(err)
	}
	got, _ := store.Get(chrome, "ProxyBypassList")
	if !strings.Contains(got.Data, "*.youtube.com") {
		t.Fatalf("applied bypass = %q", got.Data)
	}
	// Toggle off while Tor stays on: list shrinks back to <local>.
	if err := applyPolicyValues(store, browserPolicyKeys, torBrowserProxyValuesFor(false)); err != nil {
		t.Fatal(err)
	}
	got, _ = store.Get(chrome, "ProxyBypassList")
	if got.Data != "<local>" {
		t.Fatalf("bypass off list = %q", got.Data)
	}
	if err := restorePolicySnapshot(store, snap); err != nil {
		t.Fatal(err)
	}
	got, _ = store.Get(chrome, "ProxyBypassList")
	if !got.Exists || got.Data != "intranet.example" {
		t.Fatalf("restored bypass = %+v, want prior value exactly", got)
	}
	for _, key := range browserPolicyKeys {
		if v, _ := store.Get(key, "ProxyServer"); key != chrome && v.Exists {
			t.Fatalf("Edge ProxyServer invented by restore: %+v", v)
		}
	}
}

func TestModeTransitions(t *testing.T) {
	if decideSpeedRoute(true) != "warp" || decideSpeedRoute(false) != "direct" {
		t.Fatal("speed route: WARP when available, else direct — never Tor")
	}
	cases := []struct {
		torOn   bool
		current string
		want    string
		expect  string
	}{
		{false, "", "us", "start"},
		{true, "us", "us", "reuse"},
		{true, "de", "us", "restart"},
		{true, "de", "", "reuse"}, // any country: running Tor qualifies
		{false, "", "", "start"},
	}
	for _, c := range cases {
		if got := decidePrivacyAction(c.torOn, c.current, c.want); got != c.expect {
			t.Fatalf("decidePrivacyAction(%v,%q,%q)=%q want %q", c.torOn, c.current, c.want, got, c.expect)
		}
	}
	if modeConflict(true, false) == "" || modeConflict(false, true) == "" {
		t.Fatal("devil/account must block speed/privacy transitions")
	}
	if modeConflict(false, false) != "" {
		t.Fatal("no conflict expected when devil/account are off")
	}
	if decideNewIdentity(true) != "newnym" || decideNewIdentity(false) != "restart" {
		t.Fatal("new identity must prefer NEWNYM, restart only as fallback")
	}
}

// The bypass setting persists, defaults OFF, and is never effective in
// devil or account mode.
func TestBypassSettingPersistAndModeGate(t *testing.T) {
	dir := t.TempDir()
	t.Setenv("XDG_CONFIG_HOME", dir)
	t.Setenv("APPDATA", dir)
	// Reset the in-memory cache so the temp config dir is used.
	speedCfgMu.Lock()
	speedCfg, speedCfgReady = speedSettings{}, false
	speedCfgMu.Unlock()
	defer func() {
		speedCfgMu.Lock()
		speedCfg, speedCfgReady = speedSettings{}, false
		speedCfgMu.Unlock()
	}()

	if bypassSettingOn() {
		t.Fatal("streaming bypass must default OFF")
	}
	setSpeedSetting(func(s *speedSettings) { s.StreamingBypass = true; s.Mode = modePrivacy })
	if !effectiveBypassForPolicy() {
		t.Fatal("bypass must be effective in privacy when the user enabled it")
	}
	setMode(modeDevil)
	if effectiveBypassForPolicy() {
		t.Fatal("bypass must never be effective in devil mode")
	}
	setMode(modeAccount)
	if effectiveBypassForPolicy() {
		t.Fatal("bypass must never be effective in account mode")
	}
	setMode(modePrivacy)
	// Persisted to disk: a fresh load sees the setting.
	speedCfgMu.Lock()
	speedCfg, speedCfgReady = speedSettings{}, false
	speedCfgMu.Unlock()
	if !bypassSettingOn() || currentMode() != modePrivacy {
		t.Fatalf("persisted settings lost: %+v", loadSpeedSettings())
	}
	if _, err := os.Stat(filepath.Join(appDir(), "speed-settings.json")); err != nil {
		t.Fatalf("settings file missing: %v", err)
	}
}

func TestTorTuningArgsSafe(t *testing.T) {
	args := torArgs("/data", "us", []string{"--GeoIPFile", "geoip"})
	joined := strings.Join(args, " ")
	for _, want := range []string{
		"--SocksPort 127.0.0.1:9050",
		"--ControlPort 127.0.0.1:9051",
		"--CookieAuthentication 1",
		"--CircuitBuildTimeout 30",
		"--LearnCircuitBuildTimeout 1",
		"--MaxCircuitDirtiness 300",
		"--ExitNodes {us}", "--StrictNodes 1", "--GeoIPExcludeUnknown 1",
		"--GeoIPFile geoip",
	} {
		if !strings.Contains(joined, want) {
			t.Fatalf("tor args %q missing %q", joined, want)
		}
	}
	// Anonymity-weakening options must never appear.
	for _, banned := range []string{"ConnectionPadding", "EntryNodes", "NumEntryGuards", "ExcludeNodes"} {
		if strings.Contains(joined, banned) {
			t.Fatalf("tor args must not contain %q: %q", banned, joined)
		}
	}
	anyCountry := strings.Join(torArgs("/data", "", nil), " ")
	if strings.Contains(anyCountry, "ExitNodes") || strings.Contains(anyCountry, "GeoIPExcludeUnknown") {
		t.Fatalf("any-country must not pin exit nodes: %q", anyCountry)
	}
}

func TestParseTorControlReply(t *testing.T) {
	if parseTorControlReply("250 OK") != 250 {
		t.Fatal("250 not parsed")
	}
	if parseTorControlReply("515 Authentication failed") != 515 {
		t.Fatal("515 not parsed")
	}
	if parseTorControlReply("garbage") != 0 || parseTorControlReply("") != 0 {
		t.Fatal("garbage must parse as 0")
	}
}

func TestQuicAndProxyOffStates(t *testing.T) {
	if quicStateFromReg(regValue{Exists: false}) != "allowed-default" {
		t.Fatal("absent QuicAllowed = browser default (allowed)")
	}
	if quicStateFromReg(regValue{Exists: true, Type: "REG_DWORD", Data: "0x0"}) != "disabled" {
		t.Fatal("QuicAllowed 0 = disabled")
	}
	if quicStateFromReg(regValue{Exists: true, Type: "REG_DWORD", Data: "0x1"}) != "allowed" {
		t.Fatal("QuicAllowed 1 = allowed")
	}
	if !proxyOffFrom(false, "socks=127.0.0.1:9050") {
		t.Fatal("disabled proxy is off even with a stale server value")
	}
	if proxyOffFrom(true, "socks=127.0.0.1:9050") {
		t.Fatal("enabled Tor proxy is not off")
	}
	if !proxyOffFrom(true, "127.0.0.1:8080") {
		t.Fatal("enabled non-Tor proxy is not the Tor proxy")
	}
}

func TestYouTubeExpectationHonest(t *testing.T) {
	if !strings.Contains(youtubeExpectation(modePrivacy, true, false), "صوت بس") {
		t.Fatal("Tor without bypass must warn YouTube may be audio-only")
	}
	if !strings.Contains(youtubeExpectation(modePrivacy, true, true), "الحقيقي") {
		t.Fatal("bypass must state YouTube sees the real IP")
	}
	if !strings.Contains(youtubeExpectation(modeSpeed, false, false), "أسرع") {
		t.Fatal("speed mode expectation missing")
	}
}

// /api/state must not freeze while Tor connects: startTor holds
// torMu for the whole bootstrap, so the fast state read has to
// return the last confirmed value immediately, never queue.
func TestTorRunningFastNeverBlocks(t *testing.T) {
	// Establish a known cache value with torMu free.
	_ = torRunningFast()
	if torTransitioning() {
		t.Fatal("no transition expected with torMu free")
	}
	torMu.Lock() // simulate startTor mid-bootstrap
	defer torMu.Unlock()
	if !torTransitioning() {
		t.Fatal("held torMu must report transitioning")
	}
	done := make(chan bool, 1)
	go func() { done <- torRunningFast() }()
	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("torRunningFast blocked behind torMu — /api/state would freeze during Tor connect")
	}
}

// QUIC state: cached, stale served instantly with background
// refresh, invalidate forces a real read, and a hung fetch is
// bounded instead of freezing the state endpoint.
func TestReadQuicStateCache(t *testing.T) {
	orig := quicFetchFn
	defer func() { quicFetchFn = orig; invalidateQuicCache() }()
	calls := 0
	quicFetchFn = func() string { calls++; return "disabled" }
	invalidateQuicCache()
	if got := readQuicState(); got != "disabled" || calls != 1 {
		t.Fatalf("first read = %q calls=%d", got, calls)
	}
	if got := readQuicState(); got != "disabled" || calls != 1 {
		t.Fatalf("fresh cache must not refetch: %q calls=%d", got, calls)
	}
	// Stale: served immediately, refreshed in background.
	quicCache.Lock()
	quicCache.at = time.Now().Add(-quicCacheTTL - time.Second)
	quicCache.Unlock()
	quicFetchFn = func() string { calls++; return "allowed" }
	if got := readQuicState(); got != "disabled" {
		t.Fatalf("stale value must be served instantly, got %q", got)
	}
	deadline := time.Now().Add(2 * time.Second)
	for time.Now().Before(deadline) && readQuicState() != "allowed" {
		time.Sleep(10 * time.Millisecond)
	}
	if got := readQuicState(); got != "allowed" {
		t.Fatalf("background refresh never landed, got %q", got)
	}
	// Invalidate (policy write) forces a real synchronous read.
	invalidateQuicCache()
	quicFetchFn = func() string { return "disabled" }
	if got := readQuicState(); got != "disabled" {
		t.Fatalf("after invalidate = %q", got)
	}
	// Hung fetch: bounded, returns unknown, does not freeze.
	invalidateQuicCache()
	release := make(chan struct{})
	quicFetchFn = func() string { <-release; return "allowed" }
	start := time.Now()
	if got := readQuicState(); got != "unknown" {
		t.Fatalf("hung fetch = %q, want unknown", got)
	}
	if elapsed := time.Since(start); elapsed > 3*time.Second {
		t.Fatalf("hung fetch blocked state read for %s", elapsed)
	}
	close(release) // let the background fill land, then clean up
	deadline = time.Now().Add(2 * time.Second)
	for time.Now().Before(deadline) {
		quicCache.Lock()
		done := !quicCache.refreshing && quicCache.value == "allowed"
		quicCache.Unlock()
		if done {
			break
		}
		time.Sleep(10 * time.Millisecond)
	}
}
