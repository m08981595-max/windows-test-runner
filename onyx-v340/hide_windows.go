//go:build windows

package main

import (
	"os/exec"
	"syscall"
)

// No CMD windows flashing on Abdullah's PC, ever.
func hideWindow(cmd *exec.Cmd) {
	cmd.SysProcAttr = &syscall.SysProcAttr{HideWindow: true, CreationFlags: 0x08000000}
}
