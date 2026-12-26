package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"runtime"
	"strings"
	"testing"
)

const guardTestPort = 8771

func guardTestHandler(t *testing.T) (*localGuard, http.Handler) {
	t.Helper()
	g, err := newLocalGuard()
	if err != nil {
		t.Fatalf("newLocalGuard: %v", err)
	}
	if len(g.token) < 32 {
		t.Fatalf("token too short: %d chars", len(g.token))
	}
	g.port = guardTestPort
	mux := http.NewServeMux()
	mux.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte("ui"))
	})
	mux.HandleFunc("/api/state", func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte(`{"ok":true}`))
	})
	mux.HandleFunc("/api/quit", func(w http.ResponseWriter, r *http.Request) {
		_, _ = w.Write([]byte(`{"ok":true}`))
	})
	return g, g.handler(mux)
}

func guardReq(method, target, host string) *http.Request {
	r := httptest.NewRequest(method, target, nil)
	r.Host = host
	return r
}

func TestGuardTokensAreRandomPerLaunch(t *testing.T) {
	a, err := newLocalGuard()
	if err != nil {
		t.Fatal(err)
	}
	b, err := newLocalGuard()
	if err != nil {
		t.Fatal(err)
	}
	if a.token == b.token {
		t.Fatal("two launches minted the same token")
	}
}

func TestGuardRejectsBadHost(t *testing.T) {
	_, h := guardTestHandler(t)
	for _, host := range []string{
		"evil.example:8771",   // DNS rebinding name
		"192.168.1.5:8771",    // LAN address
		"127.0.0.1:9999",      // wrong port (another local app)
		"127.0.0.1",           // no port: not our UI
		"localhost.evil:8771", // suffix trick
		"[::1]:8771",          // we bind IPv4 loopback only
		"",                    // missing Host
	} {
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, guardReq("GET", "/", host))
		if rec.Code != http.StatusForbidden {
			t.Errorf("Host %q: got %d, want 403", host, rec.Code)
		}
	}
	for _, host := range []string{"127.0.0.1:8771", "localhost:8771", "LOCALHOST:8771"} {
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, guardReq("GET", "/", host))
		if rec.Code != http.StatusOK {
			t.Errorf("Host %q: got %d, want 200", host, rec.Code)
		}
	}
}

func TestGuardAPIRequiresToken(t *testing.T) {
	g, h := guardTestHandler(t)

	// No token at all.
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, guardReq("POST", "/api/quit", "127.0.0.1:8771"))
	if rec.Code != http.StatusForbidden {
		t.Errorf("no token: got %d, want 403", rec.Code)
	}

	// Wrong token, header and cookie.
	r := guardReq("POST", "/api/quit", "127.0.0.1:8771")
	r.Header.Set(guardTokenHeader, strings.Repeat("0", len(g.token)))
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, r)
	if rec.Code != http.StatusForbidden {
		t.Errorf("wrong header token: got %d, want 403", rec.Code)
	}
	r = guardReq("GET", "/api/state", "127.0.0.1:8771")
	r.AddCookie(&http.Cookie{Name: guardTokenCookie, Value: "nope"})
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, r)
	if rec.Code != http.StatusForbidden {
		t.Errorf("wrong cookie token: got %d, want 403", rec.Code)
	}

	// Token in an /api/* query string is never accepted.
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, guardReq("POST", "/api/quit?t="+g.token, "127.0.0.1:8771"))
	if rec.Code != http.StatusForbidden {
		t.Errorf("query token on API: got %d, want 403", rec.Code)
	}

	// Correct header token (what the UI fetch wrapper sends).
	r = guardReq("POST", "/api/quit", "127.0.0.1:8771")
	r.Header.Set(guardTokenHeader, g.token)
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, r)
	if rec.Code != http.StatusOK {
		t.Errorf("header token: got %d, want 200", rec.Code)
	}

	// Correct cookie token (planted by the initial page load).
	r = guardReq("GET", "/api/state", "localhost:8771")
	r.AddCookie(&http.Cookie{Name: guardTokenCookie, Value: g.token})
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, r)
	if rec.Code != http.StatusOK {
		t.Errorf("cookie token: got %d, want 200", rec.Code)
	}
}

