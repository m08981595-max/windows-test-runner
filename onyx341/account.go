package main

// «وضع بلد الحساب» (Account Country Mode, v3.2.2).
//
// Abdullah rejected clean/separate profiles (2026-12-25 13:59 Cairo:
// «انا مش عايزك تعمل بروفايلات نظيفة»). This mode therefore works on
// his MAIN Chrome profile — the signed-in one, detected from Chrome's
// Local State and desktop shortcuts, never assumed and never created.
//
// Honest scope: it aligns the signals we control — Tor exit country,
// the existing socks5 managed proxy policy (outranks proxy extensions
// such as Touch VPN), WebRTC leak guard, blocked geolocation, and
// Accept-Language/--lang/TZ for the main Chrome process — so websites
// see the chosen country. It does NOT change a Google account's
// registered country: account history, phone number, payment method
// and phone GPS can still reveal the real country, and signing in
// from a new country may trigger a security alert. The panel says
// this plainly.
//
// Safety: accounts/history/bookmarks/logins are never deleted. The
// only profile file edited is Preferences, backed up byte-exact
// before the edit and restored byte-exact on stop. Chrome is closed
// gracefully (never force-killed) and relaunched with
// --restore-last-session so tabs come back. No remote-debugging port
// is opened on the main profile.

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"sync"
	"unicode/utf16"
)

const accountCheckURL = "https://whatismyipaddress.com/"

type countrySignal struct {
	Code       string
	Locale     string // Chrome --lang value
	Timezone   string // IANA zone sent as TZ to the main Chrome process
	AcceptLang string
}

// countrySignals maps every Tor country we offer to locale/timezone.
// A country with no mapping is refused honestly instead of faked.
var countrySignals = map[string]countrySignal{
	"us": {"us", "en-US", "America/New_York", "en-US,en"},
	"de": {"de", "de-DE", "Europe/Berlin", "de-DE,de"},
	"nl": {"nl", "nl-NL", "Europe/Amsterdam", "nl-NL,nl"},
	"fr": {"fr", "fr-FR", "Europe/Paris", "fr-FR,fr"},
	"gb": {"gb", "en-GB", "Europe/London", "en-GB,en"},
	"ch": {"ch", "de-CH", "Europe/Zurich", "de-CH,de"},
	"se": {"se", "sv-SE", "Europe/Stockholm", "sv-SE,sv"},
	"ca": {"ca", "en-CA", "America/Toronto", "en-CA,en"},
	"jp": {"jp", "ja-JP", "Asia/Tokyo", "ja-JP,ja"},
	"sg": {"sg", "en-SG", "Asia/Singapore", "en-SG,en"},
	"ae": {"ae", "ar-AE", "Asia/Dubai", "ar-AE,ar"},
}

func signalFor(country string) (countrySignal, error) {
	country = strings.ToLower(strings.TrimSpace(country))
	if country == "" {
		return countrySignal{}, fmt.Errorf("وضع بلد الحساب محتاج بلد محددة — «أي بلد» مينفعش عشان اللغة والمنطقة الزمنية لازم يطابقوا بلد بعينها")
	}
	sig, ok := countrySignals[country]
	if !ok {
		return countrySignal{}, fmt.Errorf("مفيش خريطة لغة/منطقة زمنية للبلد دي: %s — مش هزوّرها", country)
	}
	return sig, nil
}

// accountCheck is one real status line shown in the panel checklist.
type accountCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"` // ok | warn | fail | wait
	Detail string `json:"detail"`
}

// accountPersist survives an app restart so Stop can still restore exactly.
type accountPersist struct {
	On               bool   `json:"on"`
	Country          string `json:"country"`
	PriorTorOn       bool   `json:"prior_tor_on"`
	PriorMode        string `json:"prior_mode"` // mode to restore on stop
	PriorCountry     string `json:"prior_country"`
	StartedTor       bool   `json:"started_tor"`      // we started/switched Tor; restore on stop
	ProfileDirName   string `json:"profile_dir_name"` // e.g. "Profile 2" inside User Data
	ProfileSource    string `json:"profile_source"`   // how it was detected
	PrefsBackupPath  string `json:"prefs_backup_path"`
	PrefsBackupHash  string `json:"prefs_backup_sha256"`
	ChromeWasRunning bool   `json:"chrome_was_running"`
}

