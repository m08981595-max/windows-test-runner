package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"net/url"
	"regexp"
	"sort"
	"strings"
)

// Vodafone DSL firmware (Abdullah's router, fingerprinted 2026-12-25 from
// his PC): nginx, login page with orgusername/orgpassword fields, onlogin()
// posts username + SHA256(password) hex to /. Captcha is client-side only.
// This is a different protocol from the WE Huawei DN8245V login.cgi flow.

// isVodafoneLogin: either credential field alone is enough — a partial
// or variant login form must never be read as an authenticated page.
// No authenticated Vodafone page carries orgusername/orgpassword.
func isVodafoneLogin(html string) bool {
	return strings.Contains(html, "orgusername") || strings.Contains(html, "orgpassword")
}

// isVodafoneSessionPage: real authenticated page. The login page itself
// contains neither menu.shtml (verified on device 2026-12-25: 0 hits in
// the 19562-byte login page) nor a session; every protected path serves
// that same login page when logged out, so login-form presence decides.
func isVodafoneSessionPage(html string) bool {
	return !isVodafoneLogin(html) && strings.Contains(html, "menu.shtml")
}

// vodafoneLoginOutcome classifies a login POST response. Evidence from the
// router's own login.html (fetched 2026-12-25, no login attempt): failure
// is reported only via the redirect URL query — JS reads
// location.href.split('error=')[1] and compares fail/outtimes/logined.
// The body always contains those words in JS, so body matching (the old
// code) could never classify and always fell through to the generic
// message. Captcha: validateCodeForLogin() returns true when the
// INPUT_CAPTCHA1 element is absent, and the served page has no such
// element; the submitted form carries only username+password. So no
// captcha field is sent by a browser either — nothing to compute.
type vodafoneLoginOutcome int

const (
	vfOutcomeUnknown vodafoneLoginOutcome = iota
	vfOutcomeSuccess
	vfOutcomeFail     // error=fail: credentials rejected
	vfOutcomeOuttimes // error=outtimes: locked from too many attempts
	vfOutcomeLogined  // error=logined: another session active
	vfOutcomeLoginPage
)

// classifyVodafoneLogin: success requires positive evidence only —
// the login_succ redirect or a real session page (menu.shtml), and
// never when a login form is in the body. A bare 200, an unknown
// page, or a redirect back to a login path is NOT success: the old
// "200 and not the login form => success" fallthrough claimed a
// session whenever the router answered with anything unexpected,
// and every later WAN call then failed against the login page.
func classifyVodafoneLogin(finalURL, body string, code int) vodafoneLoginOutcome {
	path := ""
	if u, err := url.Parse(finalURL); err == nil {
		path = strings.ToLower(u.Path)
		switch u.Query().Get("error") {
		case "fail":
			return vfOutcomeFail
		case "outtimes":
			return vfOutcomeOuttimes
		case "logined":
			return vfOutcomeLogined
		}
	}
	// Login form in the body beats every URL hint, login_succ included.
	if isVodafoneLogin(body) {
		return vfOutcomeLoginPage
	}
	if code == 200 && strings.Contains(path, "login_succ") {
		return vfOutcomeSuccess
	}
	if code == 200 && isVodafoneSessionPage(body) {
		return vfOutcomeSuccess
	}
	// Redirected back to a login path (login.html, /login, …) with a
	// body we do not recognise: still a refused login, not a session.
	if strings.Contains(path, "login") {
		return vfOutcomeLoginPage
	}
	return vfOutcomeUnknown
}

// vodafoneDiag is a sanitized one-line diagnostic: status, final path and
// error param only, body size, marker presence. Never credentials,
// password hash, or cookies.
func vodafoneDiag(finalURL, body string, code int) string {
	path := finalURL
	if u, err := url.Parse(finalURL); err == nil {
		path = u.Path
		if e := u.Query().Get("error"); e != "" {
			path += "?error=" + e
		}
	}
	mark := func(name, needle string) string {
		if strings.Contains(body, needle) {
			return name + "=نعم"
		}
		return name + "=لا"
	}
	return fmt.Sprintf("[تشخيص: كود %d، الرابط النهائي %s، %d بايت، %s، %s، %s]",
		code, path, len(body),
		mark("صفحة-دخول", "orgusername"),
		mark("قائمة-رئيسية", "menu.shtml"),
		mark("كابتشا", `id="INPUT_CAPTCHA1"`))
}

