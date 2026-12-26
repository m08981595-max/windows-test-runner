package main

import (
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf16"
)

// Every Tor country offered (except "any") must have a locale/timezone
// mapping; "any" and unknown countries are refused, never faked.
func TestCountrySignalMapping(t *testing.T) {
	for code := range torCountries {
		if code == "" {
			continue
		}
		sig, err := signalFor(code)
		if err != nil {
			t.Fatalf("country %s has no signal mapping: %v", code, err)
		}
		if sig.Locale == "" || sig.Timezone == "" || sig.AcceptLang == "" {
			t.Fatalf("country %s mapping incomplete: %+v", code, sig)
		}
	}
	if _, err := signalFor(""); err == nil {
		t.Fatal("empty country must be refused for account mode")
	}
	if _, err := signalFor("xx"); err == nil {
		t.Fatal("unknown country must be refused, not faked")
	}
	us, _ := signalFor("US")
	if us.Locale != "en-US" || us.Timezone != "America/New_York" {
		t.Fatalf("us mapping wrong: %+v", us)
	}
}

// Main-profile launch: detected profile, session restore, matching
// --lang, WebRTC guard, check page. NEVER a separate user-data-dir,
// never a clean/account profile, never a debugging port.
func TestMainChromeArgs(t *testing.T) {
	sig, _ := signalFor("de")
	args := mainChromeArgs("Profile 2", sig)
	joined := strings.Join(args, " ")
	for _, want := range []string{
		"--profile-directory=Profile 2",
		"--restore-last-session",
		"--lang=de-DE",
		"--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
		accountCheckURL,
	} {
		if !strings.Contains(joined, want) {
			t.Fatalf("args missing %q: %s", want, joined)
		}
	}
	for _, banned := range []string{"--user-data-dir", "account-profile", "--remote-debugging"} {
		if strings.Contains(joined, banned) {
			t.Fatalf("args must never contain %q: %s", banned, joined)
		}
	}
	normal := strings.Join(normalChromeArgs("Profile 2"), " ")
	if normal != "--profile-directory=Profile 2 --restore-last-session" {
		t.Fatalf("normal relaunch args wrong: %s", normal)
	}
}

// TZ env is set for the main Chrome process and replaces inherited TZ.
func TestMainChromeEnv(t *testing.T) {
	sig, _ := signalFor("jp")
	env := mainChromeEnv([]string{"PATH=x", "TZ=Africa/Cairo", "LANG=ar_EG.UTF-8"}, sig)
	joined := strings.Join(env, "\n")
	if !strings.Contains(joined, "TZ=Asia/Tokyo") {
		t.Fatalf("TZ not set: %s", joined)
	}
	if strings.Contains(joined, "Africa/Cairo") || strings.Count(joined, "TZ=") != 1 {
		t.Fatalf("inherited TZ must be replaced exactly once: %s", joined)
	}
	if !strings.Contains(joined, "PATH=x") {
		t.Fatalf("base env must be preserved: %s", joined)
	}
}

// Preference seeding touches ONLY geolocation/WebRTC/accept-languages
// and preserves everything else, including existing notification prefs.
func TestSeedPreferencesMinimal(t *testing.T) {
	sig, _ := signalFor("fr")
	existing := map[string]any{
		"homepage": "https://example.com",
		"profile": map[string]any{
			"default_content_setting_values": map[string]any{"notifications": float64(1)},
		},
	}
	prefs := seedPreferences(existing, sig)
	if prefs["homepage"] != "https://example.com" {
		t.Fatal("unrelated keys must be preserved")
	}
	profile := prefs["profile"].(map[string]any)
	dcsv := profile["default_content_setting_values"].(map[string]any)
	if dcsv["geolocation"] != float64(2) {
		t.Fatalf("geolocation must be blocked (2): %v", dcsv["geolocation"])
	}
	if dcsv["notifications"] != float64(1) {
		t.Fatalf("notifications pref must be untouched: %v", dcsv["notifications"])
	}
	if prefs["webrtc"].(map[string]any)["ip_handling_policy"] != "disable_non_proxied_udp" {
		t.Fatal("webrtc ip_handling_policy not seeded")
	}
	if prefs["intl"].(map[string]any)["accept_languages"] != "fr-FR,fr" {
		t.Fatal("accept_languages not seeded")
	}
}

