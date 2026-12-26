package main

import (
	"context"
	"os/exec"
	"strings"
	"time"
)

// hiddenCommand is the ONLY way console tools may be launched.
// Audit (2026-12-26): hideWindow (hide_windows.go) sets
// SysProcAttr{HideWindow: true, CreationFlags: 0x08000000} —
// 0x08000000 is CREATE_NO_WINDOW, and Go maps HideWindow to
// STARTF_USESHOWWINDOW + SW_HIDE in STARTUPINFO. Both layers are
// therefore present on every command built here: no CMD/Terminal/
// console ever appears on Abdullah's screen. Output is captured by
// callers and reported through the in-app log (st.logf), never a
// console window. TestNoUnhiddenConsoleCommands guards against
// direct console launches outside the GUI whitelist.
//
// Callers must not replace cmd.SysProcAttr after construction —
// that would drop CREATE_NO_WINDOW/SW_HIDE. runHiddenLogged
// re-asserts hideWindow at run time for exactly that reason; no
// caller in the tree relies on a custom SysProcAttr.
func hiddenCommand(name string, args ...string) *exec.Cmd {
	cmd := exec.Command(name, args...)
	hideWindow(cmd)
	return cmd
}

func hiddenCommandContext(ctx context.Context, name string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, name, args...)
	hideWindow(cmd)
	// When the context kills the process, do not let Wait hang on
	// output pipes a grandchild inherited (reg/powershell helpers
	// do this): bound the drain so a timeout really unblocks the
	// caller instead of freezing whoever holds a lock around it.
	cmd.WaitDelay = 3 * time.Second
	return cmd
}

// runHiddenTimeout runs a short console command hidden with a hard
// deadline. Use it for every probe whose caller can block the UI
// state path or hold torMu/speedMu: an unbounded reg.exe/warp-cli
// that hangs must surface as an error, not freeze the app.
func runHiddenTimeout(timeout time.Duration, name string, args ...string) ([]byte, error) {
	ctx, cancel := context.WithTimeout(context.Background(), timeout)
	defer cancel()
	cmd := hiddenCommandContext(ctx, name, args...)
	hideWindow(cmd)
	return cmd.CombinedOutput()
}

// runHiddenLogged runs a console command hidden and sends a trimmed
// output/error summary to the in-app log on failure.
func runHiddenLogged(label string, cmd *exec.Cmd) ([]byte, error) {
	hideWindow(cmd) // re-assert CREATE_NO_WINDOW + SW_HIDE at run time
	out, err := cmd.CombinedOutput()
	if err != nil {
		msg := strings.TrimSpace(string(out))
		if len(msg) > 300 {
			msg = msg[:300]
		}
		if msg != "" {
			st.logf("✗ %s: %v — %s", label, err, msg)
		} else {
			st.logf("✗ %s: %v", label, err)
		}
	}
	return out, err
}
