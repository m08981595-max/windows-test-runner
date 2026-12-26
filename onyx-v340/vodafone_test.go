package main

import (
	"strings"
	"testing"
)

// Login page as served by the real router (shape only): orgusername form,
// JS mentioning outtimes/logined/error_string, no menu.shtml, no captcha
// element. Body words must never classify a failure.
const vfLoginPage = `<html><input id="orgusername" name="orgusername">` +
	`<input id="orgpassword" name="orgpassword">` +
	`<script>var error_string=(window.location.href.split('error='))[1];` +
	`if(error_string=="fail"){}else if(error_string=="outtimes"){}` +
	`else if(error_string=="logined"){}</script></html>`

const vfMenuPage = `<html><a href="menu.shtml">menu</a> main</html>`

func TestClassifyVodafoneLogin(t *testing.T) {
	cases := []struct {
		name, finalURL, body string
		code                 int
		want                 vodafoneLoginOutcome
	}{
		{"fail redirect", "https://192.168.1.1/page/login/login.html?error=fail", vfLoginPage, 200, vfOutcomeFail},
		{"outtimes redirect", "https://192.168.1.1/page/login/login.html?error=outtimes", vfLoginPage, 200, vfOutcomeOuttimes},
		{"logined redirect", "https://192.168.1.1/page/login/login.html?error=logined", vfLoginPage, 200, vfOutcomeLogined},
		{"login page no error param", "https://192.168.1.1/page/login/login.html", vfLoginPage, 200, vfOutcomeLoginPage},
		{"login_succ redirect", "https://192.168.1.1/page/login/login_succ.html", vfMenuPage, 200, vfOutcomeSuccess},
		{"session page", "https://192.168.1.1/index.html", vfMenuPage, 200, vfOutcomeSuccess},
		{"non-login 200", "https://192.168.1.1/", `<html>ok</html>`, 200, vfOutcomeSuccess},
		{"server error", "https://192.168.1.1/", ``, 500, vfOutcomeUnknown},
	}
	for _, c := range cases {
		if got := classifyVodafoneLogin(c.finalURL, c.body, c.code); got != c.want {
			t.Errorf("%s: classify = %v, want %v", c.name, got, c.want)
		}
	}
}

func TestVodafoneSessionPageDistinguishesLogin(t *testing.T) {
	if isVodafoneSessionPage(vfLoginPage) {
		t.Fatal("login page classified as session page")
	}
	// Even if a login page mentioned menu.shtml in JS, the login form wins.
	if isVodafoneSessionPage(vfLoginPage + "menu.shtml") {
		t.Fatal("login page with menu marker classified as session")
	}
	if !isVodafoneSessionPage(vfMenuPage) {
		t.Fatal("real menu page not classified as session")
	}
}

func TestVodafoneDiagSanitized(t *testing.T) {
	d := vodafoneDiag("https://192.168.1.1/page/login/login.html?error=fail&sid=secretcookie", vfLoginPage, 200)
	if !strings.Contains(d, "error=fail") || !strings.Contains(d, "200") {
		t.Fatalf("diag missing classification: %s", d)
	}
	if strings.Contains(d, "secretcookie") || strings.Contains(d, "sid=") {
		t.Fatalf("diag leaks query secrets: %s", d)
	}
}

func TestParseProfileDirectory(t *testing.T) {
	if got := parseProfileDirectory(`"C:\chrome.exe" --source-shortcut-location=taskbar`); got != "" {
		t.Fatalf("no profile arg = %q, want empty", got)
	}
	if got := parseProfileDirectory(`chrome.exe --profile-directory="Profile 2" --restore-last-session`); got != "Profile 2" {
		t.Fatalf("quoted profile = %q", got)
	}
	if got := parseProfileDirectory(`chrome.exe --profile-directory=Default`); got != "Default" {
		t.Fatalf("bare profile = %q", got)
	}
	args := relaunchArgs("Profile 2")
	if len(args) != 2 || args[0] != "--restore-last-session" || args[1] != "--profile-directory=Profile 2" {
		t.Fatalf("relaunch args = %v", args)
	}
	if args := relaunchArgs(""); len(args) != 1 || args[0] != "--restore-last-session" {
		t.Fatalf("relaunch args no profile = %v", args)
	}
}

func TestRouterTransportNeverProxies(t *testing.T) {
	tr := routerTransport()
	if tr.Proxy == nil {
		t.Fatal("Proxy func must be explicit")
	}
	u, err := tr.Proxy(nil)
	if err != nil || u != nil {
		t.Fatalf("router transport must bypass proxy, got %v %v", u, err)
	}
}
