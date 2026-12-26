package main

import (
	"context"
	"os/exec"
	"strings"
)

// hiddenCommand is the ONLY way console tools may be launched.
// CREATE_NO_WINDOW + SW_HIDE: no CMD/Terminal/console ever appears
// on Abdullah's screen. Output is captured by callers and reported
// through the in-app log (st.logf), never a console window.
func hiddenCommand(name string, args ...string) *exec.Cmd {
	cmd := exec.Command(name, args...)
	hideWindow(cmd)
	return cmd
}

func hiddenCommandContext(ctx context.Context, name string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, name, args...)
	hideWindow(cmd)
	return cmd
}

// runHiddenLogged runs a console command hidden and sends a trimmed
// output/error summary to the in-app log on failure.
func runHiddenLogged(label string, cmd *exec.Cmd) ([]byte, error) {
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
