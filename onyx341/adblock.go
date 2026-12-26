package main

// منع الإعلانات — two honest layers:
//  1. AdGuard DNS on the PC: blocks many site ads/trackers by domain.
//     It does NOT block YouTube ads (they come from YouTube's own domains).
//  2. An in-browser blocker, which is what actually stops YouTube ads:
//     uBlock Origin Lite (Chrome) / uBlock Origin (Edge), force-installed
//     through the per-user browser policy (HKCU, no admin needed) and
//     cleanly removable by this app. Firefox gets a guided official-store
//     install instead, because its force-install policy is machine-wide.
// No HTTPS interception, no 100% promise: filter lists are maintained by
// the uBlock Origin project (Raymond Hill / gorhill) and update themselves.

import (
	"encoding/json"
	"fmt"
	"net"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"time"
)

// Official extension IDs / store pages (verified 2026-12-25 against the
// Chrome Web Store listing by Raymond Hill (gorhill), the Microsoft Edge
// Add-ons listing, and Mozilla Add-ons).
const (
	chromeBlockerID  = "ddkjiahejlhfcafbddmgiahcphecmpfh" // uBlock Origin Lite
	chromeUpdateURL  = "https://clients2.google.com/service/update2/crx"
	chromeStoreURL   = "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh"
	edgeBlockerID    = "odfafepnkmbhccpbejgmiehpchacaeak" // uBlock Origin
	edgeUpdateURL    = "https://edge.microsoft.com/extensionwebstorebase/v1/crx"
	edgeStoreURL     = "https://microsoftedge.microsoft.com/addons/detail/ublock-origin/odfafepnkmbhccpbejgmiehpchacaeak"
	firefoxStoreURL  = "https://addons.mozilla.org/en-US/firefox/addon/ublock-origin/"
	adblockDNSPreset = "adguard"
)

type browserBlocker struct {
	Name      string // arabic label for logs
	Key       string // HKCU policy key for ExtensionInstallForcelist
	ExtID     string
	UpdateURL string
	StoreURL  string
	ExePaths  []string // candidate install locations (env vars expanded)
}

func chromiumBlockers() []browserBlocker {
	expand := func(paths ...string) []string {
		var out []string
		for _, p := range paths {
			out = append(out, os.ExpandEnv(p))
		}
		return out
	}
	return []browserBlocker{
		{
			Name:      "Chrome (uBlock Origin Lite)",
			Key:       `HKCU\Software\Policies\Google\Chrome\ExtensionInstallForcelist`,
			ExtID:     chromeBlockerID,
			UpdateURL: chromeUpdateURL,
			StoreURL:  chromeStoreURL,
			ExePaths: expand(
				`$ProgramFiles\Google\Chrome\Application\chrome.exe`,
				`$ProgramFiles(x86)\Google\Chrome\Application\chrome.exe`,
				`$LOCALAPPDATA\Google\Chrome\Application\chrome.exe`,
			),
		},
		{
			Name:      "Edge (uBlock Origin)",
			Key:       `HKCU\Software\Policies\Microsoft\Edge\ExtensionInstallForcelist`,
			ExtID:     edgeBlockerID,
			UpdateURL: edgeUpdateURL,
			StoreURL:  edgeStoreURL,
			ExePaths: expand(
				`$ProgramFiles(x86)\Microsoft\Edge\Application\msedge.exe`,
				`$ProgramFiles\Microsoft\Edge\Application\msedge.exe`,
			),
		},
	}
}

func firefoxInstalled() bool {
	for _, p := range []string{
		os.ExpandEnv(`$ProgramFiles\Mozilla Firefox\firefox.exe`),
		os.ExpandEnv(`$ProgramFiles(x86)\Mozilla Firefox\firefox.exe`),
	} {
		if fileExists(p) {
			return true
		}
	}
	return false
}

func (b browserBlocker) installed() bool {
	for _, p := range b.ExePaths {
		if fileExists(p) {
			return true
		}
	}
	return false
}

