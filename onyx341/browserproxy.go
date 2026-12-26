package main

// Browser proxy policy enforcement (v3.1.2).
//
// Root cause proven on device 2026-12-25: a Chrome extension with the
// "proxy" permission (Touch VPN) sets chrome.proxy, which overrides the
// Windows system SOCKS proxy — Chrome exited Egypt while Tor's verified
// exit was US. A clean profile via the system proxy exited US (IsTor).
// Managed policy (HKCU\Software\Policies\...) outranks extension proxy
// settings, so while Tor/devil is on we pin Chrome/Edge to
// socks5://127.0.0.1:9050 by policy. socks5 also resolves DNS remotely,
// fixing the socks4 local-DNS leak. Prior policy values are snapshotted
// (persisted to disk so an app restart can still restore) and restored
// exactly on stop: values that did not exist are deleted again.

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"time"
)

var regValueLine = regexp.MustCompile(`(?m)^\s+(\S+)\s+(REG_\w+)\s+(.*)$`)

// parseRegQueryValue extracts one value from `reg query key /v name` output.
// ok=false when the value (or key) does not exist.
func parseRegQueryValue(out, name string) (regValue, bool) {
	for _, m := range regValueLine.FindAllStringSubmatch(out, -1) {
		if strings.EqualFold(m[1], name) {
			return regValue{Exists: true, Type: m[2], Data: strings.TrimRight(m[3], " \t\r")}, true
		}
	}
	return regValue{}, false
}

var browserPolicyKeys = []string{
	`HKCU\Software\Policies\Google\Chrome`,
	`HKCU\Software\Policies\Microsoft\Edge`,
}

// torBrowserProxyValues are the policy values pinned while Tor is on.
// The bypass list is "<local>" only unless the user enabled the
// streaming bypass and the current mode allows it (never devil/account).
func torBrowserProxyValues() map[string]string {
	return torBrowserProxyValuesFor(effectiveBypassForPolicy())
}

func torBrowserProxyValuesFor(bypass bool) map[string]string {
	return map[string]string{
		"ProxyMode":       "fixed_servers",
		"ProxyServer":     "socks5://" + torSocksAddr,
		"ProxyBypassList": proxyBypassListValue(bypass),
	}
}

type regValue struct {
	Exists bool   `json:"exists"`
	Type   string `json:"type,omitempty"`
	Data   string `json:"data,omitempty"`
}

// regStore abstracts the registry so snapshot/restore logic is testable
// off Windows with a mock.
type regStore interface {
	Get(key, name string) (regValue, error)
	Set(key, name, typ, data string) error
	Delete(key, name string) error
}

// timeoutRegStore bounds every registry operation. The Windows
// implementation shells out to reg.exe with no deadline; policy
// apply/restore run under torMu during Tor start/stop, so one hung
// reg.exe froze torRunning() — and with it /api/state — for as long
// as it hung. A timed-out write may still land afterwards, so the
// error is surfaced honestly instead of pretending success; that
// beats an unbounded freeze. The abandoned goroutine is bounded by
// reg.exe itself and cannot pile up beyond the caller's attempts.
type timeoutRegStore struct {
	inner   regStore
	timeout time.Duration
}

func (s timeoutRegStore) Get(key, name string) (regValue, error) {
	type res struct {
		v   regValue
		err error
	}
	ch := make(chan res, 1)
	go func() { v, err := s.inner.Get(key, name); ch <- res{v, err} }()
	select {
	case r := <-ch:
		return r.v, r.err
	case <-time.After(s.timeout):
		return regValue{}, fmt.Errorf("قراءة الريجستري %s\\%s عدّت %s من غير رد", key, name, s.timeout)
	}
}

func (s timeoutRegStore) Set(key, name, typ, data string) error {
	ch := make(chan error, 1)
	go func() { ch <- s.inner.Set(key, name, typ, data) }()
	select {
	case err := <-ch:
		return err
	case <-time.After(s.timeout):
		return fmt.Errorf("كتابة الريجستري %s\\%s عدّت %s من غير رد", key, name, s.timeout)
	}
}

func (s timeoutRegStore) Delete(key, name string) error {
	ch := make(chan error, 1)
	go func() { ch <- s.inner.Delete(key, name) }()
	select {
	case err := <-ch:
		return err
	case <-time.After(s.timeout):
		return fmt.Errorf("حذف الريجستري %s\\%s عدّى %s من غير رد", key, name, s.timeout)
	}
}

// regStoreBounded is the store every caller should use: nil off
// Windows, otherwise each reg.exe call capped at 5s.
func regStoreBounded() regStore {
	store := newRegStore()
	if store == nil {
		return nil
	}
	return timeoutRegStore{inner: store, timeout: 5 * time.Second}
}

// policySnapshot: key -> value name -> prior state.
type policySnapshot map[string]map[string]regValue

func takePolicySnapshot(store regStore, keys []string, names []string) (policySnapshot, error) {
	snap := policySnapshot{}
	for _, key := range keys {
		snap[key] = map[string]regValue{}
		for _, name := range names {
			v, err := store.Get(key, name)
			if err != nil {
				return nil, fmt.Errorf("قراءة %s\\%s: %w", key, name, err)
			}
			snap[key][name] = v
		}
	}
	return snap, nil
}

func applyPolicyValues(store regStore, keys []string, values map[string]string) error {
	for _, key := range keys {
		for name, data := range values {
			if err := store.Set(key, name, "REG_SZ", data); err != nil {
				return fmt.Errorf("كتابة %s\\%s: %w", key, name, err)
			}
		}
	}
	return nil
}

