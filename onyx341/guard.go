package main

import (
	"crypto/rand"
	"crypto/subtle"
	"encoding/hex"
	"net"
	"net/http"
	"net/url"
	"strconv"
	"strings"
)

// Local-server guard.
//
// The UI server listens on loopback only, but that alone does not stop
// other local software — or a web page in the user's browser — from
// POSTing to http://127.0.0.1:<port>/api/... (CSRF / DNS rebinding).
// Every request therefore passes three checks:
//
//  1. Host must be exactly 127.0.0.1:<listen port> or
//     localhost:<listen port>. A rebound DNS name, a LAN address, or
//     any other port is rejected, so a hostile site cannot even read
//     the page shell through a rebound name.
//  2. Origin, when present, must be that same http origin, and
//     Sec-Fetch-Site, when present, must be same-origin/none.
//     Cross-site requests are rejected outright.
//  3. Every /api/* request must carry this launch's random token,
//     either as the X-ONYX-Token header (the UI fetch wrapper sends
//     it) or as the onyx_token cookie. The cookie is set only by the
//     initial page load that presents the token once as ?t=<token>
//     (the URL the app itself opens); that load immediately redirects
//     to "/" so the token does not stay in the address bar. The
//     cookie is HttpOnly + SameSite=Strict + host-only, so no other
//     site can read it or cause the browser to send it cross-site.
//
// The token is regenerated on every launch and never written to disk.

const (
	guardTokenHeader = "X-ONYX-Token"
	guardTokenCookie = "onyx_token"
	guardTokenParam  = "t"
)

type localGuard struct {
	token string
	port  int // actual listen port; set before serving
}

// newLocalGuard mints a fresh 256-bit per-launch token. It fails
// closed: if the OS RNG is unavailable the caller must not serve.
func newLocalGuard() (*localGuard, error) {
	b := make([]byte, 32)
	if _, err := rand.Read(b); err != nil {
		return nil, err
	}
	return &localGuard{token: hex.EncodeToString(b)}, nil
}

// launchURL is the one URL the app opens itself; it carries the token
// once so the initial load can plant the cookie (see handler).
func (g *localGuard) launchURL(addr string) string {
	return "http://" + addr + "/?" + guardTokenParam + "=" + g.token
}

func (g *localGuard) tokenOK(candidate string) bool {
	if candidate == "" || g.token == "" {
		return false
	}
	// Constant-time compare; lengths are checked first because
	// subtle.ConstantTimeCompare requires equal-length inputs.
	if len(candidate) != len(g.token) {
		return false
	}
	return subtle.ConstantTimeCompare([]byte(candidate), []byte(g.token)) == 1
}

// hostPortOK reports whether a Host header value (or an Origin's host
// part) names this server: loopback name + the exact listen port.
func (g *localGuard) hostPortOK(hostport string) bool {
	host, port, err := net.SplitHostPort(hostport)
	if err != nil {
		// No port (or malformed). Browsers always send the port for
		// a non-default-port loopback URL, and we never listen on
		// 80, so a portless Host is not our UI. Reject unless the
		// port is not yet known (unit tests construct guards with
		// an explicit port; production sets it before serving).
		if g.port != 0 {
			return false
		}
		host = hostport
		port = ""
	}
	host = strings.ToLower(strings.TrimSpace(host))
	if host != "127.0.0.1" && host != "localhost" {
		return false
	}
	if g.port != 0 {
		p, err := strconv.Atoi(port)
		if err != nil || p != g.port {
			return false
		}
	}
	return true
}

// originOK validates the Origin header when the browser sends one.
// Absent Origin is allowed here because the token check below is the
// real gate for /api/*; a present-but-foreign Origin is always a
// cross-site request and is rejected even with a token.
func (g *localGuard) originOK(r *http.Request) bool {
	origin := r.Header.Get("Origin")
	if origin == "" {
		return true
	}
	u, err := url.Parse(origin)
	if err != nil || u.Scheme != "http" || u.Host == "" {
		return false // includes the opaque Origin: null
	}
	return g.hostPortOK(u.Host)
}

func (g *localGuard) fetchSiteOK(r *http.Request) bool {
	switch strings.ToLower(r.Header.Get("Sec-Fetch-Site")) {
	case "", "same-origin", "none":
		return true
	default: // cross-site, same-site (another local port/app)
		return false
	}
}

func isAPIPath(path string) bool {
	return path == "/api" || strings.HasPrefix(path, "/api/")
}

// authorized reports whether an /api/* request carries the token,
// via header (UI fetch wrapper) or the initial-load cookie.
func (g *localGuard) authorized(r *http.Request) bool {
	if g.tokenOK(r.Header.Get(guardTokenHeader)) {
		return true
	}
	if c, err := r.Cookie(guardTokenCookie); err == nil && g.tokenOK(c.Value) {
		return true
	}
	return false
}

func guardReject(w http.ResponseWriter, status int, msg string) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	w.WriteHeader(status)
	_, _ = w.Write([]byte(`{"ok":false,"error":"` + msg + `"}` + "\n"))
}

// handler wraps the app mux with the checks above plus hardening
// headers. It also handles the initial token-bearing page load:
// GET /?t=<token> plants the cookie and redirects to a clean "/".
func (g *localGuard) handler(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		h := w.Header()
		h.Set("X-Content-Type-Options", "nosniff")
		h.Set("X-Frame-Options", "DENY")
		h.Set("Referrer-Policy", "no-referrer")
		h.Set("Cache-Control", "no-store")
		h.Set("Content-Security-Policy",
			"default-src 'self'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; "+
				"img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; "+
				"base-uri 'none'; form-action 'self'")

		if !g.hostPortOK(r.Host) {
			guardReject(w, http.StatusForbidden, "bad host")
			return
		}
		if !g.originOK(r) || !g.fetchSiteOK(r) {
			guardReject(w, http.StatusForbidden, "cross-site request rejected")
			return
		}

		// Initial page load carrying the token: plant the cookie,
		// then redirect so the token leaves the address bar/history
		// entry the user sees. Only the exact root path may do this;
		// a token in an /api/* query string is never accepted.
		if r.URL.Path == "/" && r.URL.Query().Has(guardTokenParam) {
			if !g.tokenOK(r.URL.Query().Get(guardTokenParam)) {
				guardReject(w, http.StatusForbidden, "bad token")
				return
			}
			http.SetCookie(w, &http.Cookie{
				Name:     guardTokenCookie,
				Value:    g.token,
				Path:     "/",
				HttpOnly: true,
				SameSite: http.SameSiteStrictMode,
				// No Secure flag: the server is plain http on
				// loopback; Secure would stop the cookie being
				// sent back at all. Host-only (no Domain) pins
				// it to 127.0.0.1/localhost exactly.
			})
			http.Redirect(w, r, "/", http.StatusSeeOther)
			return
		}

		if isAPIPath(r.URL.Path) && !g.authorized(r) {
			guardReject(w, http.StatusForbidden, "missing or bad token")
			return
		}
		next.ServeHTTP(w, r)
	})
}
