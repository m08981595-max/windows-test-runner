package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// mockRegStore is an in-memory regStore: key -> name -> value.
type mockRegStore struct {
	data map[string]map[string]regValue
}

func newMockRegStore() *mockRegStore {
	return &mockRegStore{data: map[string]map[string]regValue{}}
}

func (m *mockRegStore) Get(key, name string) (regValue, error) {
	if names, ok := m.data[key]; ok {
		if v, ok := names[name]; ok {
			return v, nil
		}
	}
	return regValue{Exists: false}, nil
}

func (m *mockRegStore) Set(key, name, typ, data string) error {
	if m.data[key] == nil {
		m.data[key] = map[string]regValue{}
	}
	m.data[key][name] = regValue{Exists: true, Type: typ, Data: data}
	return nil
}

func (m *mockRegStore) Delete(key, name string) error {
	if names, ok := m.data[key]; ok {
		delete(names, name)
	}
	return nil
}

func TestPolicySnapshotApplyRestoreExact(t *testing.T) {
	store := newMockRegStore()
	chrome := browserPolicyKeys[0]
	// Pre-existing user policy on Chrome only: ProxyMode=system, no server.
	_ = store.Set(chrome, "ProxyMode", "REG_SZ", "system")
	values := torBrowserProxyValues()
	names := []string{"ProxyMode", "ProxyServer", "ProxyBypassList"}

	snap, err := takePolicySnapshot(store, browserPolicyKeys, names)
	if err != nil {
		t.Fatal(err)
	}
	if err := applyPolicyValues(store, browserPolicyKeys, values); err != nil {
		t.Fatal(err)
	}
	for _, key := range browserPolicyKeys {
		for name, want := range values {
			got, _ := store.Get(key, name)
			if !got.Exists || got.Data != want || got.Type != "REG_SZ" {
				t.Fatalf("applied %s\\%s = %+v, want %q", key, name, got, want)
			}
		}
	}
	if values["ProxyServer"] != "socks5://127.0.0.1:9050" {
		t.Fatalf("ProxyServer = %q, want socks5 (remote DNS)", values["ProxyServer"])
	}

	if err := restorePolicySnapshot(store, snap); err != nil {
		t.Fatal(err)
	}
	// Prior value back exactly; values that never existed are gone again,
	// on both browsers.
	got, _ := store.Get(chrome, "ProxyMode")
	if !got.Exists || got.Data != "system" {
		t.Fatalf("restored ProxyMode = %+v, want system", got)
	}
	for _, key := range browserPolicyKeys {
		for _, name := range []string{"ProxyServer", "ProxyBypassList"} {
			if v, _ := store.Get(key, name); v.Exists {
				t.Fatalf("%s\\%s still exists after restore: %+v", key, name, v)
			}
		}
	}
	if v, _ := store.Get(browserPolicyKeys[1], "ProxyMode"); v.Exists {
		t.Fatalf("Edge ProxyMode invented by restore: %+v", v)
	}
}

func TestParseRegQueryValue(t *testing.T) {
	out := "\r\nHKEY_CURRENT_USER\\Software\\Policies\\Google\\Chrome\r\n    ProxyMode    REG_SZ    fixed_servers\r\n    ProxyServer    REG_SZ    socks5://127.0.0.1:9050\r\n\r\n"
	v, ok := parseRegQueryValue(out, "ProxyServer")
	if !ok || !v.Exists || v.Type != "REG_SZ" || v.Data != "socks5://127.0.0.1:9050" {
		t.Fatalf("parse = %+v ok=%v", v, ok)
	}
	if _, ok := parseRegQueryValue(out, "ProxyBypassList"); ok {
		t.Fatal("absent value parsed as present")
	}
	if _, ok := parseRegQueryValue("ERROR: The system was unable to find the specified registry key or value.", "ProxyMode"); ok {
		t.Fatal("error output parsed as value")
	}
}

func TestScanProxyExtensions(t *testing.T) {
	root := t.TempDir()
	mk := func(profile, id, ver, manifest string, locales map[string]string) {
		dir := filepath.Join(root, profile, "Extensions", id, ver)
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(dir, "manifest.json"), []byte(manifest), 0o644); err != nil {
			t.Fatal(err)
		}
		for lang, body := range locales {
			ld := filepath.Join(dir, "_locales", lang)
			_ = os.MkdirAll(ld, 0o755)
			_ = os.WriteFile(filepath.Join(ld, "messages.json"), []byte(body), 0o644)
		}
	}
	mk("Default", "aaa", "1.0", `{"name":"__MSG_appName__","permissions":["proxy","tabs"]}`,
		map[string]string{"en": `{"appName":{"message":"Touch VPN"}}`})
	mk("Default", "bbb", "2.0", `{"name":"uBlock Origin Lite","permissions":["declarativeNetRequest"]}`, nil)
	mk("Profile 1", "aaa", "1.0", `{"name":"__MSG_appName__","permissions":["proxy"]}`,
		map[string]string{"en": `{"appName":{"message":"Touch VPN"}}`})
	mk("Default", "ccc", "1.0", `{"name":"Plain Proxy Tool","permissions":["storage","proxy"]}`, nil)

	got := scanProxyExtensions([]string{root})
	joined := strings.Join(got, ",")
	if joined != "Plain Proxy Tool,Touch VPN" {
		t.Fatalf("scan = %v, want [Plain Proxy Tool Touch VPN] (deduped, proxy-only)", got)
	}
}
