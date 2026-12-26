package main

// v3.4.0 integrated sections: home dashboard, device, cleanup,
// startup, apps, study, tools. All console work goes through
// hiddenCommand; outputs land in the in-app log only.

import (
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
	"path/filepath"
	"runtime"
	"sort"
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

// psRun runs PowerShell hidden (Windows only) and returns stdout.
func psRun(script string) (string, error) {
	if runtime.GOOS != "windows" {
		return "", fmt.Errorf("متاح على ويندوز بس")
	}
	out, err := hiddenCommand("powershell", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script).CombinedOutput()
	if err != nil {
		msg := strings.TrimSpace(string(out))
		if len(msg) > 300 {
			msg = msg[:300]
		}
		return "", fmt.Errorf("%v %s", err, msg)
	}
	return strings.TrimSpace(string(out)), nil
}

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

func cleanupCats() []cleanCat {
	home, _ := os.UserHomeDir()
	local := os.Getenv("LOCALAPPDATA")
	defs := []struct{ id, name, path string }{
		{"temp", "ملفات مؤقتة (Temp)", os.TempDir()},
		{"wintemp", "مؤقتات ويندوز", filepath.Join(os.Getenv("SystemRoot"), "Temp")},
		{"inetcache", "كاش الإنترنت", filepath.Join(local, "Microsoft", "Windows", "INetCache")},
		{"thumbcache", "كاش الصور المصغرة", filepath.Join(local, "Microsoft", "Windows", "Explorer")},
		{"downloads", "التنزيلات (فحص بس — مش بتتمسح تلقائي)", filepath.Join(home, "Downloads")},
	}
	var out []cleanCat
	for _, d := range defs {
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

// cleanupDelete moves category contents to a quarantine folder
// (undoable) instead of permanent delete.
func cleanupDelete(ids []string) (int64, int, error) {
	want := map[string]bool{}
	for _, id := range ids {
		if id == "downloads" {
			continue // never auto-delete downloads
		}
		want[id] = true
	}
	qdir := filepath.Join(configDir(), "quarantine", time.Now().Format("20060102-150405"))
	var manifest []quarantineItem
	var freed int64
	var count int
	for _, c := range cleanupCats() {
		if !want[c.ID] {
			continue
		}
		entries, err := os.ReadDir(c.Path)
		if err != nil {
			continue
		}
		for _, e := range entries {
			src := filepath.Join(c.Path, e.Name())
			dst := filepath.Join(qdir, c.ID, e.Name())
			_ = os.MkdirAll(filepath.Dir(dst), 0o700)
			b, _ := dirSize(src, 20000)
			if info, err := os.Stat(src); err == nil && !info.IsDir() {
				b = info.Size()
			}
			if err := os.Rename(src, dst); err == nil {
				manifest = append(manifest, quarantineItem{src, dst})
				freed += b
				count++
			}
		}
	}
	if len(manifest) > 0 {
		writeJSONFile("quarantine-last.json", manifest)
	}
	st.logf("🧹 تنضيف: اتنقل %d عنصر (%.1f MB) لحجر قابل للاسترجاع", count, float64(freed)/1048576)
	return freed, count, nil
}

func cleanupUndo() (int, error) {
	var manifest []quarantineItem
	readJSONFile("quarantine-last.json", &manifest)
	n := 0
	for _, m := range manifest {
		_ = os.MkdirAll(filepath.Dir(m.From), 0o700)
		if err := os.Rename(m.To, m.From); err == nil {
			n++
		}
	}
	st.logf("↩ استرجاع التنضيف: رجع %d عنصر", n)
	return n, nil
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
	esc := strings.ReplaceAll(name, "'", "''")
	var script string
	if enable {
		script = fmt.Sprintf(`$bk='HKCU:\Software\ONYX-IP-Changer\StartupBackup';$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$v=Get-ItemPropertyValue $bk '%s';Set-ItemProperty $run -Name '%s' -Value $v;Remove-ItemProperty $bk -Name '%s'`, esc, esc, esc)
	} else {
		script = fmt.Sprintf(`$bk='HKCU:\Software\ONYX-IP-Changer\StartupBackup';$run='HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if(-not(Test-Path $bk)){New-Item $bk -Force|Out-Null}
$v=Get-ItemPropertyValue $run '%s';Set-ItemProperty $bk -Name '%s' -Value $v;Remove-ItemProperty $run -Name '%s'`, esc, esc, esc)
	}
	_, err := psRun(script)
	if err == nil {
		st.logf("بدء التشغيل: %s %s", name, map[bool]string{true: "اتفعّل", false: "اتعطّل (محفوظ للاسترجاع)"}[enable])
	}
	return err
}

// ---------- apps ----------
func appsList() (any, error) {
	var raw any
	script := `$apps=@()
foreach($p in @('HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*')){
 Get-ItemProperty $p -ErrorAction SilentlyContinue|Where-Object{$_.DisplayName}|ForEach-Object{$sz=0;if($_.EstimatedSize){$sz=[math]::Round($_.EstimatedSize/1024,0)};$apps+=@{name=$_.DisplayName;version=[string]$_.DisplayVersion;publisher=[string]$_.Publisher;size_mb=$sz;uninstall=[string]$_.UninstallString;location=[string]$_.InstallLocation}}}}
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

func appUninstall(uninstall string) error {
	if strings.TrimSpace(uninstall) == "" {
		return fmt.Errorf("مفيش أمر إلغاء تثبيت رسمي للبرنامج ده")
	}
	if runtime.GOOS != "windows" {
		return fmt.Errorf("متاح على ويندوز بس")
	}
	// Official uninstaller, hidden console; its own GUI may appear
	// (that is the program's uninstaller, by design).
	cmd := hiddenCommand("cmd", "/c", uninstall)
	if err := cmd.Start(); err != nil {
		return err
	}
	st.logf("🗑 بدأ إلغاء التثبيت الرسمي — تابع نافذة البرنامج نفسه لو ظهرت")
	return nil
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
	mu       sync.Mutex
	On       bool      `json:"on"`
	PartMin  int       `json:"part_min"`
	Part     int       `json:"part"`
	EndsAt   time.Time `json:"ends_at"`
	prevToast *int     `json:"-"`
	timer    *time.Timer `json:"-"`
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
		_, _ = psRun(fmt.Sprintf(`Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings' -Name 'NOC_GLOBAL_SETTING_TOASTS_ENABLED' -Value %d -Type DWord`, *study.prevToast))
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
	script := fmt.Sprintf(`Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$b=[System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height
$g=[System.Drawing.Graphics]::FromImage($bmp);$g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size)
$bmp.Save('%s');$g.Dispose();$bmp.Dispose()`, strings.ReplaceAll(path, "'", "''"))
	if _, err := psRun(script); err != nil {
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
			n, _ := cleanupUndo()
			writeJSON(w, map[string]any{"ok": true, "restored": n})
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
			Action    string `json:"action"`
			Name      string `json:"name"`
			Uninstall string `json:"uninstall"`
		}
		decodeBody(r, &body)
		switch body.Action {
		case "uninstall":
			err := runOp("apps", "إلغاء تثبيت "+body.Name, 30*time.Second, func() error { return appUninstall(body.Uninstall) })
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
			esc := strings.ReplaceAll(body.Text, "'", "''")
			_, err := psRun(fmt.Sprintf(`Set-Clipboard -Value '%s'`, esc))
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
