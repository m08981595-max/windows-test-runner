package main

import (
	"strings"
	"testing"
	"time"
)

func TestParseDefenderStatus(t *testing.T) {
	now := time.Date(2026, 12, 26, 12, 0, 0, 0, time.Local)
	out := "AMServiceEnabled=True\r\nAntivirusEnabled=True\r\nRealTimeProtectionEnabled=False\r\n" +
		"AntivirusSignatureLastUpdated=2026-12-25 12:00:00\r\nAntivirusSignatureVersion=1.403.0.0\r\n" +
		"QuickScanAge=3\r\nFullScanAge=4294967295\r\n"
	s := parseDefenderStatus(out, now)
	if !s.OK || !s.ServiceEnabled || s.RealTimeOn {
		t.Fatalf("status = %+v", s)
	}
	if s.DefinitionsAgeH != 24 {
		t.Fatalf("definitions age = %dh, want 24", s.DefinitionsAgeH)
	}
	if s.QuickScanAgeD != 3 || s.FullScanAgeD != -1 {
		t.Fatalf("scan ages = %d/%d (never-scanned sentinel must be unknown)", s.QuickScanAgeD, s.FullScanAgeD)
	}
	if bad := parseDefenderStatus("", now); bad.OK || bad.Error == "" {
		t.Fatalf("empty output must fail honestly: %+v", bad)
	}
}

func TestParseMpCmdRunResult(t *testing.T) {
	if !strings.Contains(parseMpCmdRunResult("Scan finished. Found no threats.", nil), "ملقاش تهديدات") {
		t.Fatal("clean scan misread")
	}
	// A bare "threat" word in output is NOT a verdict anymore:
	// exit 2 / output text alone must never claim threats.
	if strings.Contains(parseMpCmdRunResult("Threat found: Trojan:Win32/X", nil), "لقى تهديدات") {
		t.Fatal("output text alone must not claim threats")
	}
	if !strings.Contains(parseMpCmdRunResult("", errTest{}), "فشل") {
		t.Fatal("failed scan must say so")
	}
}

type errTest struct{}

func (errTest) Error() string { return "boom" }

func TestHeuristicClassifiers(t *testing.T) {
	for _, name := range []string{"invoice.pdf.exe", "photo.jpg.scr", "doc.docx.bat"} {
		if !isDoubleExtension(name) {
			t.Fatalf("%s must flag as double extension", name)
		}
	}
	for _, name := range []string{"setup.exe", "archive.tar.gz", "photo.jpg", "my.file.txt"} {
		if isDoubleExtension(name) {
			t.Fatalf("%s must not flag", name)
		}
	}
	if suspiciousRunValue(`"C:\Program Files\App\app.exe"`) != "" {
		t.Fatal("normal Run value flagged")
	}
	if suspiciousRunValue(`powershell -WindowStyle hidden -enc AAAA`) == "" {
		t.Fatal("hidden powershell Run value not flagged")
	}
	if suspiciousRunValue(`C:\Users\x\AppData\Local\Temp\evil.exe`) == "" {
		t.Fatal("temp Run value not flagged")
	}
	vals := parseRunKeys("HKEY_CURRENT_USER\\...\\Run\r\n    OneDrive    REG_SZ    \"C:\\OneDrive.exe\" /background\r\n    Bad    REG_EXPAND_SZ    %TEMP%\\x.exe\r\n")
	if vals["OneDrive"] == "" || vals["Bad"] == "" {
		t.Fatalf("run keys = %v", vals)
	}
	unsigned := parseUnsignedLines("C:\\a.exe|Valid\r\nC:\\b.exe|NotSigned\r\nC:\\c.exe|HashMismatch\r\n")
	if len(unsigned) != 2 {
		t.Fatalf("unsigned = %v", unsigned)
	}
}

