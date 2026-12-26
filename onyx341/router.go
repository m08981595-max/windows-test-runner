package main

import (
	"crypto/tls"
	"encoding/base64"
	"fmt"
	"io"
	"net/http"
	"net/http/cookiejar"
	"net/url"
	"regexp"
	"strings"
	"time"
)

// Router client for Huawei DN8245V-56 / DG8045 (WE firmware), the router in
// the reference screenshot. Login flow (verified against the same firmware
// family): GET / -> POST /asp/GetRandCount.asp -> POST /login.cgi with
// base64(password) + token + language cookie. WAN toggle goes through the
// firmware's own set.cgi with the page's onttoken, exactly like its web UI.

type Router struct {
	Base   string // https://192.168.1.1
	User   string
	Pass   string
	Kind   string // "huawei" (WE) | "vodafone" — set by Login fingerprint
	client *http.Client
}

func NewRouter(addr, user, pass string) *Router {
	addr = strings.TrimSpace(addr)
	addr = strings.TrimSuffix(addr, "/")
	if !strings.HasPrefix(addr, "http://") && !strings.HasPrefix(addr, "https://") {
		addr = "https://" + addr
	}
	jar, _ := cookiejar.New(nil)
	tr := routerTransport()
	return &Router{
		Base: addr, User: user, Pass: pass,
		client: &http.Client{Jar: jar, Transport: tr, Timeout: 12 * time.Second},
	}
}

// Browser-like identity: Vodafone firmware accepted the browser-form POST
// (Referer + browser UA) while rejecting the bare Go client request
// (proven on Abdullah's router 2026-12-25). Mimic the browser exactly.
const routerUserAgent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

// routerTransport never proxies: the router is on the LAN, and Tor/system
// proxy must not intercept it (a proxied request to 192.168.1.1 fails).
func routerTransport() *http.Transport {
	return &http.Transport{
		Proxy:           func(*http.Request) (*url.URL, error) { return nil, nil },
		TLSClientConfig: &tls.Config{InsecureSkipVerify: true}, // router self-signed cert
	}
}

