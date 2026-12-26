package main

// v3.4.0 integrated sections: home dashboard, device, cleanup,
// startup, apps, study, tools. All console work goes through
// hiddenCommand; outputs land in the in-app log only.

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"image"
	"image/jpeg"
	"image/png"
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

func configDir() string {
	d, err := os.UserConfigDir()
	if err != nil {
		d = os.TempDir()
	}
	p := filepath.Join(d, "ONYX-IP-Changer")
	_ = os.MkdirAll(p, 0o700)
	return p
}

func readJSONFile(name string, v any) {
	b, err := os.ReadFile(filepath.Join(configDir(), name))
	if err == nil {
		_ = json.Unmarshal(b, v)
	}
}

func writeJSONFile(name string, v any) {
	b, _ := json.MarshalIndent(v, "", " ")
	_ = os.WriteFile(filepath.Join(configDir(), name), b, 0o600)
}

// envWithOverrides returns the process environment with the given
// variables set, dropping any inherited copies of the same keys (and
// any stale ONYX_PS_*/ONYX_ELEV_* values) so a value can never be
// shadowed or smuggled in from the parent environment.
func envWithOverrides(env map[string]string) []string {
	var out []string
	for _, kv := range os.Environ() {
		key := kv
		if i := strings.Index(kv, "="); i >= 0 {
			key = kv[:i]
		}
		if _, replaced := env[key]; replaced {
			continue
		}
		if strings.HasPrefix(key, "ONYX_PS_") || strings.HasPrefix(key, "ONYX_ELEV_") {
			continue
		}
		out = append(out, kv)
	}
	keys := make([]string, 0, len(env))
	for k := range env {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		out = append(out, k+"="+env[k])
	}
	return out
}

// psCommand builds a hidden PowerShell invocation. The script text is
// always a fixed literal from this codebase; every variable value
// travels in an ONYX_PS_* environment variable, never interpolated
// into the script (no fmt.Sprintf into PowerShell anywhere).
func psCommand(script string, env map[string]string) *exec.Cmd {
	cmd := hiddenCommand("powershell", "-NoProfile", "-NonInteractive",
		"-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-Command", script)
	if len(env) > 0 {
		cmd.Env = envWithOverrides(env)
	}
	return cmd
}

// psRunEnv runs a fixed PowerShell script hidden (Windows only) with
// values passed via environment variables, and returns stdout.
func psRunEnv(script string, env map[string]string) (string, error) {
	if runtime.GOOS != "windows" {
		return "", fmt.Errorf("متاح على ويندوز بس")
	}
	out, err := psCommand(script, env).CombinedOutput()
	if err != nil {
		msg := strings.TrimSpace(string(out))
		if len(msg) > 300 {
			msg = msg[:300]
		}
		return "", fmt.Errorf("%v %s", err, msg)
	}
	return strings.TrimSpace(string(out)), nil
}

// psRun runs a fixed PowerShell script (no values) hidden.
func psRun(script string) (string, error) { return psRunEnv(script, nil) }

func psJSON(script string, v any) error {
	out, err := psRun(script)
	if err != nil {
		return err
	}
	if out == "" {
		return fmt.Errorf("مفيش نتيجة")
	}
	return json.Unmarshal([]byte(out), v)
}

func decodeBody(r *http.Request, v any) {
	_ = json.NewDecoder(io.LimitReader(r.Body, 1<<20)).Decode(v)
}

// ---------- summaries cache for home cards ----------
var (
	sumMu      sync.Mutex
	summaries  = map[string]string{}
	lastDevice map[string]any
)

func setSummary(k, v string) {
	sumMu.Lock()
	summaries[k] = v
	sumMu.Unlock()
}

// ---------- device ----------
func deviceInfo() (map[string]any, error) {
	var raw map[string]any
	script := `$os=Get-CimInstance Win32_OperatingSystem
$cpu=(Get-CimInstance Win32_Processor|Measure-Object LoadPercentage -Average).Average
$disks=Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3"|ForEach-Object{@{drive=$_.DeviceID;total_gb=[math]::Round($_.Size/1GB,1);free_gb=[math]::Round($_.FreeSpace/1GB,1)}}
$bat=Get-CimInstance Win32_Battery|Select-Object -First 1
$temp=$null;try{$t=Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop|Select-Object -First 1;if($t){$temp=[math]::Round($t.CurrentTemperature/10-273.15,0)}}catch{}
$procs=Get-Process|Sort-Object CPU -Descending|Select-Object -First 8|ForEach-Object{@{name=$_.ProcessName;cpu_s=[math]::Round($_.CPU,0);ram_mb=[math]::Round($_.WorkingSet64/1MB,0)}}
@{cpu_pct=[math]::Round($cpu,0);ram_total_gb=[math]::Round($os.TotalVisibleMemorySize/1MB,1);ram_free_gb=[math]::Round($os.FreePhysicalMemory/1MB,1);disks=@($disks);battery_pct=if($bat){$bat.EstimatedChargeRemaining}else{$null};battery_charging=if($bat){$bat.BatteryStatus -eq 2}else{$null};temp_c=$temp;top_processes=@($procs)}|ConvertTo-Json -Depth 4 -Compress`
	if err := psJSON(script, &raw); err != nil {
		return nil, err
	}
	// freeze warning thresholds
	var warns []string
	if c, ok := raw["cpu_pct"].(float64); ok && c >= 90 {
		warns = append(warns, "المعالج مضغوط جدًا — الجهاز ممكن يجمّد")
	}
	if f, ok := raw["ram_free_gb"].(float64); ok && f < 0.8 {
		warns = append(warns, "الرام الفاضية قليلة جدًا — اقفل برامج تقيلة")
	}
	if t, ok := raw["temp_c"].(float64); ok && t >= 85 {
		warns = append(warns, "الحرارة عالية")
	}
	raw["warnings"] = warns
	sumMu.Lock()
	lastDevice = raw
	sumMu.Unlock()
	setSummary("device", fmt.Sprintf("معالج %v%% · رام فاضية %vGB", raw["cpu_pct"], raw["ram_free_gb"]))
	return raw, nil
}

// ---------- cleanup ----------
type cleanCat struct {
	ID    string `json:"id"`
	Name  string `json:"name"`
	Path  string `json:"path"`
	Bytes int64  `json:"bytes"`
	Files int    `json:"files"`
}

