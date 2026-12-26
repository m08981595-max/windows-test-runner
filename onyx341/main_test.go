package main

import (
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"fmt"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"
)

// Mock Huawei DN8245V: token login, QoS verify page, WAN page, set.cgi toggle.
type mockRouter struct {
	mu      sync.Mutex
	enabled bool
	logged  bool
	toggles []string
}

func (m *mockRouter) handler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprint(w, `<html><title>Login</title>txt_Username</html>`)
	})
	mux.HandleFunc("/asp/GetRandCount.asp", func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprint(w, "\ufeff0123456789abcdef0123456789abcdef")
	})
	mux.HandleFunc("/login.cgi", func(w http.ResponseWriter, r *http.Request) {
		_ = r.ParseForm()
		want := base64.StdEncoding.EncodeToString([]byte("routerpass"))
		ck, _ := r.Cookie("body")
		if ck != nil && ck.Value == "Language:english:id=-1" &&
			r.Form.Get("UserName") == "admin" && r.Form.Get("PassWord") == want &&
			len(r.Form.Get("x.X_HW_Token")) >= 16 {
			m.mu.Lock()
			m.logged = true
			m.mu.Unlock()
			http.SetCookie(w, &http.Cookie{Name: "sid", Value: "ok", Path: "/"})
		}
		fmt.Fprint(w, `<html>ok</html>`)
	})
	guard := func(w http.ResponseWriter) bool {
		m.mu.Lock()
		defer m.mu.Unlock()
		if !m.logged {
			fmt.Fprint(w, `<html>txt_Username LoginSubmit</html>`)
			return false
		}
		return true
	}
	mux.HandleFunc("/html/bbsp/qosconfig/qosconfig.asp", func(w http.ResponseWriter, r *http.Request) {
		if guard(w) {
			fmt.Fprint(w, `<html>QosSmartList <input id="hwonttoken" value="tok1234567890123456"></html>`)
		}
	})
	mux.HandleFunc("/html/bbsp/wan/wan.asp", func(w http.ResponseWriter, r *http.Request) {
		if !guard(w) {
			return
		}
		m.mu.Lock()
		en, status := "1", "Connected"
		if !m.enabled {
			en, status = "0", "Disconnected"
		}
		m.mu.Unlock()
		fmt.Fprintf(w, `<html><input id="hwonttoken" value="tok1234567890123456">
<script>
var WanList = new Array();
WanList[0] = new Wan("InternetGatewayDevice.WANDevice.1.WANConnectionDevice.7.WANPPPConnection.1","7_TR069_INTERNET","TR069_INTERNET",%s,"%s","203.0.113.10");
WanList[1] = new Wan("InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANIPConnection.1","1_VOIP","VOIP","1","Connected","10.0.0.2");
</script></html>`, en, status)
	})
	mux.HandleFunc("/html/bbsp/wan/set.cgi", func(w http.ResponseWriter, r *http.Request) {
		if !guard(w) {
			return
		}
		_ = r.ParseForm()
		if r.Form.Get("x.X_HW_Token") == "" {
			http.Error(w, "no token", 403)
			return
		}
		v := r.Form.Get("x.Enable")
		if v == "" {
			v = r.Form.Get("y.Enable")
		}
		m.mu.Lock()
		m.enabled = v == "1"
		m.toggles = append(m.toggles, v)
		m.mu.Unlock()
		fmt.Fprint(w, `<html>done</html>`)
	})
	return mux
}

func TestParseWAN(t *testing.T) {
	html := `<input id="hwonttoken" value="abc123">
	new Wan("InternetGatewayDevice.WANDevice.1.WANConnectionDevice.7.WANPPPConnection.1","7_TR069_INTERNET","TR069_INTERNET","1","Connected","203.0.113.9")`
	cs := parseWAN(html, "/html/bbsp/wan/wan.asp")
	if len(cs) != 1 || cs[0].Name != "7_TR069_INTERNET" || cs[0].Service != "TR069_INTERNET" || cs[0].Token != "abc123" {
		t.Fatalf("parseWAN = %+v", cs)
	}
}

func TestFullChangeFlow(t *testing.T) {
	mock := &mockRouter{enabled: true}
	srv := httptest.NewTLSServer(mock.handler())
	defer srv.Close()

	calls := 0
	oldFn := publicIPFn
	publicIPFn = func() (string, error) {
		calls++
		if calls == 1 {
			return "203.0.113.10", nil
		}
		return "198.51.100.77", nil
	}
	defer func() { publicIPFn = oldFn }()

	// Speed: shrink the post-toggle verify sleep effect by using wait=3 (min).
	start := time.Now()
	runChange(changeReq{Router: srv.URL, User: "admin", Pass: "routerpass", WaitSec: 3})
	if time.Since(start) > 30*time.Second {
		t.Fatalf("flow too slow: %v", time.Since(start))
	}
	snap := st.snapshot()
	if !strings.Contains(snap.Result, "198.51.100.77") {
		t.Fatalf("result = %q log=%v", snap.Result, snap.Log)
	}
	mock.mu.Lock()
	defer mock.mu.Unlock()
	if !mock.enabled {
		t.Fatal("WAN left disabled!")
	}
	if len(mock.toggles) < 2 || mock.toggles[0] != "0" || mock.toggles[len(mock.toggles)-1] != "1" {
		t.Fatalf("toggles = %v, want 0 then ...1", mock.toggles)
	}
	for i, s := range snap.Steps {
		if s.State != "ok" {
			t.Fatalf("step %d (%s) = %s, log=%v", i, s.Name, s.State, snap.Log)
		}
	}
}