func TestBlocklistParseAndHostsSection(t *testing.T) {
	text := "# URLhaus hostfile\n127.0.0.1 localhost\n127.0.0.1 evil.example.com\n" +
		"127.0.0.1 EVIL.example.com\n127.0.0.1 bad_domain!\n0.0.0.0 malware.test.org # comment\n"
	domains := parseURLhausHosts(text)
	if len(domains) != 2 || domains[0] != "evil.example.com" || domains[1] != "malware.test.org" {
		t.Fatalf("domains = %v (dedupe/lowercase/filter)", domains)
	}
	original := "# my hosts\r\n127.0.0.1 myprinter\r\n"
	merged := mergeHostsSection(original, domains)
	if countHostsSection(merged) != 2 {
		t.Fatalf("merged count wrong:\n%s", merged)
	}
	if !strings.Contains(merged, "0.0.0.0 evil.example.com") {
		t.Fatal("merged missing entry")
	}
	// Re-applying replaces the section instead of stacking it.
	merged2 := mergeHostsSection(merged, []string{"only.example.net"})
	if countHostsSection(merged2) != 1 || strings.Contains(merged2, "evil.example.com") {
		t.Fatalf("re-apply stacked sections:\n%s", merged2)
	}
	// Restore returns the original byte-identical.
	if stripped := stripHostsSection(merged); stripped != original {
		t.Fatalf("strip = %q, want original %q", stripped, original)
	}
	if stripHostsSection(original) != original {
		t.Fatal("strip without section must be identity")
	}
}

