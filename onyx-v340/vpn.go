package main

// "قريب من VPN" layers, all free and account-free:
//  1. Tor with a chosen exit country (system SOCKS proxy for browsers/apps
//     that honour Windows proxy settings) — real country change, slower.
//  2. Cloudflare WARP if installed (fast, IP becomes Cloudflare's).
//  3. Fast / ad-blocking DNS.
// Plus leak checks (IPv4/IPv6/country/ISP/ping) so every layer is verified,
// not just claimed.

import (
	"archive/tar"
	"bufio"
	"compress/gzip"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"strconv"
	"strings"
	"sync"
	"time"
)

const torBundleURL = "https://archive.torproject.org/tor-package-archive/torbrowser/16.0.4/tor-expert-bundle-windows-x86_64-16.0.4.tar.gz"
const torSocksAddr = "127.0.0.1:9050"

var (
	torMu  sync.Mutex
	torCmd *exec.Cmd
)

// Injectable for tests: the stop path must notify browsers and kill any
// orphan tor.exe even when this process did not start Tor (app restart /
// self-install while Tor was running left the browser on the Tor exit).
var proxyRefreshFn = refreshProxySettings
var killTorProcessesFn = killTorProcesses

func killTorProcesses() {
	if runtime.GOOS != "windows" {
		return
	}
	k := hiddenCommand("taskkill", "/IM", "tor.exe", "/F")
	hideWindow(k)
	_ = k.Run()
}

func appDir() string {
	dir, err := os.UserConfigDir()
	if err != nil {
		dir = "."
	}
	d := filepath.Join(dir, "ONYX-IP-Changer")
	_ = os.MkdirAll(d, 0o700)
	return d
}

// warpPausedByTor: WARP was connected when Tor country mode started, so we
// disconnected it (its Egypt exit was masking the Tor exit in the browser,
// device evidence 2026-12-25) and must reconnect it when Tor stops.
var warpPausedByTor bool

func warpConnected() bool {
	cli := warpCLI()
	if cli == "" {
		return false
	}
	cmd := hiddenCommand(cli, "status")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	return err == nil && parseWarpConnected(string(out))
}

// countryMatches is the success gate: a chosen country is claimed only when
// the verified exit country code equals it (empty choice = any country).
func countryMatches(chosen, verifiedCode string) bool {
	return chosen == "" || strings.EqualFold(chosen, verifiedCode)
}

func torExePath() string {
	candidates := []string{
		filepath.Join(appDir(), "tor", "tor", "tor.exe"),
		filepath.Join(appDir(), "tor", "tor.exe"),
		"tor.exe",
	}
	if exe, err := os.Executable(); err == nil {
		candidates = append(candidates, filepath.Join(filepath.Dir(exe), "tor.exe"))
	}
	for _, c := range candidates {
		if _, err := os.Stat(c); err == nil {
			return c
		}
	}
	if p, err := exec.LookPath("tor"); err == nil {
		return p
	}
	return ""
}

// downloadTor fetches the official Tor expert bundle (~23MB) once.
func downloadTor() error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("تنزيل Tor التلقائي لويندوز بس")
	}
	st.logf("بنزّل Tor الرسمي (حوالي 23 ميجا، مرة واحدة بس)…")
	resp, err := (&http.Client{Timeout: 5 * time.Minute}).Get(torBundleURL)
	if err != nil {
		return fmt.Errorf("فشل تنزيل Tor: %v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return fmt.Errorf("سيرفر Tor رد %d", resp.StatusCode)
	}
	gz, err := gzip.NewReader(resp.Body)
	if err != nil {
		return err
	}
	dest := filepath.Join(appDir(), "tor")
	_ = os.MkdirAll(dest, 0o700)
	tr := tar.NewReader(gz)
	for {
		hdr, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return err
		}
		name := filepath.Clean(hdr.Name)
		if strings.HasPrefix(name, "..") {
			continue
		}
		target := filepath.Join(dest, name)
		if hdr.Typeflag == tar.TypeDir {
			_ = os.MkdirAll(target, 0o700)
			continue
		}
		if hdr.Typeflag != tar.TypeReg {
			continue
		}
		_ = os.MkdirAll(filepath.Dir(target), 0o700)
		f, err := os.Create(target)
		if err != nil {
			return err
		}
		_, err = io.Copy(f, io.LimitReader(tr, 200<<20))
		f.Close()
		if err != nil {
			return err
		}
	}
	if torExePath() == "" {
		return fmt.Errorf("Tor اتنزل بس ملقيتش tor.exe جواه")
	}
	st.logf("✓ Tor جاهز")
	return nil
}

var torCountries = map[string]string{
	"": "أي بلد", "us": "أمريكا", "de": "ألمانيا", "nl": "هولندا",
	"fr": "فرنسا", "gb": "بريطانيا", "ch": "سويسرا", "se": "السويد",
	"ca": "كندا", "jp": "اليابان", "sg": "سنغافورة", "ae": "الإمارات",
}

type torResult struct {
	IP          string
	Country     string // verified exit country, never just the chosen one
	CountryCode string
	Verified    bool // exit country verified through the Tor SOCKS tunnel
}