func TestGuardRejectsCrossSite(t *testing.T) {
	g, h := guardTestHandler(t)
	for _, origin := range []string{
		"http://evil.example",
		"https://127.0.0.1:8771", // we serve plain http only
		"http://127.0.0.1:9999",  // another local app/port
		"http://localhost:8766",  // Runner UI port
		"null",                   // opaque origin
	} {
		r := guardReq("POST", "/api/quit", "127.0.0.1:8771")
		r.Header.Set("Origin", origin)
		r.Header.Set(guardTokenHeader, g.token) // even with a token
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, r)
		if rec.Code != http.StatusForbidden {
			t.Errorf("Origin %q: got %d, want 403", origin, rec.Code)
		}
	}
	for _, site := range []string{"cross-site", "same-site"} {
		r := guardReq("POST", "/api/quit", "127.0.0.1:8771")
		r.Header.Set("Sec-Fetch-Site", site)
		r.Header.Set(guardTokenHeader, g.token)
		rec := httptest.NewRecorder()
		h.ServeHTTP(rec, r)
		if rec.Code != http.StatusForbidden {
			t.Errorf("Sec-Fetch-Site %q: got %d, want 403", site, rec.Code)
		}
	}
	// Same origin as the UI itself sends.
	r := guardReq("POST", "/api/quit", "127.0.0.1:8771")
	r.Header.Set("Origin", "http://127.0.0.1:8771")
	r.Header.Set("Sec-Fetch-Site", "same-origin")
	r.Header.Set(guardTokenHeader, g.token)
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, r)
	if rec.Code != http.StatusOK {
		t.Errorf("same-origin: got %d, want 200", rec.Code)
	}
}

func TestGuardInitialLoadPlantsCookieAndRedirects(t *testing.T) {
	g, h := guardTestHandler(t)

	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, guardReq("GET", "/?t="+g.token, "127.0.0.1:8771"))
	if rec.Code != http.StatusSeeOther {
		t.Fatalf("initial load: got %d, want 303", rec.Code)
	}
	if loc := rec.Header().Get("Location"); loc != "/" {
		t.Errorf("redirect Location = %q, want / (token stripped)", loc)
	}
	var planted *http.Cookie
	for _, c := range rec.Result().Cookies() {
		if c.Name == guardTokenCookie {
			planted = c
		}
	}
	if planted == nil {
		t.Fatal("no token cookie planted")
	}
	if planted.Value != g.token || !planted.HttpOnly ||
		planted.SameSite != http.SameSiteStrictMode || planted.Path != "/" ||
		planted.Domain != "" {
		t.Errorf("cookie not HttpOnly/SameSite=Strict/host-only: %+v", planted)
	}

	// A wrong token on the initial load plants nothing.
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, guardReq("GET", "/?t=wrong", "127.0.0.1:8771"))
	if rec.Code != http.StatusForbidden {
		t.Errorf("bad initial token: got %d, want 403", rec.Code)
	}
	if len(rec.Result().Cookies()) != 0 {
		t.Error("bad initial token planted a cookie")
	}

	// Hardening headers ride along on every response.
	rec = httptest.NewRecorder()
	h.ServeHTTP(rec, guardReq("GET", "/", "127.0.0.1:8771"))
	for _, hdr := range []string{"X-Content-Type-Options", "X-Frame-Options",
		"Referrer-Policy", "Cache-Control", "Content-Security-Policy"} {
		if rec.Header().Get(hdr) == "" {
			t.Errorf("missing %s header", hdr)
		}
	}
}

// The settings endpoint must never reveal the router password, and
// an empty password must keep the saved one.
func TestPublicSettingsNeverLeaksPassword(t *testing.T) {
	dir := t.TempDir()
	t.Setenv("APPDATA", dir)         // Windows UserConfigDir
	t.Setenv("XDG_CONFIG_HOME", dir) // Linux UserConfigDir
	// macOS ignores both; skip there rather than touch real config.
	if settingsPath() == "" || !strings.HasPrefix(settingsPath(), dir) {
		t.Skipf("config dir not redirected on this OS: %s", settingsPath())
	}

	if runtime.GOOS != "windows" {
		// Off Windows protectSecret refuses to persist passwords
		// at all, so there is nothing to leak or keep; only the
		// response shape is checkable here.
		saveSettings(changeReq{Router: "192.168.1.1", User: "vodafone", Pass: "s3cret-router-pass"})
		b, _ := json.Marshal(publicSettings())
		if strings.Contains(string(b), "s3cret-router-pass") || strings.Contains(string(b), `"pass":`) {
			t.Fatalf("public settings leaked password: %s", b)
		}
		t.Skip("password persistence is Windows/DPAPI-only")
	}
	saveSettings(changeReq{Router: "192.168.1.1", User: "vodafone", Pass: "s3cret-router-pass"})
	pub := publicSettings()
	b, _ := json.Marshal(pub)
	if strings.Contains(string(b), "s3cret-router-pass") || strings.Contains(string(b), `"pass":`) {
		t.Fatalf("public settings leaked password: %s", b)
	}
	if pub["pass_set"] != true {
		t.Errorf("pass_set = %v, want true", pub["pass_set"])
	}

	// Empty password on save keeps the existing one.
	saveSettings(changeReq{Router: "192.168.1.1", User: "vodafone", Pass: ""})
	if got := loadSettings().Pass; got != "s3cret-router-pass" {
		t.Errorf("empty save wiped password: loadSettings().Pass = %q", got)
	}

	// Empty password in a request is filled from the saved one.
	req := changeReq{Router: "192.168.1.1", User: "vodafone"}
	if !fillSavedPass(&req) || req.Pass != "s3cret-router-pass" {
		t.Errorf("fillSavedPass = %q, want saved password", req.Pass)
	}
}
