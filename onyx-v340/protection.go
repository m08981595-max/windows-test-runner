package main

// «الحماية» (Protection, v3.3.0).
//
// Honest scope: this app does not ship a fake antivirus engine. It
// drives the real Windows Defender already on the PC (status + scans
// via Get-MpComputerStatus / MpCmdRun), adds a clearly-labelled
// heuristic sweep (double extensions, unsigned startup executables,
// suspicious Run keys — hints, not verdicts), a public malicious-domain
// blocklist (urlhaus-filter mirror of URLhaus; abuse.ch's own keyless
// hostfile retired with HTTP 410 in Oct 2026) in hosts, snapshot/restore,
// a privacy-leak panel with named pass/fail checks, an optional
// firewall kill switch for Tor mode designed so Abdullah cannot be
// locked out (persisted snapshot, auto-restore on Tor stop and on app
// start, emergency restore button), and a security scanner with safe,
// individually-confirmed fix buttons.
//
// ClamAV is deliberately not bundled: it would add a large engine plus
// definition updates and a service to maintain, duplicating Defender
// which is already present and updated by Windows.

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// ---- persisted protection settings ----

type protectionSettings struct {
	BlocklistOn     bool   `json:"blocklist_on"`
	BlocklistCount  int    `json:"blocklist_count"`
	BlocklistAt     string `json:"blocklist_at"`
	BlocklistSource string `json:"blocklist_source"`
	KillSwitchOn    bool   `json:"killswitch_on"` // user toggle: apply while Tor runs
}

func protectionSettingsPath() string {
	return filepath.Join(appDir(), "protection-settings.json")
}

func loadProtectionSettings() protectionSettings {
	var s protectionSettings
	if b, err := os.ReadFile(protectionSettingsPath()); err == nil {
		_ = json.Unmarshal(b, &s)
	}
	return s
}

func saveProtectionSettings(s protectionSettings) {
	b, _ := json.Marshal(s)
	_ = os.WriteFile(protectionSettingsPath(), b, 0o600)
}

// ---- Windows Defender (real engine, driven not faked) ----

type defenderStatus struct {
	OK              bool   `json:"ok"`
	ServiceEnabled  bool   `json:"service_enabled"`
	AntivirusOn     bool   `json:"antivirus_on"`
	RealTimeOn      bool   `json:"realtime_on"`
	DefinitionsAt   string `json:"definitions_at"`
	DefinitionsAgeH int    `json:"definitions_age_hours"` // -1 unknown
	SignatureVer    string `json:"signature_version"`
	QuickScanAgeD   int    `json:"quick_scan_age_days"` // -1 unknown/never
	FullScanAgeD    int    `json:"full_scan_age_days"`
	QuickScanStart  string `json:"quick_scan_start"`
	QuickScanEnd    string `json:"quick_scan_end"`
	FullScanEnd     string `json:"full_scan_end"`
	Error           string `json:"error,omitempty"`
}

// parseDefenderStatus parses "Key=Value" lines from the PowerShell probe.
func parseDefenderStatus(out string, now time.Time) defenderStatus {
	s := defenderStatus{DefinitionsAgeH: -1, QuickScanAgeD: -1, FullScanAgeD: -1}
	kv := parseKeyValues(out)
	if len(kv) == 0 {
		s.Error = "معرفتش أقرا حالة Defender"
		return s
	}
	s.OK = true
	s.ServiceEnabled = kv["AMServiceEnabled"] == "True"
	s.AntivirusOn = kv["AntivirusEnabled"] == "True"
	s.RealTimeOn = kv["RealTimeProtectionEnabled"] == "True"
	s.DefinitionsAt = kv["AntivirusSignatureLastUpdated"]
	s.SignatureVer = kv["AntivirusSignatureVersion"]
	s.QuickScanStart = kv["QuickScanStartTime"]
	s.QuickScanEnd = kv["QuickScanEndTime"]
	s.FullScanEnd = kv["FullScanEndTime"]
	if t, err := time.ParseInLocation("2006-01-02 15:04:05", s.DefinitionsAt, time.Local); err == nil {
		s.DefinitionsAgeH = int(now.Sub(t).Hours())
		if s.DefinitionsAgeH < 0 {
			s.DefinitionsAgeH = 0
		}
	}
	if n, err := strconv.Atoi(kv["QuickScanAge"]); err == nil && n < 10000 {
		s.QuickScanAgeD = n
	}
	if n, err := strconv.Atoi(kv["FullScanAge"]); err == nil && n < 10000 {
		s.FullScanAgeD = n
	}
	return s
}

func parseKeyValues(out string) map[string]string {
	kv := map[string]string{}
	for _, line := range strings.Split(out, "\n") {
		line = strings.TrimRight(line, "\r")
		if i := strings.Index(line, "="); i > 0 {
			kv[strings.TrimSpace(line[:i])] = strings.TrimSpace(line[i+1:])
		}
	}
	return kv
}

func defenderStatusNow() defenderStatus {
	if runtime.GOOS != "windows" {
		return defenderStatus{DefinitionsAgeH: -1, QuickScanAgeD: -1, FullScanAgeD: -1,
			Error: "Defender لويندوز بس"}
	}
	script := `$s = Get-MpComputerStatus -ErrorAction Stop
"AMServiceEnabled=$($s.AMServiceEnabled)"
"AntivirusEnabled=$($s.AntivirusEnabled)"
"RealTimeProtectionEnabled=$($s.RealTimeProtectionEnabled)"
"AntivirusSignatureLastUpdated=$($s.AntivirusSignatureLastUpdated.ToString('yyyy-MM-dd HH:mm:ss'))"
"AntivirusSignatureVersion=$($s.AntivirusSignatureVersion)"
"QuickScanAge=$($s.QuickScanAge)"
"FullScanAge=$($s.FullScanAge)"
"QuickScanStartTime=$(if($s.QuickScanStartTime){$s.QuickScanStartTime.ToString('yyyy-MM-dd HH:mm:ss')})"
"QuickScanEndTime=$(if($s.QuickScanEndTime){$s.QuickScanEndTime.ToString('yyyy-MM-dd HH:mm:ss')})"
"FullScanEndTime=$(if($s.FullScanEndTime){$s.FullScanEndTime.ToString('yyyy-MM-dd HH:mm:ss')})"`
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return defenderStatus{DefinitionsAgeH: -1, QuickScanAgeD: -1, FullScanAgeD: -1,
			Error: "Get-MpComputerStatus فشل: " + err.Error()}
	}
	return parseDefenderStatus(string(out), time.Now())
}

var (
	defenderScanMu      sync.Mutex
	defenderScanRunning bool
	defenderScanResult  string
	defenderScanState   string // running | clean | threats | error | ""
)

func setDefenderScanState(state, result string) {
	defenderScanMu.Lock()
	defenderScanState, defenderScanResult = state, result
	defenderScanMu.Unlock()
}

// defenderVerdict is the honest interpretation of one MpCmdRun run.
// Exit code 2 does NOT mean "threats found": Microsoft documents it as
// "malware not remediated OR user action required OR scan error".
// The old code turned any exit 2 into a synthetic "Threat found" line,
// so an instant scan error (device 2026-12-26 01:58, QuickScanEndTime
// unchanged, zero detections) was reported as threats. A verdict now
// needs corroboration: new Get-MpThreatDetection entries for threats,
// and a changed QuickScanEndTime (quick scan) for clean.
type defenderEvidence struct {
	ExitCode       int
	Output         string
	Custom         bool
	Duration       time.Duration
	ScanEndBefore  string
	ScanEndAfter   string
	NewDetections  int
	DetectionNames []string
}

