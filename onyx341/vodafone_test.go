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
		// A bare 200 with no session evidence is NOT success.
		{"non-login 200", "https://192.168.1.1/", `<html>ok</html>`, 200, vfOutcomeUnknown},
		{"server error", "https://192.168.1.1/", ``, 500, vfOutcomeUnknown},
		// Login form beats even a login_succ URL.
		{"login_succ but login form", "https://192.168.1.1/page/login/login_succ.html", vfLoginPage, 200, vfOutcomeLoginPage},
		// Redirect back to a login path, unrecognised body: refused.
		{"login redirect unknown body", "https://192.168.1.1/page/login/login.html", `<html>wait</html>`, 200, vfOutcomeLoginPage},
		// Either credential field alone marks the login page.
		{"partial login form", "https://192.168.1.1/", `<input id="orgpassword">`, 200, vfOutcomeLoginPage},
		{"error param beats session body", "https://192.168.1.1/page/login/login.html?error=fail", vfMenuPage, 200, vfOutcomeFail},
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

// The reconnect-after-disconnect case: R_PTM is Disconnected with no
// external IP, while a TR069/ETH entry is Connected. The R_PTM entry
// must still be selected — identity beats connection state.
func TestSelectVodafoneWANDisconnectedPTM(t *testing.T) {
	list := []vodafoneWAN{
		{Path: "InternetGatewayDevice.WANDevice.2.WANConnectionDevice.1.WANPPPConnection.1.",
			Name: "Internet_Tr069_ETH1", Status: "Connected", ExtIP: "10.0.0.2"},
		{Path: "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.",
			Name: "R_PTM3", Status: "Disconnected", ExtIP: ""},
	}
	w, ok := selectVodafoneWAN(list)
	if !ok || w.Name != "R_PTM3" || w.Status != "Disconnected" {
		t.Fatalf("disconnected R_PTM not selected: %+v ok=%v", w, ok)
	}
	// 0.0.0.0 placeholder is normalised away, entry still found.
	list[1].ExtIP = "0.0.0.0"
	w, ok = selectVodafoneWAN(list)
	if !ok || w.Name != "R_PTM3" || w.ExtIP != "" {
		t.Fatalf("R_PTM with 0.0.0.0 not selected cleanly: %+v ok=%v", w, ok)
	}
}

func TestSelectVodafoneWANVariants(t *testing.T) {
	// Connected R_PTM (the normal case) still wins.
	w, ok := selectVodafoneWAN([]vodafoneWAN{
		{Path: "a.WANPPPConnection.1.", Name: "R_PTM3", Status: "Connected", ExtIP: "102.185.77.69"},
		{Path: "b.WANPPPConnection.1.", Name: "Internet_Tr069_ETH1", Status: "Disconnected"},
	})
	if !ok || w.Name != "R_PTM3" {
		t.Fatalf("connected R_PTM: %+v ok=%v", w, ok)
	}
	// No PTM at all: plain INTERNET beats TR069-only and VOIP.
	w, ok = selectVodafoneWAN([]vodafoneWAN{
		{Path: "a.WANPPPConnection.1.", Name: "TR069_ETH1", Status: "Connected", ExtIP: "10.0.0.2"},
		{Path: "b.WANPPPConnection.1.", Name: "VOIP_PTM", Status: "Connected", ExtIP: "10.0.0.3"},
		{Path: "c.WANPPPConnection.1.", Name: "INTERNET_ETH1", Status: "Disconnected"},
	})
	if !ok || w.Name != "INTERNET_ETH1" {
		t.Fatalf("internet fallback: %+v ok=%v", w, ok)
	}
	// Only a disconnected entry: still returned (reconnect needs it).
	w, ok = selectVodafoneWAN([]vodafoneWAN{
		{Path: "a.WANPPPConnection.1.", Name: "R_PTM3", Status: "Disconnected"},
	})
	if !ok || w.Name != "R_PTM3" {
		t.Fatalf("only disconnected entry: %+v ok=%v", w, ok)
	}
	// No toggleable entry (empty paths / empty list): not found.
	if _, ok = selectVodafoneWAN(nil); ok {
		t.Fatal("empty list must not select")
	}
	if _, ok = selectVodafoneWAN([]vodafoneWAN{{Name: "R_PTM3", Status: "Connected"}}); ok {
		t.Fatal("path-less entry must not select")
	}
}

// Parse + select end to end on a disconnected-R_PTM status page,
// including a repeated Path block (firmware repeats connections).
func TestParseAndSelectVodafoneWANDisconnected(t *testing.T) {
	html := "G_wanConnction[index].Path = \"InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.\";\n" +
		"G_wanConnction[index].Name = \"R_PTM3\";\n" +
		"G_wanConnction[index].ExternalIPAddress = \"\";\n" +
		"G_wanConnction[index].ConnectionStatus = \"Disconnected\";\n" +
		"G_wanConnction[index].Path = \"InternetGatewayDevice.WANDevice.2.WANConnectionDevice.1.WANPPPConnection.1.\";\n" +
		"G_wanConnction[index].Name = \"Internet_Tr069_ETH1\";\n" +
		"G_wanConnction[index].ExternalIPAddress = \"10.0.0.2\";\n" +
		"G_wanConnction[index].ConnectionStatus = \"Connected\";\n" +
		// Repeat of the first connection with empty fields must merge,
		// not duplicate or erase.
		"G_wanConnction[index].Path = \"InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.\";\n" +
		"G_wanConnction[index].Name = \"\";\n"
	list := parseVodafoneWAN(html)
	if len(list) != 2 {
		t.Fatalf("want 2 merged entries, got %d: %+v", len(list), list)
	}
	w, ok := selectVodafoneWAN(list)
	if !ok || w.Name != "R_PTM3" || w.Status != "Disconnected" {
		t.Fatalf("want disconnected R_PTM3, got %+v ok=%v", w, ok)
	}
}