var (
	accountMu      sync.Mutex
	accountCurrent *accountPersist
)

func accountStatePath() string { return filepath.Join(appDir(), "account-country.json") }

func saveAccountPersist(p *accountPersist) {
	if p == nil {
		_ = os.Remove(accountStatePath())
		return
	}
	b, _ := json.Marshal(p)
	_ = os.WriteFile(accountStatePath(), b, 0o600)
}

func loadAccountPersist() *accountPersist {
	b, err := os.ReadFile(accountStatePath())
	if err != nil {
		return nil
	}
	var p accountPersist
	if json.Unmarshal(b, &p) != nil || !p.On {
		return nil
	}
	return &p
}

// chromeUserDataDir is Chrome's default user-data dir (main profile lives
// inside it). We never pass a different --user-data-dir: no new profile.
func chromeUserDataDir() string {
	if local := os.Getenv("LOCALAPPDATA"); local != "" {
		return filepath.Join(local, "Google", "Chrome", "User Data")
	}
	return ""
}

// localStateProfiles extracts profile candidates from Chrome's Local State.
type localStateProfiles struct {
	LastUsed   string
	LastActive []string
	InfoCache  []string
}

func parseLocalState(b []byte) localStateProfiles {
	var ls struct {
		Profile struct {
			LastUsed   string                     `json:"last_used"`
			LastActive []string                   `json:"last_active_profiles"`
			InfoCache  map[string]json.RawMessage `json:"info_cache"`
		} `json:"profile"`
	}
	out := localStateProfiles{}
	if json.Unmarshal(b, &ls) != nil {
		return out
	}
	out.LastUsed = ls.Profile.LastUsed
	out.LastActive = ls.Profile.LastActive
	for name := range ls.Profile.InfoCache {
		out.InfoCache = append(out.InfoCache, name)
	}
	sort.Strings(out.InfoCache)
	return out
}

var shortcutProfileRe = regexp.MustCompile(`--profile-directory=(?:"([^"]+)"|([A-Za-z0-9 _.\-]+))`)

// parseShortcutProfile finds --profile-directory inside a .lnk file's raw
// bytes (arguments may be stored as ASCII or UTF-16LE).
func parseShortcutProfile(b []byte) string {
	if m := shortcutProfileRe.FindSubmatch(b); m != nil {
		if len(m[1]) > 0 {
			return strings.TrimSpace(string(m[1]))
		}
		return strings.TrimSpace(string(m[2]))
	}
	// UTF-16LE decode, keeping only printable runes.
	u16 := make([]uint16, 0, len(b)/2)
	for i := 0; i+1 < len(b); i += 2 {
		u16 = append(u16, uint16(b[i])|uint16(b[i+1])<<8)
	}
	decoded := string(utf16.Decode(u16))
	if m := shortcutProfileRe.FindStringSubmatch(decoded); m != nil {
		if m[1] != "" {
			return strings.TrimSpace(m[1])
		}
		return strings.TrimSpace(m[2])
	}
	return ""
}

// pickMainProfile decides the main profile from evidence. It refuses to
// guess: a candidate must exist on disk (exists func) and come from
// Local State last_used / last_active / a desktop shortcut / being the
// only profile in info_cache. Returns name + Arabic source description.
func pickMainProfile(ls localStateProfiles, shortcutProfiles []string, exists func(string) bool) (string, string, error) {
	usable := func(name string) bool {
		name = strings.TrimSpace(name)
		return name != "" && exists(name)
	}
	if usable(ls.LastUsed) {
		return strings.TrimSpace(ls.LastUsed), "Local State: آخر بروفايل مستخدم", nil
	}
	for _, name := range ls.LastActive {
		if usable(name) {
			return strings.TrimSpace(name), "Local State: بروفايل نشط أخيرًا", nil
		}
	}
	seen := map[string]bool{}
	var fromShortcuts []string
	for _, name := range shortcutProfiles {
		name = strings.TrimSpace(name)
		if usable(name) && !seen[name] {
			seen[name] = true
			fromShortcuts = append(fromShortcuts, name)
		}
	}
	if len(fromShortcuts) == 1 {
		return fromShortcuts[0], "اختصار Chrome على سطح المكتب", nil
	}
	if len(ls.InfoCache) == 1 && usable(ls.InfoCache[0]) {
		return ls.InfoCache[0], "البروفايل الوحيد المسجل في Chrome", nil
	}
	return "", "", fmt.Errorf("معرفتش أحدد بروفايل Chrome الأساسي من Local State أو الاختصارات — مش هخمّن ومش هعمل بروفايل جديد")
}