func decideDefenderVerdict(ev defenderEvidence) (state, result string) {
	lower := strings.ToLower(ev.Output)
	scanMoved := ev.ScanEndAfter != "" && ev.ScanEndAfter != ev.ScanEndBefore
	if ev.NewDetections > 0 {
		names := ""
		if len(ev.DetectionNames) > 0 {
			names = " (" + strings.Join(ev.DetectionNames, "، ") + ")"
		}
		return "threats", fmt.Sprintf("⚠ Defender لقى %d تهديد جديد أثناء الفحص%s — افتح Windows Security > Protection history وشوف الإجراء اللي اتاخد", ev.NewDetections, names)
	}
	if !ev.Custom && !scanMoved {
		// The quick scan clock never moved: whatever MpCmdRun said,
		// no quick scan actually completed. Never call this threats
		// and never call it clean.
		return "error", fmt.Sprintf("✗ الفحص ما اكتملش فعليًا: MpCmdRun رجع بكود %d في %s ووقت آخر فحص سريع ما اتغيرش (%s) ومفيش اكتشافات جديدة — ده خطأ فحص/صلاحيات، مش تهديدات ومش نظافة مؤكدة", ev.ExitCode, ev.Duration.Round(time.Second), ev.ScanEndBefore)
	}
	if strings.Contains(lower, "found no threats") || strings.Contains(lower, "no threats") {
		return "clean", "✓ الفحص خلص واتأكد بوقت الفحص: Defender ملقاش تهديدات في اللي اتفحص"
	}
	if ev.ExitCode == 0 {
		return "clean", "✓ الفحص خلص (كود 0 ووقت الفحص اتحدّث) ومفيش اكتشافات جديدة في سجل Defender"
	}
	if ev.ExitCode == 2 {
		return "error", "✗ MpCmdRun رجع بكود 2 بعد ما الفحص اتحرك، بس مفيش اكتشافات جديدة في السجل — الكود ده معناه إجراء مطلوب منك أو خطأ فحص، مش إثبات تهديد. راجع Windows Security > Protection history"
	}
	return "error", fmt.Sprintf("✗ الفحص فشل بكود %d — راجع Windows Security > Protection history", ev.ExitCode)
}

// parseMpCmdRunResult kept for compatibility; new code uses
// decideDefenderVerdict with corroborating evidence.
func parseMpCmdRunResult(out string, exitErr error) string {
	lower := strings.ToLower(out)
	switch {
	case strings.Contains(lower, "found no threats") || strings.Contains(lower, "no threats"):
		return "✓ الفحص خلص: Defender ملقاش تهديدات في اللي اتفحص"
	case exitErr != nil:
		return "✗ الفحص فشل أو اتقطع: " + exitErr.Error()
	default:
		return "الفحص خلص من غير رسالة واضحة من Defender — راجع Windows Security > Protection history للتأكيد"
	}
}

// mpCmdRunPath prefers the newest Platform build, falling back to the
// inbox copy. The inbox stub can fail instantly on some installs.
func mpCmdRunPath() string {
	platform := filepath.Join(os.Getenv("ProgramData"), `Microsoft\Windows Defender\Platform`)
	if entries, err := os.ReadDir(platform); err == nil {
		best := ""
		for _, e := range entries {
			if e.IsDir() && e.Name() > best {
				if fileExists(filepath.Join(platform, e.Name(), "MpCmdRun.exe")) {
					best = e.Name()
				}
			}
		}
		if best != "" {
			return filepath.Join(platform, best, "MpCmdRun.exe")
		}
	}
	inbox := filepath.Join(os.Getenv("ProgramFiles"), "Windows Defender", "MpCmdRun.exe")
	if fileExists(inbox) {
		return inbox
	}
	return ""
}

// defenderDetectionsSince returns names of detections first seen at or
// after `since` (Get-MpThreatDetection joined to Get-MpThreat names).
func defenderDetectionsSince(since time.Time) []string {
	if runtime.GOOS != "windows" {
		return nil
	}
	script := fmt.Sprintf(`
$since = [datetime]'%s'
$dets = @(Get-MpThreatDetection -ErrorAction SilentlyContinue | Where-Object { $_.InitialDetectionTime -ge $since })
foreach ($d in $dets) {
  $t = Get-MpThreat -ErrorAction SilentlyContinue | Where-Object { $_.ThreatID -eq $d.ThreatID } | Select-Object -First 1
  if ($t) { $t.ThreatName } else { "ThreatID $($d.ThreatID)" }
}`, since.Format("2006-01-02 15:04:05"))
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return nil
	}
	var names []string
	for _, line := range strings.Split(string(out), "\n") {
		if line = strings.TrimSpace(line); line != "" {
			names = append(names, line)
		}
	}
	return names
}

func runMpCmdRun(exe string, args []string) (string, int, time.Duration) {
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Minute)
	defer cancel()
	start := time.Now()
	cmd := hiddenCommandContext(ctx, exe, args...)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	code := 0
	if ee, ok := err.(*exec.ExitError); ok {
		code = ee.ExitCode()
	} else if err != nil {
		code = -1
		out = append(out, []byte("\n"+err.Error())...)
	}
	return string(out), code, time.Since(start)
}

// runMpCmdRunElevated retries through one UAC prompt, capturing the
// real exit code and output to files (Start-Process -Wait alone does
// not surface them).
func runMpCmdRunElevated(exe string, args []string) (string, int, time.Duration, error) {
	outFile := filepath.Join(appDir(), "defender-scan-out.txt")
	codeFile := filepath.Join(appDir(), "defender-scan-code.txt")
	_ = os.Remove(outFile)
	_ = os.Remove(codeFile)
	quoted := make([]string, len(args))
	for i, a := range args {
		quoted[i] = psQuote(a)
	}
	script := fmt.Sprintf("& %s %s *> %s; $LASTEXITCODE | Set-Content -LiteralPath %s",
		psQuote(exe), strings.Join(quoted, " "), psQuote(outFile), psQuote(codeFile))
	start := time.Now()
	if err := runElevatedPowerShell(script); err != nil {
		return "", -1, time.Since(start), err
	}
	out, _ := os.ReadFile(outFile)
	codeBytes, err := os.ReadFile(codeFile)
	if err != nil {
		return string(out), -1, time.Since(start), fmt.Errorf("الفحص المرتفع ما سابش كود خروج — غالبًا UAC اترفض")
	}
	code, _ := strconv.Atoi(strings.TrimSpace(string(codeBytes)))
	_ = os.Remove(outFile)
	_ = os.Remove(codeFile)
	return string(out), code, time.Since(start), nil
}

// runDefenderScan triggers a real Defender scan (quick or custom path),
// waits for it, and only then verdicts from exit code + scan clock +
// detection log together. An instant no-move failure is retried once
// elevated (UAC), because MpCmdRun commonly needs admin.
func runDefenderScan(customPath string) {
	defenderScanMu.Lock()
	if defenderScanRunning {
		defenderScanMu.Unlock()
		st.logf("🛡 فحص Defender شغال أصلًا — استناه يخلص")
		return
	}
	defenderScanRunning = true
	defenderScanMu.Unlock()
	defer func() {
		defenderScanMu.Lock()
		defenderScanRunning = false
		defenderScanMu.Unlock()
	}()
	if runtime.GOOS != "windows" {
		setDefenderScanState("error", "✗ فحص Defender لويندوز بس")
		st.logf("✗ فحص Defender لويندوز بس")
		return
	}
	exe := mpCmdRunPath()
	if exe == "" {
		setDefenderScanState("error", "✗ ملقيتش MpCmdRun.exe — Defender مش متاح على الجهاز ده")
		st.logf("✗ ملقيتش MpCmdRun.exe — Defender مش متاح على الجهاز ده")
		return
	}
	args := []string{"-Scan", "-ScanType", "1"}
	what := "فحص سريع"
	if customPath != "" {
		if _, err := os.Stat(customPath); err != nil {
			setDefenderScanState("error", "✗ المسار مش موجود: "+customPath)
			st.logf("✗ المسار مش موجود: %s", customPath)
			return
		}
		args = []string{"-Scan", "-ScanType", "3", "-File", customPath}
		what = "فحص مخصص لـ" + customPath
	}
	before := defenderStatusNow()
	scanStart := time.Now().Add(-time.Minute)
	setDefenderScanState("running", "⏳ "+what+" بـDefender شغال دلوقتي…")
	st.logf("🛡 بدأ %s بـDefender الحقيقي (%s) — ممكن ياخد دقائق، سيبه يخلص. آخر فحص سريع قبلها خلص %s", what, exe, before.QuickScanEnd)
	out, code, dur := runMpCmdRun(exe, args)
	after := defenderStatusNow()
	dets := defenderDetectionsSince(scanStart)
	ev := defenderEvidence{
		ExitCode: code, Output: out, Custom: customPath != "", Duration: dur,
		ScanEndBefore: before.QuickScanEnd, ScanEndAfter: after.QuickScanEnd,
		NewDetections: len(dets), DetectionNames: dets,
	}
	state, result := decideDefenderVerdict(ev)
	if state == "error" && customPath == "" && !strings.Contains(strings.ToLower(out), "found no threats") {
		st.logf("🛡 المحاولة العادية ما حرّكتش الفحص (كود %d في %s) — بجرب مرة واحدة بصلاحية مسؤول (هيظهر UAC، دوس نعم)", code, dur.Round(time.Second))
		out2, code2, dur2, err := runMpCmdRunElevated(exe, args)
		if err != nil {
			result += " | المحاولة بصلاحية مسؤول فشلت: " + err.Error()
		} else {
			after = defenderStatusNow()
			dets = defenderDetectionsSince(scanStart)
			ev = defenderEvidence{
				ExitCode: code2, Output: out2, Duration: dur2,
				ScanEndBefore: before.QuickScanEnd, ScanEndAfter: after.QuickScanEnd,
				NewDetections: len(dets), DetectionNames: dets,
			}
			state, result = decideDefenderVerdict(ev)
			result += fmt.Sprintf(" (بعد محاولة بصلاحية مسؤول، آخر فحص سريع خلص %s)", after.QuickScanEnd)
		}
	}
	setDefenderScanState(state, result)
	st.logf("🛡 %s", result)
	st.mu.Lock()
	st.Result = "🛡 " + result
	st.mu.Unlock()
}

