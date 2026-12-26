//go:build windows

package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// regExeStore implements regStore via reg.exe (same approach as the rest
// of the app; HKCU policy needs no admin).
type regExeStore struct{}

func newRegStore() regStore { return regExeStore{} }

func (regExeStore) Get(key, name string) (regValue, error) {
	cmd := hiddenCommand("reg", "query", key, "/v", name)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		// reg.exe exits 1 when key/value is absent: that is "not exists",
		// not a failure. Anything else surfaces via empty parse below.
		if strings.Contains(string(out), "unable to find") || strings.Contains(string(out), "ERROR") {
			return regValue{Exists: false}, nil
		}
		return regValue{Exists: false}, nil
	}
	if v, ok := parseRegQueryValue(string(out), name); ok {
		return v, nil
	}
	return regValue{Exists: false}, nil
}

func (regExeStore) Set(key, name, typ, data string) error {
	cmd := hiddenCommand("reg", "add", key, "/v", name, "/t", typ, "/d", data, "/f")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	return nil
}

func (regExeStore) Delete(key, name string) error {
	cmd := hiddenCommand("reg", "delete", key, "/v", name, "/f")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && !strings.Contains(string(out), "unable to find") {
		// Already-absent is success for restore; other errors surface.
		if v, gerr := (regExeStore{}).Get(key, name); gerr == nil && !v.Exists {
			return nil
		}
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	return nil
}

// proxyPermissionExtensions scans Chrome and Edge user-data roots.
func proxyPermissionExtensions() []string {
	local := os.Getenv("LOCALAPPDATA")
	if local == "" {
		return nil
	}
	return scanProxyExtensions([]string{
		filepath.Join(local, "Google", "Chrome", "User Data"),
		filepath.Join(local, "Microsoft", "Edge", "User Data"),
	})
}