// startTor launches tor with the chosen exit country, pauses WARP (its exit
// masks Tor's in the browser), points the Windows system proxy at Tor,
// verifies the proxy actually landed in the registry, and verifies the
// exit country through the same SOCKS tunnel the browser is directed to.
// Success is claimed only for the verified country.
func startTor(country string) (torResult, error) {
	torMu.Lock()
	defer torMu.Unlock()
	if torCmd != nil && torCmd.Process != nil {
		return torResult{}, fmt.Errorf("Tor شغال أصلًا — وقّفه الأول لو عايز تغيّر البلد")
	}
	exe := torExePath()
	if exe == "" {
		if err := downloadTor(); err != nil {
			return torResult{}, err
		}
		exe = torExePath()
	}
	if runtime.GOOS == "windows" {
		killTorProcessesFn()
		time.Sleep(500 * time.Millisecond)
	}
	if country != "" {
		if _, ok := torCountries[country]; !ok {
			return torResult{}, fmt.Errorf("بلد مش مدعومة: %s", country)
		}
	}
	dataDir := filepath.Join(appDir(), "tor-data")
	_ = os.MkdirAll(dataDir, 0o700)
	var geoArgs []string
	for _, dir := range []string{filepath.Dir(exe), filepath.Join(filepath.Dir(exe), "..", "data"), filepath.Join(appDir(), "tor", "data")} {
		if len(geoArgs) > 0 {
			break
		}
		if g := filepath.Join(dir, "geoip"); fileExists(g) {
			geoArgs = append(geoArgs, "--GeoIPFile", g)
			if g6 := filepath.Join(dir, "geoip6"); fileExists(g6) {
				geoArgs = append(geoArgs, "--GeoIPv6File", g6)
			}
		}
	}
	// torArgs adds safe circuit tuning + loopback control port (NEWNYM).
	args := torArgs(dataDir, country, geoArgs)
	if country != "" && len(geoArgs) == 0 {
		st.logf("⚠ ملقيتش ملفات GeoIP بتاعة Tor جنب tor.exe — اختيار بلد الخروج {%s} من غيرها مش مضمون، والتحقق بعد التشغيل هو الحكم", country)
	} else if country != "" {
		st.logf("Tor: ExitNodes {%s} + GeoIPExcludeUnknown مع ملف GeoIP %s", country, geoArgs[1])
	}
	st.logf("تظبيط دوائر Tor: مهلة بناء 30 ثانية بتتعلم من الواقع، وتجديد دائرة للتدفقات الجديدة بعد 5 دقائق — من غير لمس حشو الاتصال (ConnectionPadding) عشان ما نضعفش التخفي")
	if warpConnected() {
		st.logf("WARP شغال وبيغطي بلد خروج Tor في المتصفح — بوقّفه مؤقتًا وهرجّعه لما Tor يقف")
		if _, err := warpAction("disconnect"); err != nil {
			st.logf("⚠ معرفتش أوقف WARP: %v — البلد اللي المتصفح شايفها ممكن تفضل بلد WARP", err)
		} else {
			warpPausedByTor = true
		}
	}
	if killSwitchSettingOn() {
		if err := applyKillSwitch(exe); err != nil {
			st.logf("⚠ Kill switch ما اتطبقش (%v) — Tor هيشتغل من غيره، فخلي بالك إن التسريب بره Tor مش محظور بالفايروول دلوقتي", err)
		}
	}
	cmd := hiddenCommand(exe, args...)
	hideWindow(cmd)
	if out, err := cmd.StdoutPipe(); err == nil {
		cmd.Stderr = cmd.Stdout
		go func() {
			sc := bufio.NewScanner(out)
			sc.Buffer(make([]byte, 65536), 65536)
			for sc.Scan() {
				line := sc.Text()
				if strings.Contains(line, "Bootstrapped") || strings.Contains(line, "[warn]") || strings.Contains(line, "[err]") {
					st.logf("Tor: %s", line)
				}
			}
		}()
	}
	if err := cmd.Start(); err != nil {
		return torResult{}, fmt.Errorf("معرفتش أشغّل Tor: %v", err)
	}
	torCmd = cmd
	setTorCountryState(country)
	name := torCountries[country]
	st.logf("Tor بيتصل (بلد الخروج: %s) — أول مرة ممكن ياخد دقيقة…", name)
	deadline := time.Now().Add(240 * time.Second)
	for time.Now().Before(deadline) {
		if ip, err := socksPublicIP(torSocksAddr); err == nil {
			setWebRTCLeakBlock(true)
			if err := setSystemProxy(true); err != nil || !verifySystemProxy() {
				// Browser would not exit via Tor: do not claim success.
				st.logf("✗ Tor اشتغل بس بروكسي ويندوز ما اتطبقش فعليًا (%v) — المتصفح مش هيطلع من Tor، فوقفّته بدل ما أدّعي نجاح كداب", err)
				setWebRTCLeakBlock(false)
				_ = cmd.Process.Kill()
				torCmd = nil
				if err := restoreKillSwitch(); err != nil {
					st.logf("⚠ استرجاع الفايروول بعد فشل Tor: %v — دوس الاسترجاع الطارئ من قسم الحماية", err)
				}
				resumeWarpAfterTor()
				return torResult{}, fmt.Errorf("بروكسي ويندوز ما اتطبقش — المتصفح مش هيطلع من Tor")
			}
			st.logf("✓ بروكسي ويندوز اتطبق واتأكدت منه في الريجستري (socks=%s) وبعت إشعار تغيير للمتصفحات", torSocksAddr)
			// Pin Chrome/Edge by managed policy: an extension with the
			// "proxy" permission (Touch VPN on device) overrides the
			// system proxy, but policy outranks extensions. socks5 =
			// remote DNS, fixing the socks4 local-DNS leak.
			if exts, perr := applyBrowserProxyPolicy(); perr != nil {
				st.logf("⚠ معرفتش أثبّت بروكسي المتصفح بالسياسة (%v) — إضافة VPN في المتصفح ممكن تغطي Tor وتطلّعك من بلدك", perr)
			} else {
				st.logf("✓ ثبّت بروكسي Chrome/Edge بسياسة socks5://%s (DNS بيتحل من بعيد، ومفيش إضافة تقدر تغطيه)", torSocksAddr)
				for _, e := range exts {
					st.logf("⚠ إضافة عندها صلاحية بروكسي: %s — السياسة بتاعتنا أقوى منها طول ما Tor شغال، وهرجّع كل حاجة زي ما كانت لما يقف", e)
				}
			}
			res := torResult{IP: ip}
			// Verify, and if the first circuit exits in the wrong
			// country (device 2026-12-26: DE first despite
			// ExitNodes {us} — Tor's GeoIP and the checkers'
			// databases disagree on some relays), rebuild circuits
			// with NEWNYM and re-verify before declaring anything.
			for attempt := 1; attempt <= 3; attempt++ {
				info, err := socksIPInfoFor(country)
				if err == nil && info.CountryCode != "" {
					res.IP, res.Country, res.CountryCode, res.Verified = info.IP, info.Country, info.CountryCode, true
					if countryMatches(country, info.CountryCode) {
						st.logf("✓ اتأكدت من بلد الخروج فعليًا: %s %s بـIP %s", info.Country, info.City, info.IP)
						break
					}
					st.logf("⚠ الخروج الحالي %s بـIP %s مش %s (محاولة %d/3) — ببني دوائر جديدة بـNEWNYM وبعيد التحقق بدل ما أسلّمك بلد غلط", info.Country, info.IP, name, attempt)
				} else {
					st.logf("⚠ معرفتش أتحقق من بلد الخروج (%v) — IP الخروج %s، والبلد غير مؤكدة", err, ip)
					break
				}
				if attempt == 3 {
					st.logf("✗ تحقق البلد فشل بعد 3 محاولات: اخترت %s بس الخروج الفعلي %s بـIP %s — مش هقول إن %s شغالة، دوس «هوية جديدة» أو غيّر البلد", name, res.Country, res.IP, name)
					break
				}
				if err := signalNewnym(); err != nil {
					st.logf("⚠ NEWNYM فشل (%v) — الخروج فضل %s", err, res.Country)
					break
				}
				time.Sleep(6 * time.Second)
			}
			if v6 := fetchIPv6(); v6 != "" {
				st.logf("⚠ جهازك عنده IPv6 ظاهر (%s) — مواقع بتعرض IPv6 ممكن توري مكانك الحقيقي جنب IP الخروج", v6)
			}
			// Chrome/Edge read managed proxy policy only at startup, so a
			// running browser keeps the old route until restarted. Restart
			// it ourselves (graceful, tabs restored) instead of asking
			// Abdullah to close/reopen manually.
			for _, line := range restartBrowsersForPolicy() {
				st.logf("%s", line)
			}
			return res, nil
		}
		time.Sleep(3 * time.Second)
	}
	_ = cmd.Process.Kill()
	torCmd = nil
	if err := restoreKillSwitch(); err != nil {
		st.logf("⚠ استرجاع الفايروول بعد فشل Tor: %v — دوس الاسترجاع الطارئ من قسم الحماية", err)
	}
	return torResult{}, fmt.Errorf("Tor موصلش في 4 دقائق — شوف سطور Tor في اللوج، وجرّب أي بلد")
}