// ---- heuristic sweep (labelled heuristic, never a verdict) ----

type heuristicFinding struct {
	Where  string `json:"where"`
	What   string `json:"what"`
	Reason string `json:"reason"`
}

var executableExts = map[string]bool{
	".exe": true, ".scr": true, ".bat": true, ".cmd": true, ".ps1": true,
	".vbs": true, ".js": true, ".jar": true, ".msi": true, ".com": true,
	".pif": true, ".hta": true, ".lnk": true,
}

var innocentExts = map[string]bool{
	".pdf": true, ".jpg": true, ".jpeg": true, ".png": true, ".gif": true,
	".doc": true, ".docx": true, ".xls": true, ".xlsx": true, ".txt": true,
	".mp3": true, ".mp4": true, ".zip": true, ".rar": true,
}

// isDoubleExtension flags "invoice.pdf.exe" style disguises.
func isDoubleExtension(name string) bool {
	parts := strings.Split(strings.ToLower(name), ".")
	if len(parts) < 3 {
		return false
	}
	last := "." + parts[len(parts)-1]
	prev := "." + parts[len(parts)-2]
	return executableExts[last] && innocentExts[prev]
}

// suspiciousRunValue flags autostart values pointing at temp/download
// locations or script interpreters. Returns "" when nothing looks off.
func suspiciousRunValue(value string) string {
	lower := strings.ToLower(value)
	var reasons []string
	for _, frag := range []string{`\temp\`, `\appdata\local\temp`, `\downloads\`, `\users\public\`, `\programdata\`} {
		if strings.Contains(lower, frag) {
			reasons = append(reasons, "بيشغّل من مكان مؤقت/تنزيلات ("+frag+")")
			break
		}
	}
	for _, frag := range []string{"powershell", "wscript", "cscript", "mshta", "rundll32", "-enc", "hidden"} {
		if strings.Contains(lower, frag) {
			reasons = append(reasons, "بيستخدم "+frag)
			break
		}
	}
	return strings.Join(reasons, "؛ ")
}

// parseRunKeys parses `reg query ...\Run` output into name -> value.
func parseRunKeys(out string) map[string]string {
	vals := map[string]string{}
	re := regexp.MustCompile(`(?m)^\s+(.+?)\s+REG_(?:SZ|EXPAND_SZ)\s+(.+?)\s*$`)
	for _, m := range re.FindAllStringSubmatch(out, -1) {
		vals[strings.TrimSpace(m[1])] = strings.TrimSpace(m[2])
	}
	return vals
}

// heuristicSweep checks Downloads (double extensions, fresh executables),
// startup folders (unsigned executables via Authenticode) and Run keys.
// Everything returned is a hint to look, labelled as such in the UI.
func heuristicSweep() []heuristicFinding {
	var findings []heuristicFinding
	home, _ := os.UserHomeDir()
	if home != "" {
		downloads := filepath.Join(home, "Downloads")
		if entries, err := os.ReadDir(downloads); err == nil {
			for _, e := range entries {
				if e.IsDir() {
					continue
				}
				name := e.Name()
				if isDoubleExtension(name) {
					findings = append(findings, heuristicFinding{"التنزيلات", name,
						"امتداد مزدوج متنكر (شكله ملف عادي وهو تنفيذي) — علامة كلاسيكية، ما تفتحوش قبل فحص Defender"})
				} else if executableExts[strings.ToLower(filepath.Ext(name))] {
					findings = append(findings, heuristicFinding{"التنزيلات", name,
						"ملف تنفيذي في التنزيلات — طبيعي لو انت منزّله بنفسك، افحصه بـDefender لو مش متأكد من مصدره"})
				}
			}
		}
	}
	// Run keys (user + machine).
	if runtime.GOOS == "windows" {
		for _, key := range []string{
			`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
			`HKLM\Software\Microsoft\Windows\CurrentVersion\Run`,
		} {
			cmd := hiddenCommand("reg", "query", key)
			hideWindow(cmd)
			out, err := cmd.CombinedOutput()
			if err != nil {
				continue
			}
			for name, value := range parseRunKeys(string(out)) {
				if reason := suspiciousRunValue(value); reason != "" {
					findings = append(findings, heuristicFinding{"تشغيل تلقائي (Run)", name + " = " + value, reason})
				}
			}
		}
		// Unsigned executables in startup folders.
		var startupExes []string
		for _, dir := range []string{
			filepath.Join(os.Getenv("APPDATA"), `Microsoft\Windows\Start Menu\Programs\Startup`),
			filepath.Join(os.Getenv("ProgramData"), `Microsoft\Windows\Start Menu\Programs\Startup`),
		} {
			if entries, err := os.ReadDir(dir); err == nil {
				for _, e := range entries {
					if strings.EqualFold(filepath.Ext(e.Name()), ".exe") {
						startupExes = append(startupExes, filepath.Join(dir, e.Name()))
					}
				}
			}
		}
		for _, p := range unsignedFiles(startupExes) {
			findings = append(findings, heuristicFinding{"مجلد بدء التشغيل", p,
				"تنفيذي بيشتغل مع الويندوز ومن غير توقيع رقمي صالح — ممكن يكون برنامج صغير شرعي، وممكن لأ؛ افحصه"})
		}
	}
	sort.SliceStable(findings, func(i, j int) bool { return findings[i].Where < findings[j].Where })
	if len(findings) > 100 {
		findings = findings[:100]
	}
	return findings
}

// unsignedFiles returns the subset without a valid Authenticode signature.
func unsignedFiles(paths []string) []string {
	if runtime.GOOS != "windows" || len(paths) == 0 {
		return nil
	}
	if len(paths) > 40 {
		paths = paths[:40]
	}
	var quoted []string
	for _, p := range paths {
		quoted = append(quoted, "'"+strings.ReplaceAll(p, "'", "''")+"'")
	}
	script := "@(" + strings.Join(quoted, ",") + ") | ForEach-Object { $s = Get-AuthenticodeSignature -FilePath $_ -ErrorAction SilentlyContinue; \"$_|$($s.Status)\" }"
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return nil
	}
	return parseUnsignedLines(string(out))
}

func parseUnsignedLines(out string) []string {
	var unsigned []string
	for _, line := range strings.Split(out, "\n") {
		parts := strings.Split(strings.TrimRight(line, "\r"), "|")
		if len(parts) == 2 && strings.TrimSpace(parts[1]) != "Valid" {
			unsigned = append(unsigned, strings.TrimSpace(parts[0]))
		}
	}
	return unsigned
}

// ---- malicious-domain blocklist (hosts file) ----
//
// abuse.ch retired the keyless URLhaus hostfile in Oct 2026 (HTTP 410,
// confirmed on device 2026-12-26); exports now need a personal Auth-Key,
// which this app must not demand. Sources below are free, keyless and
// were fetch-tested from Abdullah's PC on 2026-12-26:
//   1. urlhaus-filter hosts (community mirror of URLhaus data,
//      updated twice daily): 2,917 domains — light enough for hosts.
//   2. urlhaus-filter hosts-online (online-only lite): 606 domains.
//   3. StevenBlack unified hosts: 91,972 domains (ads+malware, much
//      broader and heavier — last resort, labelled as such in the log).
// HaGeZi TIF mini (124k+) and CERT Polska (130k+) were tested and
// rejected for the hosts file: that many entries slows Windows DNS
// resolution, which fights وضع السرعة.

type blocklistSource struct {
	Name string
	URL  string
}

var blocklistSources = []blocklistSource{
	{"urlhaus-filter (مرآة URLhaus)", "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-hosts.txt"},
	{"urlhaus-filter online-only (مرآة URLhaus)", "https://malware-filter.gitlab.io/malware-filter/urlhaus-filter-hosts-online.txt"},
	{"StevenBlack unified (إعلانات+خبيثة، أوسع وأتقل)", "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts"},
}

