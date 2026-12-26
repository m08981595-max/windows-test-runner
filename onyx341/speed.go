package main

// Speed architecture (v3.3.0).
//
// Honest premise, stated in the UI too: Tor is inherently slow and
// high-ping (three relays, TCP-only, QUIC disabled to stop UDP leaking
// around the SOCKS proxy). No tuning makes Tor fast; it only avoids
// needlessly slow circuits. Real speed comes from NOT using Tor:
//   - «وضع السرعة» (Speed): Tor off, proxy/policy removed, QUIC allowed
//     again, fastest *measured* DNS applied (snapshot/restore), WARP
//     connected when installed (fast tunnel), else direct-optimized.
//   - «وضع الخصوصية» (Privacy): Tor with the chosen exit country, QUIC
//     disabled (as before), optional streaming bypass (below).
//   - «وضع العفريت» (Devil): unchanged, and streaming bypass is never
//     effective inside it or inside account-country mode.
//
// Streaming bypass: while Tor is on, the user may let YouTube domains
// skip the proxy (ProxyBypassList + WinINET ProxyOverride) so video
// streams direct at full speed. Those sites then see the REAL IP —
// the UI says so in plain words. Default OFF in privacy; it only turns
// on when the user enables it. QUIC stays disabled even with bypass:
// QuicAllowed is a global browser policy, and allowing QUIC would let
// every site's UDP traffic leak around Tor, not just YouTube's.

import (
	"bufio"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"time"
)

const (
	modeNone    = ""
	modeSpeed   = "speed"
	modePrivacy = "privacy"
	modeDevil   = "devil"
	modeAccount = "account"

	torControlAddr = "127.0.0.1:9051"

	// A stable, long-lived public test video (Big Buck Bunny) so the
	// YouTube check measures playback, not a removed/private video.
	youtubeTestURL = "https://www.youtube.com/watch?v=aqz-KE-bpKQ"
)

// streamingBypassDomains are the only hosts allowed to skip Tor when the
// user enables the bypass. Bare domains are included because Chrome's
// "*.youtube.com" pattern does not match the bare "youtube.com".
var streamingBypassDomains = []string{
	"*.youtube.com", "youtube.com",
	"*.googlevideo.com",
	"*.ytimg.com",
	"*.youtube-nocookie.com", "youtube-nocookie.com",
}

// proxyBypassListValue is the Chrome/Edge ProxyBypassList policy value.
func proxyBypassListValue(bypass bool) string {
	if !bypass {
		return "<local>"
	}
	return "<local>;" + strings.Join(streamingBypassDomains, ";")
}

// systemProxyOverrideValue is the WinINET ProxyOverride value, same list.
func systemProxyOverrideValue(bypass bool) string {
	return proxyBypassListValue(bypass)
}

// ---- persisted speed settings (bypass toggle + mode + Tor country) ----

type speedSettings struct {
	StreamingBypass bool   `json:"streaming_bypass"`
	Mode            string `json:"mode"`
	TorCountry      string `json:"tor_country"`
}

var (
	speedMu       sync.Mutex // serializes mode transitions / bypass / new identity
	speedCfgMu    sync.Mutex
	speedCfg      speedSettings
	speedCfgReady bool
)

func speedSettingsPath() string { return filepath.Join(appDir(), "speed-settings.json") }

func loadSpeedSettings() speedSettings {
	speedCfgMu.Lock()
	defer speedCfgMu.Unlock()
	if speedCfgReady {
		return speedCfg
	}
	speedCfgReady = true
	if b, err := os.ReadFile(speedSettingsPath()); err == nil {
		_ = json.Unmarshal(b, &speedCfg)
	}
	return speedCfg
}

func saveSpeedSettingsLocked() {
	b, _ := json.Marshal(speedCfg)
	_ = os.WriteFile(speedSettingsPath(), b, 0o600)
}

func setSpeedSetting(mut func(*speedSettings)) speedSettings {
	loadSpeedSettings()
	speedCfgMu.Lock()
	defer speedCfgMu.Unlock()
	mut(&speedCfg)
	saveSpeedSettingsLocked()
	return speedCfg
}

func currentMode() string { return loadSpeedSettings().Mode }

func setMode(m string) { setSpeedSetting(func(s *speedSettings) { s.Mode = m }) }

func bypassSettingOn() bool { return loadSpeedSettings().StreamingBypass }

// effectiveBypassForPolicy decides what the proxy policy must contain
// right now. Devil and account-country modes never bypass: devil is
// unchanged by design, and account mode exists to align every signal
// (a direct YouTube connection would contradict the chosen country).
func effectiveBypassForPolicy() bool {
	if !bypassSettingOn() {
		return false
	}
	switch currentMode() {
	case modeDevil, modeAccount:
		return false
	}
	return true
}

// bypassEffectiveNow is for status display: setting on, allowed in this
// mode, and Tor actually running. Display path: never blocks.
func bypassEffectiveNow() bool {
	return effectiveBypassForPolicy() && torRunningFast()
}

