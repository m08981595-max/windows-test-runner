package main

// Browser restart on proxy-policy toggle (v3.1.3).
//
// Abdullah's complaint 2026-12-25: after disconnecting Tor and refreshing,
// Chrome had to be closed/reopened manually before the change took effect.
// Cause: Chrome/Edge read HKCU managed proxy policy at startup; there is
// no supported external trigger to reload policy in a running browser
// (chrome://policy "Reload policies" is manual-only, periodic refresh is
// hours). So the app now gracefully restarts whichever of Chrome/Edge is
// actually running after applying/restoring the policy, with
// --restore-last-session so tabs come back. Never force-killed: if a
// browser refuses to close (e.g. unsaved-work prompt), we log and leave it.

import (
	"regexp"
	"strings"
)

type browserProc struct {
	Name    string // display name, e.g. Chrome
	Exe     string // full path of running browser exe
	Profile string // --profile-directory value if present, else ""
}

var profileDirRe = regexp.MustCompile(`--profile-directory=(?:"([^"]+)"|(\S+))`)

// parseProfileDirectory extracts --profile-directory from a browser
// command line; "" means the browser's last-used profile.
func parseProfileDirectory(cmdline string) string {
	m := profileDirRe.FindStringSubmatch(cmdline)
	if m == nil {
		return ""
	}
	if m[1] != "" {
		return m[1]
	}
	return strings.Trim(m[2], `"`)
}

// relaunchArgs restores the previous session (tabs) in the same profile.
func relaunchArgs(profile string) []string {
	args := []string{"--restore-last-session"}
	if profile != "" {
		args = append(args, "--profile-directory="+profile)
	}
	return args
}

// restartBrowsersForPolicy is implemented per-OS; returns Arabic log lines.