const (
	hostsBeginMarker  = "# ONYX-IP-CHANGER-BLOCKLIST-BEGIN (managed by ONYX IP Changer - do not edit inside)"
	hostsEndMarker    = "# ONYX-IP-CHANGER-BLOCKLIST-END"
	maxBlocklistHosts = 100000
	minBlocklistHosts = 100
)

// blocklistNeverBlock: exact major domains a false positive must never
// take down (YouTube/Google/Microsoft/update paths). Subdomains of
// these in a list are still blocked; only the bare domain is spared.
var blocklistNeverBlock = map[string]bool{
	"google.com": true, "youtube.com": true, "googlevideo.com": true,
	"ytimg.com": true, "microsoft.com": true, "windowsupdate.com": true,
	"cloudflare.com": true, "github.com": true, "whatsapp.com": true,
	"facebook.com": true, "localhost": true, "broadcasthost": true,
}

var blocklistDomainRe = regexp.MustCompile(`^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,}$`)

// parseBlocklistDomains extracts domains from hosts format
// ("0.0.0.0 domain"), plain domain lists, and adblock "||domain^".
func parseBlocklistDomains(text string) []string {
	seen := map[string]bool{}
	var domains []string
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if line == "" || strings.HasPrefix(line, "#") || strings.HasPrefix(line, "!") {
			continue
		}
		fields := strings.Fields(line)
		cand := fields[0]
		if len(fields) >= 2 && regexp.MustCompile(`^\d+\.\d+\.\d+\.\d+$`).MatchString(fields[0]) {
			cand = fields[1]
		}
		cand = strings.TrimPrefix(cand, "||")
		cand = strings.TrimSuffix(cand, "^")
		cand = strings.ToLower(strings.TrimSuffix(strings.TrimPrefix(cand, "*."), "."))
		if blocklistNeverBlock[cand] || !blocklistDomainRe.MatchString(cand) || seen[cand] {
			continue
		}
		seen[cand] = true
		domains = append(domains, cand)
	}
	sort.Strings(domains)
	return domains
}

// parseURLhausHosts kept as the old name for the same parser.
func parseURLhausHosts(text string) []string { return parseBlocklistDomains(text) }

func buildHostsSection(domains []string) string {
	var b strings.Builder
	b.WriteString(hostsBeginMarker + "\r\n")
	for _, d := range domains {
		b.WriteString("0.0.0.0 " + d + "\r\n")
	}
	b.WriteString(hostsEndMarker + "\r\n")
	return b.String()
}

// stripHostsSection removes our managed section, leaving the rest of the
// hosts file byte-identical.
func stripHostsSection(content string) string {
	start := strings.Index(content, hostsBeginMarker)
	if start < 0 {
		return content
	}
	end := strings.Index(content, hostsEndMarker)
	if end < 0 || end < start {
		return content[:start]
	}
	end += len(hostsEndMarker)
	// Swallow one trailing newline belonging to the section.
	if end < len(content) && content[end] == '\r' {
		end++
	}
	if end < len(content) && content[end] == '\n' {
		end++
	}
	return content[:start] + content[end:]
}

func mergeHostsSection(content string, domains []string) string {
	base := stripHostsSection(content)
	if base != "" && !strings.HasSuffix(base, "\n") {
		base += "\r\n"
	}
	return base + buildHostsSection(domains)
}

func countHostsSection(content string) int {
	start := strings.Index(content, hostsBeginMarker)
	end := strings.Index(content, hostsEndMarker)
	if start < 0 || end < 0 || end < start {
		return 0
	}
	return strings.Count(content[start:end], "0.0.0.0 ")
}

func hostsFilePath() string {
	if runtime.GOOS == "windows" {
		return filepath.Join(os.Getenv("SystemRoot"), `System32\drivers\etc\hosts`)
	}
	return "/etc/hosts"
}

// fetchBlocklist tries each source in order and returns the first
// list that actually downloads with a sane domain count. A source
// over the hosts cap is refused whole (never silently truncated to
// an alphabetical slice) and the next source is tried.
func fetchBlocklist() ([]string, string, error) {
	client := &http.Client{Timeout: 30 * time.Second}
	var errs []string
	for _, src := range blocklistSources {
		req, err := http.NewRequest("GET", src.URL, nil)
		if err != nil {
			errs = append(errs, src.Name+": "+err.Error())
			continue
		}
		req.Header.Set("User-Agent", "ONYX-IP-Changer/"+version)
		resp, err := client.Do(req)
		if err != nil {
			errs = append(errs, src.Name+": "+err.Error())
			continue
		}
		b, rerr := io.ReadAll(io.LimitReader(resp.Body, 12<<20))
		resp.Body.Close()
		if resp.StatusCode != 200 {
			errs = append(errs, fmt.Sprintf("%s: HTTP %d", src.Name, resp.StatusCode))
			continue
		}
		if rerr != nil {
			errs = append(errs, src.Name+": "+rerr.Error())
			continue
		}
		domains := parseBlocklistDomains(string(b))
		if len(domains) < minBlocklistHosts {
			errs = append(errs, fmt.Sprintf("%s: رجعت %d دومين بس — مش قائمة سليمة", src.Name, len(domains)))
			continue
		}
		if len(domains) > maxBlocklistHosts {
			errs = append(errs, fmt.Sprintf("%s: %d دومين أكبر من حد ملف hosts (%d) — رفضتها كاملة بدل قصّها", src.Name, len(domains), maxBlocklistHosts))
			continue
		}
		if len(errs) > 0 {
			st.logf("قائمة الحجب: المصدر الأول فشل (%s) — استخدمت البديل %s", strings.Join(errs, "؛ "), src.Name)
		}
		return domains, src.Name, nil
	}
	return nil, "", fmt.Errorf("كل مصادر قائمة الحجب فشلت: %s — ما طبّقتش حاجة", strings.Join(errs, "؛ "))
}

// writeHostsElevated replaces the hosts file via one UAC prompt. The new
// content is staged in the app dir; the elevated step only copies it.
func writeHostsElevated(newContent string) error {
	staged := filepath.Join(appDir(), "hosts-staged.txt")
	if err := os.WriteFile(staged, []byte(newContent), 0o600); err != nil {
		return err
	}
	defer os.Remove(staged)
	script := fmt.Sprintf("Copy-Item -LiteralPath '%s' -Destination '%s' -Force; ipconfig /flushdns | Out-Null",
		strings.ReplaceAll(staged, "'", "''"), strings.ReplaceAll(hostsFilePath(), "'", "''"))
	return runElevatedPowerShell(script)
}

// runElevatedPowerShell runs one script through a single UAC prompt.
func runElevatedPowerShell(script string) error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("الخطوة دي لويندوز بس")
	}
	psFile := filepath.Join(appDir(), "elevated.ps1")
	if err := os.WriteFile(psFile, []byte(script+"\r\n"), 0o600); err != nil {
		return err
	}
	defer os.Remove(psFile)
	launch := fmt.Sprintf("Start-Process -FilePath 'powershell.exe' -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"%s\"' -Verb RunAs -Wait", psFile)
	cmd := hiddenCommand("powershell", "-NoProfile", "-NonInteractive", "-Command", launch)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("طلب صلاحية المسؤول اترفض أو فشل: %s", strings.TrimSpace(string(out)))
	}
	return nil
}