func (r *Router) newRequest(method, path string, body io.Reader) (*http.Request, error) {
	req, err := http.NewRequest(method, r.Base+path, body)
	if err != nil {
		return nil, err
	}
	req.Header.Set("User-Agent", routerUserAgent)
	req.Header.Set("Referer", r.Base+"/")
	req.Header.Set("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
	req.Header.Set("Accept-Language", "en-US,en;q=0.9,ar;q=0.8")
	if method == http.MethodPost {
		req.Header.Set("Content-Type", "application/x-www-form-urlencoded")
		req.Header.Set("Origin", r.Base)
	}
	return req, nil
}

func (r *Router) do(req *http.Request) (string, int, string, error) {
	resp, err := r.client.Do(req)
	if err != nil {
		return "", 0, "", err
	}
	defer resp.Body.Close()
	b, _ := io.ReadAll(io.LimitReader(resp.Body, 2<<20))
	return string(b), resp.StatusCode, resp.Request.URL.String(), nil
}

func (r *Router) get(path string) (string, int, error) {
	body, code, _, err := r.getFull(path)
	return body, code, err
}

// getFull also returns the final URL after redirects. Vodafone firmware
// reports login failure ONLY as ?error=fail|outtimes|logined on the
// redirect target (login.html JS reads it from location.href), so the
// final URL is the classification source — the body never contains it.
func (r *Router) getFull(path string) (string, int, string, error) {
	req, err := r.newRequest(http.MethodGet, path, nil)
	if err != nil {
		return "", 0, "", err
	}
	return r.do(req)
}

func (r *Router) postForm(path string, data url.Values) (string, int, error) {
	body, code, _, err := r.postFormFull(path, data)
	return body, code, err
}

func (r *Router) postFormFull(path string, data url.Values) (string, int, string, error) {
	req, err := r.newRequest(http.MethodPost, path, strings.NewReader(data.Encode()))
	if err != nil {
		return "", 0, "", err
	}
	return r.do(req)
}

// postFormOrdered sends fields in the exact order given, like the
// browser form (url.Values.Encode sorts keys alphabetically).
func (r *Router) postFormOrdered(path string, fields [][2]string) (string, int, string, error) {
	parts := make([]string, 0, len(fields))
	for _, f := range fields {
		parts = append(parts, url.QueryEscape(f[0])+"="+url.QueryEscape(f[1]))
	}
	req, err := r.newRequest(http.MethodPost, path, strings.NewReader(strings.Join(parts, "&")))
	if err != nil {
		return "", 0, "", err
	}
	return r.do(req)
}

// authExpiredMarkers: Huawei login markers plus the Vodafone
// credential fields, so a Vodafone login page served for a protected
// path is never mistaken for an authenticated page on either flow.
var authExpiredMarkers = []string{"txt_Username", "LoginSubmit", "<title>Waiting...</title>", "top.location.replace", "orgusername", "orgpassword"}

func looksLikeLogin(html string) bool {
	for _, m := range authExpiredMarkers {
		if strings.Contains(html, m) {
			return true
		}
	}
	return false
}

// Login performs the Huawei token login and verifies the session by loading
// an authenticated page.
func (r *Router) Login() error {
	home, _, err := r.get("/")
	if err != nil {
		// Many WE routers answer on plain http only; retry there before giving up.
		if strings.HasPrefix(r.Base, "https://") {
			r.Base = "http://" + strings.TrimPrefix(r.Base, "https://")
			var err2 error
			if home, _, err2 = r.get("/"); err2 != nil {
				return fmt.Errorf("مش قادر أوصل للراوتر على %s لا https ولا http — اتأكد إنك متصل بنفس الشبكة والعنوان صح (%v)", r.Base, err2)
			}
		} else {
			return fmt.Errorf("مش قادر أوصل للراوتر على %s — اتأكد إنك متصل بنفس الشبكة والعنوان صح (%v)", r.Base, err)
		}
	}
	if isVodafoneLogin(home) {
		r.Kind = "vodafone"
		return r.loginVodafone()
	}
	r.Kind = "huawei"
	cnt, _, err := r.postForm("/asp/GetRandCount.asp", url.Values{})
	if err != nil {
		return fmt.Errorf("الراوتر مردش على طلب الدخول: %v", err)
	}
	cnt = strings.TrimSpace(strings.TrimPrefix(cnt, "\ufeff"))
	if len(cnt) < 16 {
		return fmt.Errorf("الراوتر ده مش بيرد زي Huawei DN8245V/DG8045 (رمز الدخول ناقص) — جرّب زرار التشخيص وابعتلي النتيجة")
	}
	host := strings.TrimPrefix(strings.TrimPrefix(r.Base, "https://"), "http://")
	host = strings.Split(host, "/")[0]
	u, _ := url.Parse(r.Base)
	r.client.Jar.SetCookies(u, []*http.Cookie{
		{Name: "body", Value: "Language:english:id=-1", Domain: strings.Split(host, ":")[0], Path: "/"},
	})
	_, _, err = r.postForm("/login.cgi", url.Values{
		"UserName":     {r.User},
		"PassWord":     {base64.StdEncoding.EncodeToString([]byte(r.Pass))},
		"Language":     {"english"},
		"x.X_HW_Token": {cnt},
	})
	if err != nil {
		return fmt.Errorf("فشل إرسال بيانات الدخول: %v", err)
	}
	// Verify session on a page that only loads when authenticated.
	html, code, err := r.get("/html/bbsp/qosconfig/qosconfig.asp")
	if err != nil || code != 200 || looksLikeLogin(html) || !strings.Contains(html, "QosSmartList") {
		return fmt.Errorf("تسجيل الدخول فشل — راجع اسم المستخدم وكلمة سر الراوتر (اللي على ضهر الراوتر، مش باسورد الواي فاي)")
	}
	return nil
}

type WANConn struct {
	Domain  string // InternetGatewayDevice.WANDevice.1.WANConnectionDevice.7.WANPPPConnection.1
	Name    string // 7_TR069_INTERNET
	Service string // TR069_INTERNET / INTERNET
	Enabled bool
	Status  string
	ExtIP   string
	Page    string // page it was found on
	Token   string // onttoken of that page
}

var wanPages = []string{
	"/html/bbsp/wan/wan.asp",
	"/html/bbsp/wanconfig/wanconfig.asp",
	"/html/bbsp/waninfo/waninfo.asp",
	"/html/amp/waninfo/waninfo.asp",
}

var (
	domainRe = regexp.MustCompile(`InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.\d+\.WAN(?:PPP|IP)Connection\.\d+`)
	tokenRe  = regexp.MustCompile(`(?:id="hwonttoken"|name="onttoken")[^>]*value="([^"]+)"`)
	nameRe   = regexp.MustCompile(`\d+_(?:TR069_)?(?:IPTV_)?INTERNET[^\s"']*`)
)

// parseWAN extracts WAN connections from a Huawei ASP page. The firmware
// emits JS constructor calls whose argument lists contain the domain, name,
// service list, enable flag and external IP in varying order, so we scan a
// window around each domain occurrence instead of assuming fixed positions.
func parseWAN(html, page string) []WANConn {
	token := ""
	if m := tokenRe.FindStringSubmatch(html); m != nil {
		token = m[1]
	}
	seen := map[string]bool{}
	var out []WANConn
	for _, loc := range domainRe.FindAllStringIndex(html, -1) {
		domain := html[loc[0]:loc[1]]
		if seen[domain] {
			continue
		}
		seen[domain] = true
		start := loc[0] - 400
		if start < 0 {
			start = 0
		}
		end := loc[1] + 1200
		if end > len(html) {
			end = len(html)
		}
		win := html[start:end]
		c := WANConn{Domain: domain, Page: page, Token: token, Enabled: true}
		if m := nameRe.FindString(win); m != "" {
			c.Name = m
			c.Service = strings.TrimPrefix(m, strings.Split(m, "_")[0]+"_")
		}
		if strings.Contains(win, "TR069_INTERNET") {
			c.Service = "TR069_INTERNET"
		} else if c.Service == "" && strings.Contains(win, "INTERNET") {
			c.Service = "INTERNET"
		}
		// Enable flag: look for an explicit ,"0", / ,"1", right after domain-ish args,
		// or Enable fields. Default enabled; only mark disabled on clear evidence.
		if regexp.MustCompile(`(?i)enable["']?\s*[:=]\s*["']?0`).MatchString(win) {
			c.Enabled = false
		}
		// Positional form: Wan(domain, name, service, "0"|"1", status, ...)
		if m := regexp.MustCompile(`"(?:TR069_|IPTV_)?INTERNET"\s*,\s*"?([01])"?\s*,`).FindStringSubmatch(win); m != nil {
			c.Enabled = m[1] == "1"
		}
		for _, st := range []string{"Disconnected", "Connected", "Connecting", "Unconfigured"} {
			if strings.Contains(win, st) {
				c.Status = st
				break
			}
		}
		if c.Status == "Disconnected" || c.Status == "Unconfigured" {
			c.Enabled = false
		}
		if m := regexp.MustCompile(`\b(?:\d{1,3}\.){3}\d{1,3}\b`).FindAllString(win, -1); len(m) > 0 {
			for _, ip := range m {
				if !strings.HasPrefix(ip, "192.168.") && !strings.HasPrefix(ip, "10.") && ip != "0.0.0.0" && ip != "255.255.255.0" {
					c.ExtIP = ip
					break
				}
			}
		}
		out = append(out, c)
	}
	return out
}

// FindInternetWAN logs in (session must exist) and locates the internet WAN.
func (r *Router) FindInternetWAN() (*WANConn, []string, error) {
	if r.Kind == "vodafone" {
		w, err := r.findVodafoneWAN()
		return w, nil, err
	}
	var tried []string
	var candidates []WANConn
	for _, page := range wanPages {
		html, code, err := r.get(page)
		tried = append(tried, fmt.Sprintf("%s -> %d", page, code))
		if err != nil || code != 200 || looksLikeLogin(html) {
			continue
		}
		candidates = append(candidates, parseWAN(html, page)...)
		if len(candidates) > 0 {
			break
		}
	}
	if len(candidates) == 0 {
		return nil, tried, fmt.Errorf("دخلت الراوتر بس ملقيتش اتصال WAN في الصفحات المعروفة — دوس تشخيص وابعتلي النتيجة")
	}
	// Prefer enabled INTERNET/TR069_INTERNET PPP, then any INTERNET, then first.
	score := func(c WANConn) int {
		s := 0
		if strings.Contains(c.Service, "INTERNET") {
			s += 4
		}
		if strings.Contains(c.Domain, "WANPPPConnection") {
			s += 2
		}
		if c.Enabled {
			s++
		}
		if c.Status == "Connected" {
			s++
		}
		return s
	}
	best := candidates[0]
	for _, c := range candidates[1:] {
		if score(c) > score(best) {
			best = c
		}
	}
	return &best, tried, nil
}

// SetWANEnabled toggles the WAN connection through the firmware set.cgi and
// verifies by re-reading the page. Tries the x= form first, then y=.
func (r *Router) SetWANEnabled(w *WANConn, enable bool) error {
	if r.Kind == "vodafone" {
		return r.setVodafoneWAN(w, enable)
	}
	val := "0"
	if enable {
		val = "1"
	}
	dir := w.Page[:strings.LastIndex(w.Page, "/")+1]
	reqFile := strings.TrimPrefix(w.Page, "/")
	var lastErr error
	for _, key := range []string{"x", "y"} {
		// Fresh token each attempt.
		html, code, err := r.get(w.Page)
		if err == nil && code == 200 {
			if m := tokenRe.FindStringSubmatch(html); m != nil {
				w.Token = m[1]
			}
		}
		data := url.Values{
			key + ".Enable": {val},
			"x.X_HW_Token":  {w.Token},
		}
		path := fmt.Sprintf("%sset.cgi?%s=%s&RequestFile=%s", dir, key, url.QueryEscape(w.Domain), reqFile)
		body, code, err := r.postForm(path, data)
		if err != nil {
			lastErr = err
			continue
		}
		if code != 200 || looksLikeLogin(body) {
			lastErr = fmt.Errorf("set.cgi رد %d", code)
			continue
		}
		// Verify state flipped (best effort: page may lag).
		time.Sleep(600 * time.Millisecond)
		if now, _, err := r.FindInternetWAN(); err == nil && now.Domain == w.Domain {
			if now.Enabled == enable || (!enable && now.Status != "Connected") || (enable && now.Status == "Connected") {
				*w = *now
				return nil
			}
			lastErr = fmt.Errorf("الأمر اتبعت بس الحالة لسه %v/%s", now.Enabled, now.Status)
			continue
		}
		// Could not verify (e.g. internet down breaks nothing on LAN, but be lenient
		// on disconnect): accept the 200 from set.cgi.
		return nil
	}
	return fmt.Errorf("معرفتش %s اتصال الإنترنت: %v", map[bool]string{true: "أوصّل", false: "أفصل"}[enable], lastErr)
}

// Diagnose probes known pages after login and reports what answered.
func (r *Router) Diagnose() []string {
	if r.Kind == "vodafone" {
		return r.diagnoseVodafone()
	}
	var lines []string
	pages := append([]string{"/", "/html/bbsp/qosconfig/qosconfig.asp"}, wanPages...)
	for _, p := range pages {
		html, code, err := r.get(p)
		if err != nil {
			lines = append(lines, fmt.Sprintf("%s -> خطأ: %v", p, err))
			continue
		}
		marks := []string{}
		if strings.Contains(html, "WANPPPConnection") {
			marks = append(marks, "WANPPPConnection")
		}
		if strings.Contains(html, "TR069_INTERNET") {
			marks = append(marks, "TR069_INTERNET")
		}
		if tokenRe.MatchString(html) {
			marks = append(marks, "onttoken")
		}
		if looksLikeLogin(html) {
			marks = append(marks, "صفحة دخول")
		}
		lines = append(lines, fmt.Sprintf("%s -> %d (%d بايت) [%s]", p, code, len(html), strings.Join(marks, ", ")))
	}
	return lines
}
