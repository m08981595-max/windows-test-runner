package main

import (
	"encoding/json"
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestConvertImagePNGtoJPG(t *testing.T) {
	dir := t.TempDir()
	src := filepath.Join(dir, "a.png")
	f, _ := os.Create(src)
	img := image.NewRGBA(image.Rect(0, 0, 4, 4))
	img.Set(0, 0, color.RGBA{255, 0, 0, 255})
	_ = png.Encode(f, img)
	f.Close()
	dst, err := convertImage(src, "jpg")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := os.Stat(dst); err != nil {
		t.Fatal(err)
	}
}

// setupCleanupEnv points configDir + the temp cleanup root at
// throwaway dirs so journal/undo tests never touch real paths.
func setupCleanupEnv(t *testing.T) (tmpRoot string) {
	t.Helper()
	home := t.TempDir()
	tmpRoot = filepath.Join(home, "tmp")
	if err := os.MkdirAll(tmpRoot, 0o700); err != nil {
		t.Fatal(err)
	}
	t.Setenv("HOME", home)
	t.Setenv("XDG_CONFIG_HOME", filepath.Join(home, ".config"))
	t.Setenv("TMPDIR", tmpRoot)
	t.Setenv("LOCALAPPDATA", "")
	t.Setenv("SystemRoot", filepath.Join(home, "Windows"))
	return tmpRoot
}

func TestCleanupUndoRoundtrip(t *testing.T) {
	tmpRoot := setupCleanupEnv(t)
	// Legacy bare-array manifest + legacy quarantine file location.
	src := filepath.Join(tmpRoot, "x.txt")
	_ = os.WriteFile(src, []byte("hi"), 0o600)
	dst := filepath.Join(configDir(), "quarantine-legacy-x.txt")
	_ = os.Rename(src, dst)
	writeJSONFile("quarantine-last.json", []quarantineItem{{src, dst}})
	n, err := cleanupUndo()
	if err != nil || n != 1 {
		t.Fatalf("undo n=%d err=%v", n, err)
	}
	if _, err := os.Stat(src); err != nil {
		t.Fatal(err)
	}
}

func TestCleanupJournalTwoRunsAndUndo(t *testing.T) {
	tmpRoot := setupCleanupEnv(t)
	catDir := filepath.Join(tmpRoot, "cat")
	if err := os.MkdirAll(catDir, 0o700); err != nil {
		t.Fatal(err)
	}
	cats := []cleanCat{{ID: "temp", Name: "temp", Path: catDir}}

	// Run 1 quarantines a.txt (v1).
	_ = os.WriteFile(filepath.Join(catDir, "a.txt"), []byte("v1"), 0o600)
	if _, n, err := cleanupDeleteFrom(cats, []string{"temp"}); err != nil || n != 1 {
		t.Fatalf("run1 n=%d err=%v", n, err)
	}
	// Run 2 quarantines a.txt (v2) and b.txt.
	_ = os.WriteFile(filepath.Join(catDir, "a.txt"), []byte("v2"), 0o600)
	_ = os.WriteFile(filepath.Join(catDir, "b.txt"), []byte("b"), 0o600)
	if _, n, err := cleanupDeleteFrom(cats, []string{"temp"}); err != nil || n != 2 {
		t.Fatalf("run2 n=%d err=%v", n, err)
	}

	// Both runs keep their own manifest; journal has two delete
	// lines; the last pointer names run 2. Nothing was overwritten.
	manifests, _ := filepath.Glob(filepath.Join(quarantineManifestDir(), "*.json"))
	if len(manifests) != 2 {
		t.Fatalf("manifests = %v, want 2", manifests)
	}
	journal, err := os.ReadFile(quarantineJournalPath())
	if err != nil || strings.Count(string(journal), `"action":"delete"`) != 2 {
		t.Fatalf("journal = %s err=%v", journal, err)
	}
	var ptr quarantineLastPointer
	b, _ := os.ReadFile(filepath.Join(configDir(), "quarantine-last.json"))
	if json.Unmarshal(b, &ptr) != nil || ptr.RunID == "" {
		t.Fatalf("last pointer = %s", b)
	}
	qdirs, _ := os.ReadDir(quarantineRoot())
	if len(qdirs) != 2 || qdirs[0].Name() == qdirs[1].Name() {
		t.Fatalf("quarantine dirs = %v, want 2 unique", qdirs)
	}

	// Undo restores run 2 exactly.
	if n, err := cleanupUndo(); err != nil || n != 2 {
		t.Fatalf("undo run2 n=%d err=%v", n, err)
	}
	if got, _ := os.ReadFile(filepath.Join(catDir, "a.txt")); string(got) != "v2" {
		t.Fatalf("a.txt = %q, want v2", got)
	}
	// Undo again reaches run 1 via the journal; a.txt (v2) exists, so
	// v1 must land beside it, never overwrite it.
	if n, err := cleanupUndo(); err != nil || n != 1 {
		t.Fatalf("undo run1 n=%d err=%v", n, err)
	}
	if got, _ := os.ReadFile(filepath.Join(catDir, "a.txt")); string(got) != "v2" {
		t.Fatalf("a.txt overwritten: %q", got)
	}
	if got, _ := os.ReadFile(filepath.Join(catDir, "a.txt.onyx-restored")); string(got) != "v1" {
		t.Fatalf("a.txt.onyx-restored = %q, want v1", got)
	}
}

func TestCleanupUndoKeepsFailedItems(t *testing.T) {
	tmpRoot := setupCleanupEnv(t)
	home, _ := os.UserHomeDir()
	runID := "20261226-010203-123456789-abcdef01"
	qdir := filepath.Join(quarantineRoot(), runID, "temp")
	if err := os.MkdirAll(qdir, 0o700); err != nil {
		t.Fatal(err)
	}
	goodFrom := filepath.Join(tmpRoot, "good.txt")
	goodTo := filepath.Join(qdir, "good.txt")
	_ = os.WriteFile(goodTo, []byte("good"), 0o600)
	// Tampered entry: restore target outside the cleanup roots.
	badFrom := filepath.Join(home, "evil.txt")
	badTo := filepath.Join(qdir, "evil.txt")
	_ = os.WriteFile(badTo, []byte("evil"), 0o600)
	m := quarantineManifest{RunID: runID, QDir: filepath.Dir(qdir), Items: []quarantineItem{
		{goodFrom, goodTo}, {badFrom, badTo},
	}}
	if err := saveQuarantineManifest(m); err != nil {
		t.Fatal(err)
	}
	n, err := cleanupUndo()
	if n != 1 || err == nil {
		t.Fatalf("undo n=%d err=%v, want partial restore + error", n, err)
	}
	if _, err := os.Stat(goodFrom); err != nil {
		t.Fatal("good item not restored")
	}
	if _, err := os.Stat(badFrom); err == nil {
		t.Fatal("tampered item was restored outside cleanup roots")
	}
	// Manifest survives with only the failed item recorded.
	left, _, err := loadQuarantineManifest()
	if err != nil || len(left.Items) != 1 || left.Items[0].From != badFrom {
		t.Fatalf("remaining manifest = %+v err=%v", left, err)
	}
}

func TestCleanupDstCollisionSuffix(t *testing.T) {
	tmpRoot := setupCleanupEnv(t)
	dir := t.TempDir()
	p := filepath.Join(dir, "same.txt")
	_ = os.WriteFile(p, []byte("x"), 0o600)
	if got := uniqueDstPath(p); got != filepath.Join(dir, "same-1.txt") {
		t.Fatalf("uniqueDstPath = %q", got)
	}
	_ = os.WriteFile(filepath.Join(dir, "same-1.txt"), []byte("x"), 0o600)
	if got := uniqueDstPath(p); got != filepath.Join(dir, "same-2.txt") {
		t.Fatalf("uniqueDstPath = %q", got)
	}
	// Two categories with the same id and same filename: both copies
	// quarantined, neither overwriting the other.
	var cats []cleanCat
	for _, sub := range []string{"c1", "c2"} {
		d := filepath.Join(tmpRoot, sub)
		_ = os.MkdirAll(d, 0o700)
		_ = os.WriteFile(filepath.Join(d, "same.txt"), []byte(sub), 0o600)
		cats = append(cats, cleanCat{ID: "temp", Path: d})
	}
	if _, n, err := cleanupDeleteFrom(cats, []string{"temp"}); err != nil || n != 2 {
		t.Fatalf("collision delete n=%d err=%v", n, err)
	}
	m, _, err := loadQuarantineManifest()
	if err != nil || len(m.Items) != 2 || m.Items[0].To == m.Items[1].To {
		t.Fatalf("manifest = %+v err=%v", m, err)
	}
}

func TestParseAppID(t *testing.T) {
	for _, id := range []string{"HKLM64:{12345678-1234-1234-1234-1234567890AB}",
		"HKLM32:My App 1.0", "HKCU:SomeApp"} {
		if _, _, err := parseAppID(id); err != nil {
			t.Fatalf("parseAppID(%q): %v", id, err)
		}
	}
	for _, id := range []string{"", "nocolon", "HKXX:Foo", "HKCU:",
		`HKLM64:..\..\evil`, "HKCU:a/b", "HKCU:a\\b", "HKCU:bad\nkey"} {
		if _, _, err := parseAppID(id); err == nil {
			t.Fatalf("parseAppID(%q) accepted", id)
		}
	}
}

func TestParseUninstallCommand(t *testing.T) {
	t.Setenv("SystemRoot", `C:\Windows`)
	t.Setenv("ProgramFiles", `C:\Program Files`)
	good := []struct {
		in   string
		exe  string
		args string
	}{
		{`"C:\Program Files\App\unins000.exe" /SILENT`, `C:\Program Files\App\unins000.exe`, "/SILENT"},
		{`C:\Program Files (x86)\App\uninstall.exe -x "a b"`, `C:\Program Files (x86)\App\uninstall.exe`, "-x|a b"},
		{`MsiExec.exe /I{12345678-1234-1234-1234-1234567890AB}`, "msiexec.exe", "/I{12345678-1234-1234-1234-1234567890AB}"},
		{`%ProgramFiles%\App\un.exe /quiet`, `C:\Program Files\App\un.exe`, "/quiet"},
		{`"C:\App\un.exe"`, `C:\App\un.exe`, ""},
	}
	for _, tc := range good {
		exe, args, err := parseUninstallCommand(tc.in)
		if err != nil {
			t.Fatalf("parseUninstallCommand(%q): %v", tc.in, err)
		}
		if !strings.HasSuffix(exe, tc.exe) {
			t.Fatalf("parseUninstallCommand(%q) exe=%q, want suffix %q", tc.in, exe, tc.exe)
		}
		if got := strings.Join(args, "|"); got != tc.args {
			t.Fatalf("parseUninstallCommand(%q) args=%q, want %q", tc.in, got, tc.args)
		}
	}
	// Bare .msi goes through msiexec /x.
	exe, args, err := parseUninstallCommand(`C:\App\setup.msi /quiet`)
	if err != nil || !strings.HasSuffix(strings.ToLower(exe), "msiexec.exe") ||
		len(args) != 3 || args[0] != "/x" || args[1] != `C:\App\setup.msi` {
		t.Fatalf("msi: exe=%q args=%v err=%v", exe, args, err)
	}
	bad := []string{
		`cmd.exe /c del C:\App`,
		`"C:\App\un.exe" & calc.exe`,
		`C:\App\un.exe | more`,
		`C:\App\un.exe; calc`,
		`unins000.exe /SILENT`,
		`\\server\share\un.exe`,
		`C:\App\un.bat`,
		`C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe -enc AAAA`,
		`App\un.exe`,
		`"C:\App\un.exe /SILENT`,
		``,
	}
	for _, in := range bad {
		if exe, _, err := parseUninstallCommand(in); err == nil {
			t.Fatalf("parseUninstallCommand(%q) accepted exe=%q", in, exe)
		}
	}
}

func TestNotesAndClipboardLocal(t *testing.T) {
	t.Setenv("HOME", t.TempDir())
	h := clipboardHistoryAdd("hello")
	if len(h) == 0 || h[0] != "hello" {
		t.Fatal(h)
	}
	writeJSONFile("notes.json", []noteTask{{ID: 1, Text: "مذاكرة", Kind: "task"}})
	if got := loadNotes(); len(got) != 1 || got[0].Text != "مذاكرة" {
		t.Fatal(got)
	}
}

func TestStudyLifecycleNoWindows(t *testing.T) {
	if err := studyStart(1); err != nil {
		t.Fatal(err)
	}
	studyNext()
	studyStop()
	study.mu.Lock()
	defer study.mu.Unlock()
	if study.On {
		t.Fatal("study still on")
	}
}