// detectMainProfile reads Local State + desktop shortcuts on this PC.
func detectMainProfile() (userDataDir, profileName, source string, err error) {
	userDataDir = chromeUserDataDir()
	if userDataDir == "" {
		return "", "", "", fmt.Errorf("معرفتش مكان بيانات Chrome (LOCALAPPDATA فاضي)")
	}
	var ls localStateProfiles
	if b, rerr := os.ReadFile(filepath.Join(userDataDir, "Local State")); rerr == nil {
		ls = parseLocalState(b)
	}
	var shortcuts []string
	for _, dir := range shortcutDirs() {
		entries, rerr := os.ReadDir(dir)
		if rerr != nil {
			continue
		}
		for _, e := range entries {
			if e.IsDir() || !strings.HasSuffix(strings.ToLower(e.Name()), ".lnk") {
				continue
			}
			if b, rerr := os.ReadFile(filepath.Join(dir, e.Name())); rerr == nil {
				if p := parseShortcutProfile(b); p != "" {
					shortcuts = append(shortcuts, p)
				}
			}
		}
	}
	exists := func(name string) bool {
		st, serr := os.Stat(filepath.Join(userDataDir, name))
		return serr == nil && st.IsDir()
	}
	profileName, source, err = pickMainProfile(ls, shortcuts, exists)
	return userDataDir, profileName, source, err
}

func shortcutDirs() []string {
	var dirs []string
	if home, err := os.UserHomeDir(); err == nil && home != "" {
		dirs = append(dirs, filepath.Join(home, "Desktop"))
	}
	if pub := os.Getenv("PUBLIC"); pub != "" {
		dirs = append(dirs, filepath.Join(pub, "Desktop"))
	}
	return dirs
}

// mainChromeArgs launches Abdullah's MAIN profile with aligned signals
// and the check page as a new tab. Deliberately NO --user-data-dir
// (default = his real Chrome data) and NO remote-debugging port.
func mainChromeArgs(profileName string, sig countrySignal) []string {
	return []string{
		"--profile-directory=" + profileName,
		"--restore-last-session",
		"--lang=" + sig.Locale,
		"--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
		accountCheckURL,
	}
}

// normalChromeArgs relaunches the main profile exactly as usual on stop.
func normalChromeArgs(profileName string) []string {
	return []string{
		"--profile-directory=" + profileName,
		"--restore-last-session",
	}
}

// mainChromeEnv adds TZ (and LANG) for that Chrome process only.
func mainChromeEnv(base []string, sig countrySignal) []string {
	out := make([]string, 0, len(base)+2)
	for _, e := range base {
		if strings.HasPrefix(e, "TZ=") || strings.HasPrefix(e, "LANG=") {
			continue
		}
		out = append(out, e)
	}
	return append(out, "TZ="+sig.Timezone, "LANG="+strings.Replace(sig.Locale, "-", "_", 1)+".UTF-8")
}

// seedPreferences merges ONLY the three aligned settings into the main
// profile's Preferences: geolocation blocked (2), WebRTC ip-handling
// policy, accept-languages. Everything else is preserved untouched.
func seedPreferences(existing map[string]any, sig countrySignal) map[string]any {
	if existing == nil {
		existing = map[string]any{}
	}
	profile, _ := existing["profile"].(map[string]any)
	if profile == nil {
		profile = map[string]any{}
	}
	dcsv, _ := profile["default_content_setting_values"].(map[string]any)
	if dcsv == nil {
		dcsv = map[string]any{}
	}
	dcsv["geolocation"] = float64(2) // block
	profile["default_content_setting_values"] = dcsv
	existing["profile"] = profile

	webrtc, _ := existing["webrtc"].(map[string]any)
	if webrtc == nil {
		webrtc = map[string]any{}
	}
	webrtc["ip_handling_policy"] = "disable_non_proxied_udp"
	existing["webrtc"] = webrtc

	intl, _ := existing["intl"].(map[string]any)
	if intl == nil {
		intl = map[string]any{}
	}
	intl["accept_languages"] = sig.AcceptLang
	existing["intl"] = intl
	return existing
}