func setBlocklist(on bool) error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("قائمة الحجب في ملف hosts لويندوز بس")
	}
	current, err := os.ReadFile(hostsFilePath())
	if err != nil {
		return fmt.Errorf("معرفتش أقرا ملف hosts: %v", err)
	}
	settings := loadProtectionSettings()
	if !on {
		if countHostsSection(string(current)) == 0 {
			settings.BlocklistOn, settings.BlocklistCount, settings.BlocklistSource = false, 0, ""
			saveProtectionSettings(settings)
			st.logf("قائمة الحجب مش مطبقة أصلًا في ملف hosts")
			return nil
		}
		st.logf("بنزيل قائمة الحجب من ملف hosts (هيظهر طلب UAC)…")
		if err := writeHostsElevated(stripHostsSection(string(current))); err != nil {
			return err
		}
		after, _ := os.ReadFile(hostsFilePath())
		if countHostsSection(string(after)) != 0 {
			return fmt.Errorf("الأمر اتنفذ بس قسم الحجب لسه في ملف hosts — التحقق فشل")
		}
		settings.BlocklistOn, settings.BlocklistCount, settings.BlocklistSource = false, 0, ""
		saveProtectionSettings(settings)
		st.logf("✓ قائمة الحجب اتشالت وملف hosts رجع من غير قسمنا")
		return nil
	}
	st.logf("بنزّل قائمة الدومينات الخبيثة (مرآة URLhaus المجانية، وبدائل لو وقعت)…")
	domains, source, err := fetchBlocklist()
	if err != nil {
		return err
	}
	// Snapshot the pre-blocklist hosts once, for exact reference/restore.
	snapPath := filepath.Join(appDir(), "hosts-before-blocklist.txt")
	if _, err := os.Stat(snapPath); err != nil {
		_ = os.WriteFile(snapPath, []byte(stripHostsSection(string(current))), 0o600)
	}
	st.logf("القائمة من %s فيها %d دومين خبيث معروف — بطبقها في ملف hosts (هيظهر طلب UAC)…", source, len(domains))
	if err := writeHostsElevated(mergeHostsSection(string(current), domains)); err != nil {
		return err
	}
	after, _ := os.ReadFile(hostsFilePath())
	applied := countHostsSection(string(after))
	if applied != len(domains) {
		return fmt.Errorf("التحقق فشل: اللي في ملف hosts %d دومين مش %d", applied, len(domains))
	}
	settings.BlocklistOn = true
	settings.BlocklistSource = source
	settings.BlocklistCount = applied
	settings.BlocklistAt = time.Now().Format("2006-01-02 15:04")
	saveProtectionSettings(settings)
	st.logf("✓ قائمة الحجب شغالة من %s: %d دومين بيتحولوا لـ0.0.0.0 على مستوى الجهاز. حدودها بصراحة: دومينات مطابقة بالظبط من غير نطاقات فرعية زيادة، ومتصفح بيستخدم DNS مشفر (DoH) ممكن يتجاوز ملف hosts", source, applied)
	return nil
}

// ---- privacy leak panel ----

type leakCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"` // pass | fail | warn
	Detail string `json:"detail"`
}

type leakInputs struct {
	Mode         string
	TorOn        bool
	WarpOn       bool
	DirectIP     string
	DirectGeo    string
	TorExitIP    string
	TorExitGeo   string
	IPv6         string
	WebRTCPolicy string // disable_non_proxied_udp | "" | other
	Quic         string
	ResolverSeen string // egress resolver reported by edns.ip-api.com
	ResolverGeo  string
	BypassOn     bool
}

// buildLeakChecks names each signal pass/fail/warn for the current mode.
// Expectations differ: in speed/direct mode a visible real IP is the
// chosen trade-off (warn), in Tor mode it would be a failure.
func buildLeakChecks(in leakInputs) []leakCheck {
	var checks []leakCheck
	if in.TorOn {
		if in.TorExitIP != "" && in.DirectIP != "" && in.TorExitIP != in.DirectIP {
			checks = append(checks, leakCheck{"IP الخروج (Tor)", "pass",
				fmt.Sprintf("المواقع شايفاك من %s بـIP %s، مختلف عن IP بتاعك المباشر %s", in.TorExitGeo, in.TorExitIP, in.DirectIP)})
		} else if in.TorExitIP != "" && in.TorExitIP == in.DirectIP {
			checks = append(checks, leakCheck{"IP الخروج (Tor)", "fail",
				"خروج Tor هو نفس IP بتاعك المباشر — في تسريب أو Tor مش شغال فعليًا"})
		} else {
			checks = append(checks, leakCheck{"IP الخروج (Tor)", "warn",
				"معرفتش أتحقق من خروج Tor دلوقتي — الرقم مش متاح"})
		}
	} else if in.WarpOn {
		checks = append(checks, leakCheck{"IP الخروج (WARP)", "warn",
			fmt.Sprintf("المواقع شايفاك بـIP %s (%s) عبر Cloudflare — البلد غالبًا بلدك الحقيقية، دي سرعة مش تخفي", in.DirectIP, in.DirectGeo)})
	} else {
		checks = append(checks, leakCheck{"IP الخروج (مباشر)", "warn",
			fmt.Sprintf("المواقع شايفاك بـIP بتاعك الحقيقي %s (%s) — ده اختيار وضع السرعة/المباشر", in.DirectIP, in.DirectGeo)})
	}
	if in.BypassOn {
		checks = append(checks, leakCheck{"تجاوز بث يوتيوب", "warn",
			"مفعّل: يوتيوب شايف IP بتاعك الحقيقي، وباقي المواقع من Tor"})
	}
	if in.IPv6 != "" {
		state := "warn"
		if in.TorOn {
			state = "fail"
		}
		checks = append(checks, leakCheck{"IPv6", state,
			"عندك IPv6 ظاهر (" + in.IPv6 + ") — مواقع بتعرض IPv6 ممكن توري مكانك الحقيقي جنب IP الخروج"})
	} else {
		checks = append(checks, leakCheck{"IPv6", "pass", "مش ظاهر IPv6 عام — مفيش تسريب من الطريق ده"})
	}
	if in.WebRTCPolicy == "disable_non_proxied_udp" {
		checks = append(checks, leakCheck{"WebRTC", "pass",
			"سياسة المتصفح بتمنع WebRTC يكشف IP الحقيقي بره البروكسي"})
	} else if in.TorOn {
		checks = append(checks, leakCheck{"WebRTC", "fail",
			"Tor شغال بس حارس WebRTC مش مثبّت في سياسة المتصفح — مكالمات/مواقع WebRTC ممكن تكشف IP الحقيقي"})
	} else {
		checks = append(checks, leakCheck{"WebRTC", "warn",
			"حارس WebRTC مش مثبّت — طبيعي بره وضع الخصوصية، وبيتثبت تلقائيًا مع Tor"})
	}
	if in.Quic == "disabled" {
		checks = append(checks, leakCheck{"QUIC/UDP", "pass", "QUIC مقفول بسياسة المتصفح — مفيش UDP بيهرب بره Tor"})
	} else if in.TorOn {
		checks = append(checks, leakCheck{"QUIC/UDP", "fail", "Tor شغال وQUIC مسموح — ترافيك جوجل/يوتيوب UDP ممكن يطلع مباشر"})
	} else {
		checks = append(checks, leakCheck{"QUIC/UDP", "pass", "QUIC مسموح — صح في وضع السرعة/المباشر"})
	}
	if in.ResolverSeen != "" {
		detail := fmt.Sprintf("سيرفر DNS اللي شايفاه خدمة الفحص: %s (%s)", in.ResolverSeen, in.ResolverGeo)
		if in.TorOn {
			detail += " — ملحوظة: فحصنا ده نفسه بيستعلم مباشر؛ المتصفح عبر Tor بيحل DNS من بعيد جوه النفق"
			checks = append(checks, leakCheck{"DNS", "warn", detail})
		} else {
			checks = append(checks, leakCheck{"DNS", "pass", detail})
		}
	} else {
		checks = append(checks, leakCheck{"DNS", "warn",
			"معرفتش أجيب سيرفر DNS الظاهر من خدمة الفحص — مش هخترع رقم"})
	}
	modeLabel := map[string]string{
		modeSpeed: "وضع السرعة", modePrivacy: "وضع الخصوصية", modeDevil: "وضع العفريت",
		modeAccount: "وضع بلد الحساب", modeNone: "مفيش وضع",
	}[in.Mode]
	checks = append(checks, leakCheck{"المسار الحالي", "pass",
		fmt.Sprintf("%s · Tor=%v · WARP=%v", modeLabel, in.TorOn, in.WarpOn)})
	return checks
}

// fetchResolverSeen asks edns.ip-api.com which resolver egress it sees.
func fetchResolverSeen() (string, string) {
	client := &http.Client{Timeout: 8 * time.Second}
	resp, err := client.Get("https://edns.ip-api.com/json")
	if err != nil {
		return "", ""
	}
	defer resp.Body.Close()
	var j struct {
		DNS struct {
			IP  string `json:"ip"`
			Geo string `json:"geo"`
		} `json:"dns"`
	}
	if json.NewDecoder(io.LimitReader(resp.Body, 8192)).Decode(&j) != nil {
		return "", ""
	}
	return j.DNS.IP, j.DNS.Geo
}

func readWebRTCPolicy() string {
	store := newRegStore()
	if store == nil {
		return ""
	}
	v, err := store.Get(`HKCU\Software\Policies\Google\Chrome`, "WebRtcIPHandling")
	if err != nil || !v.Exists {
		return ""
	}
	return v.Data
}