func resumeWarpAfterTor() {
	if !warpPausedByTor {
		return
	}
	warpPausedByTor = false
	if _, err := warpAction("connect"); err != nil {
		st.logf("⚠ معرفتش أرجّع WARP زي ما كان: %v", err)
	} else {
		st.logf("✓ رجّعت WARP زي ما كان قبل Tor")
	}
}

func stopTor() error {
	torMu.Lock()
	defer torMu.Unlock()
	setTorCountryState("")
	if currentMode() == modePrivacy {
		// Clear the mode AND its checks: stale privacy checks must
		// never outlive the mode they described.
		setModeState(modeNone, nil)
	}
	setWebRTCLeakBlock(false)
	if err := restoreBrowserProxyPolicy(); err != nil {
		st.logf("⚠ استرجاع سياسة بروكسي المتصفح: %v", err)
	}
	_ = setSystemProxy(false) // includes the browser change notification
	wasChild := torCmd != nil && torCmd.Process != nil
	if wasChild {
		_ = torCmd.Process.Kill()
		torCmd = nil
	}
	// Always sweep tor.exe: after an app restart/self-install the running
	// Tor is an orphan this process has no handle on, and leaving it alive
	// keeps an already-open browser on the Tor exit country after "stop".
	killTorProcessesFn()
	if err := restoreKillSwitch(); err != nil {
		st.logf("⚠ استرجاع الفايروول بعد إيقاف Tor فشل: %v — دوس الاسترجاع الطارئ من قسم الحماية عشان النت يرجع طبيعي", err)
	}
	// Policy was restored above; a running browser still holds the Tor
	// policy until restarted, so restart it gracefully (tabs restored).
	for _, line := range restartBrowsersForPolicy() {
		st.logf("%s", line)
	}
	resumeWarpAfterTor()
	if wasChild {
		st.logf("✓ Tor وقف والبروكسي اتشال")
	} else {
		st.logf("✓ شلت البروكسي وقفلت أي tor.exe شغال احتياطيًا")
	}
	return nil
}