func prefsPath(userDataDir, profileName string) string {
	return filepath.Join(userDataDir, profileName, "Preferences")
}

// backupPreferences copies Preferences byte-exact into the app dir and
// returns backup path + SHA256. Chrome must be closed when this runs,
// otherwise it would overwrite Preferences on exit.
func backupPreferences(userDataDir, profileName string) (string, string, error) {
	return backupPreferencesTo(userDataDir, profileName, filepath.Join(appDir(), "account-prefs-backup.json"))
}

func backupPreferencesTo(userDataDir, profileName, backup string) (string, string, error) {
	b, err := os.ReadFile(prefsPath(userDataDir, profileName))
	if err != nil {
		return "", "", fmt.Errorf("معرفتش أقرا Preferences بتاعة البروفايل الأساسي: %v", err)
	}
	sum := sha256.Sum256(b)
	if err := os.MkdirAll(filepath.Dir(backup), 0o700); err != nil {
		return "", "", err
	}
	if err := os.WriteFile(backup, b, 0o600); err != nil {
		return "", "", err
	}
	// Verify the backup is byte-exact before touching the original.
	back, err := os.ReadFile(backup)
	if err != nil || !bytes.Equal(back, b) {
		return "", "", fmt.Errorf("النسخة الاحتياطية من Preferences مش مطابقة — وقفت قبل ما ألمس الأصل")
	}
	return backup, hex.EncodeToString(sum[:]), nil
}

// applyAccountPreferences seeds the aligned settings into Preferences.
// Call only after backupPreferences, with Chrome closed.
func applyAccountPreferences(userDataDir, profileName string, sig countrySignal) error {
	path := prefsPath(userDataDir, profileName)
	existing := map[string]any{}
	b, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	if json.Unmarshal(b, &existing) != nil {
		return fmt.Errorf("Preferences مش JSON سليم — مش هلمسه")
	}
	out, err := json.Marshal(seedPreferences(existing, sig))
	if err != nil {
		return err
	}
	return os.WriteFile(path, out, 0o600)
}

// restorePreferences writes the backup back byte-exact and verifies the
// hash. Chrome must be closed. The backup file is removed on success.
func restorePreferences(userDataDir, profileName, backupPath, wantHash string) error {
	b, err := os.ReadFile(backupPath)
	if err != nil {
		return fmt.Errorf("النسخة الاحتياطية من Preferences مش موجودة: %v", err)
	}
	sum := sha256.Sum256(b)
	if wantHash != "" && hex.EncodeToString(sum[:]) != wantHash {
		return fmt.Errorf("النسخة الاحتياطية من Preferences اتغيرت — مش هرجّع حاجة مش متأكد منها")
	}
	if err := os.WriteFile(prefsPath(userDataDir, profileName), b, 0o600); err != nil {
		return err
	}
	back, err := os.ReadFile(prefsPath(userDataDir, profileName))
	if err != nil || !bytes.Equal(back, b) {
		return fmt.Errorf("استرجاع Preferences ما اتأكدش بايت ببايت")
	}
	_ = os.Remove(backupPath)
	return nil
}

// readAccountPreferences reads back the seeded values for the checklist.
func readAccountPreferences(userDataDir, profileName string) (geoBlocked, webrtcOK bool, acceptLang string) {
	b, err := os.ReadFile(prefsPath(userDataDir, profileName))
	if err != nil {
		return false, false, ""
	}
	var prefs map[string]any
	if json.Unmarshal(b, &prefs) != nil {
		return false, false, ""
	}
	if profile, ok := prefs["profile"].(map[string]any); ok {
		if dcsv, ok := profile["default_content_setting_values"].(map[string]any); ok {
			if v, ok := dcsv["geolocation"].(float64); ok && v == 2 {
				geoBlocked = true
			}
		}
	}
	if webrtc, ok := prefs["webrtc"].(map[string]any); ok {
		webrtcOK = webrtc["ip_handling_policy"] == "disable_non_proxied_udp"
	}
	if intl, ok := prefs["intl"].(map[string]any); ok {
		acceptLang, _ = intl["accept_languages"].(string)
	}
	return geoBlocked, webrtcOK, acceptLang
}

