//go:build windows

package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// findChromeExe locates chrome.exe in the standard install locations.
func findChromeExe() string {
	candidates := []string{
		filepath.Join(os.Getenv("ProgramFiles"), "Google", "Chrome", "Application", "chrome.exe"),
		filepath.Join(os.Getenv("ProgramFiles(x86)"), "Google", "Chrome", "Application", "chrome.exe"),
		filepath.Join(os.Getenv("LOCALAPPDATA"), "Google", "Chrome", "Application", "chrome.exe"),
	}
	for _, c := range candidates {
		if c != "" && fileExists(c) {
			return c
		}
	}
	if p, err := exec.LookPath("chrome.exe"); err == nil {
		return p
	}
	return ""
}

// closeMainChrome gracefully closes the running main Chrome (WM_CLOSE,
// never force-kill). Returns (wasRunning, exited).
func closeMainChrome() (bool, bool) {
	_, running, exited := closeBrowserGracefully("chrome")
	return running, exited
}

// launchMainChrome launches Abdullah's main profile with aligned
// lang/TZ/WebRTC signals and the check page tab. No --user-data-dir:
// this is his real Chrome data, accounts and history included.
func launchMainChrome(profileName string, sig countrySignal) error {
	exe := findChromeExe()
	if exe == "" {
		return fmt.Errorf("ملقيتش chrome.exe — وضع بلد الحساب محتاج Chrome متثبت")
	}
	cmd := exec.Command(exe, mainChromeArgs(profileName, sig)...)
	cmd.Env = mainChromeEnv(os.Environ(), sig)
	// Detached from our console/job so closing the app never kills it
	// and it never blocks the app (lesson from the v3.1.0 install hang).
	hideWindow(cmd)
	if err := cmd.Start(); err != nil {
		return fmt.Errorf("معرفتش أفتح Chrome الأساسي: %v", err)
	}
	_ = cmd.Process.Release()
	st.logf("✓ فتحت Chrome الأساسي «%s» بلغة %s ومنطقة زمنية %s على صفحة الفحص — حساباتك وتبويباتك زي ما هم", profileName, sig.Locale, sig.Timezone)
	return nil
}

// relaunchNormalChrome relaunches the main profile with plain args and
// inherited env (no lang/TZ overrides), restoring the session. Only
// when Chrome was running before; failures are logged, not fatal.
func relaunchNormalChrome(profileName string, wasRunning bool) {
	if !wasRunning {
		return
	}
	exe := findChromeExe()
	if exe == "" {
		st.logf("⚠ ملقيتش chrome.exe عشان أرجّع فتح Chrome — افتحه انت، تبويباتك هترجع بـRestore")
		return
	}
	cmd := exec.Command(exe, normalChromeArgs(profileName)...)
	hideWindow(cmd)
	if err := cmd.Start(); err != nil {
		st.logf("⚠ معرفتش أرجّع فتح Chrome الأساسي (%v) — افتحه انت، تبويباتك هترجع بـRestore", err)
		return
	}
	_ = cmd.Process.Release()
	st.logf("✓ Chrome الأساسي «%s» رجع بتشغيله الطبيعي وتبويباته", profileName)
}

// chromeProcesses returns "pid|cmdline" lines for every chrome.exe.
func chromeProcesses() []string {
	script := `Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | ForEach-Object { "$($_.ProcessId)|$($_.CommandLine)" }`
	cmd := hiddenCommand("powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return nil
	}
	var lines []string
	for _, line := range strings.Split(string(out), "\n") {
		line = strings.TrimRight(line, "\r")
		if strings.Contains(line, "|") {
			lines = append(lines, line)
		}
	}
	return lines
}

// mainChromeCmdlines returns command lines of the main-profile Chrome
// browser process(es) only.
func mainChromeCmdlines(profileName string) []string {
	var out []string
	for _, line := range chromeProcesses() {
		parts := strings.SplitN(line, "|", 2)
		if len(parts) == 2 && isMainProfileCmdline(parts[1], profileName) {
			out = append(out, parts[1])
		}
	}
	return out
}