func fileExists(p string) bool { _, err := os.Stat(p); return err == nil }

// setSystemProxy toggles the Windows WinINET proxy (Chrome/Edge/most apps).
func setSystemProxy(on bool) error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("بروكسي النظام لويندوز بس")
	}
	key := `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
	enable := "0"
	if on {
		enable = "1"
		if out, err := hiddenCommand("reg", "add", key, "/v", "ProxyServer", "/t", "REG_SZ", "/d", "socks="+torSocksAddr, "/f").CombinedOutput(); err != nil {
			return fmt.Errorf("%s", strings.TrimSpace(string(out)))
		}
	}
	out, err := hiddenCommand("reg", "add", key, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", enable, "/f").CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	if on {
		// Bypass list: "<local>" only, plus the YouTube streaming
		// domains when the user enabled the streaming bypass (never
		// in devil/account modes — see effectiveBypassForPolicy).
		c := hiddenCommand("reg", "add", key, "/v", "ProxyOverride", "/t", "REG_SZ", "/d", systemProxyOverrideValue(effectiveBypassForPolicy()), "/f")
		hideWindow(c)
		_ = c.Run()
	}
	proxyRefreshFn()
	return nil
}

// parseProxySettings reads ProxyEnable/ProxyServer reg-query output.
func parseProxySettings(enableOut, serverOut string) (bool, string) {
	enabled := strings.Contains(enableOut, "0x1")
	server := ""
	if m := regexp.MustCompile(`ProxyServer\s+REG_SZ\s+(.+)`).FindStringSubmatch(serverOut); m != nil {
		server = strings.TrimSpace(m[1])
	}
	return enabled, server
}

// verifySystemProxy proves the browser is actually directed at Tor, instead
// of trusting that the registry write worked.
func verifySystemProxy() bool {
	if runtime.GOOS != "windows" {
		return false
	}
	key := `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
	en, _ := hiddenCommand("reg", "query", key, "/v", "ProxyEnable").CombinedOutput()
	sv, _ := hiddenCommand("reg", "query", key, "/v", "ProxyServer").CombinedOutput()
	enabled, server := parseProxySettings(string(en), string(sv))
	return enabled && strings.Contains(server, torSocksAddr)
}

// socksPublicIP fetches the public IP through a SOCKS5 proxy (remote DNS).
func socksPublicIP(proxyAddr string) (string, error) {
	conn, err := socks5Dial(proxyAddr, "api.ipify.org", 80)
	if err != nil {
		return "", err
	}
	defer conn.Close()
	_ = conn.SetDeadline(time.Now().Add(20 * time.Second))
	fmt.Fprintf(conn, "GET / HTTP/1.0\r\nHost: api.ipify.org\r\n\r\n")
	br := bufio.NewReader(conn)
	body := ""
	for {
		line, err := br.ReadString('\n')
		if err != nil {
			break
		}
		if strings.TrimSpace(line) == "" {
			rest, _ := io.ReadAll(io.LimitReader(br, 256))
			body = strings.TrimSpace(string(rest))
			break
		}
	}
	if net.ParseIP(body) == nil {
		return "", fmt.Errorf("رد غريب من فحص الـIP: %q", body)
	}
	return body, nil
}

func socks5Dial(proxyAddr, host string, port int) (net.Conn, error) {
	return socks5DialTimeout(proxyAddr, host, port, 20*time.Second)
}