func dirSize(root string, capFiles int) (int64, int) {
	var total int64
	var n int
	_ = filepath.Walk(root, func(p string, info os.FileInfo, err error) error {
		if err != nil || info.IsDir() {
			return nil
		}
		total += info.Size()
		n++
		if n >= capFiles {
			return filepath.SkipAll
		}
		return nil
	})
	return total, n
}

// cleanupRootDefs is the single source of truth for cleanup roots.
// cleanupUndo validates manifest "from" paths against these roots
// (minus downloads, which is scan-only and never quarantined).
func cleanupRootDefs() []struct{ id, name, path string } {
	home, _ := os.UserHomeDir()
	local := os.Getenv("LOCALAPPDATA")
	return []struct{ id, name, path string }{
		{"temp", "ملفات مؤقتة (Temp)", os.TempDir()},
		{"wintemp", "مؤقتات ويندوز", filepath.Join(os.Getenv("SystemRoot"), "Temp")},
		{"inetcache", "كاش الإنترنت", filepath.Join(local, "Microsoft", "Windows", "INetCache")},
		{"thumbcache", "كاش الصور المصغرة", filepath.Join(local, "Microsoft", "Windows", "Explorer")},
		{"downloads", "التنزيلات (فحص بس — مش بتتمسح تلقائي)", filepath.Join(home, "Downloads")},
	}
}

func cleanupCats() []cleanCat {
	var out []cleanCat
	for _, d := range cleanupRootDefs() {
		if d.path == "" {
			continue
		}
		b, n := dirSize(d.path, 20000)
		out = append(out, cleanCat{d.id, d.name, d.path, b, n})
	}
	return out
}

type dupGroup struct {
	Size  int64    `json:"size"`
	Files []string `json:"files"`
}

func findDuplicates() []dupGroup {
	home, _ := os.UserHomeDir()
	root := filepath.Join(home, "Downloads")
	bySize := map[int64][]string{}
	_ = filepath.Walk(root, func(p string, info os.FileInfo, err error) error {
		if err == nil && !info.IsDir() && info.Size() > 1024 {
			bySize[info.Size()] = append(bySize[info.Size()], p)
		}
		return nil
	})
	byHash := map[string][]string{}
	sizes := map[string]int64{}
	for size, files := range bySize {
		if len(files) < 2 {
			continue
		}
		for _, f := range files {
			fh, err := os.Open(f)
			if err != nil {
				continue
			}
			h := sha256.New()
			_, _ = io.Copy(h, fh)
			fh.Close()
			k := hex.EncodeToString(h.Sum(nil))
			byHash[k] = append(byHash[k], f)
			sizes[k] = size
		}
	}
	var out []dupGroup
	for k, files := range byHash {
		if len(files) > 1 {
			out = append(out, dupGroup{sizes[k], files})
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Size > out[j].Size })
	if len(out) > 30 {
		out = out[:30]
	}
	return out
}

type quarantineItem struct {
	From string `json:"from"`
	To   string `json:"to"`
}

// quarantineManifest is one cleanup run's record. Every run gets its
// own manifest file; runs are never overwritten, so undoing the last
// run cannot lose the record of earlier ones.
type quarantineManifest struct {
	RunID     string           `json:"run_id"`
	CreatedAt string           `json:"created_at"`
	QDir      string           `json:"qdir"`
	Items     []quarantineItem `json:"items"`
}

// quarantineJournalEntry is one append-only line in
// quarantine-journal.jsonl (the index of all runs and undos).
type quarantineJournalEntry struct {
	RunID     string `json:"run_id"`
	Action    string `json:"action"` // delete | undo
	Manifest  string `json:"manifest,omitempty"`
	CreatedAt string `json:"created_at"`
	Count     int    `json:"count"`
	Remaining int    `json:"remaining,omitempty"`
}

// quarantineLastPointer is quarantine-last.json: a pointer to the most
// recent run's manifest, not the manifest itself.
type quarantineLastPointer struct {
	RunID    string `json:"run_id"`
	Manifest string `json:"manifest"`
}

func quarantineRoot() string { return filepath.Join(configDir(), "quarantine") }
func quarantineManifestDir() string {
	return filepath.Join(configDir(), "quarantine-manifests")
}
func quarantineJournalPath() string {
	return filepath.Join(configDir(), "quarantine-journal.jsonl")
}

var quarantineRunIDRe = regexp.MustCompile(`^[0-9]{8}-[0-9]{6}-[0-9]+-[0-9a-f]{8}$`)

// newQuarantineRun creates a unique quarantine directory for one run:
// timestamp + nanoseconds + random suffix, created with Mkdir (never
// MkdirAll on the run dir itself), retrying on collision so two runs
// in the same second can never share a folder.
func newQuarantineRun() (runID, qdir string, err error) {
	if err := os.MkdirAll(quarantineRoot(), 0o700); err != nil {
		return "", "", err
	}
	for attempt := 0; attempt < 20; attempt++ {
		var rnd [4]byte
		if _, err := rand.Read(rnd[:]); err != nil {
			return "", "", err
		}
		now := time.Now()
		runID = fmt.Sprintf("%s-%d-%s", now.Format("20060102-150405"),
			now.Nanosecond(), hex.EncodeToString(rnd[:]))
		qdir = filepath.Join(quarantineRoot(), runID)
		if err := os.Mkdir(qdir, 0o700); err == nil {
			return runID, qdir, nil
		} else if !os.IsExist(err) {
			return "", "", err
		}
	}
	return "", "", fmt.Errorf("معرفتش أعمل مجلد حجر فريد للتنضيف")
}

// uniqueDstPath returns dst, or dst with a -N suffix before the
// extension when something already sits there. It never returns a
// path that exists, so a move can never overwrite a quarantined item.
func uniqueDstPath(dst string) string {
	if _, err := os.Lstat(dst); err != nil {
		return dst
	}
	ext := filepath.Ext(dst)
	base := strings.TrimSuffix(dst, ext)
	for i := 1; ; i++ {
		cand := fmt.Sprintf("%s-%d%s", base, i, ext)
		if _, err := os.Lstat(cand); err != nil {
			return cand
		}
	}
}

// movePath renames src to dst (dst must not exist), falling back to
// copy+remove for regular files across volumes.
func movePath(src, dst string) error {
	if err := os.Rename(src, dst); err == nil {
		return nil
	}
	info, err := os.Lstat(src)
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() {
		return fmt.Errorf("معرفتش أنقل %s (مجلد على قرص تاني أو نوع خاص)", src)
	}
	in, err := os.Open(src)
	if err != nil {
		return err
	}
	out, err := os.OpenFile(dst, os.O_CREATE|os.O_EXCL|os.O_WRONLY, info.Mode().Perm())
	if err != nil {
		in.Close()
		return err
	}
	if _, err := io.Copy(out, in); err != nil {
		in.Close()
		out.Close()
		_ = os.Remove(dst)
		return err
	}
	in.Close()
	if err := out.Close(); err != nil {
		_ = os.Remove(dst)
		return err
	}
	return os.Remove(src)
}