func collectLeakChecks() []leakCheck {
	in := leakInputs{
		Mode: currentMode(), TorOn: torRunning(), WarpOn: warpConnected(),
		IPv6: fetchIPv6(), WebRTCPolicy: readWebRTCPolicy(), Quic: readQuicState(),
		BypassOn: bypassEffectiveNow(),
	}
	if ip, err := publicIPFn(); err == nil {
		in.DirectIP = ip
	}
	if info := fetchIPInfo(); info.Country != "" {
		in.DirectGeo = info.Country
		if in.DirectIP == "" {
			in.DirectIP = info.IP
		}
	}
	if in.TorOn {
		if info, err := socksIPInfo(); err == nil {
			in.TorExitIP, in.TorExitGeo = info.IP, info.Country
		}
	}
	in.ResolverSeen, in.ResolverGeo = fetchResolverSeen()
	return buildLeakChecks(in)
}

// ---- kill switch (firewall, anti-lockout by design) ----
//
// Mechanism: Windows Firewall block rules outrank allow rules, so a
// "block everything except tor.exe" rule set cannot work. The working
// design is: default outbound action = Block on all profiles, plus
// explicit allow rules (tor.exe, local subnet/LAN+router, Tailscale
// range + its UDP port, tailscaled.exe when present). Everything else
// — browsers trying to go direct, system DNS to public resolvers,
// background apps — is stopped while Tor runs.
//
// Anti-lockout: the prior per-profile outbound policy is snapshotted to
// disk BEFORE applying; restore runs on Tor stop, on app start if a
// leftover applied-state is found with Tor off, and from an emergency
// button. Inbound policy is never touched. Honest limit: cloud Direct
// over outbound 443 is blocked while the kill switch is on (allowing
// 443 would let browsers bypass Tor); the Tailscale/LAN path stays open.

type ksRule struct {
	Name          string
	Program       string
	RemoteAddress string
	Protocol      string
	RemotePort    string
}

const ksRulePrefix = "ONYX-KS-"

// killSwitchPlan is the exact allow-list; everything not listed is
// blocked by the default outbound policy while applied.
func killSwitchPlan(torExe, tailscaleExe string) []ksRule {
	rules := []ksRule{
		{Name: ksRulePrefix + "tor", Program: torExe},
		{Name: ksRulePrefix + "lan", RemoteAddress: "LocalSubnet"},
		// The router explicitly: on the tethering path the PC sits in
		// the phone's subnet (device: 10.185.4.x) and 192.168.1.1 is
		// routed, NOT in LocalSubnet — without this rule the kill
		// switch would cut the router page and IP-change with it.
		{Name: ksRulePrefix + "router", RemoteAddress: "192.168.1.1"},
		{Name: ksRulePrefix + "tailscale-net", RemoteAddress: "100.64.0.0/10"},
		{Name: ksRulePrefix + "tailscale-udp", Protocol: "UDP", RemotePort: "41641"},
	}
	if tailscaleExe != "" {
		rules = append(rules, ksRule{Name: ksRulePrefix + "tailscaled", Program: tailscaleExe})
	}
	return rules
}

func psQuote(s string) string { return "'" + strings.ReplaceAll(s, "'", "''") + "'" }

// renderKillSwitchApplyScript builds the elevated PowerShell that
// installs the allow rules and flips default outbound to Block.
func renderKillSwitchApplyScript(rules []ksRule) string {
	var b strings.Builder
	b.WriteString("$ErrorActionPreference='Stop'\r\n")
	b.WriteString("Remove-NetFirewallRule -DisplayName '" + ksRulePrefix + "*' -ErrorAction SilentlyContinue\r\n")
	for _, r := range rules {
		parts := []string{
			"New-NetFirewallRule",
			"-DisplayName " + psQuote(r.Name),
			"-Direction Outbound", "-Action Allow", "-Profile Any",
		}
		if r.Program != "" {
			parts = append(parts, "-Program "+psQuote(r.Program))
		}
		if r.RemoteAddress != "" {
			parts = append(parts, "-RemoteAddress "+psQuote(r.RemoteAddress))
		}
		if r.Protocol != "" {
			parts = append(parts, "-Protocol "+r.Protocol)
		}
		if r.RemotePort != "" {
			parts = append(parts, "-RemotePort "+r.RemotePort)
		}
		b.WriteString(strings.Join(parts, " ") + " | Out-Null\r\n")
	}
	b.WriteString("Set-NetFirewallProfile -Profile Domain,Private,Public -DefaultOutboundAction Block\r\n")
	return b.String()
}

// renderKillSwitchRestoreScript removes our rules and restores the exact
// prior per-profile outbound policy from the snapshot.
func renderKillSwitchRestoreScript(prior map[string]string) string {
	var b strings.Builder
	b.WriteString("$ErrorActionPreference='SilentlyContinue'\r\n")
	for _, profile := range []string{"Domain", "Private", "Public"} {
		action := prior[profile]
		if action != "Allow" && action != "Block" && action != "NotConfigured" {
			action = "Allow" // Windows default
		}
		// NotConfigured is restored exactly when that was the
		// original — never silently converted to Allow.
		b.WriteString(fmt.Sprintf("Set-NetFirewallProfile -Profile %s -DefaultOutboundAction %s\r\n", profile, action))
	}
	b.WriteString("Remove-NetFirewallRule -DisplayName '" + ksRulePrefix + "*' -ErrorAction SilentlyContinue\r\n")
	return b.String()
}

// parseFirewallProfiles parses "Name|Enabled|DefaultInbound|DefaultOutbound".
func parseFirewallProfiles(out string) map[string][3]string {
	profiles := map[string][3]string{}
	for _, line := range strings.Split(out, "\n") {
		parts := strings.Split(strings.TrimRight(line, "\r"), "|")
		if len(parts) != 4 {
			continue
		}
		profiles[strings.TrimSpace(parts[0])] = [3]string{
			strings.TrimSpace(parts[1]), strings.TrimSpace(parts[2]), strings.TrimSpace(parts[3]),
		}
	}
	return profiles
}

func firewallProfiles() map[string][3]string {
	if runtime.GOOS != "windows" {
		return nil
	}
	script := `Get-NetFirewallProfile | ForEach-Object { "$($_.Name)|$($_.Enabled)|$($_.DefaultInboundAction)|$($_.DefaultOutboundAction)" }`
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return nil
	}
	return parseFirewallProfiles(string(out))
}

type killSwitchState struct {
	Applied     bool              `json:"applied"`
	PriorPolicy map[string]string `json:"prior_policy"`
	AppliedAt   string            `json:"applied_at"`
	TorExe      string            `json:"tor_exe"`
}

func killSwitchStatePath() string { return filepath.Join(appDir(), "killswitch-state.json") }

func loadKillSwitchState() *killSwitchState {
	b, err := os.ReadFile(killSwitchStatePath())
	if err != nil {
		return nil
	}
	var s killSwitchState
	if json.Unmarshal(b, &s) != nil || !s.Applied {
		return nil
	}
	return &s
}

func tailscaledExe() string {
	for _, p := range []string{
		`C:\Program Files\Tailscale\tailscaled.exe`,
		`C:\Program Files (x86)\Tailscale\tailscaled.exe`,
	} {
		if fileExists(p) {
			return p
		}
	}
	return ""
}

// applyKillSwitch snapshots the prior firewall policy to disk first,
// then applies allow-rules + default-outbound-Block via one UAC prompt,
// then verifies by reading the profiles back.
func applyKillSwitch(torExe string) error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("Kill switch لويندوز بس")
	}
	if loadKillSwitchState() != nil {
		return nil // already applied; original snapshot is the one to keep
	}
	if torExe == "" {
		torExe = torExePath()
	}
	if torExe == "" {
		return fmt.Errorf("معرفتش مكان tor.exe عشان أسمحله في الفايروول")
	}
	profiles := firewallProfiles()
	if len(profiles) == 0 {
		return fmt.Errorf("معرفتش أقرا سياسة الفايروول الحالية — مش هطبق Kill switch من غير صورة أرجع لها")
	}
	prior := map[string]string{}
	for name, v := range profiles {
		prior[name] = v[2]
	}
	state := &killSwitchState{
		Applied: true, PriorPolicy: prior, TorExe: torExe,
		AppliedAt: time.Now().Format("2006-01-02 15:04"),
	}
	b, _ := json.Marshal(state)
	if err := os.WriteFile(killSwitchStatePath(), b, 0o600); err != nil {
		return fmt.Errorf("معرفتش أحفظ صورة الفايروول، فما طبّقتش حاجة: %v", err)
	}
	st.logf("🛡 Kill switch: حفظت سياسة الفايروول الحالية، وبطبق حظر الخروج الافتراضي مع سماح لـTor والشبكة المحلية والراوتر 192.168.1.1 وTailscale بس (هيظهر طلب UAC)…")
	if err := runElevatedPowerShell(renderKillSwitchApplyScript(killSwitchPlan(torExe, tailscaledExe()))); err != nil {
		_ = os.Remove(killSwitchStatePath())
		return err
	}
	after := firewallProfiles()
	for name, v := range after {
		if v[2] != "Block" {
			st.logf("⚠ Kill switch: بروفايل %s لسه الخروج الافتراضي بتاعه %s — التحقق مش كامل، راجع Windows Firewall", name, v[2])
			return fmt.Errorf("تحقق Kill switch فشل على بروفايل %s", name)
		}
	}
	st.logf("✓ Kill switch شغال ومتحقق: أي خروج بره Tor/الشبكة المحلية/الراوتر 192.168.1.1/Tailscale محظور طول ما Tor شغال. ملحوظة: Direct السحابي على 443 هيتوقف أثناءه، ومسار Tailscale/المحلي مفتوح، وزر الاسترجاع الطارئ موجود دايمًا")
	return nil
}