// loginVodafone mimics the browser exactly (proven 2026-12-25: direct
// browser-form POST reached login_succ.html, bare app POST was returned
// the plain login page): Login() already did GET / (session cookies in
// jar), then POST / with Referer + browser UA (newRequest) and fields
// in form order username,password. No extra GET /index.html before POST.
func (r *Router) loginVodafone() error {
	sum := sha256.Sum256([]byte(r.Pass))
	body, code, finalURL, err := r.postFormOrdered("/", [][2]string{
		{"username", r.User},
		{"password", hex.EncodeToString(sum[:])},
	})
	if err != nil {
		return fmt.Errorf("فشل إرسال بيانات دخول Vodafone: %v", err)
	}
	diag := vodafoneDiag(finalURL, body, code)
	switch classifyVodafoneLogin(finalURL, body, code) {
	case vfOutcomeSuccess:
		return nil
	case vfOutcomeOuttimes:
		return fmt.Errorf("الراوتر قافل الدخول مؤقتًا من كتر المحاولات (error=outtimes) — استنى شوية وما تحاولش تاني دلوقتي %s", diag)
	case vfOutcomeLogined:
		return fmt.Errorf("في جلسة دخول شغالة أصلًا على الراوتر من متصفح/جهاز تاني (error=logined) — اقفل صفحة الراوتر من كل حتة وجرّب تاني %s", diag)
	case vfOutcomeFail:
		return fmt.Errorf("الراوتر رفض بيانات الدخول (error=fail) — اسم المستخدم أو كلمة السر المحفوظة مش مطابقة للي الراوتر عايزه دلوقتي؛ جرّب تدخل يدوي من المتصفح بنفس البيانات عشان نتأكد %s", diag)
	}
	// No explicit error param: verify by loading /index.html with the
	// session cookie, exactly like the browser would land.
	html, code2, final2, err := r.getFull("/index.html")
	if err == nil && code2 == 200 && isVodafoneSessionPage(html) {
		return nil
	}
	return fmt.Errorf("تسجيل دخول Vodafone فشل من غير تصنيف صريح من الراوتر %s وبعده %s — ابعتلي سطر التشخيص ده", diag, vodafoneDiag(final2, html, code2))
}

var linkRe = regexp.MustCompile(`[A-Za-z0-9_/.-]+\.(?:shtml|html|asp|cgi)(?:\?[A-Za-z0-9_=&.-]*)?`)
var formRe = regexp.MustCompile(`(?i)<form[^>]*>`)