// restorePolicySnapshot puts every value back exactly: prior values are
// rewritten with their original type, values that did not exist are deleted.
func restorePolicySnapshot(store regStore, snap policySnapshot) error {
	var firstErr error
	for key, names := range snap {
		for name, v := range names {
			var err error
			if v.Exists {
				typ := v.Type
				if typ == "" {
					typ = "REG_SZ"
				}
				err = store.Set(key, name, typ, v.Data)
			} else {
				err = store.Delete(key, name)
			}
			if err != nil && firstErr == nil {
				firstErr = fmt.Errorf("استرجاع %s\\%s: %w", key, name, err)
			}
		}
	}
	return firstErr
}

func policySnapshotPath() string {
	return filepath.Join(appDir(), "browser-proxy-snapshot.json")
}

func savePolicySnapshot(snap policySnapshot) error {
	b, err := json.Marshal(snap)
	if err != nil {
		return err
	}
	return os.WriteFile(policySnapshotPath(), b, 0o600)
}

func loadPolicySnapshot() (policySnapshot, bool) {
	b, err := os.ReadFile(policySnapshotPath())
	if err != nil {
		return nil, false
	}
	var snap policySnapshot
	if json.Unmarshal(b, &snap) != nil || len(snap) == 0 {
		return nil, false
	}
	return snap, true
}

// applyBrowserProxyPolicy snapshots prior Chrome/Edge proxy policy (once —
// a leftover snapshot from a crashed session is the original, keep it),
// then pins both browsers to Tor's socks5. Returns names of installed
// extensions holding the "proxy" permission (informational; policy wins).
func applyBrowserProxyPolicy() ([]string, error) {
	store := regStoreBounded()
	if store == nil {
		return nil, nil // non-Windows: nothing to pin
	}
	values := torBrowserProxyValues()
	names := make([]string, 0, len(values))
	for n := range values {
		names = append(names, n)
	}
	sort.Strings(names)
	if _, exists := loadPolicySnapshot(); !exists {
		snap, err := takePolicySnapshot(store, browserPolicyKeys, names)
		if err != nil {
			return nil, err
		}
		if err := savePolicySnapshot(snap); err != nil {
			return nil, err
		}
	}
	if err := applyPolicyValues(store, browserPolicyKeys, values); err != nil {
		return nil, err
	}
	return proxyPermissionExtensions(), nil
}

// restoreBrowserProxyPolicy restores the snapshot exactly and removes it.
// No snapshot = nothing was pinned by us; leave policy alone.
func restoreBrowserProxyPolicy() error {
	store := regStoreBounded()
	if store == nil {
		return nil
	}
	snap, exists := loadPolicySnapshot()
	if !exists {
		return nil
	}
	if err := restorePolicySnapshot(store, snap); err != nil {
		return err
	}
	_ = os.Remove(policySnapshotPath())
	return nil
}

// ---- proxy-permission extension detection (informational warning) ----

type extManifest struct {
	Name        string   `json:"name"`
	Permissions []string `json:"permissions"`
}

func manifestHasProxyPermission(m extManifest) bool {
	for _, p := range m.Permissions {
		if p == "proxy" {
			return true
		}
	}
	return false
}

// resolveExtName turns "__MSG_appName__" into the localized string from
// _locales/<lang>/messages.json when present; otherwise returns raw name.
func resolveExtName(extDir, raw string) string {
	if !strings.HasPrefix(raw, "__MSG_") || !strings.HasSuffix(raw, "__") {
		return raw
	}
	key := strings.TrimSuffix(strings.TrimPrefix(raw, "__MSG_"), "__")
	for _, lang := range []string{"en", "en_US", "ar"} {
		b, err := os.ReadFile(filepath.Join(extDir, "_locales", lang, "messages.json"))
		if err != nil {
			continue
		}
		var msgs map[string]struct {
			Message string `json:"message"`
		}
		if json.Unmarshal(b, &msgs) == nil {
			if m, ok := msgs[key]; ok && m.Message != "" {
				return m.Message
			}
		}
	}
	return raw
}

// scanProxyExtensions walks <userData>/<profile>/Extensions/<id>/<ver>/
// manifest.json under each root and returns display names of extensions
// holding the "proxy" permission, deduped and sorted.
func scanProxyExtensions(roots []string) []string {
	seen := map[string]bool{}
	var names []string
	for _, root := range roots {
		profiles, _ := os.ReadDir(root)
		for _, prof := range profiles {
			if !prof.IsDir() {
				continue
			}
			extRoot := filepath.Join(root, prof.Name(), "Extensions")
			ids, _ := os.ReadDir(extRoot)
			for _, id := range ids {
				if !id.IsDir() {
					continue
				}
				vers, _ := os.ReadDir(filepath.Join(extRoot, id.Name()))
				for _, ver := range vers {
					if !ver.IsDir() {
						continue
					}
					dir := filepath.Join(extRoot, id.Name(), ver.Name())
					b, err := os.ReadFile(filepath.Join(dir, "manifest.json"))
					if err != nil {
						continue
					}
					var m extManifest
					if json.Unmarshal(b, &m) != nil || !manifestHasProxyPermission(m) {
						continue
					}
					name := resolveExtName(dir, m.Name)
					if name == "" {
						name = id.Name()
					}
					if !seen[name] {
						seen[name] = true
						names = append(names, name)
					}
				}
			}
		}
	}
	sort.Strings(names)
	return names
}