func TestKillSwitchPlanAndScripts(t *testing.T) {
	rules := killSwitchPlan(`C:\Users\a b\AppData\Local\ONYX-IP-Changer\tor\tor.exe`, `C:\Program Files\Tailscale\tailscaled.exe`)
	apply := renderKillSwitchApplyScript(rules)
	for _, want := range []string{
		"ONYX-KS-tor", "tor.exe", "LocalSubnet", "100.64.0.0/10", "41641",
		"tailscaled.exe", "DefaultOutboundAction Block",
	} {
		if !strings.Contains(apply, want) {
			t.Fatalf("apply script missing %q:\n%s", want, apply)
		}
	}
	// The plan must never allow generic web ports (that would let
	// browsers bypass Tor) and never touch inbound policy.
	for _, banned := range []string{"-RemotePort 443", "-RemotePort 80", "DefaultInboundAction"} {
		if strings.Contains(apply, banned) {
			t.Fatalf("apply script must not contain %q", banned)
		}
	}
	// Paths with spaces are single-quoted for PowerShell.
	if !strings.Contains(apply, `'C:\Users\a b\`) {
		t.Fatalf("tor path not quoted:\n%s", apply)
	}
	restore := renderKillSwitchRestoreScript(map[string]string{
		"Domain": "Allow", "Private": "Block", "Public": "Allow",
	})
	for _, want := range []string{
		"-Profile Domain -DefaultOutboundAction Allow",
		"-Profile Private -DefaultOutboundAction Block",
		"Remove-NetFirewallRule", "ONYX-KS-*",
	} {
		if !strings.Contains(restore, want) {
			t.Fatalf("restore script missing %q:\n%s", want, restore)
		}
	}
	// Missing snapshot entries fall back to the Windows default (Allow),
	// never to Block — anti-lockout.
	restoreEmpty := renderKillSwitchRestoreScript(nil)
	if strings.Contains(restoreEmpty, "DefaultOutboundAction Block") {
		t.Fatalf("empty snapshot must restore Allow:\n%s", restoreEmpty)
	}
	profiles := parseFirewallProfiles("Domain|True|Block|Allow\r\nPrivate|True|Block|Allow\r\nPublic|False|Block|Block\r\n")
	if profiles["Public"][0] != "False" || profiles["Domain"][2] != "Allow" {
		t.Fatalf("profiles = %v", profiles)
	}
}

func TestBuildLeakChecks(t *testing.T) {
	tor := buildLeakChecks(leakInputs{
		Mode: modePrivacy, TorOn: true, DirectIP: "1.2.3.4", DirectGeo: "Egypt",
		TorExitIP: "5.6.7.8", TorExitGeo: "United States", IPv6: "",
		WebRTCPolicy: "disable_non_proxied_udp", Quic: "disabled",
		ResolverSeen: "9.9.9.9", ResolverGeo: "Quad9",
	})
	byName := map[string]leakCheck{}
	for _, c := range tor {
		byName[c.Name] = c
	}
	if byName["IP الخروج (Tor)"].State != "pass" || byName["IPv6"].State != "pass" ||
		byName["WebRTC"].State != "pass" || byName["QUIC/UDP"].State != "pass" {
		t.Fatalf("clean Tor checks = %+v", tor)
	}
	leaky := buildLeakChecks(leakInputs{
		Mode: modePrivacy, TorOn: true, DirectIP: "1.2.3.4",
		TorExitIP: "1.2.3.4", IPv6: "2001:db8::1", WebRTCPolicy: "", Quic: "allowed",
	})
	fails := 0
	for _, c := range leaky {
		if c.State == "fail" {
			fails++
		}
	}
	if fails < 4 {
		t.Fatalf("leaky Tor must fail IP/IPv6/WebRTC/QUIC, got %+v", leaky)
	}
	direct := buildLeakChecks(leakInputs{
		Mode: modeSpeed, DirectIP: "1.2.3.4", DirectGeo: "Egypt", Quic: "allowed-default",
	})
	for _, c := range direct {
		if c.Name == "IP الخروج (مباشر)" && c.State != "warn" {
			t.Fatalf("direct real IP is the chosen trade-off (warn), got %+v", c)
		}
		if c.Name == "QUIC/UDP" && c.State != "pass" {
			t.Fatalf("QUIC allowed is correct in speed mode, got %+v", c)
		}
	}
}

func TestEvaluateScanner(t *testing.T) {
	raw := parseScannerOutput(
		"RealTimeProtectionEnabled=False\r\nFW_Domain=True\r\nFW_Private=True\r\nFW_Public=False\r\n" +
			"EnableLUA=0\r\nSMB1State=Enabled\r\nfDenyTSConnections=0\r\nRunKeyCount=7\r\n" +
			"PORT|445|0.0.0.0|System\r\nPORT|8771|127.0.0.1|ONYX-IP-Changer\r\nPORT|3389|192.168.1.5|svchost\r\n" +
			"SHARE|C$\r\nSHARE|ADMIN$\r\nSHARE|FamilyPhotos\r\n")
	checks := evaluateScanner(raw)
	byName := map[string]scanCheck{}
	for _, c := range checks {
		byName[c.Name] = c
	}
	expect := map[string]string{
		"Defender (حماية فورية)":     "fail",
		"جدار الحماية":               "fail",
		"UAC (طلب صلاحية المسؤول)":   "fail",
		"SMBv1 (بروتوكول قديم خطير)": "fail",
		"RDP (سطح مكتب بعيد)":        "warn",
		"منافذ استماع خطيرة":         "warn", // 445 on 0.0.0.0; LAN-bound 3389 not counted external
		"مجلدات مشاركة على الشبكة":   "warn",
		"برامج بدء التشغيل (Run)":    "ok",
	}
	for name, state := range expect {
		if byName[name].State != state {
			t.Fatalf("check %q = %+v, want state %s", name, byName[name], state)
		}
	}
	if byName["Defender (حماية فورية)"].Fix != "defender-realtime" ||
		byName["SMBv1 (بروتوكول قديم خطير)"].Fix != "smb1-off" {
		t.Fatalf("fix ids missing: %+v", checks)
	}
	if strings.Contains(byName["منافذ استماع خطيرة"].Detail, "3389") {
		t.Fatal("LAN-bound port must not be reported as externally open")
	}
	// Missing data = unknown, never fake pass.
	empty := evaluateScanner(parseScannerOutput(""))
	for _, c := range empty {
		if c.Name == "Defender (حماية فورية)" && c.State != "unknown" {
			t.Fatalf("missing Defender data must be unknown, got %+v", c)
		}
	}
	// Every fix id the scanner emits must have a script.
	for _, c := range checks {
		if c.Fix != "" {
			if _, ok := scannerFixScripts[c.Fix]; !ok {
				t.Fatalf("fix %q has no script", c.Fix)
			}
		}
	}
}

// The exact device failure 2026-12-26 01:58: instant return, exit 2,
// QuickScanEndTime unchanged, zero detections => error, NOT threats.
func TestDefenderVerdictHonest(t *testing.T) {
	state, result := decideDefenderVerdict(defenderEvidence{
		ExitCode: 2, Duration: time.Second,
		ScanEndBefore: "2026-12-24 17:18:52", ScanEndAfter: "2026-12-24 17:18:52",
	})
	if state != "error" || strings.Contains(result, "لقى") && !strings.Contains(result, "مش تهديدات") {
		t.Fatalf("instant exit2 = %s %q, want honest error", state, result)
	}
	// Clean needs the scan clock to move.
	state, _ = decideDefenderVerdict(defenderEvidence{
		ExitCode: 0, Output: "Scan finished. Found no threats.", Duration: 3 * time.Minute,
		ScanEndBefore: "2026-12-24 17:18:52", ScanEndAfter: "2026-12-26 02:30:00",
	})
	if state != "clean" {
		t.Fatalf("moved clock + no threats = %s, want clean", state)
	}
	// Same output but clock unmoved is still not clean.
	state, _ = decideDefenderVerdict(defenderEvidence{
		ExitCode: 0, Output: "Found no threats.",
		ScanEndBefore: "2026-12-24 17:18:52", ScanEndAfter: "2026-12-24 17:18:52",
	})
	if state != "error" {
		t.Fatalf("unmoved clock = %s, want error", state)
	}
	// Threats only from new detections in the log.
	state, result = decideDefenderVerdict(defenderEvidence{
		ExitCode: 2, Duration: 2 * time.Minute,
		ScanEndBefore: "2026-12-24 17:18:52", ScanEndAfter: "2026-12-26 02:30:00",
		NewDetections: 1, DetectionNames: []string{"Trojan:Win32/Test"},
	})
	if state != "threats" || !strings.Contains(result, "Trojan:Win32/Test") {
		t.Fatalf("detection = %s %q", state, result)
	}
	// Exit 2 with moved clock but no detections: user action/error.
	state, _ = decideDefenderVerdict(defenderEvidence{
		ExitCode: 2, Duration: 2 * time.Minute,
		ScanEndBefore: "2026-12-24 17:18:52", ScanEndAfter: "2026-12-26 02:30:00",
	})
	if state != "error" {
		t.Fatalf("exit2 moved no detections = %s, want error", state)
	}
}

func TestBlocklistSourcesAndFormats(t *testing.T) {
	if len(blocklistSources) < 3 {
		t.Fatal("need primary + fallbacks")
	}
	for _, src := range blocklistSources {
		if strings.Contains(src.URL, "urlhaus.abuse.ch/downloads") {
			t.Fatalf("retired 410 URL still a source: %s", src.URL)
		}
	}
	// Plain + adblock formats parse; never-block bare domains spared.
	domains := parseBlocklistDomains("evil.example.com\n||bad.test.org^\n0.0.0.0 youtube.com\n0.0.0.0 ads.youtube.com\n")
	joined := strings.Join(domains, ",")
	if !strings.Contains(joined, "evil.example.com") || !strings.Contains(joined, "bad.test.org") ||
		!strings.Contains(joined, "ads.youtube.com") || strings.Contains(joined, ",youtube.com") {
		t.Fatalf("domains = %v", domains)
	}
}

func TestKillSwitchRouterAndNotConfiguredRestore(t *testing.T) {
	rules := killSwitchPlan(`C:\tor\tor.exe`, "")
	found := false
	for _, r := range rules {
		if r.RemoteAddress == "192.168.1.1" {
			found = true
		}
	}
	if !found {
		t.Fatalf("router 192.168.1.1 must be explicitly allowed (tethering path): %+v", rules)
	}
	restore := renderKillSwitchRestoreScript(map[string]string{
		"Domain": "NotConfigured", "Private": "Allow", "Public": "Block",
	})
	for _, want := range []string{
		"-Profile Domain -DefaultOutboundAction NotConfigured",
		"-Profile Private -DefaultOutboundAction Allow",
		"-Profile Public -DefaultOutboundAction Block",
	} {
		if !strings.Contains(restore, want) {
			t.Fatalf("restore missing %q:\n%s", want, restore)
		}
	}
}