// policyValue is the ExtensionInstallForcelist entry: "<id>;<update URL>".
func (b browserBlocker) policyValue() string { return b.ExtID + ";" + b.UpdateURL }

// mergeForcelist decides where our entry goes in the numbered policy list.
// Returns the value name to write and whether a write is needed at all.
// Existing entries (other extensions) are never touched.
func mergeForcelist(existing map[string]string, extID string) (name string, write bool) {
	for n, v := range existing {
		if strings.HasPrefix(v, extID) {
			return n, false // already force-installed
		}
	}
	for i := 1; ; i++ {
		n := strconv.Itoa(i)
		if _, taken := existing[n]; !taken {
			return n, true
		}
	}
}

// forcelistRemovalNames lists only the entries that are ours (matching ID),
// so disabling never removes someone else's forced extension.
func forcelistRemovalNames(existing map[string]string, extID string) []string {
	var names []string
	for n, v := range existing {
		if strings.HasPrefix(v, extID) {
			names = append(names, n)
		}
	}
	sort.Strings(names)
	return names
}

var regValueRe = regexp.MustCompile(`(?m)^\s+(\S+)\s+REG_SZ\s+(.+?)\s*$`)

// parseRegQueryValues parses `reg query <key>` output into name -> value.
func parseRegQueryValues(out string) map[string]string {
	vals := map[string]string{}
	for _, m := range regValueRe.FindAllStringSubmatch(out, -1) {
		vals[m[1]] = m[2]
	}
	return vals
}

func regQueryValues(key string) map[string]string {
	cmd := hiddenCommand("reg", "query", key)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return map[string]string{}
	}
	return parseRegQueryValues(string(out))
}

func regAddValue(key, name, value string) error {
	cmd := hiddenCommand("reg", "add", key, "/v", name, "/t", "REG_SZ", "/d", value, "/f")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	return nil
}

func regDeleteValue(key, name string) error {
	cmd := hiddenCommand("reg", "delete", key, "/v", name, "/f")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	return nil
}

// ---- DNS layer with exact snapshot/restore ----

type adapterDNS struct {
	DHCP    bool     `json:"dhcp"`
	Servers []string `json:"servers,omitempty"`
}

func connectedAdapters() ([]string, error) {
	cmd := hiddenCommand("netsh", "interface", "show", "interface")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return nil, fmt.Errorf("netsh: %v", err)
	}
	adapters := parseAdapters(string(out))
	if len(adapters) == 0 {
		return nil, fmt.Errorf("ملقيتش كارت شبكة متصل")
	}
	return adapters, nil
}

// currentDNS snapshots every connected adapter's DNS (DHCP or exact servers).
func currentDNS() map[string]adapterDNS {
	snap := map[string]adapterDNS{}
	adapters, err := connectedAdapters()
	if err != nil {
		return snap
	}
	for _, a := range adapters {
		cmd := hiddenCommand("netsh", "interface", "ip", "show", "dns", "name="+a)
		hideWindow(cmd)
		if out, err := cmd.CombinedOutput(); err == nil {
			servers := parseDNSServers(string(out))
			snap[a] = adapterDNS{DHCP: len(servers) == 0, Servers: servers}
		}
	}
	return snap
}

func dnsApplyCommands(adapters []string, preset string) [][]string {
	p := dnsPresets[preset]
	var cmds [][]string
	for _, a := range adapters {
		cmds = append(cmds,
			[]string{"interface", "ip", "set", "dns", "name=" + a, "static", p[0]},
			[]string{"interface", "ip", "add", "dns", "name=" + a, p[1], "index=2"},
		)
	}
	return cmds
}