func TestWrongPasswordFailsCleanly(t *testing.T) {
	mock := &mockRouter{enabled: true}
	srv := httptest.NewTLSServer(mock.handler())
	defer srv.Close()
	r := NewRouter(srv.URL, "admin", "wrong")
	if err := r.Login(); err == nil {
		t.Fatal("login with wrong password should fail")
	}
}

// Router that only answers http: bare host defaults to https, login must
// fall back to http instead of dying.
func TestHTTPFallbackLogin(t *testing.T) {
	mock := &mockRouter{enabled: true}
	srv := httptest.NewServer(mock.handler())
	defer srv.Close()
	host := strings.TrimPrefix(srv.URL, "http://")
	r := NewRouter(host, "admin", "routerpass")
	if err := r.Login(); err != nil {
		t.Fatalf("http fallback login: %v (base=%s)", err, r.Base)
	}
	if !strings.HasPrefix(r.Base, "http://") {
		t.Fatalf("base = %s, want http fallback", r.Base)
	}
}

// Vodafone DSL mock: orgusername login page, POST / with SHA256(password).
func TestVodafoneLogin(t *testing.T) {
	mux := http.NewServeMux()
	logged := false
	var seq []string
	mux.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		seq = append(seq, r.Method+" /")
		if r.Method == http.MethodPost {
			// Browser-mimicry assertions: Referer, browser UA, cookie
			// from the initial GET /, fields in form order.
			raw, _ := io.ReadAll(r.Body)
			sum := sha256.Sum256([]byte("routerpass"))
			wantBody := "username=admin&password=" + hex.EncodeToString(sum[:])
			ck, _ := r.Cookie("pre")
			if string(raw) == wantBody && ck != nil && ck.Value == "1" &&
				strings.HasSuffix(r.Header.Get("Referer"), "/") &&
				strings.Contains(r.Header.Get("User-Agent"), "Mozilla/5.0") &&
				strings.Contains(r.Header.Get("Content-Type"), "application/x-www-form-urlencoded") {
				logged = true
				http.SetCookie(w, &http.Cookie{Name: "sid", Value: "ok", Path: "/"})
				http.Redirect(w, r, "/page/login/login_succ.html", http.StatusFound)
				return
			}
			fmt.Fprint(w, `<html><input id="orgusername" name="orgusername"><input id="orgpassword" name="orgpassword"></html>`)
			return
		}
		http.SetCookie(w, &http.Cookie{Name: "pre", Value: "1", Path: "/"})
		if logged {
			fmt.Fprint(w, `<html>main menu</html>`)
			return
		}
		fmt.Fprint(w, `<html><input id="orgusername" name="orgusername"><input id="orgpassword" name="orgpassword"></html>`)
	})
	mux.HandleFunc("/page/login/login_succ.html", func(w http.ResponseWriter, r *http.Request) {
		fmt.Fprint(w, `<html><a href="menu.shtml">menu</a></html>`)
	})
	srv := httptest.NewTLSServer(mux)
	defer srv.Close()
	r := NewRouter(srv.URL, "admin", "routerpass")
	if err := r.Login(); err != nil {
		t.Fatalf("vodafone login: %v", err)
	}
	if r.Kind != "vodafone" {
		t.Fatalf("kind = %q", r.Kind)
	}
	if len(seq) < 2 || seq[0] != "GET /" || seq[1] != "POST /" {
		t.Fatalf("request sequence = %v, want GET / then POST / (no /index.html before POST)", seq)
	}
	lines := r.Diagnose()
	joined := strings.Join(lines, "\n")
	if !strings.Contains(joined, "Vodafone") {
		t.Fatalf("diagnose lines = %v", lines)
	}
	bad := NewRouter(srv.URL, "admin", "wrong")
	logged = false
	if err := bad.Login(); err == nil {
		t.Fatal("wrong vodafone password should fail")
	}
}

func TestParseVodafoneWAN(t *testing.T) {
	html := "G_wanConnction[index].Path = \"InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.\";\n" +
		"G_wanConnction[index].Name = \"R_PTM3\";\n" +
		"G_wanConnction[index].ExternalIPAddress = \"102.185.77.69\";\n" +
		"G_wanConnction[index].ConnectionStatus = \"Connected\";\n" +
		"G_wanConnction[index].Path = \"InternetGatewayDevice.WANDevice.2.WANConnectionDevice.1.WANPPPConnection.1.\";\n" +
		"G_wanConnction[index].Name = \"Internet_Tr069_ETH1\";\n" +
		"G_wanConnction[index].ExternalIPAddress = \"\";\n" +
		"G_wanConnction[index].ConnectionStatus = \"Disconnected\";"
	list := parseVodafoneWAN(html)
	if len(list) != 2 || list[0].Name != "R_PTM3" || list[0].Status != "Connected" || list[0].ExtIP == "" {
		t.Fatalf("parseVodafoneWAN = %+v", list)
	}
}