// ---- non-blocking Tor state for /api/state ----
//
// startTor/stopTor hold torMu for the whole transition: bootstrap
// (up to 240s), exit verification (up to ~80s), policy writes and
// browser restarts. torRunning() takes that same mutex, so every
// /api/state poll froze until Tor finished connecting — the UI
// looked dead exactly while the user was watching it connect.
// torRunningFast never waits: it TryLocks torMu, and while a
// transition owns it, returns the last confirmed state. Mutating
// flows (start/stop/decide) keep using blocking torRunning() for
// correctness; only display/state paths use the fast variant.
// /api/state (main.go snapshot) must call torRunningFast, not
// torRunning — see the patch note in the delivery report.
var torFastCache struct {
	sync.Mutex
	running bool
	known   bool
}

func torRunningFast() bool {
	if torMu.TryLock() {
		running := torCmd != nil && torCmd.Process != nil
		torMu.Unlock()
		torFastCache.Lock()
		torFastCache.running, torFastCache.known = running, true
		torFastCache.Unlock()
		return running
	}
	// A Tor start/stop transition is in progress: serve the last
	// confirmed state instantly instead of queueing behind it.
	torFastCache.Lock()
	defer torFastCache.Unlock()
	return torFastCache.known && torFastCache.running
}

// torTransitioning reports whether a Tor start/stop currently owns
// torMu, for state display ("connecting…") without blocking.
func torTransitioning() bool {
	if torMu.TryLock() {
		torMu.Unlock()
		return false
	}
	return true
}

func torCountryState() string { return loadSpeedSettings().TorCountry }

func setTorCountryState(c string) {
	setSpeedSetting(func(s *speedSettings) { s.TorCountry = c })
}

// ---- Tor tuning (safe values only) ----

// torTuningArgs returns the circuit-tuning options passed to tor.
//
// Reasoning, honestly bounded:
//   - CircuitBuildTimeout 30 (default 60) with LearnCircuitBuildTimeout 1:
//     abandon a circuit build that is clearly stalling sooner, while Tor
//     still learns the real timeout from observed builds and adapts.
//     This trims worst-case waits; it does not make a built circuit faster.
//   - MaxCircuitDirtiness 300 (default 600): new streams stop reusing a
//     circuit sooner, so a slow exit is escaped within ~5 minutes instead
//     of ~10. Existing streams (a playing video) are unaffected either way.
//   - ConnectionPadding is deliberately NOT touched: padding resists
//     traffic-analysis fingerprinting, and disabling it would trade real
//     anonymity for a marginal, unproven gain. Default stays on.
//   - No EntryNodes/ExitNodes widening, no path-length changes, nothing
//     that weakens anonymity. Tor remains slow/high-ping by design.
func torTuningArgs() []string {
	return []string{
		"--CircuitBuildTimeout", "30",
		"--LearnCircuitBuildTimeout", "1",
		"--MaxCircuitDirtiness", "300",
	}
}

// torArgs builds the full tor command line. The control port is
// loopback-only with cookie authentication, used for SIGNAL NEWNYM
// (new identity) without restarting Tor.
func torArgs(dataDir, country string, geoArgs []string) []string {
	args := []string{
		"--SocksPort", torSocksAddr,
		"--ControlPort", torControlAddr,
		"--CookieAuthentication", "1",
		"--DataDirectory", dataDir,
		"--Log", "notice stdout",
	}
	args = append(args, torTuningArgs()...)
	args = append(args, geoArgs...)
	if country != "" {
		// ExitNodes restricts exits to the country (StrictNodes only
		// governs ExcludeNodes, kept harmless); GeoIPExcludeUnknown
		// stops relays Tor cannot geolocate from slipping through.
		args = append(args, "--ExitNodes", "{"+country+"}", "--StrictNodes", "1",
			"--GeoIPExcludeUnknown", "1")
	}
	return args
}

// ---- mode decision helpers (pure, tested) ----

// decideSpeedRoute: WARP when installed (fast tunnel, IP becomes
// Cloudflare's), otherwise direct-optimized. Never Tor.
func decideSpeedRoute(warpAvailable bool) string {
	if warpAvailable {
		return "warp"
	}
	return "direct"
}

// decidePrivacyAction: reuse a running Tor already exiting in the wanted
// country, restart it for a different country, or start it fresh.
func decidePrivacyAction(torOn bool, currentCountry, wantCountry string) string {
	if !torOn {
		return "start"
	}
	if countryMatches(wantCountry, currentCountry) {
		return "reuse"
	}
	return "restart"
}

// modeConflict refuses speed/privacy transitions while devil or account
// mode owns the network state; the user stops that mode first.
func modeConflict(devilOn, accountOn bool) string {
	if devilOn {
		return "وضع العفريت شغال ومالك إعدادات الشبكة — وقّفه الأول من زراره، وبعدين بدّل الوضع"
	}
	if accountOn {
		return "وضع بلد الحساب شغال ومالك إعدادات الشبكة — وقّفه الأول من زراره، وبعدين بدّل الوضع"
	}
	return ""
}

type speedCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"` // ok | warn | fail | wait
	Detail string `json:"detail"`
}

func setModeState(mode string, checks []speedCheck) {
	setMode(mode)
	st.mu.Lock()
	st.Mode = mode
	st.ModeChecks = checks
	st.mu.Unlock()
}

// privacyChecks builds the mode checklist from a FRESH verification.
// Every new verification (privacy start, new identity, account start,
// identity check) replaces the whole list — a stale DE fail must never
// sit next to a later US success (device 2026-12-26).
func privacyChecks(country string, res torResult) []speedCheck {
	quic := readQuicState()
	return []speedCheck{
		{"خروج Tor", boolState(res.Verified && countryMatches(country, res.CountryCode)),
			fmt.Sprintf("%s بـIP %s (متحقق من نفق Tor نفسه، %s)", res.Country, res.IP, time.Now().Format("15:04:05"))},
		{"QUIC", boolState(quic == "disabled"), quicArabic(quic)},
		{"تجاوز بث يوتيوب", bypassCheckState(), bypassCheckDetail()},
		{"السرعة المتوقعة", "warn", "Tor بطيء وبينجه عالي بطبيعته — لو يوتيوب صوت بس، فعّل تجاوز البث أو روح وضع السرعة"},
	}
}

// noteVerifiedTorExit refreshes mode checks from any new verification
// while a Tor mode is active.
func noteVerifiedTorExit(country string, res torResult) {
	switch currentMode() {
	case modePrivacy, modeAccount, modeDevil:
		setModeState(currentMode(), privacyChecks(country, res))
	}
}

func setModeBusy(busy bool) {
	st.mu.Lock()
	st.ModeBusy = busy
	st.mu.Unlock()
}

// quicStateFromReg interprets Chrome's QuicAllowed policy value:
// absent = browser default (allowed), 0 = disabled, anything else allowed.
func quicStateFromReg(v regValue) string {
	if !v.Exists {
		return "allowed-default"
	}
	if strings.TrimSpace(v.Data) == "0x0" || strings.TrimSpace(v.Data) == "0" {
		return "disabled"
	}
	return "allowed"
}

// QUIC state is read on every /api/state poll (~900ms). The old
// version spawned reg.exe synchronously on each poll with no
// deadline: during Tor start (policy keys being written, machine
// loaded) that alone could stall the state endpoint. Now it is
// cached with stale-while-revalidate: fresh values return at once,
// stale values return at once and refresh in the background
// (single-flight), and only the first read after start/invalidate
// waits — bounded at 1.5s, then "unknown" instead of a freeze.
var quicCache struct {
	sync.Mutex
	value      string
	at         time.Time
	refreshing bool
}

const quicCacheTTL = 3 * time.Second

// quicFetchFn is injectable for tests.
var quicFetchFn = fetchQuicState

func fetchQuicState() string {
	store := regStoreBounded()
	if store == nil {
		return "unknown"
	}
	v, err := store.Get(`HKCU\Software\Policies\Google\Chrome`, "QuicAllowed")
	if err != nil {
		return "unknown"
	}
	return quicStateFromReg(v)
}

// invalidateQuicCache drops the cached value after QuicAllowed is
// written (setWebRTCLeakBlock), so the next read is a real one.
func invalidateQuicCache() {
	quicCache.Lock()
	quicCache.value, quicCache.at = "", time.Time{}
	quicCache.Unlock()
}

func readQuicState() string {
	quicCache.Lock()
	if quicCache.value != "" && time.Since(quicCache.at) < quicCacheTTL {
		v := quicCache.value
		quicCache.Unlock()
		return v
	}
	if quicCache.value != "" {
		// Stale: serve it now, refresh once in the background.
		stale := quicCache.value
		if !quicCache.refreshing {
			quicCache.refreshing = true
			go refreshQuicCache()
		}
		quicCache.Unlock()
		return stale
	}
	quicCache.Unlock()
	// Nothing cached (start, or just invalidated by a policy
	// write): one bounded synchronous fetch.
	done := make(chan string, 1)
	go func() { done <- quicFetchFn() }()
	select {
	case v := <-done:
		quicCache.Lock()
		quicCache.value, quicCache.at = v, time.Now()
		quicCache.Unlock()
		return v
	case <-time.After(1500 * time.Millisecond):
		// Fetch still running in the background; when it lands it
		// only fills the cache via refreshQuicCache's single-flight
		// guard on the next stale read. Report unknown, never hang.
		quicCache.Lock()
		if !quicCache.refreshing {
			quicCache.refreshing = true
			go func() {
				v := <-done
				quicCache.Lock()
				quicCache.value, quicCache.at, quicCache.refreshing = v, time.Now(), false
				quicCache.Unlock()
			}()
		}
		quicCache.Unlock()
		return "unknown"
	}
}