// Backup -> seed -> restore must return Preferences byte-exact, verify
// by hash, and remove the backup. This is the main-profile safety core.
func TestPreferencesBackupSeedRestoreByteExact(t *testing.T) {
	userData := t.TempDir()
	profile := "Profile 2"
	dir := filepath.Join(userData, profile)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		t.Fatal(err)
	}
	original := []byte("{\n  \"homepage\": \"https://example.com\",\n  \"intl\": {\"accept_languages\": \"ar\"}\n}\n")
	if err := os.WriteFile(filepath.Join(dir, "Preferences"), original, 0o600); err != nil {
		t.Fatal(err)
	}
	backupPath := filepath.Join(t.TempDir(), "account-prefs-backup.json")
	backup, hash, err := backupPreferencesTo(userData, profile, backupPath)
	if err != nil {
		t.Fatal(err)
	}
	if backup != backupPath || hash == "" {
		t.Fatalf("backup result wrong: %q %q", backup, hash)
	}
	sig, _ := signalFor("us")
	if err := applyAccountPreferences(userData, profile, sig); err != nil {
		t.Fatal(err)
	}
	geo, webrtc, lang := readAccountPreferences(userData, profile)
	if !geo || !webrtc || lang != "en-US,en" {
		t.Fatalf("seeded read-back wrong: geo=%v webrtc=%v lang=%q", geo, webrtc, lang)
	}
	if err := restorePreferences(userData, profile, backup, hash); err != nil {
		t.Fatal(err)
	}
	restored, err := os.ReadFile(filepath.Join(dir, "Preferences"))
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(restored, original) {
		t.Fatalf("restore not byte-exact:\n got %q\nwant %q", restored, original)
	}
	if _, err := os.Stat(backupPath); !os.IsNotExist(err) {
		t.Fatal("backup must be removed after successful restore")
	}
	// Tampered backup must be refused by hash.
	if err := os.WriteFile(backupPath, []byte("{}"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := restorePreferences(userData, profile, backupPath, hash); err == nil {
		t.Fatal("tampered backup must be refused")
	}
}

// Main profile detection: Local State last_used wins, then last_active,
// then a unique shortcut profile, then a sole info_cache profile.
// Ambiguous/missing evidence refuses instead of guessing or creating.
func TestPickMainProfile(t *testing.T) {
	exists := func(name string) bool {
		return name == "Profile 2" || name == "Default" || name == "Profile 1"
	}
	ls := parseLocalState([]byte(`{"profile":{"last_used":"Profile 2","last_active_profiles":["Profile 2"],"info_cache":{"Default":{},"Profile 2":{}}}}`))
	name, source, err := pickMainProfile(ls, []string{"Default"}, exists)
	if err != nil || name != "Profile 2" || source == "" {
		t.Fatalf("last_used must win: %q %q %v", name, source, err)
	}
	ls = parseLocalState([]byte(`{"profile":{"last_active_profiles":["Profile 1"],"info_cache":{"Default":{},"Profile 1":{}}}}`))
	if name, _, err = pickMainProfile(ls, nil, exists); err != nil || name != "Profile 1" {
		t.Fatalf("last_active fallback wrong: %q %v", name, err)
	}
	ls = parseLocalState([]byte(`{"profile":{"info_cache":{"Default":{},"Profile 2":{}}}}`))
	if name, _, err = pickMainProfile(ls, []string{"Profile 2", "Profile 2"}, exists); err != nil || name != "Profile 2" {
		t.Fatalf("unique shortcut fallback wrong: %q %v", name, err)
	}
	ls = parseLocalState([]byte(`{"profile":{"info_cache":{"Profile 2":{}}}}`))
	if name, _, err = pickMainProfile(ls, nil, exists); err != nil || name != "Profile 2" {
		t.Fatalf("sole profile fallback wrong: %q %v", name, err)
	}
	// Ambiguous: two profiles, conflicting shortcuts, no last_used.
	ls = parseLocalState([]byte(`{"profile":{"info_cache":{"Default":{},"Profile 2":{}}}}`))
	if _, _, err = pickMainProfile(ls, []string{"Default", "Profile 2"}, exists); err == nil {
		t.Fatal("ambiguous evidence must refuse, not guess")
	}
	// Candidate not on disk must not be picked.
	ls = parseLocalState([]byte(`{"profile":{"last_used":"Profile 9","info_cache":{"Profile 9":{}}}}`))
	if _, _, err = pickMainProfile(ls, nil, exists); err == nil {
		t.Fatal("nonexistent profile must refuse")
	}
}

// Shortcut parsing finds --profile-directory in ASCII and UTF-16LE .lnk bytes.
func TestParseShortcutProfile(t *testing.T) {
	ascii := []byte(`....chrome.exe --profile-directory="Profile 2" https://example.com`)
	if got := parseShortcutProfile(ascii); got != "Profile 2" {
		t.Fatalf("ascii shortcut parse: %q", got)
	}
	runes := utf16.Encode([]rune(`chrome.exe --profile-directory="Profile 2"`))
	var raw []byte
	for _, r := range runes {
		raw = append(raw, byte(r), byte(r>>8))
	}
	if got := parseShortcutProfile(raw); got != "Profile 2" {
		t.Fatalf("utf16 shortcut parse: %q", got)
	}
	if got := parseShortcutProfile([]byte("chrome.exe https://example.com")); got != "" {
		t.Fatalf("no profile arg must parse empty: %q", got)
	}
}

// Main cmdline matching: browser process of the detected profile (or
// default last-used) matches; children and foreign user-data-dirs don't.
func TestIsMainProfileCmdline(t *testing.T) {
	main := `"C:\Program Files\Google\Chrome\Application\chrome.exe" --profile-directory="Profile 2" --lang=en-US`
	def := `chrome.exe --restore-last-session`
	child := `chrome.exe --type=renderer --profile-directory="Profile 2"`
	foreign := `chrome.exe --user-data-dir=C:\Temp\other-profile --profile-directory="Profile 2"`
	otherProfile := `chrome.exe --profile-directory="Profile 1"`
	if !isMainProfileCmdline(main, "Profile 2") || !isMainProfileCmdline(def, "Profile 2") {
		t.Fatal("main profile cmdlines must match")
	}
	if isMainProfileCmdline(child, "Profile 2") {
		t.Fatal("renderer child must not match")
	}
	if isMainProfileCmdline(foreign, "Profile 2") {
		t.Fatal("foreign user-data-dir must never match")
	}
	if isMainProfileCmdline(otherProfile, "Profile 2") {
		t.Fatal("different profile must not match")
	}
}

// Restore plan: reused Tor is left alone; Tor we started is stopped;
// Tor we switched returns to the prior country.
func TestRestorePlan(t *testing.T) {
	if got := restorePlan(&accountPersist{StartedTor: false, PriorTorOn: true, PriorCountry: "us"}); got != restoreLeaveTor {
		t.Fatalf("reused tor: got %v", got)
	}
	if got := restorePlan(&accountPersist{StartedTor: true, PriorTorOn: false}); got != restoreStopTor {
		t.Fatalf("started tor, prior off: got %v", got)
	}
	if got := restorePlan(&accountPersist{StartedTor: true, PriorTorOn: true, PriorCountry: "de"}); got != restorePriorTor {
		t.Fatalf("switched tor: got %v", got)
	}
	if got := restorePlan(nil); got != restoreLeaveTor {
		t.Fatalf("nil: got %v", got)
	}
}

func TestDecideAccountStopModeNeverEmptyWithTor(t *testing.T) {
	cases := []struct {
		prior string
		torOn bool
		want  string
	}{
		{modePrivacy, true, modePrivacy},
		{"", true, modePrivacy}, // the device bug: was ""
		{modeAccount, true, modePrivacy},
		{modeSpeed, true, modePrivacy}, // Tor on wins over stale speed
		{modeDevil, true, modeDevil},
		{modeSpeed, false, modeSpeed},
		{modePrivacy, false, modeNone},
		{"", false, modeNone},
	}
	for _, c := range cases {
		if got := decideAccountStopMode(c.prior, c.torOn); got != c.want {
			t.Fatalf("decideAccountStopMode(%q,%v)=%q want %q", c.prior, c.torOn, got, c.want)
		}
	}
}