// restoreKillSwitch returns the firewall to the snapshotted policy and
// removes our rules. Safe to call when nothing is applied.
func restoreKillSwitch() error {
	state := loadKillSwitchState()
	if state == nil {
		return nil
	}
	if runtime.GOOS != "windows" {
		_ = os.Remove(killSwitchStatePath())
		return nil
	}
	st.logf("🛡 بنرجّع الفايروول لسياسته الأصلية وبنشيل قواعد Kill switch (هيظهر طلب UAC)…")
	if err := runElevatedPowerShell(renderKillSwitchRestoreScript(state.PriorPolicy)); err != nil {
		return err
	}
	// Verify by reading the profiles back; keep the snapshot (and say
	// so) if the restore did not land exactly, NotConfigured included.
	after := firewallProfiles()
	for name, want := range state.PriorPolicy {
		if got, ok := after[name]; ok && got[2] != want {
			return fmt.Errorf("استرجاع الفايروول ما ثبتش على بروفايل %s: الحالي %s والمفروض %s — الصورة الأصلية محفوظة، دوس الاسترجاع الطارئ تاني", name, got[2], want)
		}
	}
	_ = os.Remove(killSwitchStatePath())
	st.logf("✓ الفايروول رجع لسياسته الأصلية بالظبط (اتأكدت بالقراءة) وقواعد ONYX-KS اتشالت")
	return nil
}

func killSwitchSettingOn() bool { return loadProtectionSettings().KillSwitchOn }
func killSwitchApplied() bool   { return loadKillSwitchState() != nil }

// initProtectionState crash-recovery: a leftover applied kill switch
// with Tor off (app crashed / PC restarted mid-Tor) is restored at
// startup so Abdullah is never silently left with blocked outbound.
func initProtectionState() {
	if killSwitchApplied() && !torRunning() {
		st.logf("⚠ لقيت Kill switch مطبق من جلسة فاتت وTor مش شغال — برجّع الفايروول لطبيعته دلوقتي")
		go func() {
			if err := restoreKillSwitch(); err != nil {
				st.logf("✗ استرجاع الفايروول التلقائي فشل: %v — دوس زر الاسترجاع الطارئ في قسم الحماية", err)
			}
		}()
	}
}

// ---- security scanner ----

type scanCheck struct {
	Name   string `json:"name"`
	State  string `json:"state"` // ok | warn | fail | unknown
	Detail string `json:"detail"`
	Fix    string `json:"fix,omitempty"` // fix action id, when a safe fix exists
}

type scannerRaw struct {
	KV     map[string]string
	Ports  []listenPort
	Shares []string
}

type listenPort struct {
	Port    int
	Address string
	Process string
}

// parseScannerOutput parses the collector script's prefixed lines:
// KV lines, "PORT|port|address|process", "SHARE|name".
func parseScannerOutput(out string) scannerRaw {
	raw := scannerRaw{KV: map[string]string{}}
	for _, line := range strings.Split(out, "\n") {
		line = strings.TrimRight(line, "\r")
		switch {
		case strings.HasPrefix(line, "PORT|"):
			parts := strings.Split(line, "|")
			if len(parts) == 4 {
				port, _ := strconv.Atoi(parts[1])
				raw.Ports = append(raw.Ports, listenPort{port, parts[2], parts[3]})
			}
		case strings.HasPrefix(line, "SHARE|"):
			raw.Shares = append(raw.Shares, strings.TrimSpace(strings.TrimPrefix(line, "SHARE|")))
		case strings.Contains(line, "="):
			i := strings.Index(line, "=")
			raw.KV[strings.TrimSpace(line[:i])] = strings.TrimSpace(line[i+1:])
		}
	}
	return raw
}

var riskyPorts = map[int]string{
	21: "FTP", 23: "Telnet", 135: "RPC", 139: "NetBIOS", 445: "SMB",
	3306: "MySQL", 3389: "RDP", 5432: "PostgreSQL", 5900: "VNC",
}

// evaluateScanner turns raw collector data into named checks. Missing
// data is "unknown", never a fake pass.
func evaluateScanner(raw scannerRaw) []scanCheck {
	var checks []scanCheck
	kv := raw.KV
	// Defender real-time.
	switch kv["RealTimeProtectionEnabled"] {
	case "True":
		checks = append(checks, scanCheck{"Defender (حماية فورية)", "ok", "شغالة", ""})
	case "False":
		checks = append(checks, scanCheck{"Defender (حماية فورية)", "fail",
			"مقفولة — الجهاز من غير حماية فورية ضد الفيروسات", "defender-realtime"})
	default:
		checks = append(checks, scanCheck{"Defender (حماية فورية)", "unknown", "معرفتش أقرا حالتها", ""})
	}
	// Firewall profiles.
	fwBad := []string{}
	fwSeen := 0
	for _, p := range []string{"Domain", "Private", "Public"} {
		if v, ok := kv["FW_"+p]; ok {
			fwSeen++
			if v != "True" {
				fwBad = append(fwBad, p)
			}
		}
	}
	switch {
	case fwSeen == 0:
		checks = append(checks, scanCheck{"جدار الحماية", "unknown", "معرفتش أقرا بروفايلات الفايروول", ""})
	case len(fwBad) > 0:
		checks = append(checks, scanCheck{"جدار الحماية", "fail",
			"مقفول على بروفايل: " + strings.Join(fwBad, "، "), "firewall-on"})
	default:
		checks = append(checks, scanCheck{"جدار الحماية", "ok", "شغال على كل البروفايلات", ""})
	}
	// UAC.
	switch kv["EnableLUA"] {
	case "1":
		checks = append(checks, scanCheck{"UAC (طلب صلاحية المسؤول)", "ok", "مفعّل", ""})
	case "0":
		checks = append(checks, scanCheck{"UAC (طلب صلاحية المسؤول)", "fail",
			"مقفول — أي برنامج يقدر ياخد صلاحيات كاملة من غير ما يسألك", "uac-on"})
	default:
		checks = append(checks, scanCheck{"UAC (طلب صلاحية المسؤول)", "unknown", "معرفتش أقرا إعداده", ""})
	}
	// SMBv1.
	switch strings.ToLower(kv["SMB1State"]) {
	case "disabled", "disabledwithpayloadremoved":
		checks = append(checks, scanCheck{"SMBv1 (بروتوكول قديم خطير)", "ok", "مقفول", ""})
	case "enabled":
		checks = append(checks, scanCheck{"SMBv1 (بروتوكول قديم خطير)", "fail",
			"مفعّل — بروتوكول قديم استُخدم في هجمات فدية مشهورة، اقفله لو مش محتاجه لطابعة/جهاز قديم", "smb1-off"})
	default:
		checks = append(checks, scanCheck{"SMBv1 (بروتوكول قديم خطير)", "unknown", "معرفتش أقرا حالته (ممكن محتاج مسؤول)", ""})
	}
	// RDP.
	switch kv["fDenyTSConnections"] {
	case "1":
		checks = append(checks, scanCheck{"RDP (سطح مكتب بعيد)", "ok", "مقفول", ""})
	case "0":
		checks = append(checks, scanCheck{"RDP (سطح مكتب بعيد)", "warn",
			"مفعّل — لو مش بتستخدمه اقفله، ولو بتستخدمه خليه بكلمة سر قوية وشبكة خاصة بس", "rdp-off"})
	default:
		checks = append(checks, scanCheck{"RDP (سطح مكتب بعيد)", "unknown", "معرفتش أقرا إعداده", ""})
	}
	// Listening ports (externally bound risky ones).
	var risky []string
	for _, p := range raw.Ports {
		name, isRisky := riskyPorts[p.Port]
		external := p.Address == "0.0.0.0" || p.Address == "::"
		if isRisky && external {
			risky = append(risky, fmt.Sprintf("%d (%s، %s)", p.Port, name, p.Process))
		}
	}
	sort.Strings(risky)
	if len(risky) > 0 {
		checks = append(checks, scanCheck{"منافذ استماع خطيرة", "warn",
			"مفتوحة على كل الواجهات: " + strings.Join(risky, "، ") + " — على شبكة البيت الخطر أقل، بس اقفل اللي مش محتاجه", ""})
	} else {
		checks = append(checks, scanCheck{"منافذ استماع خطيرة", "ok",
			fmt.Sprintf("مفيش منافذ خطيرة معروفة مفتوحة للخارج (%d منفذ استماع إجمالًا)", len(raw.Ports)), ""})
	}
	// Shares (non-default).
	var shares []string
	for _, s := range raw.Shares {
		if s != "C$" && s != "ADMIN$" && s != "IPC$" && !strings.HasSuffix(s, "$") {
			shares = append(shares, s)
		}
	}
	if len(shares) > 0 {
		checks = append(checks, scanCheck{"مجلدات مشاركة على الشبكة", "warn",
			"مشاركات غير افتراضية: " + strings.Join(shares, "، ") + " — اتأكد إنك قاصد مشاركتها", ""})
	} else {
		checks = append(checks, scanCheck{"مجلدات مشاركة على الشبكة", "ok", "مفيش مشاركات غير الافتراضية بتاعة ويندوز", ""})
	}
	// Autorun count.
	if n, err := strconv.Atoi(kv["RunKeyCount"]); err == nil {
		checks = append(checks, scanCheck{"برامج بدء التشغيل (Run)", "ok",
			fmt.Sprintf("%d برنامج بيشتغل مع الويندوز — التفاصيل المشبوهة في الفحص الاستكشافي فوق", n), ""})
	} else {
		checks = append(checks, scanCheck{"برامج بدء التشغيل (Run)", "unknown", "معرفتش أعدّها", ""})
	}
	return checks
}