func refreshQuicCache() {
	v := quicFetchFn()
	quicCache.Lock()
	quicCache.value, quicCache.at, quicCache.refreshing = v, time.Now(), false
	quicCache.Unlock()
}

func quicArabic(state string) string {
	switch state {
	case "disabled":
		return "مقفول (سياسة المتصفح) — لازم في الخصوصية عشان UDP ما يهربش بره Tor"
	case "allowed", "allowed-default":
		return "مسموح — يوتيوب وجوجل بيستفيدوا منه في السرعة"
	default:
		return "مش معروف (مش قادر أقرا سياسة المتصفح)"
	}
}

// proxyOffFrom reports whether the WinINET proxy no longer points at Tor.
func proxyOffFrom(enabled bool, server string) bool {
	return !enabled || !strings.Contains(server, torSocksAddr)
}

func verifyProxyOff() bool {
	if runtime.GOOS != "windows" {
		return false
	}
	key := `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
	en, _ := runHiddenTimeout(3*time.Second, "reg", "query", key, "/v", "ProxyEnable")
	sv, _ := runHiddenTimeout(3*time.Second, "reg", "query", key, "/v", "ProxyServer")
	enabled, server := parseProxySettings(string(en), string(sv))
	return proxyOffFrom(enabled, server)
}

// ---- «وضع السرعة» ----

func startSpeedMode() error {
	speedMu.Lock()
	defer speedMu.Unlock()
	snap := st.snapshot()
	if msg := modeConflict(snap.DevilOn, snap.AccountOn); msg != "" {
		return fmt.Errorf("%s", msg)
	}
	setModeBusy(true)
	defer setModeBusy(false)
	setModeState(modeSpeed, []speedCheck{{"وضع السرعة", "wait", "بيتبدّل وبيتحقق دلوقتي — الفحوصات القديمة اتشالت"}})
	st.logf("🚀 وضع السرعة: Tor هيقف والبروكسي هيتشال وQUIC هيرجع مسموح — السرعة الحقيقية بتيجي من عدم استخدام Tor، مش من تظبيطه")
	st.logf("⚠ بصراحة: في وضع السرعة المواقع بتشوف IP بتاعك الحقيقي (أو IP بتاع WARP لو شغال) — دي مقايضة سرعة مقابل خصوصية")

	// 1) Tor off + proxy/policy removed + QUIC/WebRTC policy cleared.
	//    stopTor does all of that (and restarts browsers for the policy
	//    change, and resumes a WARP that Tor had paused).
	if torRunning() || browserPolicyPinned() {
		_ = stopTor()
	} else {
		// No Tor child, but sweep leftovers so "speed" is verified, not assumed.
		setWebRTCLeakBlock(false)
		if err := restoreBrowserProxyPolicy(); err != nil {
			st.logf("⚠ استرجاع سياسة بروكسي المتصفح: %v", err)
		}
		_ = setSystemProxy(false)
		killTorProcessesFn()
	}
	setMode(modeSpeed)

	// 2) Fastest measured DNS, applied with a persisted snapshot.
	dnsDetail := "ما اتغيّرش"
	if runtime.GOOS == "windows" {
		if detail, err := applyFastestDNS(); err != nil {
			dnsDetail = "فشل: " + err.Error()
			st.logf("⚠ أسرع DNS ما اتطبقش: %v — كمّلت بالـDNS الحالي", err)
		} else {
			dnsDetail = detail
		}
	} else {
		dnsDetail = "تغيير DNS لويندوز بس"
	}

	// 3) WARP when available; honest fallback to direct.
	route := decideSpeedRoute(warpCLI() != "")
	warpDetail := ""
	if route == "warp" {
		// ensureWarpConnected also repairs a Disabled/Stopped
		// CloudflareWARP service (one UAC) — the exact device
		// blocker that made speed mode fall back to direct.
		if detail, err := ensureWarpConnected(); err != nil {
			st.logf("⚠ WARP موجود بس معرفتش أوصّله: %v — كمّلت مباشر (direct) بدل ما أدّعي إنه شغال. زرار «شغّل خدمة WARP» في كارت Tor/WARP بيحاول الإصلاح تاني", err)
			route = "direct"
			warpDetail = "WARP فشل (" + err.Error() + ")، فالاتصال مباشر"
		} else {
			warpDetail = detail
		}
	} else {
		warpDetail = "WARP مش متثبت — اتصال مباشر مظبّط (Tor مقفول + أسرع DNS + QUIC مسموح). تنزيل WARP من زراره ممكن يسرّع أكتر عند ناس كتير، بس مش مضمون على كل خط"
	}

	// 4) Verify, measured: Tor off, proxy off, policy unpinned, QUIC
	//    allowed, public IP reachable, ping to 1.1.1.1.
	ip, ipErr := publicIPFn()
	ping := measurePing("1.1.1.1")
	quic := readQuicState()
	checks := []speedCheck{
		{"Tor", boolState(!torRunning()), "مقفول — مفيش 3 ريليهات في الطريق"},
		{"بروكسي ويندوز وسياسة المتصفح", boolState(verifyProxyOff() && !browserPolicyPinned()), "البروكسي مش بيوجّه لـTor وسياسة socks5 اتشالت"},
		{"QUIC", boolState(quic == "allowed" || quic == "allowed-default"), quicArabic(quic)},
		{"DNS", "ok", dnsDetail},
		{"المسار", "ok", warpDetail},
	}
	if ipErr == nil {
		checks = append(checks, speedCheck{"الـIP العام", "ok", ip})
		st.mu.Lock()
		st.PublicIP = ip
		st.mu.Unlock()
	} else {
		checks = append(checks, speedCheck{"الـIP العام", "fail", "معرفتش أجيبه: " + ipErr.Error()})
	}
	if ping >= 0 {
		checks = append(checks, speedCheck{"بينج 1.1.1.1", "ok", fmt.Sprintf("%dms (متوسط 4 محاولات)", ping)})
	} else {
		checks = append(checks, speedCheck{"بينج 1.1.1.1", "warn", "مفيش رد على البينج — الرقم مش متاح، مش هخترعه"})
	}
	setModeState(modeSpeed, checks)
	st.mu.Lock()
	if ipErr == nil {
		st.Result = "🚀 وضع السرعة شغال ومتحقق — المسار " + map[string]string{"warp": "WARP", "direct": "مباشر"}[route] + " بـIP " + ip
	} else {
		st.Result = "🚀 وضع السرعة اتظبط بس فحص الـIP فشل — راجع اللوج"
	}
	st.mu.Unlock()
	st.logf("🚀 وضع السرعة جاهز. جرّب يوتيوب دلوقتي — لو لسه بطيء، دوس «قيس دلوقتي» عشان نعرف البطء من الخط ولا من الجهاز ولا من برامج بتسحب في الخلفية")
	return nil
}

func boolState(ok bool) string {
	if ok {
		return "ok"
	}
	return "fail"
}

// ---- «وضع الخصوصية» ----

func startPrivacyMode(country string) error {
	speedMu.Lock()
	defer speedMu.Unlock()
	snap := st.snapshot()
	if msg := modeConflict(snap.DevilOn, snap.AccountOn); msg != "" {
		return fmt.Errorf("%s", msg)
	}
	if country != "" {
		if _, ok := torCountries[country]; !ok {
			return fmt.Errorf("بلد مش مدعومة: %s", country)
		}
	}
	setModeBusy(true)
	defer setModeBusy(false)
	// Set the mode before Tor starts so the bypass policy applied by
	// startTor reflects privacy rules (bypass only if the user enabled it).
	setModeState(modePrivacy, []speedCheck{{"وضع الخصوصية", "wait", "بيتبدّل وبيتحقق من بلد الخروج دلوقتي — الفحوصات القديمة اتشالت"}})
	st.logf("🕶 وضع الخصوصية: Tor ببلد الخروج %s — بصراحة Tor بطيء وبينجه عالي بطبيعته (3 ريليهات)، والتظبيط بيقلل الانتظار الوحش بس مش بيخليه سريع", torCountries[country])
	if bypassSettingOn() {
		st.logf("⚠ تجاوز البث (يوتيوب مباشر) مفعّل من عندك: يوتيوب هيشوف IP بتاعك الحقيقي، وباقي المواقع من Tor")
	} else {
		st.logf("تجاوز البث مقفول: كل حاجة بما فيها يوتيوب من Tor — يوتيوب هيبقى أبطأ، وده تمن الخصوصية الكاملة")
	}

	action := decidePrivacyAction(torRunning(), torCountryState(), country)
	var res torResult
	if action == "reuse" {
		info, err := socksIPInfoFor(country)
		if err != nil {
			// Running Tor no longer verifies: restart honestly.
			st.logf("Tor شغال بس التحقق من خروجه فشل (%v) — هرستره", err)
			action = "restart"
		} else {
			res = torResult{IP: info.IP, Country: info.Country, CountryCode: info.CountryCode, Verified: true}
			st.logf("✓ Tor شغال أصلًا ومتحقق خروجه من %s بـIP %s — هستعمله", info.Country, info.IP)
			// Re-apply policy so a bypass toggle made while Tor was
			// running under another mode takes effect exactly.
			if err := reapplyTorProxyPolicy(); err != nil {
				st.logf("⚠ إعادة تطبيق سياسة البروكسي: %v", err)
			}
		}
	}
	if action == "restart" {
		_ = stopTor()
		setMode(modePrivacy) // stopTor clears privacy mode; we are re-entering it
		action = "start"
	}
	if action == "start" {
		r, err := startTor(country)
		if err != nil {
			setModeState(modeNone, []speedCheck{{"وضع الخصوصية", "fail", err.Error()}})
			return err
		}
		res = r
	}
	setModeState(modePrivacy, privacyChecks(country, res))
	st.mu.Lock()
	if res.Verified && countryMatches(country, res.CountryCode) {
		st.Result = "🕶 وضع الخصوصية شغال ومتحقق — الخروج من " + res.Country + " بـIP " + res.IP
	} else if res.Verified {
		st.Result = "🕶 Tor شغال بس الخروج الفعلي " + res.Country + " مش البلد المختارة"
	} else {
		st.Result = "🕶 Tor شغال بـIP " + res.IP + " بس البلد غير مؤكدة"
	}
	st.mu.Unlock()
	return nil
}

func bypassCheckState() string {
	if bypassEffectiveNow() {
		return "warn"
	}
	return "ok"
}

func bypassCheckDetail() string {
	if bypassEffectiveNow() {
		return "مفعّل: يوتيوب ودومينات البث بيطلعوا مباشر وبيشوفوا IP بتاعك الحقيقي — باقي المواقع من Tor"
	}
	return "مقفول: يوتيوب كمان من Tor (أبطأ، خصوصية كاملة)"
}

// reapplyTorProxyPolicy rewrites the browser policy + system proxy
// override for the current bypass setting and restarts browsers so the
// policy is re-read (same flow as Tor start/stop).
func reapplyTorProxyPolicy() error {
	if _, err := applyBrowserProxyPolicy(); err != nil {
		return err
	}
	if err := setSystemProxy(true); err != nil {
		return err
	}
	for _, line := range restartBrowsersForPolicy() {
		st.logf("%s", line)
	}
	return nil
}

// setStreamingBypass persists the toggle and, when Tor is running and
// the mode allows it, applies/restores the bypass list exactly.
func setStreamingBypass(on bool) error {
	speedMu.Lock()
	defer speedMu.Unlock()
	setSpeedSetting(func(s *speedSettings) { s.StreamingBypass = on })
	if on {
		st.logf("⚠ تجاوز بث يوتيوب اتفعّل: *.youtube.com و*.googlevideo.com و*.ytimg.com وyoutube-nocookie هيطلعوا مباشر وهيشوفوا IP بتاعك الحقيقي — باقي المواقع تفضل من Tor. QUIC يفضل مقفول عشان UDP بتاع باقي المواقع ما يهربش")
	} else {
		st.logf("تجاوز بث يوتيوب اتقفل: كل حاجة ترجع من Tor بما فيها يوتيوب")
	}
	if !torRunning() {
		st.logf("Tor مش شغال دلوقتي — الإعداد اتحفظ وهيتطبق أول ما وضع الخصوصية يشتغل")
		return nil
	}
	switch currentMode() {
	case modeDevil, modeAccount:
		st.logf("⚠ الوضع الحالي (%s) ما بيطبقش التجاوز أبدًا — الإعداد اتحفظ وهيشتغل في وضع الخصوصية بس", currentMode())
		return nil
	}
	setModeBusy(true)
	defer setModeBusy(false)
	if err := reapplyTorProxyPolicy(); err != nil {
		return fmt.Errorf("تطبيق قائمة التجاوز فشل: %v", err)
	}
	st.logf("✓ قائمة التجاوز اتطبقت في سياسة المتصفح وبروكسي ويندوز والمتصفح اترستر عشان يقراها")
	return nil
}

// ---- new identity / circuit rebuild ----

// parseTorControlReply extracts the status code from a control reply line
// like "250 OK" or "515 Authentication failed".
func parseTorControlReply(line string) int {
	line = strings.TrimSpace(line)
	if len(line) < 3 {
		return 0
	}
	code := 0
	for _, c := range line[:3] {
		if c < '0' || c > '9' {
			return 0
		}
		code = code*10 + int(c-'0')
	}
	return code
}

// decideNewIdentity: prefer SIGNAL NEWNYM over the control port; restart
// Tor (same country) only when the control port is unavailable.
func decideNewIdentity(controlOK bool) string {
	if controlOK {
		return "newnym"
	}
	return "restart"
}

func torCookiePath() string {
	return filepath.Join(appDir(), "tor-data", "control_auth_cookie")
}

// signalNewnym authenticates to Tor's loopback control port with the
// cookie Tor wrote in its data directory and sends SIGNAL NEWNYM.
func signalNewnym() error {
	cookie, err := os.ReadFile(torCookiePath())
	if err != nil {
		return fmt.Errorf("ملف كوكي التحكم مش موجود (%v) — Tor ده غالبًا اشتغل بنسخة قديمة من غير منفذ تحكم", err)
	}
	conn, err := net.DialTimeout("tcp", torControlAddr, 5*time.Second)
	if err != nil {
		return fmt.Errorf("منفذ تحكم Tor مش بيرد: %v", err)
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(10 * time.Second))
	br := bufio.NewReader(conn)
	send := func(cmd string) (int, string, error) {
		if _, err := fmt.Fprintf(conn, "%s\r\n", cmd); err != nil {
			return 0, "", err
		}
		// Multi-line replies use "250-" continuations, final is "250 ".
		for {
			line, err := br.ReadString('\n')
			if err != nil {
				return 0, line, err
			}
			code := parseTorControlReply(line)
			if len(line) >= 4 && line[3] == '-' {
				continue
			}
			return code, strings.TrimSpace(line), nil
		}
	}
	code, line, err := send("AUTHENTICATE " + hex.EncodeToString(cookie))
	if err != nil || code != 250 {
		return fmt.Errorf("مصادقة منفذ التحكم فشلت (%d %s)", code, line)
	}
	code, line, err = send("SIGNAL NEWNYM")
	if err != nil || code != 250 {
		return fmt.Errorf("SIGNAL NEWNYM فشل (%d %s)", code, line)
	}
	_, _, _ = send("QUIT")
	return nil
}

// newTorIdentity rebuilds circuits when Tor feels slow: NEWNYM via the
// control port when available, else a verified Tor restart in the same
// country. The new exit IP is verified through the SOCKS tunnel; if it
// did not change, that is said plainly (NEWNYM is rate-limited by Tor
// to once per ~10s and a new circuit may reuse the same exit).
func newTorIdentity(countryHint string) error {
	speedMu.Lock()
	defer speedMu.Unlock()
	if !torRunning() {
		return fmt.Errorf("Tor مش شغال أصلًا — شغّل وضع الخصوصية الأول")
	}
	setModeBusy(true)
	defer setModeBusy(false)
	country := torCountryState()
	if country == "" {
		country = countryHint
	}
	oldInfo, _ := socksIPInfoFor(country)
	st.logf("🔄 هوية جديدة: بطلب من Tor يبني دوائر جديدة (الخروج الحالي %s بـIP %s)…", oldInfo.Country, oldInfo.IP)

	if err := signalNewnym(); err == nil {
		st.logf("✓ Tor قبل SIGNAL NEWNYM من منفذ التحكم — الدوائر الجديدة بتتبني، بتحقق من الخروج الجديد…")
		deadline := time.Now().Add(45 * time.Second)
		for time.Now().Before(deadline) {
			time.Sleep(4 * time.Second)
			info, err := socksIPInfoFor(country)
			if err != nil {
				continue
			}
			if oldInfo.IP == "" || info.IP != oldInfo.IP {
				st.logf("✓ خروج جديد متحقق: %s بـIP %s (كان %s)", info.Country, info.IP, oldInfo.IP)
				noteVerifiedTorExit(country, torResult{IP: info.IP, Country: info.Country, CountryCode: info.CountryCode, Verified: true})
				st.mu.Lock()
				st.Result = "🔄 هوية جديدة — الخروج دلوقتي " + info.Country + " بـIP " + info.IP
				st.mu.Unlock()
				return nil
			}
		}
		st.logf("⚠ الدوائر اتبنت بس الـIP لسه %s — Tor بيحدد NEWNYM مرة كل ~10 ثواني وممكن الدائرة الجديدة تطلع من نفس الخروج. استنى شوية ودوس تاني لو لسه بطيء", oldInfo.IP)
		st.mu.Lock()
		st.Result = "🔄 الدوائر اتجددت بس الـIP ما اتغيرش لسه — جرّب تاني بعد شوية"
		st.mu.Unlock()
		return nil
	} else {
		st.logf("منفذ التحكم مش متاح (%v) — هرستر Tor بنفس البلد (%s) كبديل متحقق", err, torCountries[country])
	}
	mode := currentMode()
	_ = stopTor()
	setMode(mode)
	res, err := startTor(country)
	if err != nil {
		return fmt.Errorf("رسترة Tor فشلت: %v", err)
	}
	if res.Verified && countryMatches(country, res.CountryCode) {
		st.logf("✓ Tor اترستر والخروج الجديد متحقق: %s بـIP %s (كان %s)", res.Country, res.IP, oldInfo.IP)
		noteVerifiedTorExit(country, res)
		st.mu.Lock()
		st.Result = "🔄 هوية جديدة بعد رسترة Tor — الخروج " + res.Country + " بـIP " + res.IP
		st.mu.Unlock()
		return nil
	}
	st.mu.Lock()
	st.Result = "🔄 Tor اترستر بـIP " + res.IP + " بس بلد الخروج غير مؤكدة"
	st.mu.Unlock()
	return nil
}

// policyBypassHasStreaming reports whether the pinned Chrome policy
// currently contains the streaming bypass domains.
func policyBypassHasStreaming() bool {
	store := regStoreBounded()
	if store == nil {
		return false
	}
	v, err := store.Get(`HKCU\Software\Policies\Google\Chrome`, "ProxyBypassList")
	return err == nil && v.Exists && strings.Contains(v.Data, "youtube")
}

// ---- YouTube check helper ----

type youtubeStatus struct {
	OK          bool   `json:"ok"`
	URL         string `json:"url"`
	OpenedIn    string `json:"opened_in"`
	Mode        string `json:"mode"`
	TorOn       bool   `json:"tor_on"`
	BypassOn    bool   `json:"bypass_on"`
	Quic        string `json:"quic"`
	Expectation string `json:"expectation"`
}

func youtubeExpectation(mode string, torOn, bypass bool) string {
	switch {
	case mode == modeSpeed:
		return "وضع السرعة: يوتيوب مباشر (أو عبر WARP) وQUIC مسموح — ده أسرع مسار ممكن على خطك. لو لسه صوت بس، المشكلة في الخط أو سحب الخلفية، وقيس من «قيس دلوقتي»"
	case torOn && bypass:
		return "Tor شغال بس يوتيوب بيطلع مباشر بالتجاوز وبيشوف IP بتاعك الحقيقي — المفروض يشتغل بسرعة خطك. QUIC مقفول لحماية باقي المواقع، فالاتصال TCP مباشر"
	case torOn:
		return "يوتيوب ماشي من Tor كله وQUIC مقفول — صوت بس أو تقطيع متوقع بصراحة. فعّل «تجاوز بث يوتيوب» أو روح «وضع السرعة»"
	default:
		return "Tor مقفول: يوتيوب مباشر. لو بطيء، قيس الخط وسحب الخلفية من «قيس دلوقتي»"
	}
}

func openYouTubeTest() youtubeStatus {
	mode := currentMode()
	torOn := torRunningFast() // HTTP handler: must not queue behind a Tor transition
	bypass := bypassEffectiveNow()
	opened := openChromeURL(youtubeTestURL)
	st.logf("▶ فتحت فيديو اختبار يوتيوب في %s — %s", opened, youtubeExpectation(mode, torOn, bypass))
	return youtubeStatus{
		OK: true, URL: youtubeTestURL, OpenedIn: opened, Mode: mode,
		TorOn: torOn, BypassOn: bypass, Quic: readQuicState(),
		Expectation: youtubeExpectation(mode, torOn, bypass),
	}
}

// ---- HTTP endpoints ----

func registerSpeedEndpoints(mux *http.ServeMux) {
	mux.HandleFunc("/api/mode", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Mode    string `json:"mode"`
			Country string `json:"country"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			var err error
			switch req.Mode {
			case modeSpeed:
				err = startSpeedMode()
			case modePrivacy:
				err = startPrivacyMode(req.Country)
			default:
				err = fmt.Errorf("وضع مش معروف: %s", req.Mode)
			}
			if err != nil {
				st.logf("✗ الوضع: %v", err)
				st.mu.Lock()
				st.Result = "الوضع فشل: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/bypass", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			On bool `json:"on"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if err := setStreamingBypass(req.On); err != nil {
				st.logf("✗ تجاوز البث: %v", err)
				st.mu.Lock()
				st.Result = "تجاوز البث فشل: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/new-identity", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Country string `json:"country"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if err := newTorIdentity(req.Country); err != nil {
				st.logf("✗ هوية جديدة: %v", err)
				st.mu.Lock()
				st.Result = "هوية جديدة فشلت: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/youtube-test", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, openYouTubeTest())
	})
	mux.HandleFunc("/api/metrics", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Download bool `json:"download"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		writeJSON(w, collectMetrics(req.Download))
	})
	mux.HandleFunc("/api/dns-benchmark", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]any{"ok": true, "results": benchmarkDNS(), "note": dnsBenchmarkNote()})
	})
	mux.HandleFunc("/api/dns-fastest", func(w http.ResponseWriter, r *http.Request) {
		go func() {
			if detail, err := applyFastestDNS(); err != nil {
				st.logf("✗ أسرع DNS: %v", err)
				st.mu.Lock()
				st.Result = "أسرع DNS فشل: " + err.Error()
				st.mu.Unlock()
			} else {
				st.logf("✓ %s", detail)
				st.mu.Lock()
				st.Result = "⚡ " + detail
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/dns-restore", func(w http.ResponseWriter, r *http.Request) {
		go func() {
			if err := restoreSpeedDNS(); err != nil {
				st.logf("✗ استرجاع DNS: %v", err)
				st.mu.Lock()
				st.Result = "استرجاع DNS فشل: " + err.Error()
				st.mu.Unlock()
			} else {
				st.mu.Lock()
				st.Result = "DNS رجع زي ما كان قبل وضع السرعة"
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/dns-flush", func(w http.ResponseWriter, r *http.Request) {
		if err := flushDNS(); err != nil {
			writeJSON(w, map[string]any{"ok": false, "error": err.Error()})
			return
		}
		st.logf("✓ كاش DNS اتمسح (ipconfig /flushdns)")
		writeJSON(w, map[string]any{"ok": true})
	})
}

// initSpeedState restores panel state after an app restart. The mode is
// the last one the user chose; Tor/bypass effectiveness is computed live
// in the snapshot, never assumed from the file.
func initSpeedState() {
	cfg := loadSpeedSettings()
	st.mu.Lock()
	st.Mode = cfg.Mode
	st.mu.Unlock()
}
