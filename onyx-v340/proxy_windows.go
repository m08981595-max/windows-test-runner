//go:build windows

package main

import (
	"os/exec"
	"syscall"
)

// refreshProxySettings notifies WinINET/Chrome that proxy settings changed;
// without it an already-open browser keeps browsing direct.
func refreshProxySettings() {
	wininet := syscall.NewLazyDLL("wininet.dll")
	proc := wininet.NewProc("InternetSetOptionW")
	const (
		optionSettingsChanged = 39
		optionRefresh         = 37
	)
	proc.Call(0, optionSettingsChanged, 0, 0)
	proc.Call(0, optionRefresh, 0, 0)
}

// setWebRTCLeakBlock stops Chrome/Edge WebRTC from revealing the real IP
// beside the Tor exit IP (the "same place" leak on ipleak-style sites),
// and disables QUIC while Tor is on: QUIC runs over UDP and bypasses the
// SOCKS system proxy, so Google/YouTube traffic could exit directly.
func setWebRTCLeakBlock(on bool) {
	for _, key := range []string{
		`HKCU\Software\Policies\Google\Chrome`,
		`HKCU\Software\Policies\Microsoft\Edge`,
	} {
		var cmds []*exec.Cmd
		if on {
			cmds = []*exec.Cmd{
				hiddenCommand("reg", "add", key, "/v", "WebRtcIPHandling", "/t", "REG_SZ", "/d", "disable_non_proxied_udp", "/f"),
				hiddenCommand("reg", "add", key, "/v", "QuicAllowed", "/t", "REG_DWORD", "/d", "0", "/f"),
			}
		} else {
			cmds = []*exec.Cmd{
				hiddenCommand("reg", "delete", key, "/v", "WebRtcIPHandling", "/f"),
				hiddenCommand("reg", "delete", key, "/v", "QuicAllowed", "/f"),
			}
		}
		for _, cmd := range cmds {
			hideWindow(cmd)
			_ = cmd.Run()
		}
	}
}