// diagnoseVodafone dumps page/form structure after login so the WAN toggle
// endpoint can be implemented from evidence, not guessing. No credentials
// or page bodies are included.
func (r *Router) diagnoseVodafone() []string {
	lines := []string{"نوع الراوتر: Vodafone DSL (دخول SHA256)"}
	pages := []string{"/index.html", "/page/status/status_wannetwork.shtml",
		"/page/basicsetup/basic_WANServiceInfo.shtml", "/page/basicsetup/basic_lanipv4config.shtml"}
	seen := map[string]bool{}
	for _, p := range pages {
		html, code, finalURL, err := r.getFull(p)
		if err != nil {
			lines = append(lines, fmt.Sprintf("%s -> خطأ: %v", p, err))
			continue
		}
		// Honest classification: when logged out the router serves the
		// same login page (identical size) for every protected path —
		// that is "no session", not the requested page.
		kind := "صفحة عادية"
		if isVodafoneLogin(html) {
			kind = "صفحة الدخول (مفيش جلسة — الراوتر بيرد بيها على كل الصفحات المحمية)"
		} else if isVodafoneSessionPage(html) {
			kind = "صفحة جلسة حقيقية (قائمة رئيسية)"
		}
		lines = append(lines, fmt.Sprintf("%s -> %d (%d بايت) %s %s", p, code, len(html), kind, vodafoneDiag(finalURL, html, code)))
		if code != 200 || isVodafoneLogin(html) {
			continue
		}
		links := []string{}
		for _, l := range linkRe.FindAllString(html, -1) {
			if !seen[l] {
				seen[l] = true
				links = append(links, l)
			}
		}
		sort.Strings(links)
		if len(links) > 60 {
			links = links[:60]
		}
		if len(links) > 0 {
			lines = append(lines, "روابط: "+strings.Join(links, " | "))
		}
		for _, f := range formRe.FindAllString(html, -1) {
			lines = append(lines, "فورم: "+f)
		}
		// Input names hint at the WAN toggle fields.
		names := []string{}
		for _, m := range regexp.MustCompile(`(?i)<input[^>]*name="([^"]+)"`).FindAllStringSubmatch(html, -1) {
			names = append(names, m[1])
		}
		if len(names) > 0 {
			if len(names) > 40 {
				names = names[:40]
			}
			lines = append(lines, "حقول: "+strings.Join(names, ", "))
		}
	}
	return lines
}

// --- Vodafone WAN toggle, from the router's own status_wannetwork page:
// uiPppManualDisconnect/Connect POST to /cgi-bin/setup.cgi with field
// <WANPPPConnection path>X_TRI_ManualConnect = 2 (disconnect) / 1 (connect).

type vodafoneWAN struct {
	Path, Name, Status, ExtIP string
}

// The firmware's own typo is G_wanConnction; accept the corrected
// spelling and any index variable too, with either quote style.
var vfFieldRe = regexp.MustCompile("G_wan(?:Connction|Connection)\\[[^\\]]+\\]\\.(Path|Name|ConnectionStatus|ExternalIPAddress)\\s*=\\s*[`\"']([^`\"']*)")

func parseVodafoneWAN(html string) []vodafoneWAN {
	var out []vodafoneWAN
	byPath := map[string]int{} // Path -> index in out (merge repeats)
	cur := -1
	for _, m := range vfFieldRe.FindAllStringSubmatch(html, -1) {
		if m[1] == "Path" {
			if i, ok := byPath[m[2]]; ok {
				cur = i // same connection repeated on the page
				continue
			}
			out = append(out, vodafoneWAN{Path: m[2]})
			cur = len(out) - 1
			byPath[m[2]] = cur
			continue
		}
		if cur < 0 {
			continue
		}
		// Later non-empty values win; an empty repeat must not erase
		// a name/status/IP already read for this connection.
		switch m[1] {
		case "Name":
			if m[2] != "" {
				out[cur].Name = m[2]
			}
		case "ConnectionStatus":
			if m[2] != "" {
				out[cur].Status = m[2]
			}
		case "ExternalIPAddress":
			if m[2] != "" {
				out[cur].ExtIP = m[2]
			}
		}
	}
	return out
}

// vodafoneWANScore ranks a WAN entry as THE internet connection.
// Identity beats state: the R_PTM entry is the DSL internet uplink
// and must be found even while Disconnected with no external IP —
// that is exactly the state after a manual disconnect, when the
// reconnect flow goes looking for it. The old rule (Connected +
// ExtIP only) lost it then, and could pick a connected TR069/ETH
// management entry instead of the disconnected R_PTM.
func vodafoneWANScore(w vodafoneWAN) int {
	name := strings.ToUpper(w.Name)
	score := 0
	switch {
	case strings.Contains(name, "R_PTM"):
		score += 100
	case strings.Contains(name, "PTM"):
		score += 60
	}
	if strings.Contains(name, "INTERNET") {
		score += 40
	}
	// Management/voice/TV entries are not the internet uplink. An
	// INTERNET+TR069 entry stays selectable (it may be the only
	// uplink on ETH-fed firmware), just below a plain INTERNET one.
	for _, bad := range []string{"VOIP", "IPTV", "MGMT", "MANAGEMENT"} {
		if strings.Contains(name, bad) {
			score -= 60
		}
	}
	if strings.Contains(name, "TR069") {
		if strings.Contains(name, "INTERNET") {
			score -= 10
		} else {
			score -= 60
		}
	}
	if strings.Contains(w.Path, "WANPPPConnection") {
		score += 5
	} else if strings.Contains(w.Path, "WANIPConnection") {
		score += 2
	}
	// State is only a tiebreaker between same-identity entries; it
	// can never outrank R_PTM identity (100) above.
	switch {
	case strings.EqualFold(w.Status, "Connected"):
		score += 20
	case strings.EqualFold(w.Status, "Connecting"):
		score += 5
	}
	if ip := strings.TrimSpace(w.ExtIP); ip != "" && ip != "0.0.0.0" {
		score += 10
	}
	return score
}