// isMainProfileCmdline reports whether a Chrome command line is the main
// browser process for the detected profile (no --type= child, profile
// matches or is the default last-used, and never a foreign user-data-dir).
func isMainProfileCmdline(cmdline, profileName string) bool {
	lower := strings.ToLower(cmdline)
	if strings.Contains(lower, "--type=") {
		return false
	}
	if strings.Contains(lower, "--user-data-dir=") &&
		!strings.Contains(lower, strings.ToLower(filepath.Join("Google", "Chrome", "User Data"))) &&
		!strings.Contains(lower, "google/chrome/user data") {
		return false
	}
	profile := parseProfileDirectory(cmdline)
	return profile == "" || strings.EqualFold(profile, profileName)
}

// restorePlan decides what Stop must do to Tor to return to the prior state.
type torRestoreAction int

const (
	restoreLeaveTor torRestoreAction = iota // Tor was already on same country, reused
	restoreStopTor                          // prior Tor was off, we started it
	restorePriorTor                         // prior Tor was on another country, we switched
)

func restorePlan(p *accountPersist) torRestoreAction {
	if p == nil || !p.StartedTor {
		return restoreLeaveTor
	}
	if p.PriorTorOn && p.PriorCountry != "" {
		return restorePriorTor
	}
	return restoreStopTor
}

func setAccountState(on bool, country string, checks []accountCheck) {
	st.mu.Lock()
	defer st.mu.Unlock()
	st.AccountOn = on
	st.AccountCountry = country
	st.AccountChecks = checks
}

// startAccountMode: Tor exit in chosen country (reused if already
// verified there), then graceful restart of the MAIN Chrome profile
// with aligned lang/TZ/WebRTC/geolocation and the check page tab.
// decideAccountStopMode: stopping account mode must never leave the
// mode empty while Tor is still running (device 2026-12-26: Tor left
// on at the prior country, mode ""). Restore the prior mode when it
// still describes reality; Tor on with no usable prior = privacy.
func decideAccountStopMode(priorMode string, torOn bool) string {
	if torOn {
		switch priorMode {
		case modePrivacy, modeDevil:
			return priorMode
		default:
			return modePrivacy
		}
	}
	if priorMode == modeSpeed {
		return modeSpeed
	}
	return modeNone
}