func socks5DialTimeout(proxyAddr, host string, port int, timeout time.Duration) (net.Conn, error) {
	dialTimeout := 10 * time.Second
	if timeout < dialTimeout {
		dialTimeout = timeout
	}
	conn, err := net.DialTimeout("tcp", proxyAddr, dialTimeout)
	if err != nil {
		return nil, err
	}
	_ = conn.SetDeadline(time.Now().Add(timeout))
	if _, err := conn.Write([]byte{5, 1, 0}); err != nil {
		conn.Close()
		return nil, err
	}
	buf := make([]byte, 2)
	if _, err := io.ReadFull(conn, buf); err != nil || buf[0] != 5 || buf[1] != 0 {
		conn.Close()
		return nil, fmt.Errorf("البروكسي رفض الاتصال")
	}
	req := []byte{5, 1, 0, 3, byte(len(host))}
	req = append(req, []byte(host)...)
	var pb [2]byte
	binary.BigEndian.PutUint16(pb[:], uint16(port))
	req = append(req, pb[:]...)
	if _, err := conn.Write(req); err != nil {
		conn.Close()
		return nil, err
	}
	head := make([]byte, 4)
	if _, err := io.ReadFull(conn, head); err != nil {
		conn.Close()
		return nil, err
	}
	if head[1] != 0 {
		conn.Close()
		return nil, fmt.Errorf("SOCKS رد بكود %d", head[1])
	}
	var skip int
	switch head[3] {
	case 1:
		skip = 4
	case 3:
		l := make([]byte, 1)
		if _, err := io.ReadFull(conn, l); err != nil {
			conn.Close()
			return nil, err
		}
		skip = int(l[0])
	case 4:
		skip = 16
	}
	if _, err := io.CopyN(io.Discard, conn, int64(skip+2)); err != nil {
		conn.Close()
		return nil, err
	}
	_ = conn.SetDeadline(time.Time{})
	return conn, nil
}

// ---- Cloudflare WARP ----

func warpCLI() string {
	for _, p := range []string{
		`C:\Program Files\Cloudflare\Cloudflare WARP\warp-cli.exe`,
		`C:\Program Files (x86)\Cloudflare\Cloudflare WARP\warp-cli.exe`,
	} {
		if fileExists(p) {
			return p
		}
	}
	if p, err := exec.LookPath("warp-cli"); err == nil {
		return p
	}
	return ""
}

// ---- WARP service repair ----
// Device evidence 2026-12-26: CloudflareWARP service Disabled/Stopped,
// so warp-cli could not reach its daemon and speed mode silently fell
// back to direct. Speed mode (and the «شغّل خدمة WARP» button) now
// enable+start the service through one UAC prompt and verify, instead
// of reporting a dead WARP as a route.

type warpServiceInfo struct {
	Installed bool
	StartMode string // auto | manual | disabled | unknown
	State     string // running | stopped | unknown
}

// parseWarpService reads `sc qc` + `sc query` output.
func parseWarpService(qc, query string) warpServiceInfo {
	info := warpServiceInfo{StartMode: "unknown", State: "unknown"}
	if strings.Contains(qc, "CloudflareWARP") || strings.Contains(query, "CloudflareWARP") {
		info.Installed = true
	}
	switch {
	case strings.Contains(qc, "DISABLED"):
		info.StartMode = "disabled"
	case strings.Contains(qc, "AUTO_START"):
		info.StartMode = "auto"
	case strings.Contains(qc, "DEMAND_START"):
		info.StartMode = "manual"
	}
	switch {
	case strings.Contains(query, "RUNNING"):
		info.State = "running"
	case strings.Contains(query, "STOPPED"):
		info.State = "stopped"
	}
	return info
}

func warpServiceNow() warpServiceInfo {
	if runtime.GOOS != "windows" {
		return warpServiceInfo{StartMode: "unknown", State: "unknown"}
	}
	qc, _ := hiddenCommand("sc.exe", "qc", "CloudflareWARP").CombinedOutput()
	q, _ := hiddenCommand("sc.exe", "query", "CloudflareWARP").CombinedOutput()
	return parseWarpService(string(qc), string(q))
}

var (
	warpCacheMu  sync.Mutex
	warpCacheAt  time.Time
	warpCacheOn  bool
	warpCacheSvc warpServiceInfo
)

// warpStateCached avoids spawning warp-cli/sc on every 900ms UI poll.
func warpStateCached() (bool, warpServiceInfo) {
	warpCacheMu.Lock()
	defer warpCacheMu.Unlock()
	if time.Since(warpCacheAt) < 5*time.Second && !warpCacheAt.IsZero() {
		return warpCacheOn, warpCacheSvc
	}
	warpCacheOn = warpConnected()
	warpCacheSvc = warpServiceNow()
	warpCacheAt = time.Now()
	return warpCacheOn, warpCacheSvc
}

func warpCacheInvalidate() {
	warpCacheMu.Lock()
	warpCacheAt = time.Time{}
	warpCacheMu.Unlock()
}

