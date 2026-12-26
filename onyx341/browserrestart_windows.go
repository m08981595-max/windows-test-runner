//go:build windows

package main

import (
	"fmt"
	"os/exec"
	"strings"
	"time"
)

// restartBrowsersForPolicy gracefully restarts running Chrome/Edge so the
// new proxy policy is read at startup. Only browsers actually running are
// touched. Close is WM_CLOSE via CloseMainWindow (never force-kill); we
// wait for full exit, then relaunch the same exe/profile restoring tabs.
func restartBrowsersForPolicy() []string {
	var lines []string
	for _, b := range []struct{ proc, display string }{
		{"chrome", "Chrome"},
		{"msedge", "Edge"},
	} {
		info, running, exited := closeBrowserGracefully(b.proc)
		if !running {
			continue
		}
		if !exited {
			lines = append(lines, fmt.Sprintf("⚠ %s مرضيش يقفل لوحده (ممكن في شغل مش محفوظ) — سايبه زي ما هو، اقفله وافتحه انت عشان تغيير البروكسي يشتغل", b.display))
			continue
		}
		if info.Exe == "" {
			lines = append(lines, fmt.Sprintf("⚠ قفلت %s بس معرفتش مسار تشغيله — افتحه انت", b.display))
			continue
		}
		cmd := exec.Command(info.Exe, relaunchArgs(info.Profile)...)
		hideWindow(cmd)
		if err := cmd.Start(); err != nil {
			lines = append(lines, fmt.Sprintf("⚠ قفلت %s ومعرفتش أفتحه تاني (%v) — افتحه انت، التبويبات هترجع بـRestore", b.display, err))
			continue
		}
		_ = cmd.Process.Release()
		lines = append(lines, fmt.Sprintf("✓ قفلت %s وفتحته تاني لوحدي عشان يقرا إعداد البروكسي الجديد — تبويباتك رجعت زي ما كانت", b.display))
	}
	return lines
}

// closeBrowserGracefully finds the browser's main process (no --type=),
// captures exe/profile, sends CloseMainWindow to its windows and waits up
// to 20s for every process of that browser to exit.
func closeBrowserGracefully(proc string) (browserProc, bool, bool) {
	if proc != "chrome" && proc != "msedge" {
		return browserProc{}, false, false
	}
	script := `
$ErrorActionPreference='SilentlyContinue'
$name=$env:ONYX_PS_PROC
$all=@(Get-CimInstance Win32_Process -Filter ("Name='"+$name+".exe'"))
if($all.Count -eq 0){ 'RUNNING=0'; exit }
'RUNNING=1'
$main=$all | Where-Object { $_.CommandLine -notmatch '--type=' } | Select-Object -First 1
if(-not $main){ $main=$all[0] }
'EXE='+$main.ExecutablePath
'CMDLINE='+$main.CommandLine
Get-Process -Name $name | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { [void]$_.CloseMainWindow() }
$deadline=(Get-Date).AddSeconds(20)
while((Get-Date) -lt $deadline){
  if(-not (Get-Process -Name $name -ErrorAction SilentlyContinue)){ break }
  Start-Sleep -Milliseconds 400
}
if(Get-Process -Name $name -ErrorAction SilentlyContinue){ 'EXITED=0' } else { 'EXITED=1' }
`
	cmd := hiddenCommand("powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script)
	cmd.Env = envWithOverrides(map[string]string{"ONYX_PS_PROC": proc})
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return browserProc{}, false, false
	}
	info := browserProc{Name: proc}
	running, exited := false, false
	for _, line := range strings.Split(string(out), "\n") {
		line = strings.TrimRight(line, "\r")
		switch {
		case line == "RUNNING=1":
			running = true
		case line == "EXITED=1":
			exited = true
		case strings.HasPrefix(line, "EXE="):
			info.Exe = strings.TrimSpace(strings.TrimPrefix(line, "EXE="))
		case strings.HasPrefix(line, "CMDLINE="):
			info.Profile = parseProfileDirectory(strings.TrimPrefix(line, "CMDLINE="))
		}
	}
	// Small settle delay so the profile lock is released before relaunch.
	if exited {
		time.Sleep(600 * time.Millisecond)
	}
	return info, running, exited
}
