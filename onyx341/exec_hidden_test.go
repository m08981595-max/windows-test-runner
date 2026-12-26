package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Regression guard for the 2026-12-26 incident: ~41 cascaded
// Terminal/CMD windows froze Abdullah's PC because console commands
// were launched without CREATE_NO_WINDOW. Every console command must
// go through hiddenCommand/hiddenCommandContext. Only GUI launches
// (Chrome, the installed app itself, browser-open helpers) may use
// exec.Command directly, in the files/lines whitelisted below.
func TestNoUnhiddenConsoleCommands(t *testing.T) {
	guiFiles := map[string][]string{
		"account_windows.go":        {"mainChromeArgs", "normalChromeArgs"},
		"browserrestart_windows.go": {"relaunchArgs"},
		"install_windows.go":        {"exec.Command(installed)"},
		"speed_windows.go":          {"exec.Command(exe, url)"},
		"main.go":                   {"rundll32", "explorer", `"open"`, "xdg-open"},
		"exec_hidden.go":            {"exec.Command(name", "exec.CommandContext(ctx, name"},
	}
	files, _ := filepath.Glob("*.go")
	for _, f := range files {
		if strings.HasSuffix(f, "_test.go") {
			continue
		}
		b, err := os.ReadFile(f)
		if err != nil {
			t.Fatal(err)
		}
		for i, line := range strings.Split(string(b), "\n") {
			if !strings.Contains(line, "exec.Command") {
				continue
			}
			allowed := false
			for _, marker := range guiFiles[f] {
				if strings.Contains(line, marker) {
					allowed = true
				}
			}
			if !allowed {
				t.Errorf("%s:%d unhidden exec.Command: %s", f, i+1, strings.TrimSpace(line))
			}
		}
	}
}