// ensureWarpConnected makes WARP actually connected or says exactly
// why not: enables+starts the CloudflareWARP service elevated when it
// is disabled/stopped, then warp-cli connect, then status verify.
func ensureWarpConnected() (string, error) {
	defer warpCacheInvalidate()
	if warpCLI() == "" {
		return "", fmt.Errorf("WARP مش متثبت أصلًا — دوس زرار تنزيله الرسمي وثبّته مرة واحدة")
	}
	if warpConnected() {
		return "WARP متصل أصلًا ومتأكد من حالته", nil
	}
	svc := warpServiceNow()
	if svc.State != "running" {
		st.logf("⚠ خدمة CloudflareWARP حالتها %s وبدء تشغيلها %s — عشان كده warp-cli مش واصل للخدمة. بشغّلها بصلاحية مسؤول (هيظهر UAC مرة، دوس نعم)", svc.State, svc.StartMode)
		script := "sc.exe config CloudflareWARP start= auto; sc.exe start CloudflareWARP; Start-Sleep -Seconds 3; sc.exe query CloudflareWARP"
		if err := runElevatedPowerShell(script); err != nil {
			return "", fmt.Errorf("تشغيل خدمة WARP فشل أو UAC اترفض: %v", err)
		}
		deadline := time.Now().Add(25 * time.Second)
		for time.Now().Before(deadline) {
			if warpServiceNow().State == "running" {
				break
			}
			time.Sleep(2 * time.Second)
		}
		if warpServiceNow().State != "running" {
			return "", fmt.Errorf("خدمة CloudflareWARP لسه مش شغالة بعد محاولة التشغيل (الحالة %s) — افتح تطبيق Cloudflare WARP مرة بنفسك أو أعد تثبيته", warpServiceNow().State)
		}
		st.logf("✓ خدمة CloudflareWARP اشتغلت واتأكدت إنها running")
	}
	if _, err := warpAction("connect"); err != nil {
		return "", err
	}
	// warp-cli connect can take a few seconds to settle.
	for i := 0; i < 8; i++ {
		if warpConnected() {
			return "WARP اتصل واتأكدت من حالته (الخدمة شغالة)", nil
		}
		time.Sleep(2 * time.Second)
	}
	return "", fmt.Errorf("أمر connect اتبعت بس حالة WARP ما أكدتش الاتصال — افتح تطبيق WARP وشوف رسالته")
}

func warpAction(action string) (string, error) {
	cli := warpCLI()
	if cli == "" {
		return "", fmt.Errorf("WARP مش متثبت — دوس زرار تنزيله الرسمي وثبّته مرة واحدة")
	}
	var out []byte
	var err error
	for _, args := range [][]string{{"--accept-tos", action}, {action}} {
		cmd := hiddenCommand(cli, args...)
		hideWindow(cmd)
		out, err = cmd.CombinedOutput()
		if err == nil {
			break
		}
	}
	if err != nil {
		return "", fmt.Errorf("WARP: %s", strings.TrimSpace(string(out)))
	}
	time.Sleep(2 * time.Second)
	ip, _ := publicIPFn()
	st.logf("✓ WARP %s — الـIP دلوقتي: %s", map[string]string{"connect": "اتصل", "disconnect": "اتقطع"}[action], ip)
	if action == "disconnect" {
		st.logf("لو المتصفح المفتوح لسه عارض البلد القديمة، اعمل Reload أو اقفله وافتحه تاني")
	}
	return ip, nil
}

// ---- DNS ----

var dnsPresets = map[string][2]string{
	"cloudflare": {"1.1.1.1", "1.0.0.1"},
	"adguard":    {"94.140.14.14", "94.140.15.15"}, // بيحجب إعلانات
	"google":     {"8.8.8.8", "8.8.4.4"},
	"quad9":      {"9.9.9.9", "149.112.112.112"},
}

func parseAdapters(netshOut string) []string {
	var names []string
	for _, line := range strings.Split(netshOut, "\n") {
		f := strings.Fields(line)
		// Admin State | State | Type | Interface Name...
		if len(f) >= 4 && f[0] == "Enabled" && f[1] == "Connected" {
			names = append(names, strings.Join(f[3:], " "))
		}
	}
	return names
}

func setDNS(preset string) error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("تغيير DNS لويندوز بس")
	}
	out, err := hiddenCommand("netsh", "interface", "show", "interface").CombinedOutput()
	if err != nil {
		return fmt.Errorf("netsh: %v", err)
	}
	adapters := parseAdapters(string(out))
	if len(adapters) == 0 {
		return fmt.Errorf("ملقيتش كارت شبكة متصل")
	}
	for _, a := range adapters {
		var cmds [][]string
		if preset == "auto" {
			cmds = [][]string{{"interface", "ip", "set", "dns", "name=" + a, "dhcp"}}
		} else {
			p, ok := dnsPresets[preset]
			if !ok {
				return fmt.Errorf("DNS مش معروف: %s", preset)
			}
			cmds = [][]string{
				{"interface", "ip", "set", "dns", "name=" + a, "static", p[0]},
				{"interface", "ip", "add", "dns", "name=" + a, p[1], "index=2"},
			}
		}
		for _, c := range cmds {
			cmd := hiddenCommand("netsh", c...)
			hideWindow(cmd)
			if o, err := cmd.CombinedOutput(); err != nil {
				return fmt.Errorf("محتاج تشغيل كمسؤول (Admin) — %s", strings.TrimSpace(string(o)))
			}
		}
		st.logf("✓ DNS اتظبط على %s لكارت %s", preset, a)
	}
	_ = hiddenCommand("ipconfig", "/flushdns").Run()
	return nil
}

// ---- checks: country / ISP / IPv6 / ping ----

type ipInfo struct {
	IP          string `json:"ip"`
	IPv6        string `json:"ipv6"`
	Country     string `json:"country"`
	CountryCode string `json:"country_code"`
	City        string `json:"city"`
	ISP         string `json:"isp"`
	PingMs      int    `json:"ping_ms"`
}