func appendQuarantineJournal(e quarantineJournalEntry) error {
	f, err := os.OpenFile(quarantineJournalPath(),
		os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		return err
	}
	defer f.Close()
	b, _ := json.Marshal(e)
	if _, err := f.Write(append(b, '\n')); err != nil {
		return err
	}
	return f.Sync()
}

// writeJSONFileAtomic writes via a unique temp file + rename so a
// crash mid-write never leaves a torn pointer/manifest.
func writeJSONFileAtomic(path string, v any) error {
	b, err := json.MarshalIndent(v, "", " ")
	if err != nil {
		return err
	}
	tmp := fmt.Sprintf("%s.tmp-%d", path, time.Now().UnixNano())
	if err := os.WriteFile(tmp, b, 0o600); err != nil {
		return err
	}
	if err := os.Rename(tmp, path); err != nil {
		_ = os.Remove(tmp)
		return err
	}
	return nil
}

// saveQuarantineManifest persists one run: its own manifest file
// (O_EXCL — a run file is never overwritten), one appended journal
// line, and the last-run pointer. Prior runs stay fully recorded.
func saveQuarantineManifest(m quarantineManifest) error {
	if err := os.MkdirAll(quarantineManifestDir(), 0o700); err != nil {
		return err
	}
	manifestPath := filepath.Join(quarantineManifestDir(), m.RunID+".json")
	b, _ := json.MarshalIndent(m, "", " ")
	f, err := os.OpenFile(manifestPath, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0o600)
	if err != nil {
		return err
	}
	if _, err := f.Write(b); err != nil {
		f.Close()
		return err
	}
	if err := f.Close(); err != nil {
		return err
	}
	if err := appendQuarantineJournal(quarantineJournalEntry{
		RunID: m.RunID, Action: "delete", Manifest: manifestPath,
		CreatedAt: m.CreatedAt, Count: len(m.Items),
	}); err != nil {
		return err
	}
	return writeJSONFileAtomic(filepath.Join(configDir(), "quarantine-last.json"),
		quarantineLastPointer{RunID: m.RunID, Manifest: manifestPath})
}

// cleanupDelete moves category contents to a quarantine folder
// (undoable) instead of permanent delete.
func cleanupDelete(ids []string) (int64, int, error) {
	return cleanupDeleteFrom(cleanupCats(), ids)
}

func cleanupDeleteFrom(cats []cleanCat, ids []string) (int64, int, error) {
	want := map[string]bool{}
	for _, id := range ids {
		if id == "downloads" {
			continue // never auto-delete downloads
		}
		want[id] = true
	}
	if len(want) == 0 {
		return 0, 0, nil
	}
	runID, qdir, err := newQuarantineRun()
	if err != nil {
		return 0, 0, err
	}
	var manifest []quarantineItem
	var freed int64
	for _, c := range cats {
		if !want[c.ID] {
			continue
		}
		entries, err := os.ReadDir(c.Path)
		if err != nil {
			continue
		}
		catDir := filepath.Join(qdir, c.ID)
		if err := os.MkdirAll(catDir, 0o700); err != nil {
			continue
		}
		for _, e := range entries {
			src := filepath.Join(c.Path, e.Name())
			dst := uniqueDstPath(filepath.Join(catDir, e.Name()))
			b, _ := dirSize(src, 20000)
			if info, err := os.Stat(src); err == nil && !info.IsDir() {
				b = info.Size()
			}
			if err := movePath(src, dst); err == nil {
				manifest = append(manifest, quarantineItem{src, dst})
				freed += b
			}
		}
	}
	if len(manifest) == 0 {
		_ = os.Remove(qdir)
		st.logf("🧹 تنضيف: مفيش عناصر اتنقلت للحجر")
		return 0, 0, nil
	}
	m := quarantineManifest{
		RunID: runID, QDir: qdir, Items: manifest,
		CreatedAt: time.Now().Format("2006-01-02 15:04:05"),
	}
	if err := saveQuarantineManifest(m); err != nil {
		// Items are already quarantined; without a manifest they
		// cannot be undone, so this must be loud, not silent.
		st.logf("✗ تنضيف: اتنقل %d عنصر لـ%s بس حفظ سجل الاسترجاع فشل: %v — العناصر موجودة في مجلد الحجر ده يدويًا", len(manifest), qdir, err)
		return freed, len(manifest), fmt.Errorf("حفظ سجل الحجر فشل: %w", err)
	}
	st.logf("🧹 تنضيف: اتنقل %d عنصر (%.1f MB) لحجر قابل للاسترجاع (تشغيلة %s)", len(manifest), float64(freed)/1048576, runID)
	return freed, len(manifest), nil
}

// pathInside reports whether p is strictly inside root (both cleaned
// to absolute form first). Case-insensitive on Windows.
func pathInside(root, p string) bool {
	rootAbs, err1 := filepath.Abs(root)
	pAbs, err2 := filepath.Abs(p)
	if err1 != nil || err2 != nil {
		return false
	}
	if runtime.GOOS == "windows" {
		rootAbs = strings.ToLower(rootAbs)
		pAbs = strings.ToLower(pAbs)
	}
	rel, err := filepath.Rel(rootAbs, pAbs)
	if err != nil {
		return false
	}
	return rel != "." && rel != ".." && !strings.HasPrefix(rel, ".."+string(filepath.Separator))
}

// validateQuarantineItem checks one manifest entry before undo moves
// anything: the quarantined copy must live inside the quarantine tree
// (or be a legacy pre-journal file directly in configDir), and the
// restore target must live inside a known cleanup root. A tampered
// manifest therefore cannot move arbitrary files to arbitrary places.
func validateQuarantineItem(m quarantineItem) error {
	if m.From == "" || m.To == "" {
		return fmt.Errorf("عنصر حجر ناقص المسارات")
	}
	if filepath.Clean(m.From) == filepath.Clean(m.To) {
		return fmt.Errorf("مسار الاسترجاع هو نفسه مسار الحجر: %s", m.From)
	}
	legacy := filepath.Dir(filepath.Clean(m.To)) == filepath.Clean(configDir()) &&
		strings.HasPrefix(filepath.Base(m.To), "quarantine")
	if !legacy && !pathInside(quarantineRoot(), m.To) {
		return fmt.Errorf("مسار الحجر بره مجلد الحجر: %s", m.To)
	}
	for _, d := range cleanupRootDefs() {
		if d.id == "downloads" || d.path == "" {
			continue
		}
		if pathInside(d.path, m.From) {
			return nil
		}
	}
	return fmt.Errorf("مسار الاسترجاع بره جذور التنضيف المعروفة: %s", m.From)
}