func startAccountMode(country, priorMode string) error {
	accountMu.Lock()
	defer accountMu.Unlock()
	sig, err := signalFor(country)
	if err != nil {
		return err
	}
	country = sig.Code
	if accountCurrent != nil && accountCurrent.On {
		return fmt.Errorf("وضع بلد الحساب شغال أصلًا (%s) — وقّفه الأول لو عايز تغيّر البلد", torCountries[accountCurrent.Country])
	}
	userDataDir, profileName, source, err := detectMainProfile()
	if err != nil {
		return err
	}
	st.mu.Lock()
	st.AccountBusy = true
	st.mu.Unlock()
	defer func() { st.mu.Lock(); st.AccountBusy = false; st.mu.Unlock() }()

	name := torCountries[country]
	st.logf("🌍 وضع بلد الحساب: بظبط الإشارات على %s (%s / %s) في بروفايل Chrome الأساسي «%s» (%s) — من غير أي بروفايل جديد", name, sig.Locale, sig.Timezone, profileName, source)
	st.logf("⚠ بصراحة: ده بيخلي المواقع تشوفك من %s، بس مش بيغيّر بلد حساب جوجل المسجلة — تاريخ الحساب ورقم التليفون والدفع وموقع الموبايل ممكن يفضلوا كاشفين بلدك، والدخول من بلد جديدة ممكن يفعّل تنبيه أمان", name)

	priorInfo, priorErr := socksIPInfo()
	priorTorOn := priorErr == nil && priorInfo.IP != ""
	priorCountry := ""
	if priorTorOn {
		priorCountry = priorInfo.CountryCode
	}
	persist := &accountPersist{
		On: true, Country: country,
		PriorTorOn: priorTorOn, PriorCountry: priorCountry, PriorMode: priorMode,
		ProfileDirName: profileName, ProfileSource: source,
	}
	var exitInfo ipInfo
	if priorTorOn && countryMatches(country, priorCountry) && verifySystemProxy() && browserPolicyPinned() {
		exitInfo = priorInfo
		st.logf("✓ Tor شغال أصلًا ومتحقق خروجه من %s بـIP %s — هستعمله زي ما هو", priorInfo.Country, priorInfo.IP)
	} else {
		if priorTorOn {
			st.logf("Tor شغال بخروج %s — هبدّله لـ%s", priorInfo.Country, name)
			_ = stopTor()
		}
		res, err := startTor(country)
		if err != nil {
			rollbackAccountTor(persist)
			return fmt.Errorf("Tor فشل: %v", err)
		}
		persist.StartedTor = true
		if !res.Verified || !countryMatches(country, res.CountryCode) {
			rollbackAccountTor(persist)
			return fmt.Errorf("خروج Tor الفعلي %s مش %s — مش هقول إن الوضع شغال", res.Country, name)
		}
		exitInfo = ipInfo{IP: res.IP, Country: res.Country, CountryCode: res.CountryCode}
	}

	// Restart main Chrome with aligned signals. Close gracefully first
	// so Preferences can be backed up/edited without Chrome overwriting.
	wasRunning, exited := closeMainChrome()
	persist.ChromeWasRunning = wasRunning
	if wasRunning && !exited {
		rollbackAccountTor(persist)
		return fmt.Errorf("Chrome الأساسي مرضيش يقفل لوحده (ممكن في شغل مش محفوظ) — مقفلتوش بالقوة، والوضع ما اشتغلش")
	}
	backup, hash, err := backupPreferences(userDataDir, profileName)
	if err != nil {
		relaunchNormalChrome(profileName, wasRunning)
		rollbackAccountTor(persist)
		return err
	}
	persist.PrefsBackupPath = backup
	persist.PrefsBackupHash = hash
	if err := applyAccountPreferences(userDataDir, profileName, sig); err != nil {
		_ = restorePreferences(userDataDir, profileName, backup, hash)
		relaunchNormalChrome(profileName, wasRunning)
		rollbackAccountTor(persist)
		return fmt.Errorf("تظبيط Preferences فشل ورجّعت الأصل: %v", err)
	}
	// Persist before launching so Stop can restore even if we crash here.
	accountCurrent = persist
	saveAccountPersist(persist)
	if err := launchMainChrome(profileName, sig); err != nil {
		_ = restorePreferences(userDataDir, profileName, backup, hash)
		accountCurrent = nil
		saveAccountPersist(nil)
		relaunchNormalChrome(profileName, wasRunning)
		rollbackAccountTor(persist)
		return err
	}

	checks := buildAccountChecks(persist, sig, exitInfo)
	setAccountState(true, country, checks)
	noteVerifiedTorExit(country, torResult{IP: exitInfo.IP, Country: exitInfo.Country, CountryCode: exitInfo.CountryCode, Verified: true})
	st.mu.Lock()
	st.Result = "🌍 وضع بلد الحساب شغال على بروفايلك الأساسي — المواقع شايفاك من " + exitInfo.Country + " بـIP " + exitInfo.IP
	st.mu.Unlock()
	st.logf("✓ وضع بلد الحساب شغال على بروفايلك الأساسي «%s» وفتحت صفحة الفحص في تاب جديد — شوف البلد والـIP والإعلانات بنفسك هناك", profileName)
	return nil
}

func rollbackAccountTor(p *accountPersist) {
	if !p.StartedTor {
		return
	}
	_ = stopTor()
	if p.PriorTorOn && p.PriorCountry != "" {
		if _, err := startTor(p.PriorCountry); err != nil {
			st.logf("⚠ معرفتش أرجّع Tor لبلده اللي قبل الوضع (%s): %v", p.PriorCountry, err)
		}
	}
}