func dnsRestoreCommands(snap map[string]adapterDNS) [][]string {
	names := make([]string, 0, len(snap))
	for a := range snap {
		names = append(names, a)
	}
	sort.Strings(names)
	var cmds [][]string
	for _, a := range names {
		d := snap[a]
		if d.DHCP || len(d.Servers) == 0 {
			cmds = append(cmds, []string{"interface", "ip", "set", "dns", "name=" + a, "dhcp"})
			continue
		}
		cmds = append(cmds, []string{"interface", "ip", "set", "dns", "name=" + a, "static", d.Servers[0]})
		for i, s := range d.Servers[1:] {
			cmds = append(cmds, []string{"interface", "ip", "add", "dns", "name=" + a, s, fmt.Sprintf("index=%d", i+2)})
		}
	}
	return cmds
}

func runNetshAll(cmds [][]string) error {
	for _, c := range cmds {
		cmd := hiddenCommand("netsh", c...)
		hideWindow(cmd)
		if out, err := cmd.CombinedOutput(); err != nil {
			return fmt.Errorf("%s", strings.TrimSpace(string(out)))
		}
	}
	return nil
}

// validateNetshCommand checks one netsh DNS command against the exact
// shapes this app issues. Anything else — extra verbs, shell
// metacharacters, non-IPv4 servers — is refused, so the elevated
// batch can never become a general command runner.
func validateNetshCommand(c []string) error {
	if len(c) < 5 || c[0] != "interface" || c[1] != "ip" || c[3] != "dns" {
		return fmt.Errorf("أمر netsh مش من الشكل المسموح: %v", c)
	}
	if !strings.HasPrefix(c[4], "name=") || len(c[4]) == len("name=") ||
		strings.ContainsAny(c[4], "\t\r\n\x00\"&|;<>^`$") {
		return fmt.Errorf("اسم كارت الشبكة مش صالح: %q", c[4])
	}
	isIPv4 := func(s string) bool {
		ip := net.ParseIP(s)
		return ip != nil && ip.To4() != nil && strings.Count(s, ".") == 3
	}
	switch {
	case c[2] == "set" && len(c) == 6 && c[5] == "dhcp":
		return nil
	case c[2] == "set" && len(c) == 7 && c[5] == "static" && isIPv4(c[6]):
		return nil
	case c[2] == "add" && len(c) == 7 && isIPv4(c[5]) &&
		len(c[6]) == len("index=N") && strings.HasPrefix(c[6], "index=") &&
		c[6][len(c[6])-1] >= '1' && c[6][len(c[6])-1] <= '9':
		return nil
	}
	return fmt.Errorf("أمر netsh مش من الشكل المسموح: %v", c)
}

// encodeNetshCommands renders validated commands for the elevated
// helper: tokens tab-joined, commands newline-joined, carried in one
// environment variable. No .bat file is written or executed.
func encodeNetshCommands(cmds [][]string) (string, error) {
	if len(cmds) == 0 {
		return "", fmt.Errorf("مفيش أوامر netsh")
	}
	var lines []string
	for _, c := range cmds {
		if err := validateNetshCommand(c); err != nil {
			return "", err
		}
		lines = append(lines, strings.Join(c, "\t"))
	}
	return strings.Join(lines, "\n"), nil
}

// validateNetshCommands re-validates the encoded form (the elevated
// helper's parameter check).
func validateNetshCommands(encoded string) error {
	if strings.TrimSpace(encoded) == "" {
		return fmt.Errorf("مفيش أوامر netsh")
	}
	for _, line := range strings.Split(encoded, "\n") {
		if err := validateNetshCommand(strings.Split(line, "\t")); err != nil {
			return err
		}
	}
	return nil
}

// runNetshElevated runs the netsh batch through one UAC prompt via
// the fixed allowlisted "netsh-dns" elevated script. This is the only
// place ad-blocking asks for admin, and only when the direct attempt
// was refused.
func runNetshElevated(cmds [][]string) error {
	encoded, err := encodeNetshCommands(cmds)
	if err != nil {
		return err
	}
	if err := runElevatedCommand("netsh-dns", map[string]string{
		"ONYX_ELEV_COMMANDS": encoded,
	}); err != nil {
		return fmt.Errorf("طلب صلاحية المسؤول اترفض أو فشل: %v", err)
	}
	return nil
}

