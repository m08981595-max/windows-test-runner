//go:build windows

package main

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// selfInstall: a downloaded new version replaces the old installed one and
// launches it, preserving settings (they live in AppData, untouched).
// Returns true when this process should exit because the installed copy
// was launched instead.
func selfInstall() bool {
	if os.Getenv("ONYX_NO_INSTALL") != "" {
		return false
	}
	exe, err := os.Executable()
	if err != nil {
		return false
	}
	local := os.Getenv("LOCALAPPDATA")
	if local == "" {
		return false
	}
	installDir := filepath.Join(local, "ONYX-IP-Changer")
	installed := filepath.Join(installDir, "ONYX-IP-Changer.exe")
	if strings.EqualFold(exe, installed) {
		return false // already the installed copy
	}
	_ = os.MkdirAll(installDir, 0o755)
	// Stop the old version so its file can be replaced.
	kill := hiddenCommand("taskkill", "/IM", "ONYX-IP-Changer.exe", "/F",
		"/FI", fmt.Sprintf("PID ne %d", os.Getpid()))
	hideWindow(kill)
	_ = kill.Run()
	time.Sleep(600 * time.Millisecond)
	if err := copyFile(exe, installed); err != nil {
		return false // fall back to running from the download location
	}
	makeShortcut(installed)
	cmd := exec.Command(installed)
	cmd.Env = append(os.Environ(), "ONYX_JUST_INSTALLED=1")
	if err := cmd.Start(); err != nil {
		return false
	}
	return true
}

func copyFile(src, dst string) error {
	in, err := os.Open(src)
	if err != nil {
		return err
	}
	defer in.Close()
	tmp := dst + ".new"
	out, err := os.Create(tmp)
	if err != nil {
		return err
	}
	if _, err := io.Copy(out, in); err != nil {
		out.Close()
		return err
	}
	if err := out.Close(); err != nil {
		return err
	}
	_ = os.Remove(dst)
	return os.Rename(tmp, dst)
}

func makeShortcut(target string) {
	desktop := filepath.Join(os.Getenv("USERPROFILE"), "Desktop")
	link := filepath.Join(desktop, "ONYX IP Changer.lnk")
	ps := `$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:ONYX_PS_LINK);$s.TargetPath=$env:ONYX_PS_TARGET;$s.IconLocation=$env:ONYX_PS_TARGET;$s.Save()`
	cmd := hiddenCommand("powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps)
	cmd.Env = envWithOverrides(map[string]string{
		"ONYX_PS_LINK": link, "ONYX_PS_TARGET": target,
	})
	hideWindow(cmd)
	_ = cmd.Run()
}