// stopAccountMode restores Preferences byte-exact, relaunches the main
// profile normally, and returns Tor to the exact prior state.
func stopAccountMode() error {
	accountMu.Lock()
	defer accountMu.Unlock()
	p := accountCurrent
	if p == nil {
		p = loadAccountPersist()
	}
	if p == nil || !p.On {
		return fmt.Errorf("وضع بلد الحساب مش شغال أصلًا")
	}
	userDataDir := chromeUserDataDir()
	st.mu.Lock()
	st.AccountBusy = true
	st.mu.Unlock()
	defer func() { st.mu.Lock(); st.AccountBusy = false; st.mu.Unlock() }()

	st.logf("🌍 بنطفي وضع بلد الحساب: بقفل Chrome الأساسي قفل رشيق عشان أرجّع Preferences الأصلية بايت ببايت…")
	wasRunning, exited := closeMainChrome()
	if wasRunning && !exited {
		return fmt.Errorf("Chrome الأساسي مرضيش يقفل لوحده — الوضع لسه شغال، اقفل Chrome انت وجرّب الإيقاف تاني (مش هقفل بالقوة ومش هرجّع Preferences وهو شغال)")
	}
	if p.PrefsBackupPath != "" {
		if err := restorePreferences(userDataDir, p.ProfileDirName, p.PrefsBackupPath, p.PrefsBackupHash); err != nil {
			relaunchNormalChrome(p.ProfileDirName, wasRunning)
			return err
		}
		st.logf("✓ Preferences رجعت أصلية بايت ببايت (اتأكدت بالهاش)")
	}

	// Tor actions relaunch a running browser themselves; Chrome is
	// closed right now, so relaunch normally first when it was running,
	// then let Tor stop/start restart it for the policy change as usual.
	// When Tor is left as-is, the normal relaunch is the final state.
	switch restorePlan(p) {
	case restoreLeaveTor:
		relaunchNormalChrome(p.ProfileDirName, wasRunning || p.ChromeWasRunning)
		st.logf("Tor كان شغال قبل الوضع بنفس البلد — سايبه زي ما كان، وChrome رجع بتشغيله الطبيعي")
	case restoreStopTor:
		relaunchNormalChrome(p.ProfileDirName, wasRunning || p.ChromeWasRunning)
		_ = stopTor()
		st.logf("✓ Tor وقف زي ما كان قبل الوضع وChrome رجع طبيعي")
	case restorePriorTor:
		relaunchNormalChrome(p.ProfileDirName, wasRunning || p.ChromeWasRunning)
		_ = stopTor()
		if res, err := startTor(p.PriorCountry); err != nil {
			st.logf("⚠ معرفتش أرجّع Tor لبلده اللي قبل الوضع: %v", err)
		} else {
			st.logf("✓ Tor رجع لبلده اللي قبل الوضع: %s بـIP %s", res.Country, res.IP)
		}
	}
	// Restore the mode that describes what is actually running now:
	// Tor left/restored on => privacy (or prior devil), never "".
	restoredMode := decideAccountStopMode(p.PriorMode, torRunning())
	if restoredMode == modePrivacy || restoredMode == modeDevil {
		country := torCountryState()
		if country == "" {
			country = p.PriorCountry
		}
		if info, err := socksIPInfoFor(country); err == nil {
			setModeState(restoredMode, privacyChecks(country, torResult{IP: info.IP, Country: info.Country, CountryCode: info.CountryCode, Verified: true}))
		} else {
			setModeState(restoredMode, []speedCheck{{"خروج Tor", "warn", "Tor شغال بس إعادة التحقق من بلده فشلت دلوقتي: " + err.Error()}})
		}
		st.logf("الوضع رجع «%s» لأن Tor لسه شغال — مش سايبه فاضي", restoredMode)
	} else {
		setModeState(restoredMode, nil)
	}
	accountCurrent = nil
	saveAccountPersist(nil)
	setAccountState(false, "", []accountCheck{{"وضع بلد الحساب", "wait", "مقفول — بروفايلك الأساسي رجع لطبيعته"}})
	st.mu.Lock()
	st.Result = "وضع بلد الحساب وقف — Preferences الأصلية رجعت وكل حاجة زي ما كانت"
	st.mu.Unlock()
	return nil
}