// loadQuarantineManifest resolves the last-run pointer (or, failing
// that, the newest journal delete entry, or a legacy bare-array
// quarantine-last.json) to a manifest plus the file it came from.
// The manifest path itself must sit inside the manifests dir.
func loadQuarantineManifest() (quarantineManifest, string, error) {
	lastPath := filepath.Join(configDir(), "quarantine-last.json")
	if b, err := os.ReadFile(lastPath); err == nil {
		var ptr quarantineLastPointer
		if json.Unmarshal(b, &ptr) == nil && ptr.Manifest != "" {
			if !pathInside(quarantineManifestDir(), ptr.Manifest) ||
				!quarantineRunIDRe.MatchString(strings.TrimSuffix(filepath.Base(ptr.Manifest), ".json")) {
				return quarantineManifest{}, "", fmt.Errorf("مؤشر آخر تشغيلة حجر بيشاور بره مجلد السجلات: %s", ptr.Manifest)
			}
			mb, err := os.ReadFile(ptr.Manifest)
			if err != nil {
				return quarantineManifest{}, "", fmt.Errorf("سجل آخر تشغيلة حجر مش موجود: %w", err)
			}
			var m quarantineManifest
			if err := json.Unmarshal(mb, &m); err != nil {
				return quarantineManifest{}, "", fmt.Errorf("سجل الحجر تالف: %w", err)
			}
			return m, ptr.Manifest, nil
		}
		// Legacy format: quarantine-last.json was the bare item array.
		var items []quarantineItem
		if json.Unmarshal(b, &items) == nil && len(items) > 0 {
			return quarantineManifest{RunID: "legacy", Items: items}, lastPath, nil
		}
	}
	// Fall back to the newest delete entry in the journal index.
	if b, err := os.ReadFile(quarantineJournalPath()); err == nil {
		lines := strings.Split(strings.TrimSpace(string(b)), "\n")
		for i := len(lines) - 1; i >= 0; i-- {
			var e quarantineJournalEntry
			if json.Unmarshal([]byte(lines[i]), &e) != nil || e.Action != "delete" || e.Manifest == "" {
				continue
			}
			if !pathInside(quarantineManifestDir(), e.Manifest) {
				continue
			}
			mb, err := os.ReadFile(e.Manifest)
			if err != nil {
				continue
			}
			var m quarantineManifest
			if json.Unmarshal(mb, &m) == nil && len(m.Items) > 0 {
				return m, e.Manifest, nil
			}
		}
	}
	return quarantineManifest{}, "", fmt.Errorf("مفيش تشغيلة تنضيف مسجلة للاسترجاع")
}

// cleanupUndo restores the most recent quarantine run. It never
// overwrites an existing file at the original path: the restored
// copy lands beside it as <name>.onyx-restored-N and that is
// reported. Only restored items leave the manifest; skipped/failed
// items stay recorded for a later retry.
func cleanupUndo() (int, error) {
	m, manifestPath, err := loadQuarantineManifest()
	if err != nil {
		st.logf("↩ استرجاع التنضيف: %v", err)
		return 0, err
	}
	var remaining []quarantineItem
	var problems []string
	restored, renamed := 0, 0
	for _, item := range m.Items {
		if err := validateQuarantineItem(item); err != nil {
			problems = append(problems, err.Error())
			remaining = append(remaining, item)
			continue
		}
		info, err := os.Lstat(item.To)
		if err != nil {
			problems = append(problems, "النسخة المحجورة مش موجودة: "+item.To)
			remaining = append(remaining, item)
			continue
		}
		if info.Mode()&os.ModeSymlink != 0 {
			problems = append(problems, "النسخة المحجورة رابط رمزي — ما لمستوش: "+item.To)
			remaining = append(remaining, item)
			continue
		}
		dst := item.From
		if _, err := os.Lstat(dst); err == nil {
			// Something new sits at the original path. Never
			// overwrite it: restore beside it with a suffix.
			dst = item.From + ".onyx-restored"
			for i := 1; ; i++ {
				if _, err := os.Lstat(dst); err != nil {
					break
				}
				dst = fmt.Sprintf("%s.onyx-restored-%d", item.From, i)
			}
			renamed++
			st.logf("↩ «%s» موجود أصلًا — هرجّع النسخة المحجورة جنبه باسم «%s» من غير ما أكتب فوقه", item.From, dst)
		}
		if err := os.MkdirAll(filepath.Dir(dst), 0o700); err != nil {
			problems = append(problems, err.Error())
			remaining = append(remaining, item)
			continue
		}
		if err := movePath(item.To, dst); err != nil {
			problems = append(problems, fmt.Sprintf("استرجاع %s فشل: %v", item.From, err))
			remaining = append(remaining, item)
			continue
		}
		restored++
	}
	// Persist only what is still quarantined. The manifest file is
	// deleted only when every item was restored.
	if len(remaining) == 0 {
		_ = os.Remove(manifestPath)
		if m.RunID != "legacy" {
			_ = os.Remove(filepath.Join(configDir(), "quarantine-last.json"))
		}
	} else if m.RunID == "legacy" {
		_ = writeJSONFileAtomic(manifestPath, remaining)
	} else {
		m.Items = remaining
		_ = writeJSONFileAtomic(manifestPath, m)
	}
	_ = appendQuarantineJournal(quarantineJournalEntry{
		RunID: m.RunID, Action: "undo", Manifest: manifestPath,
		CreatedAt: time.Now().Format("2006-01-02 15:04:05"),
		Count:     restored, Remaining: len(remaining),
	})
	st.logf("↩ استرجاع التنضيف: رجع %d عنصر (%d منهم باسم .onyx-restored عشان الأصل موجود)، ولسه %d في الحجر", restored, renamed, len(remaining))
	if len(problems) > 0 {
		return restored, fmt.Errorf("استرجاع جزئي: %s", strings.Join(problems, "؛ "))
	}
	return restored, nil
}