// applyNetsh tries directly, then with one UAC prompt, then verifies by
// re-reading the real state — success is claimed only when verified.
func applyNetsh(cmds [][]string, verify func() bool) error {
	if err := runNetshAll(cmds); err == nil {
		_ = hiddenCommand("ipconfig", "/flushdns").Run()
		if verify() {
			return nil
		}
	}
	st.logf("تغيير DNS محتاج صلاحية مسؤول — هيظهر طلب UAC، دوس «نعم» لو موافق")
	if err := runNetshElevated(cmds); err != nil {
		return err
	}
	time.Sleep(time.Second)
	if !verify() {
		return fmt.Errorf("الأوامر اتنفذت بس التحقق من DNS الجديد فشل")
	}
	return nil
}

func dnsIsPreset(preset string) bool {
	want := dnsPresets[preset][0]
	snap := currentDNS()
	if len(snap) == 0 {
		return false
	}
	for _, d := range snap {
		found := false
		for _, s := range d.Servers {
			if s == want {
				found = true
			}
		}
		if !found {
			return false
		}
	}
	return true
}

// ---- persisted ad-block state (survives app restarts; settings untouched) ----

type adBlockState struct {
	On         bool                  `json:"on"`
	DNSApplied bool                  `json:"dns_applied"`
	DNS        map[string]adapterDNS `json:"dns,omitempty"`
	Browsers   []string              `json:"browsers,omitempty"` // labels we applied
	AppliedAt  string                `json:"applied_at,omitempty"`
}

func adBlockStatePath() string { return filepath.Join(appDir(), "adblock-state.json") }

func loadAdBlockState() *adBlockState {
	b, err := os.ReadFile(adBlockStatePath())
	if err != nil {
		return nil
	}
	var s adBlockState
	if json.Unmarshal(b, &s) != nil || !s.On {
		return nil
	}
	return &s
}

func saveAdBlockState(s *adBlockState) {
	if s == nil {
		_ = os.Remove(adBlockStatePath())
		return
	}
	b, _ := json.Marshal(s)
	_ = os.WriteFile(adBlockStatePath(), b, 0o600)
}

func setAdBlockFlag(on bool) {
	st.mu.Lock()
	st.AdBlockOn = on
	st.mu.Unlock()
}