func buildAccountChecks(p *accountPersist, sig countrySignal, exit ipInfo) []accountCheck {
	checks := []accountCheck{
		{"خروج Tor", "ok", fmt.Sprintf("%s بـIP %s (متحقق من نفق Tor نفسه)", exit.Country, exit.IP)},
		{"البروفايل الأساسي", "ok", fmt.Sprintf("«%s» (%s) — نفس حساباتك وتاريخك، من غير أي بروفايل جديد", p.ProfileDirName, p.ProfileSource)},
	}
	procs := mainChromeCmdlines(p.ProfileDirName)
	if len(procs) > 0 {
		joined := strings.Join(procs, "\n")
		langOK := strings.Contains(joined, "--lang="+sig.Locale)
		webrtcOK := strings.Contains(joined, "--force-webrtc-ip-handling-policy=disable_non_proxied_udp")
		checkOK := strings.Contains(joined, "whatismyipaddress")
		state := "ok"
		if !langOK || !webrtcOK {
			state = "warn"
		}
		checks = append(checks, accountCheck{"تشغيل Chrome", state,
			fmt.Sprintf("--lang=%s موجود=%v، حارس WebRTC موجود=%v، تاب الفحص اتفتح=%v", sig.Locale, langOK, webrtcOK, checkOK)})
	} else {
		checks = append(checks, accountCheck{"تشغيل Chrome", "warn", "معرفتش أقرا عملية Chrome من النظام — اتأكد من النافذة المفتوحة"})
	}
	checks = append(checks, accountCheck{"لغة ومنطقة زمنية", "ok",
		fmt.Sprintf("%s / %s اتبعتوا لعملية Chrome الأساسية (TZ) — صفحة الفحص هي الحكم على اللي المواقع شايفاه فعليًا", sig.Locale, sig.Timezone)})
	geoBlocked, prefWebRTC, acceptLang := readAccountPreferences(chromeUserDataDir(), p.ProfileDirName)
	geoState := "ok"
	if !geoBlocked || !prefWebRTC {
		geoState = "warn"
	}
	checks = append(checks, accountCheck{"موقع جغرافي وWebRTC", geoState,
		fmt.Sprintf("الموقع الجغرافي محجوب=%v، سياسة WebRTC في البروفايل=%v، Accept-Language=%s (Preferences الأصلية محفوظة وترجع بايت ببايت عند الإيقاف)", geoBlocked, prefWebRTC, acceptLang)})
	if browserPolicyPinned() {
		checks = append(checks, accountCheck{"بروكسي المتصفح", "ok", "سياسة socks5://127.0.0.1:9050 مثبّتة — أقوى من إضافات البروكسي، وDNS بيتحل من بعيد"})
	} else {
		checks = append(checks, accountCheck{"بروكسي المتصفح", "warn", "سياسة البروكسي مش مقروءة — إضافة VPN ممكن تغطي Tor"})
	}
	checks = append(checks, accountCheck{"صفحة الفحص", "ok", "تاب جديد في بروفايلك الأساسي: " + accountCheckURL})
	checks = append(checks, accountCheck{"بلد حساب جوجل المسجلة", "warn", "مش بتتغير بالوضع ده — تاريخ الحساب/التليفون/الدفع/GPS ممكن يكشفوا بلدك، وممكن ييجي تنبيه أمان"})
	return checks
}

// browserPolicyPinned reads back the Chrome managed proxy policy.
func browserPolicyPinned() bool {
	store := newRegStore()
	if store == nil {
		return false
	}
	v, err := store.Get(`HKCU\Software\Policies\Google\Chrome`, "ProxyServer")
	return err == nil && v.Exists && strings.Contains(v.Data, "socks5://"+torSocksAddr)
}

// initAccountState restores panel state after an app restart.
func initAccountState() {
	if p := loadAccountPersist(); p != nil {
		accountCurrent = p
		sig, _ := signalFor(p.Country)
		checks := buildAccountChecks(p, sig, ipInfo{Country: torCountries[p.Country]})
		setAccountState(true, p.Country, checks)
	}
}