// ---------- startup ----------
func startupList() (any, error) {
	var raw any
	script := `$items=@()
foreach($h in @(@{p='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run';s='user'},@{p='HKLM:\Software\Microsoft\Windows\CurrentVersion\Run';s='machine'})){
 if(Test-Path $h.p){(Get-Item $h.p).Property|ForEach-Object{$items+=@{name=$_;command=[string](Get-ItemPropertyValue $h.p $_);scope=$h.s;enabled=$true}}}}
$bk='HKCU:\Software\ONYX-IP-Changer\StartupBackup'
if(Test-Path $bk){(Get-Item $bk).Property|ForEach-Object{$items+=@{name=$_;command=[string](Get-ItemPropertyValue $bk $_);scope='user';enabled=$false}}}
@{items=@($items)}|ConvertTo-Json -Depth 3 -Compress`
	err := psJSON(script, &raw)
	if err == nil {
		if m, ok := raw.(map[string]any); ok {
			if items, ok := m["items"].([]any); ok {
				setSummary("startup", fmt.Sprintf("%d برنامج بدء تشغيل", len(items)))
			}
		}
	}
	return raw, err
}

func startupToggle(name string, enable bool) error {
	// The entry name travels in an environment variable; the script
	// text is a fixed literal either way.
	var script string
	if enable {
		script = `$bk='HKCU:\Software\ONYX-IP-Changer\StartupBackup';$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$v=Get-ItemPropertyValue $bk $env:ONYX_PS_NAME;Set-ItemProperty $run -Name $env:ONYX_PS_NAME -Value $v;Remove-ItemProperty $bk -Name $env:ONYX_PS_NAME`
	} else {
		script = `$bk='HKCU:\Software\ONYX-IP-Changer\StartupBackup';$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if(-not(Test-Path $bk)){New-Item $bk -Force|Out-Null}
$v=Get-ItemPropertyValue $run $env:ONYX_PS_NAME;Set-ItemProperty $bk -Name $env:ONYX_PS_NAME -Value $v;Remove-ItemProperty $run -Name $env:ONYX_PS_NAME`
	}
	_, err := psRunEnv(script, map[string]string{"ONYX_PS_NAME": name})
	if err == nil {
		st.logf("بدء التشغيل: %s %s", name, map[bool]string{true: "اتفعّل", false: "اتعطّل (محفوظ للاسترجاع)"}[enable])
	}
	return err
}

// ---------- apps ----------
// appsList lists installed programs. Each entry carries an opaque id
// ("<hive>:<registry subkey>") and deliberately NOT the uninstall
// string: the UI sends only the id back, and the server re-reads the
// uninstall command from the registry itself at uninstall time.
func appsList() (any, error) {
	var raw any
	script := `$apps=@()
foreach($h in @(@{id='HKLM64';p='HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'},@{id='HKLM32';p='HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'},@{id='HKCU';p='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'})){
 if(Test-Path $h.p){Get-ChildItem $h.p -ErrorAction SilentlyContinue|ForEach-Object{$v=Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue;if($v.DisplayName){$sz=0;if($v.EstimatedSize){$sz=[math]::Round($v.EstimatedSize/1024,0)};$apps+=@{id=($h.id+':'+$_.PSChildName);name=$v.DisplayName;version=[string]$v.DisplayVersion;publisher=[string]$v.Publisher;size_mb=$sz;location=[string]$v.InstallLocation}}}}}
@{apps=@($apps|Sort-Object name)}|ConvertTo-Json -Depth 3 -Compress`
	err := psJSON(script, &raw)
	if err == nil {
		if m, ok := raw.(map[string]any); ok {
			if a, ok := m["apps"].([]any); ok {
				setSummary("apps", fmt.Sprintf("%d برنامج متثبت", len(a)))
			}
		}
	}
	return raw, err
}

// parseAppID validates an uninstall id from the request: an allowlisted
// hive tag plus a single registry subkey name (no path separators, no
// control characters). Anything else is rejected before it can reach
// the registry or a process.
func parseAppID(id string) (hive, key string, err error) {
	parts := strings.SplitN(id, ":", 2)
	if len(parts) != 2 {
		return "", "", fmt.Errorf("معرّف برنامج مش صالح")
	}
	switch parts[0] {
	case "HKLM64", "HKLM32", "HKCU":
	default:
		return "", "", fmt.Errorf("معرّف برنامج مش صالح")
	}
	key = parts[1]
	if key == "" || len(key) > 255 ||
		strings.ContainsAny(key, "\\/\x00\r\n") {
		return "", "", fmt.Errorf("معرّف برنامج مش صالح")
	}
	for _, r := range key {
		if r < 0x20 || r == 0x7f {
			return "", "", fmt.Errorf("معرّف برنامج مش صالح")
		}
	}
	return parts[0], key, nil
}

// appUninstallByID re-reads the program's UninstallString from the
// registry (the request carries only the id), parses and validates it,
// then launches the official uninstaller directly — never through
// cmd /c and never with request-supplied text.
func appUninstallByID(id string) error {
	hive, key, err := parseAppID(id)
	if err != nil {
		return err
	}
	if runtime.GOOS != "windows" {
		return fmt.Errorf("متاح على ويندوز بس")
	}
	script := `$base=switch($env:ONYX_PS_HIVE){
 'HKLM64'{'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'}
 'HKLM32'{'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall'}
 'HKCU'{'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'}
 default{throw 'bad hive'}}
$v=Get-ItemProperty -LiteralPath ($base+'\'+$env:ONYX_PS_KEY) -ErrorAction Stop
@{name=[string]$v.DisplayName;uninstall=[string]$v.UninstallString}|ConvertTo-Json -Compress`
	out, err := psRunEnv(script, map[string]string{
		"ONYX_PS_HIVE": hive, "ONYX_PS_KEY": key,
	})
	if err != nil {
		return fmt.Errorf("البرنامج مش موجود في السجل (ممكن اتشال أصلًا): %v", err)
	}
	var rec struct {
		Name      string `json:"name"`
		Uninstall string `json:"uninstall"`
	}
	if err := json.Unmarshal([]byte(out), &rec); err != nil || strings.TrimSpace(rec.Uninstall) == "" {
		return fmt.Errorf("مفيش أمر إلغاء تثبيت رسمي للبرنامج ده")
	}
	exe, args, err := parseUninstallCommand(rec.Uninstall)
	if err != nil {
		return err
	}
	if _, err := os.Stat(exe); err != nil {
		return fmt.Errorf("ملف إلغاء التثبيت مش موجود على الجهاز: %s", exe)
	}
	// Official uninstaller, hidden console; its own GUI may appear
	// (that is the program's uninstaller, by design).
	cmd := hiddenCommand(exe, args...)
	if err := cmd.Start(); err != nil {
		return err
	}
	_ = cmd.Process.Release()
	st.logf("🗑 بدأ إلغاء التثبيت الرسمي لـ%s — تابع نافذة البرنامج نفسه لو ظهرت", rec.Name)
	return nil
}