func collectScanner() []scanCheck {
	if runtime.GOOS != "windows" {
		return []scanCheck{{"السكانر", "unknown", "فحص الأمان ده لويندوز بس", ""}}
	}
	script := `
$ErrorActionPreference='SilentlyContinue'
$s = Get-MpComputerStatus
"RealTimeProtectionEnabled=$($s.RealTimeProtectionEnabled)"
Get-NetFirewallProfile | ForEach-Object { "FW_$($_.Name)=$($_.Enabled)" }
"EnableLUA=$((Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System' -Name EnableLUA).EnableLUA)"
"SMB1State=$((Get-WindowsOptionalFeature -Online -FeatureName SMB1Protocol).State)"
"fDenyTSConnections=$((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Terminal Server' -Name fDenyTSConnections).fDenyTSConnections)"
$run = 0
foreach ($k in @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Run','HKLM:\Software\Microsoft\Windows\CurrentVersion\Run')) {
  $props = Get-ItemProperty $k
  if ($props) { $run += @($props.PSObject.Properties | Where-Object { $_.Name -notmatch '^PS' }).Count }
}
"RunKeyCount=$run"
Get-NetTCPConnection -State Listen | ForEach-Object {
  $p = Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue
  "PORT|$($_.LocalPort)|$($_.LocalAddress)|$($p.ProcessName)"
}
Get-SmbShare | ForEach-Object { "SHARE|$($_.Name)" }`
	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return []scanCheck{{"السكانر", "unknown", "جمع البيانات فشل: " + err.Error(), ""}}
	}
	return evaluateScanner(parseScannerOutput(string(out)))
}

// scannerFixScripts: safe, single-purpose fixes. Each runs elevated
// once and is verified by re-running the scanner afterwards.
var scannerFixScripts = map[string]string{
	"defender-realtime": "Set-MpPreference -DisableRealtimeMonitoring $false",
	"firewall-on":       "Set-NetFirewallProfile -Profile Domain,Private,Public -Enabled True",
	"uac-on":            "Set-ItemProperty -Path 'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System' -Name EnableLUA -Value 1",
	"smb1-off":          "Disable-WindowsOptionalFeature -Online -FeatureName SMB1Protocol -NoRestart",
	"rdp-off":           "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Terminal Server' -Name fDenyTSConnections -Value 1",
}

var scannerFixNotes = map[string]string{
	"defender-realtime": "حماية Defender الفورية اتفعّلت",
	"firewall-on":       "جدار الحماية اتفعّل على كل البروفايلات",
	"uac-on":            "UAC اتفعّل — بيشتغل كامل بعد إعادة تشغيل الجهاز",
	"smb1-off":          "SMBv1 اتقفل — ممكن يحتاج إعادة تشغيل عشان يكتمل",
	"rdp-off":           "RDP اتقفل",
}

func runScannerFix(fix string) error {
	script, ok := scannerFixScripts[fix]
	if !ok {
		return fmt.Errorf("إصلاح مش معروف: %s", fix)
	}
	st.logf("🛡 بنفّذ إصلاح «%s» (هيظهر طلب UAC)…", fix)
	if err := runElevatedPowerShell(script); err != nil {
		return err
	}
	st.logf("✓ %s — دوس «افحص الأمان» تاني عشان تتحقق بنفسك", scannerFixNotes[fix])
	return nil
}

// ---- HTTP endpoints ----

func registerProtectionEndpoints(mux *http.ServeMux) {
	mux.HandleFunc("/api/defender", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action string `json:"action"`
			Path   string `json:"path"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		switch req.Action {
		case "quick":
			go runDefenderScan("")
			writeJSON(w, map[string]any{"ok": true})
		case "custom":
			if strings.TrimSpace(req.Path) == "" {
				writeJSON(w, map[string]any{"ok": false, "error": "اكتب مسار المجلد أو الملف اللي عايز تفحصه"})
				return
			}
			go runDefenderScan(strings.TrimSpace(req.Path))
			writeJSON(w, map[string]any{"ok": true})
		default: // status
			defenderScanMu.Lock()
			running, result, scanState := defenderScanRunning, defenderScanResult, defenderScanState
			defenderScanMu.Unlock()
			writeJSON(w, map[string]any{
				"ok": true, "status": defenderStatusNow(),
				"scan_running": running, "scan_result": result, "scan_state": scanState,
			})
		}
	})
	mux.HandleFunc("/api/heuristic", func(w http.ResponseWriter, r *http.Request) {
		findings := heuristicSweep()
		writeJSON(w, map[string]any{
			"ok": true, "findings": findings,
			"note": "ده فحص استكشافي (heuristic) بيدوّر على علامات مشبوهة، مش حكم نهائي — اللي يقلقك افحصه بـDefender من الزرار اللي فوق",
		})
	})
	mux.HandleFunc("/api/blocklist", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			On bool `json:"on"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if err := setBlocklist(req.On); err != nil {
				st.logf("✗ قائمة الحجب: %v", err)
				st.mu.Lock()
				st.Result = "قائمة الحجب فشلت: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/leak-check", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]any{"ok": true, "checks": collectLeakChecks()})
	})
	mux.HandleFunc("/api/killswitch", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action string `json:"action"` // on | off | restore
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			settings := loadProtectionSettings()
			switch req.Action {
			case "on":
				settings.KillSwitchOn = true
				saveProtectionSettings(settings)
				st.logf("🛡 Kill switch مفعّل كإعداد: هيتطبق تلقائيًا أول ما Tor يشتغل ويتشال لما يقف")
				if torRunning() {
					if err := applyKillSwitch(torExePath()); err != nil {
						st.logf("✗ تطبيق Kill switch دلوقتي فشل: %v", err)
					}
				}
			case "off":
				settings.KillSwitchOn = false
				saveProtectionSettings(settings)
				st.logf("🛡 Kill switch اتقفل كإعداد")
				if killSwitchApplied() {
					if err := restoreKillSwitch(); err != nil {
						st.logf("✗ استرجاع الفايروول فشل: %v", err)
					}
				}
			case "restore":
				if err := restoreKillSwitch(); err != nil {
					st.logf("✗ الاسترجاع الطارئ للفايروول فشل: %v", err)
					st.mu.Lock()
					st.Result = "استرجاع الفايروول فشل: " + err.Error()
					st.mu.Unlock()
				} else {
					st.mu.Lock()
					st.Result = "🛡 الفايروول رجع لطبيعته"
					st.mu.Unlock()
				}
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/security-scan", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]any{"ok": true, "checks": collectScanner()})
	})
	mux.HandleFunc("/api/security-fix", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Fix string `json:"fix"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if err := runScannerFix(req.Fix); err != nil {
				st.logf("✗ إصلاح الأمان: %v", err)
				st.mu.Lock()
				st.Result = "إصلاح الأمان فشل: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
}