func fetchIPInfo() ipInfo {
	info := ipInfo{PingMs: -1}
	if ip, err := publicIPFn(); err == nil {
		info.IP = ip
	}
	client := &http.Client{Timeout: 8 * time.Second}
	if resp, err := client.Get("http://ip-api.com/json/?fields=status,country,city,isp,query"); err == nil {
		var j struct {
			Country     string `json:"country"`
			CountryCode string `json:"country_code"`
			City        string `json:"city"`
			ISP         string `json:"isp"`
			Query       string `json:"query"`
		}
		_ = json.NewDecoder(resp.Body).Decode(&j)
		resp.Body.Close()
		info.Country, info.City, info.ISP = j.Country, j.City, j.ISP
		if info.IP == "" {
			info.IP = j.Query
		}
	}
	info.IPv6 = fetchIPv6()
	info.PingMs = measurePing("1.1.1.1")
	return info
}

func fetchIPv6() string {
	client := &http.Client{Timeout: 6 * time.Second}
	resp, err := client.Get("https://api6.ipify.org")
	if err != nil {
		return ""
	}
	defer resp.Body.Close()
	b, _ := io.ReadAll(io.LimitReader(resp.Body, 128))
	if ip := net.ParseIP(strings.TrimSpace(string(b))); ip != nil && strings.Contains(ip.String(), ":") {
		return ip.String()
	}
	return ""
}

func parsePingMs(out string) int {
	// Windows: Average = 23ms ; Linux: rtt min/avg/max = 1.2/23.4/...
	if m := regexp.MustCompile(`Average = (\d+)ms`).FindStringSubmatch(out); m != nil {
		n, _ := strconv.Atoi(m[1])
		return n
	}
	if m := regexp.MustCompile(`= [\d.]+/([\d.]+)/`).FindStringSubmatch(out); m != nil {
		f, _ := strconv.ParseFloat(m[1], 64)
		return int(f + 0.5)
	}
	return -1
}

func measurePing(host string) int {
	var cmd *exec.Cmd
	if runtime.GOOS == "windows" {
		cmd = hiddenCommand("ping", "-n", "4", host)
	} else {
		cmd = hiddenCommand("ping", "-c", "4", "-W", "2", host)
	}
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil && len(out) == 0 {
		return -1
	}
	return parsePingMs(string(out))
}

// ---- 👹 وضع العفريت: every layer, one button ----

func devilOn(req changeReq, country string, minutes int) {
	// Devil is unchanged: streaming bypass is never effective inside it.
	setMode(modeDevil)
	st.logf("👹 وضع العفريت بيشتغل…")
	snapMu.Lock()
	savedSnap = takeSnapshot()
	snapMu.Unlock()
	st.logf("خدت صورة من إعداداتك الحالية عشان أرجّعها زي ما كانت")
	before := fetchIPInfo()
	st.logf("قبل: %s (%s) بينج %dms", before.IP, before.Country, before.PingMs)
	if req.Pass != "" {
		rotate(req)
	} else {
		st.logf("تخطيت تغيير IP الراوتر (مفيش باسورد) — باقي الطبقات شغالة")
	}
	if err := setDNS("adguard"); err != nil {
		st.logf("⚠ DNS: %v (كمّلت من غيره)", err)
	}
	// No WARP layer here: its exit (Egypt) masked the Tor exit in the
	// browser on device. startTor pauses a pre-existing WARP instead.
	res, err := startTor(country)
	if err != nil {
		st.logf("✗ Tor: %v", err)
		st.mu.Lock()
		st.Result = "وضع العفريت فشل في طبقة Tor — راجع اللوج"
		st.mu.Unlock()
		snapMu.Lock()
		snap := savedSnap
		savedSnap = nil
		snapMu.Unlock()
		restoreSnapshot(snap)
		if currentMode() == modeDevil {
			setMode(modeNone)
		}
		return
	}
	st.mu.Lock()
	if res.Verified && countryMatches(country, res.CountryCode) {
		st.Result = "👹 وضع العفريت شغال ومتحقق — الخروج من " + res.Country + " بـIP " + res.IP
	} else if res.Verified {
		st.Result = "👹 Tor شغال بس الخروج الفعلي " + res.Country + " مش البلد المختارة — راجع اللوج"
	} else {
		st.Result = "👹 Tor شغال بـIP " + res.IP + " بس بلد الخروج غير مؤكدة — راجع اللوج"
	}
	st.mu.Unlock()
	st.logf("👹 تمام. النت هيبقى أبطأ وكابتشا أكتر — ده تمن التخفي")
	st.mu.Lock()
	st.DevilOn = true
	if minutes > 0 {
		st.DevilUntil = time.Now().Add(time.Duration(minutes) * time.Minute).Unix()
	} else {
		st.DevilUntil = 0
	}
	st.mu.Unlock()
	snapMu.Lock()
	if devilTimer != nil {
		devilTimer.Stop()
		devilTimer = nil
	}
	if minutes > 0 {
		st.logf("⏱ مؤقت: هيقف لوحده بعد %d دقيقة ويرجّع كل حاجة زي ما كانت", minutes)
		devilTimer = time.AfterFunc(time.Duration(minutes)*time.Minute, func() {
			st.logf("⏱ وقت وضع العفريت خلص — برجّع كل حاجة")
			devilOff()
		})
	} else {
		st.logf("♾ دائم: شغال لحد ما توقّفه انت من الزرار")
	}
	snapMu.Unlock()
}