// shellInterpreters may never be an uninstaller executable: launching
// one would be a shell by another name.
var shellInterpreters = map[string]bool{
	"cmd.exe": true, "powershell.exe": true, "pwsh.exe": true,
	"wscript.exe": true, "cscript.exe": true, "mshta.exe": true,
	"regsvr32.exe": true, "conhost.exe": true,
}

// expandWindowsEnv expands %VAR% references using the process env.
func expandWindowsEnv(s string) string {
	return regexp.MustCompile(`%([^%]+)%`).ReplaceAllStringFunc(s, func(m string) string {
		name := m[1 : len(m)-1]
		if v, ok := os.LookupEnv(name); ok {
			return v
		}
		return m
	})
}

// splitWindowsArgs tokenises a Windows command-line tail following
// CommandLineToArgvW quoting rules.
func splitWindowsArgs(s string) ([]string, error) {
	var args []string
	var cur strings.Builder
	inQuotes := false
	has := false
	for i := 0; i < len(s); i++ {
		c := s[i]
		switch {
		case c == '\\':
			n := 0
			for i < len(s) && s[i] == '\\' {
				n++
				i++
			}
			if i < len(s) && s[i] == '"' {
				cur.WriteString(strings.Repeat("\\", n/2))
				if n%2 == 1 {
					cur.WriteByte('"')
				} else {
					inQuotes = !inQuotes
				}
				has = true
			} else {
				cur.WriteString(strings.Repeat("\\", n))
				i--
				has = true
			}
		case c == '"':
			inQuotes = !inQuotes
			has = true
		case (c == ' ' || c == '\t') && !inQuotes:
			if has {
				args = append(args, cur.String())
				cur.Reset()
				has = false
			}
		default:
			cur.WriteByte(c)
			has = true
		}
	}
	if inQuotes {
		return nil, fmt.Errorf("علامات تنصيص مش مقفولة في أمر إلغاء التثبيت")
	}
	if has {
		args = append(args, cur.String())
	}
	return args, nil
}

// parseUninstallCommand parses a registry UninstallString into an
// executable + argument list that can be launched directly, with no
// shell involved. Shell metacharacters, relative/bare executables
// (PATH hijack), UNC paths and shell interpreters are all rejected;
// the user can still uninstall such a program from Windows Settings.
func parseUninstallCommand(s string) (string, []string, error) {
	s = strings.TrimSpace(expandWindowsEnv(s))
	if s == "" {
		return "", nil, fmt.Errorf("مفيش أمر إلغاء تثبيت رسمي للبرنامج ده")
	}
	if strings.ContainsAny(s, "&|;<>^`$\r\n\x00") {
		return "", nil, fmt.Errorf("أمر إلغاء التثبيت فيه رموز شل مش آمنة — شيل البرنامج من إعدادات ويندوز يدويًا")
	}
	var exe, rest string
	if s[0] == '"' {
		end := strings.Index(s[1:], "\"")
		if end < 0 {
			return "", nil, fmt.Errorf("أمر إلغاء التثبيت مش مقروء (تنصيص مفتوح)")
		}
		exe, rest = s[1:1+end], strings.TrimSpace(s[1+end+1:])
	} else {
		// Unquoted: the executable runs up to the first .exe/.msi
		// that ends at a space or end-of-string, so unquoted paths
		// with spaces (C:\Program Files\...) still parse whole.
		lower := strings.ToLower(s)
		best := -1
		for _, ext := range []string{".exe", ".msi"} {
			for from := 0; ; {
				i := strings.Index(lower[from:], ext)
				if i < 0 {
					break
				}
				i += from
				after := i + len(ext)
				if after == len(s) || s[after] == ' ' || s[after] == '\t' {
					if best < 0 || after < best {
						best = after
					}
					break
				}
				from = i + 1
			}
		}
		if best < 0 {
			return "", nil, fmt.Errorf("أمر إلغاء التثبيت مش بيشاور على ملف تنفيذي واضح — شيله من إعدادات ويندوز يدويًا")
		}
		exe, rest = s[:best], strings.TrimSpace(s[best:])
	}
	args, err := splitWindowsArgs(rest)
	if err != nil {
		return "", nil, err
	}
	for _, a := range args {
		if strings.ContainsAny(a, "&|;<>^`$\r\n\x00") {
			return "", nil, fmt.Errorf("وسائط إلغاء التثبيت فيها رموز شل مش آمنة")
		}
	}
	base := exe
	if i := strings.LastIndexAny(base, "\\/"); i >= 0 {
		base = base[i+1:]
	}
	base = strings.ToLower(base)
	if shellInterpreters[base] {
		return "", nil, fmt.Errorf("أمر إلغاء التثبيت بيعدي على شل (%s) — رفضته، شيل البرنامج من إعدادات ويندوز يدويًا", base)
	}
	// Bare names resolve only for the two system uninstall hosts,
	// pinned to System32 — never via PATH.
	if !strings.ContainsAny(exe, "\\/") {
		switch base {
		case "msiexec.exe", "rundll32.exe":
			exe = filepath.Join(os.Getenv("SystemRoot"), "System32", base)
		default:
			return "", nil, fmt.Errorf("أمر إلغاء التثبيت من غير مسار كامل — رفضته للأمان")
		}
	} else {
		// Absolute local path only: drive-letter rooted, no UNC.
		if len(exe) < 3 || exe[1] != ':' || (exe[2] != '\\' && exe[2] != '/') ||
			!((exe[0] >= 'A' && exe[0] <= 'Z') || (exe[0] >= 'a' && exe[0] <= 'z')) {
			return "", nil, fmt.Errorf("مسار إلغاء التثبيت مش مسار محلي مطلق — رفضته للأمان")
		}
	}
	if strings.HasSuffix(strings.ToLower(exe), ".msi") {
		// A bare .msi uninstall string: hand it to msiexec /x.
		msi := filepath.Join(os.Getenv("SystemRoot"), "System32", "msiexec.exe")
		return msi, append([]string{"/x", exe}, args...), nil
	}
	if !strings.HasSuffix(strings.ToLower(exe), ".exe") {
		return "", nil, fmt.Errorf("أمر إلغاء التثبيت مش ملف .exe/.msi — رفضته")
	}
	return exe, args, nil
}

