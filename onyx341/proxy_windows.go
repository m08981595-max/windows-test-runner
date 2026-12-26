//go:build windows

package main

import (
	"sync"
	"syscall"
	"time"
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
//
// This runs under torMu during Tor start/stop, so it must be bounded:
// the four reg.exe writes run in parallel, each with a 5s deadline
// (hidden: CREATE_NO_WINDOW + SW_HIDE via runHiddenTimeout). The old
// sequential unbounded version let one hung reg.exe hold torMu —
// and freeze /api/state through torRunning() — indefinitely.
func setWebRTCLeakBlock(on bool) {
	type regWrite struct{ key, name, typ, data string }
	var writes []regWrite
	for _, key := range []string{
		`HKCU\Software\Policies\Google\Chrome`,
		`HKCU\Software\Policies\Microsoft\Edge`,
	} {
		if on {
			writes = append(writes,
				regWrite{key, "WebRtcIPHandling", "REG_SZ", "disable_non_proxied_udp"},
				regWrite{key, "QuicAllowed", "REG_DWORD", "0"})
		} else {
			writes = append(writes,
				regWrite{key, "WebRtcIPHandling", "", ""},
				regWrite{key, "QuicAllowed", "", ""})
		}
	}
	var wg sync.WaitGroup
	for _, wr := range writes {
		wg.Add(1)
		go func(wr regWrite) {
			defer wg.Done()
			if wr.typ != "" {
				_, _ = runHiddenTimeout(5*time.Second, "reg", "add", wr.key, "/v", wr.name, "/t", wr.typ, "/d", wr.data, "/f")
			} else {
				_, _ = runHiddenTimeout(5*time.Second, "reg", "delete", wr.key, "/v", wr.name, "/f")
			}
		}(wr)
	}
	wg.Wait()
	// QuicAllowed just changed: the cached QUIC state /api/state
	// serves must not keep reporting the pre-change value.
	invalidateQuicCache()
}