func devilOff() {
	st.logf("👹 بنطفي وضع العفريت وبنرجّع كل حاجة زي ما كانت…")
	snapMu.Lock()
	if devilTimer != nil {
		devilTimer.Stop()
		devilTimer = nil
	}
	snap := savedSnap
	savedSnap = nil
	snapMu.Unlock()
	_ = stopTor()
	restoreSnapshot(snap)
	if snap != nil {
		info := fetchIPInfo()
		st.logf("بعد الإيقاف المواقع شايفاك بـIP %s (%s) — المتصفح اتقفل واتفتح لوحده، اعمل Reload لصفحة الفحص", info.IP, info.Country)
	}
	st.mu.Lock()
	st.DevilOn = false
	st.DevilUntil = 0
	st.mu.Unlock()
	if currentMode() == modeDevil {
		setMode(modeNone)
	}
	st.mu.Lock()
	st.Result = "وضع العفريت وقف — رجعت لطبيعتك"
	st.mu.Unlock()
}

// ---- snapshot & restore: "يرجع زي ما كان بالظبط" ----

type netSnapshot struct {
	ProxyEnable  bool
	ProxyServer  string
	WarpWasOn    bool
	DNSByAdapter map[string][]string // nil entry = DHCP/auto
}

var (
	snapMu     sync.Mutex
	savedSnap  *netSnapshot
	devilTimer *time.Timer
)

func parseWarpConnected(out string) bool {
	l := strings.ToLower(out)
	return strings.Contains(l, "connected") && !strings.Contains(l, "disconnected")
}

func parseDNSServers(out string) []string {
	// netsh interface ip show dns: lines with IPs, or "DHCP" / "None"
	if strings.Contains(out, "DHCP") {
		return nil
	}
	var ips []string
	for _, m := range regexp.MustCompile(`\b(?:\d{1,3}\.){3}\d{1,3}\b`).FindAllString(out, -1) {
		ips = append(ips, m)
	}
	return ips
}

func takeSnapshot() *netSnapshot {
	snap := &netSnapshot{DNSByAdapter: map[string][]string{}}
	if runtime.GOOS != "windows" {
		return snap
	}
	key := `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
	if out, err := hiddenCommand("reg", "query", key, "/v", "ProxyEnable").CombinedOutput(); err == nil {
		snap.ProxyEnable = strings.Contains(string(out), "0x1")
	}
	if out, err := hiddenCommand("reg", "query", key, "/v", "ProxyServer").CombinedOutput(); err == nil {
		if m := regexp.MustCompile(`ProxyServer\s+REG_SZ\s+(.+)`).FindStringSubmatch(string(out)); m != nil {
			snap.ProxyServer = strings.TrimSpace(m[1])
		}
	}
	if cli := warpCLI(); cli != "" {
		cmd := hiddenCommand(cli, "status")
		hideWindow(cmd)
		if out, err := cmd.CombinedOutput(); err == nil {
			snap.WarpWasOn = parseWarpConnected(string(out))
		}
	}
	if out, err := hiddenCommand("netsh", "interface", "show", "interface").CombinedOutput(); err == nil {
		for _, a := range parseAdapters(string(out)) {
			if o, err := hiddenCommand("netsh", "interface", "ip", "show", "dns", "name="+a).CombinedOutput(); err == nil {
				snap.DNSByAdapter[a] = parseDNSServers(string(o))
			}
		}
	}
	return snap
}

func restoreSnapshot(snap *netSnapshot) {
	if snap == nil {
		return
	}
	defer proxyRefreshFn() // tell open browsers the proxy changed back
	if runtime.GOOS != "windows" {
		return
	}
	// Proxy back exactly as it was.
	key := `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`
	if snap.ProxyServer != "" {
		_ = hiddenCommand("reg", "add", key, "/v", "ProxyServer", "/t", "REG_SZ", "/d", snap.ProxyServer, "/f").Run()
	}
	enable := "0"
	if snap.ProxyEnable {
		enable = "1"
	}
	_ = hiddenCommand("reg", "add", key, "/v", "ProxyEnable", "/t", "REG_DWORD", "/d", enable, "/f").Run()
	// WARP back to its previous state.
	if cli := warpCLI(); cli != "" {
		action := "disconnect"
		if snap.WarpWasOn {
			action = "connect"
		}
		_, _ = warpAction(action)
	}
	// DNS per adapter back to snapshot (DHCP or the exact servers).
	for adapter, servers := range snap.DNSByAdapter {
		if len(servers) == 0 {
			_ = hiddenCommand("netsh", "interface", "ip", "set", "dns", "name="+adapter, "dhcp").Run()
			continue
		}
		_ = hiddenCommand("netsh", "interface", "ip", "set", "dns", "name="+adapter, "static", servers[0]).Run()
		for i, s := range servers[1:] {
			_ = hiddenCommand("netsh", "interface", "ip", "add", "dns", "name="+adapter, s, fmt.Sprintf("index=%d", i+2)).Run()
		}
	}
	_ = hiddenCommand("ipconfig", "/flushdns").Run()
	st.logf("✓ رجّعت إعداداتك زي ما كانت بالظبط (بروكسي/DNS/WARP)")
}

func torRunning() bool {
	torMu.Lock()
	defer torMu.Unlock()
	return torCmd != nil && torCmd.Process != nil
}