func appLeftovers(name string) []string {
	var hits []string
	roots := []string{os.Getenv("ProgramFiles"), os.Getenv("ProgramFiles(x86)"),
		filepath.Join(os.Getenv("LOCALAPPDATA")), os.Getenv("APPDATA")}
	key := strings.ToLower(strings.Fields(name)[0])
	for _, root := range roots {
		if root == "" {
			continue
		}
		entries, err := os.ReadDir(root)
		if err != nil {
			continue
		}
		for _, e := range entries {
			if e.IsDir() && strings.Contains(strings.ToLower(e.Name()), key) {
				hits = append(hits, filepath.Join(root, e.Name()))
			}
		}
	}
	return hits
}

// ---------- study ----------
type studyState struct {
	mu        sync.Mutex
	On        bool        `json:"on"`
	PartMin   int         `json:"part_min"`
	Part      int         `json:"part"`
	EndsAt    time.Time   `json:"ends_at"`
	prevToast *int        `json:"-"`
	timer     *time.Timer `json:"-"`
}

var study = &studyState{}

func studyStart(partMin int) error {
	if partMin <= 0 {
		partMin = 25
	}
	study.mu.Lock()
	defer study.mu.Unlock()
	if study.On {
		return fmt.Errorf("وضع المذاكرة شغال أصلًا")
	}
	// quiet notifications (snapshot first)
	if runtime.GOOS == "windows" {
		out, _ := psRun(`try{(Get-ItemPropertyValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' 'NOC_GLOBAL_SETTING_TOASTS_ENABLED' -ErrorAction Stop)}catch{1}`)
		v := 1
		fmt.Sscan(out, &v)
		study.prevToast = &v
		_, _ = psRun(`Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -Name 'NOC_GLOBAL_SETTING_TOASTS_ENABLED' -Value 0 -Type DWord`)
	}
	study.On = true
	study.PartMin = partMin
	study.Part = 1
	study.EndsAt = time.Now().Add(time.Duration(partMin) * time.Minute)
	study.timer = time.AfterFunc(time.Duration(partMin)*time.Minute, func() {
		st.logf("📚 خلص الجزء %d — خد استراحة، ودوس «الجزء اللي بعده» لما ترجع", study.Part)
	})
	setSummary("study", fmt.Sprintf("شغال — جزء %d (%d دقيقة)", study.Part, partMin))
	st.logf("📚 وضع المذاكرة بدأ: جزء %d دقيقة، الإشعارات ساكتة", partMin)
	return nil
}

func studyNext() {
	study.mu.Lock()
	defer study.mu.Unlock()
	if !study.On {
		return
	}
	study.Part++
	study.EndsAt = time.Now().Add(time.Duration(study.PartMin) * time.Minute)
	if study.timer != nil {
		study.timer.Stop()
	}
	part := study.Part
	study.timer = time.AfterFunc(time.Duration(study.PartMin)*time.Minute, func() {
		st.logf("📚 خلص الجزء %d — خد استراحة", part)
	})
	setSummary("study", fmt.Sprintf("شغال — جزء %d", study.Part))
	st.logf("📚 بدأ الجزء %d", study.Part)
}

func studyStop() {
	study.mu.Lock()
	defer study.mu.Unlock()
	if study.timer != nil {
		study.timer.Stop()
	}
	if runtime.GOOS == "windows" && study.prevToast != nil {
		_, _ = psRunEnv(`Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -Name 'NOC_GLOBAL_SETTING_TOASTS_ENABLED' -Value ([int]$env:ONYX_PS_TOAST) -Type DWord`,
			map[string]string{"ONYX_PS_TOAST": strconv.Itoa(*study.prevToast)})
	}
	study.On = false
	setSummary("study", "مقفول")
	st.logf("📚 وضع المذاكرة وقف والإشعارات رجعت زي ما كانت")
}

// ---------- tools ----------
func toolScreenshot() (string, error) {
	if runtime.GOOS != "windows" {
		return "", fmt.Errorf("متاح على ويندوز بس")
	}
	home, _ := os.UserHomeDir()
	dir := filepath.Join(home, "Pictures", "ONYX")
	_ = os.MkdirAll(dir, 0o700)
	path := filepath.Join(dir, "shot-"+time.Now().Format("20060102-150405")+".png")
	script := `Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b=[System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height
$g=[System.Drawing.Graphics]::FromImage($bmp);$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
$bmp.Save($env:ONYX_PS_PATH);$g.Dispose();$bmp.Dispose()`
	if _, err := psRunEnv(script, map[string]string{"ONYX_PS_PATH": path}); err != nil {
		return "", err
	}
	st.logf("📸 لقطة شاشة اتحفظت: %s", path)
	return path, nil
}

type noteTask struct {
	ID   int64  `json:"id"`
	Text string `json:"text"`
	Done bool   `json:"done"`
	Kind string `json:"kind"` // note | task
}

func loadNotes() []noteTask {
	var n []noteTask
	readJSONFile("notes.json", &n)
	return n
}

func clipboardHistoryAdd(text string) []string {
	var h []string
	readJSONFile("clipboard.json", &h)
	if text != "" && (len(h) == 0 || h[0] != text) {
		h = append([]string{text}, h...)
		if len(h) > 30 {
			h = h[:30]
		}
		writeJSONFile("clipboard.json", h)
	}
	return h
}

func convertImage(src, format string) (string, error) {
	f, err := os.Open(src)
	if err != nil {
		return "", err
	}
	defer f.Close()
	img, _, err := image.Decode(f)
	if err != nil {
		return "", fmt.Errorf("مش صورة مدعومة (PNG/JPG): %v", err)
	}
	ext := ".png"
	if format == "jpg" {
		ext = ".jpg"
	}
	dst := strings.TrimSuffix(src, filepath.Ext(src)) + "-onyx" + ext
	out, err := os.Create(dst)
	if err != nil {
		return "", err
	}
	defer out.Close()
	if format == "jpg" {
		err = jpeg.Encode(out, img, &jpeg.Options{Quality: 90})
	} else {
		err = png.Encode(out, img)
	}
	if err != nil {
		return "", err
	}
	st.logf("🖼 اتحوّلت الصورة: %s", dst)
	return dst, nil
}

