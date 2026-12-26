//go:build windows

package main

import "os/exec"

// openChromeURL opens the URL in Chrome specifically (the browser whose
// proxy/QUIC policy this app manages), falling back to the default
// browser when Chrome is not installed. Returns an Arabic label of what
// actually opened it.
func openChromeURL(url string) string {
	if exe := findChromeExe(); exe != "" {
		cmd := exec.Command(exe, url)
		hideWindow(cmd)
		if cmd.Start() == nil {
			_ = cmd.Process.Release()
			return "Chrome"
		}
	}
	openBrowser(url)
	return "المتصفح الافتراضي (Chrome مش متثبت أو معرفتش أفتحه)"
}
