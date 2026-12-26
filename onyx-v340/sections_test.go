package main

import (
	"image"
	"image/color"
	"image/png"
	"os"
	"path/filepath"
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

func TestCleanupUndoRoundtrip(t *testing.T) {
	t.Setenv("HOME", t.TempDir())
	// quarantine manifest roundtrip via direct file move logic
	src := filepath.Join(t.TempDir(), "x.txt")
	_ = os.WriteFile(src, []byte("hi"), 0o600)
	dst := filepath.Join(configDir(), "quarantine-test-x.txt")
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