// ---------- endpoints ----------
func registerSectionEndpoints(mux *http.ServeMux) {
	mux.HandleFunc("/api/home", func(w http.ResponseWriter, r *http.Request) {
		sumMu.Lock()
		sums := map[string]string{}
		for k, v := range summaries {
			sums[k] = v
		}
		dev := lastDevice
		sumMu.Unlock()
		study.mu.Lock()
		studyOn, part := study.On, study.Part
		study.mu.Unlock()
		writeJSON(w, map[string]any{"ok": true, "summaries": sums, "device": dev,
			"study_on": studyOn, "study_part": part, "version": version})
	})
	mux.HandleFunc("/api/device", func(w http.ResponseWriter, r *http.Request) {
		d, err := deviceInfo()
		if err != nil {
			writeJSON(w, map[string]any{"ok": false, "error": err.Error()})
			return
		}
		writeJSON(w, map[string]any{"ok": true, "device": d})
	})
	mux.HandleFunc("/api/cleanup", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Action string   `json:"action"`
			IDs    []string `json:"ids"`
		}
		decodeBody(r, &body)
		switch body.Action {
		case "delete":
			var freed int64
			var n int
			err := runOp("cleanup", "تنضيف", 3*time.Minute, func() error {
				var e error
				freed, n, e = cleanupDelete(body.IDs)
				return e
			})
			writeJSON(w, map[string]any{"ok": err == nil, "freed_bytes": freed, "count": n})
		case "undo":
			n, err := cleanupUndo()
			writeJSON(w, map[string]any{"ok": err == nil, "restored": n, "error": errStr(err)})
		default: // scan
			cats := cleanupCats()
			var total int64
			for _, c := range cats {
				if c.ID != "downloads" {
					total += c.Bytes
				}
			}
			setSummary("cleanup", fmt.Sprintf("%.0f MB قابلة للتنضيف", float64(total)/1048576))
			writeJSON(w, map[string]any{"ok": true, "categories": cats, "duplicates": findDuplicates()})
		}
	})
	mux.HandleFunc("/api/startup", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Action string `json:"action"`
			Name   string `json:"name"`
		}
		decodeBody(r, &body)
		if body.Action == "enable" || body.Action == "disable" {
			err := runOp("startup", "بدء التشغيل "+body.Name, 30*time.Second, func() error { return startupToggle(body.Name, body.Action == "enable") })
			writeJSON(w, map[string]any{"ok": err == nil, "error": errStr(err)})
			return
		}
		raw, err := startupList()
		writeJSON(w, map[string]any{"ok": err == nil, "error": errStr(err), "data": raw})
	})
	mux.HandleFunc("/api/apps", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Action string `json:"action"`
			Name   string `json:"name"`
			ID     string `json:"id"`
		}
		decodeBody(r, &body)
		switch body.Action {
		case "uninstall":
			// Only the program id is accepted; the uninstall
			// command is re-read from the registry server-side.
			err := runOp("apps", "إلغاء تثبيت "+body.Name, 30*time.Second, func() error { return appUninstallByID(body.ID) })
			writeJSON(w, map[string]any{"ok": err == nil, "error": errStr(err)})
		case "leftovers":
			writeJSON(w, map[string]any{"ok": true, "leftovers": appLeftovers(body.Name)})
		default:
			raw, err := appsList()
			writeJSON(w, map[string]any{"ok": err == nil, "error": errStr(err), "data": raw})
		}
	})
	mux.HandleFunc("/api/study", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Action  string `json:"action"`
			PartMin int    `json:"part_min"`
		}
		decodeBody(r, &body)
		var actErr error
		switch body.Action {
		case "start":
			actErr = studyStart(body.PartMin)
		case "next":
			studyNext()
		case "stop":
			studyStop()
		}
		study.mu.Lock()
		defer study.mu.Unlock()
		remain := 0
		if study.On {
			remain = int(time.Until(study.EndsAt).Seconds())
			if remain < 0 {
				remain = 0
			}
		}
		writeJSON(w, map[string]any{"ok": actErr == nil, "error": errStr(actErr), "on": study.On, "part": study.Part,
			"part_min": study.PartMin, "remain_sec": remain})
	})
	mux.HandleFunc("/api/tools", func(w http.ResponseWriter, r *http.Request) {
		var body struct {
			Action string `json:"action"`
			Text   string `json:"text"`
			Kind   string `json:"kind"`
			ID     int64  `json:"id"`
			Path   string `json:"path"`
			Format string `json:"format"`
		}
		decodeBody(r, &body)
		switch body.Action {
		case "screenshot":
			p, err := toolScreenshot()
			writeJSON(w, map[string]any{"ok": err == nil, "path": p, "error": errStr(err)})
		case "clipboard":
			text, err := psRun(`Get-Clipboard -Raw`)
			h := clipboardHistoryAdd(strings.TrimSpace(text))
			writeJSON(w, map[string]any{"ok": err == nil, "history": h, "error": errStr(err)})
		case "clipboard-set":
			_, err := psRunEnv(`Set-Clipboard -Value $env:ONYX_PS_TEXT`,
				map[string]string{"ONYX_PS_TEXT": body.Text})
			writeJSON(w, map[string]any{"ok": err == nil, "error": errStr(err)})
		case "notes":
			writeJSON(w, map[string]any{"ok": true, "notes": loadNotes()})
		case "note-add":
			n := loadNotes()
			kind := body.Kind
			if kind != "task" {
				kind = "note"
			}
			n = append([]noteTask{{ID: time.Now().UnixNano(), Text: body.Text, Kind: kind}}, n...)
			writeJSONFile("notes.json", n)
			writeJSON(w, map[string]any{"ok": true, "notes": n})
		case "note-toggle":
			n := loadNotes()
			for i := range n {
				if n[i].ID == body.ID {
					n[i].Done = !n[i].Done
				}
			}
			writeJSONFile("notes.json", n)
			writeJSON(w, map[string]any{"ok": true, "notes": n})
		case "note-delete":
			var n []noteTask
			for _, x := range loadNotes() {
				if x.ID != body.ID {
					n = append(n, x)
				}
			}
			writeJSONFile("notes.json", n)
			writeJSON(w, map[string]any{"ok": true, "notes": n})
		case "convert":
			p, err := convertImage(body.Path, body.Format)
			writeJSON(w, map[string]any{"ok": err == nil, "path": p, "error": errStr(err)})
		default:
			writeJSON(w, map[string]any{"ok": false, "error": "أكشن مش معروف"})
		}
	})
}

func errStr(err error) string {
	if err == nil {
		return ""
	}
	return err.Error()
}