// selectVodafoneWAN picks the internet WAN from a parsed list, in
// any connection state. Entries without a Path cannot be toggled
// and are skipped. ok=false only when no toggleable entry exists.
func selectVodafoneWAN(list []vodafoneWAN) (vodafoneWAN, bool) {
	best, bestScore, found := vodafoneWAN{}, 0, false
	for _, w := range list {
		if strings.TrimSpace(w.Path) == "" {
			continue
		}
		if s := vodafoneWANScore(w); !found || s > bestScore {
			best, bestScore, found = w, s, true
		}
	}
	if found && strings.TrimSpace(best.ExtIP) == "0.0.0.0" {
		best.ExtIP = "" // disconnected placeholder, not a real address
	}
	return best, found
}

func (r *Router) vodafoneWANList() ([]vodafoneWAN, error) {
	html, code, err := r.get("/page/status/status_wannetwork.shtml")
	if err != nil || code != 200 || isVodafoneLogin(html) {
		return nil, fmt.Errorf("معرفتش أقرا صفحة حالة WAN (كود %d)", code)
	}
	return parseVodafoneWAN(html), nil
}

func (r *Router) findVodafoneWAN() (*WANConn, error) {
	list, err := r.vodafoneWANList()
	if err != nil {
		return nil, err
	}
	w, ok := selectVodafoneWAN(list)
	if !ok {
		return nil, fmt.Errorf("ملقيتش أي اتصال WAN قابل للتحكم في الراوتر (%d اتصال في الصفحة)", len(list))
	}
	return &WANConn{Domain: w.Path, Name: w.Name, Service: "INTERNET",
		Enabled: strings.EqualFold(w.Status, "Connected") || strings.EqualFold(w.Status, "Connecting"),
		Status:  w.Status, ExtIP: w.ExtIP,
		Page: "/page/status/status_wannetwork.shtml"}, nil
}

func (r *Router) setVodafoneWAN(w *WANConn, enable bool) error {
	action := "2" // manual disconnect
	if enable {
		action = "1" // manual connect
	}
	path := w.Domain
	if !strings.HasSuffix(path, ".") {
		path += "."
	}
	body, code, finalURL, err := r.postFormFull("/cgi-bin/setup.cgi?page/status/status_wannetwork.shtml",
		url.Values{path + "X_TRI_ManualConnect": {action}})
	if err != nil {
		return err
	}
	if code != 200 {
		return fmt.Errorf("setup.cgi رد %d", code)
	}
	// A 200 carrying the login page (or an error= login redirect)
	// means the session died and the toggle never landed — that is
	// a failure the reconnect loop must see so it re-logs in, not
	// a silent success with the WAN left in its old state.
	if outcome := classifyVodafoneLogin(finalURL, body, code); outcome == vfOutcomeLoginPage ||
		outcome == vfOutcomeFail || outcome == vfOutcomeOuttimes || outcome == vfOutcomeLogined {
		return fmt.Errorf("جلسة الراوتر انتهت وأمر %s ما اتنفذش (setup.cgi رجّع صفحة الدخول) %s",
			map[bool]string{true: "التوصيل", false: "الفصل"}[enable], vodafoneDiag(finalURL, body, code))
	}
	return nil
}