// enableAdBlock applies both layers and logs exactly what did/didn't apply.
func enableAdBlock() {
	if runtime.GOOS != "windows" {
		st.logf("✗ منع الإعلانات لويندوز بس")
		return
	}
	if loadAdBlockState() != nil {
		st.logf("🚫 منع الإعلانات شغال أصلًا — لو يوتيوب لسه فيه إعلانات، اقفل المتصفح وافتحه تاني")
		setAdBlockFlag(true)
		return
	}
	st.logf("🚫 بنفعّل منع الإعلانات بطبقتين: DNS + مانع جوه المتصفح (هو اللي بيوقف إعلانات يوتيوب)")

	state := &adBlockState{On: true, AppliedAt: time.Now().Format("2006-01-02 15:04")}

	// Layer 1: DNS, with the prior state saved for exact restore.
	state.DNS = currentDNS()
	if adapters, err := connectedAdapters(); err == nil {
		err := applyNetsh(dnsApplyCommands(adapters, adblockDNSPreset), func() bool {
			return dnsIsPreset(adblockDNSPreset)
		})
		if err != nil {
			st.logf("⚠ طبقة DNS ما اتطبقتش: %v — إعلانات المواقع العامة ممكن تفضل ظاهرة، وطبقة المتصفح هي الأهم ليوتيوب", err)
		} else {
			state.DNSApplied = true
			st.logf("✓ طبقة DNS اتطبقت (AdGuard 94.140.14.14) — بتحجب إعلانات مواقع كتير، بس لوحدها ما بتحجبش يوتيوب")
		}
	} else {
		st.logf("⚠ طبقة DNS ما اتطبقتش: %v", err)
	}

	// Layer 2: in-browser blocker via per-user policy (no admin).
	browserOK := false
	for _, b := range chromiumBlockers() {
		if !b.installed() {
			st.logf("• %s مش متثبت على الجهاز — تخطيته", b.Name)
			continue
		}
		existing := regQueryValues(b.Key)
		name, write := mergeForcelist(existing, b.ExtID)
		if !write {
			st.logf("✓ %s مثبّت أصلًا بسياسة المتصفح", b.Name)
			state.Browsers = append(state.Browsers, b.Name)
			browserOK = true
			continue
		}
		if err := regAddValue(b.Key, name, b.policyValue()); err != nil {
			st.logf("⚠ معرفتش أفعّل %s: %v — ثبّته يدويًا من زرار المتجر الرسمي", b.Name, err)
			continue
		}
		st.logf("✓ %s هيتثبت تلقائيًا من المتجر الرسمي — اقفل المتصفح وافتحه تاني عشان يظهر ويشتغل على يوتيوب", b.Name)
		state.Browsers = append(state.Browsers, b.Name)
		browserOK = true
	}
	if firefoxInstalled() {
		st.logf("• Firefox متثبت: تثبيته التلقائي محتاج سياسة على مستوى الجهاز، فمش هفرضه — دوس زرار «uBlock Origin لفايرفوكس» وثبّته من المتجر الرسمي مرة واحدة")
	}

	if !state.DNSApplied && !browserOK {
		st.logf("✗ منع الإعلانات ما اتطبقش في أي طبقة — راجع السطور اللي فوق")
		st.mu.Lock()
		st.Result = "منع الإعلانات ما اتطبقش — راجع اللوج"
		st.mu.Unlock()
		return
	}
	saveAdBlockState(state)
	setAdBlockFlag(true)
	st.mu.Lock()
	st.Result = "🚫 منع الإعلانات شغال — اقفل المتصفح وافتحه تاني، وبعدين جرّب يوتيوب"
	st.mu.Unlock()
	st.logf("🚫 تمام. ملحوظة صادقة: مفيش مانع بيضمن 100%% للأبد — يوتيوب بيغيّر طرقه وقوائم الحجب بتتحدث لوحدها")
}

// disableAdBlock removes only what we added and restores the exact prior DNS.
func disableAdBlock() {
	if runtime.GOOS != "windows" {
		st.logf("✗ منع الإعلانات لويندوز بس")
		return
	}
	state := loadAdBlockState()
	st.logf("🚫 بنوقف منع الإعلانات وبنرجّع اللي غيّرناه…")

	for _, b := range chromiumBlockers() {
		existing := regQueryValues(b.Key)
		names := forcelistRemovalNames(existing, b.ExtID)
		for _, n := range names {
			if err := regDeleteValue(b.Key, n); err != nil {
				st.logf("⚠ معرفتش أشيل سياسة %s: %v", b.Name, err)
			} else {
				st.logf("✓ شلت سياسة %s — المتصفح هيشيل الإضافة بعد إعادة تشغيله", b.Name)
			}
		}
	}

	if state != nil && state.DNSApplied && len(state.DNS) > 0 {
		err := applyNetsh(dnsRestoreCommands(state.DNS), func() bool {
			return !dnsIsPreset(adblockDNSPreset)
		})
		if err != nil {
			st.logf("⚠ معرفتش أرجّع DNS الأصلي: %v — رجّعه يدويًا من زرار «رجّع التلقائي» في لوحة DNS", err)
		} else {
			st.logf("✓ رجّعت DNS زي ما كان بالظبط قبل منع الإعلانات")
		}
	} else {
		st.logf("• طبقة DNS ماكانتش مطبقة من عندنا — مفيش حاجة أرجّعها")
	}

	saveAdBlockState(nil)
	setAdBlockFlag(false)
	st.mu.Lock()
	st.Result = "منع الإعلانات وقف"
	st.mu.Unlock()
}
