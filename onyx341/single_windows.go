//go:build windows

package main

import (
	"syscall"
	"unsafe"
)

var (
	siKernel32        = syscall.NewLazyDLL("kernel32.dll")
	siUser32          = syscall.NewLazyDLL("user32.dll")
	procCreateMutex   = siKernel32.NewProc("CreateMutexW")
	procFindWindow    = siUser32.NewProc("FindWindowW")
	procShowWindow    = siUser32.NewProc("ShowWindow")
	procSetForeground = siUser32.NewProc("SetForegroundWindow")
)

const errorAlreadyExists = 183

// acquireSingleInstance returns false when another instance is already
// running; in that case it focuses the existing window instead of
// opening a new one. The mutex handle intentionally lives for the
// whole process lifetime.
func acquireSingleInstance() bool {
	name, _ := syscall.UTF16PtrFromString("Local\\ONYX-IP-Changer-single-instance")
	h, _, errno := procCreateMutex.Call(0, 1, uintptr(unsafe.Pointer(name)))
	if h == 0 {
		return true // cannot create mutex: do not block startup
	}
	if errno == syscall.Errno(errorAlreadyExists) {
		focusExistingWindow()
		return false
	}
	return true
}

func focusExistingWindow() {
	title, _ := syscall.UTF16PtrFromString("ONYX IP Changer 👹")
	hwnd, _, _ := procFindWindow.Call(0, uintptr(unsafe.Pointer(title)))
	if hwnd != 0 {
		procShowWindow.Call(hwnd, 9) // SW_RESTORE
		procSetForeground.Call(hwnd)
	}
}
