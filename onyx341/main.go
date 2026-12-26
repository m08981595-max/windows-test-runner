package main

import (
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"time"
)

const version = "3.4.1"

type Step struct {
	Name  string `json:"name"`
	State string `json:"state"` // wait | run | ok | fail
}

type State struct {
	mu              sync.Mutex
	Running         bool           `json:"running"`
	PublicIP        string         `json:"public_ip"`
	OldIP           string         `json:"old_ip"`
	WANName         string         `json:"wan_name"`
	Steps           []Step         `json:"steps"`
	Log             []string       `json:"log"`
	Result          string         `json:"result"`
	History         []string       `json:"history"`
	AutoMin         int            `json:"auto_min"`
	DevilOn         bool           `json:"devil_on"`
	DevilUntil      int64          `json:"devil_until"`
	AdBlockOn       bool           `json:"adblock_on"`
	AccountOn       bool           `json:"account_on"`
	AccountBusy     bool           `json:"account_busy"`
	AccountCountry  string         `json:"account_country"`
	AccountChecks   []accountCheck `json:"account_checks"`
	Mode            string         `json:"mode"`
	ModeBusy        bool           `json:"mode_busy"`
	ModeChecks      []speedCheck   `json:"mode_checks"`
	TorOn           bool           `json:"tor_on"`
	BypassSetting   bool           `json:"bypass_setting"`
	BypassOn        bool           `json:"bypass_on"`
	Quic            string         `json:"quic"`
	BlocklistOn     bool           `json:"blocklist_on"`
	BlocklistCount  int            `json:"blocklist_count"`
	BlocklistSource string         `json:"blocklist_source"`
	WarpOn          bool           `json:"warp_on"`
	WarpService     string         `json:"warp_service"` // running/disabled/stopped/not-installed
	KillSwitchOn    bool           `json:"killswitch_on"`
	KillSwitchLive  bool           `json:"killswitch_live"`
}

var st = &State{}

func (s *State) reset() {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.Steps = []Step{
		{"تسجيل الدخول", "wait"}, {"فصل الاتصال", "wait"},
		{"إعادة التوصيل", "wait"}, {"IP جديد", "wait"},
	}
	s.Log = nil
	s.Result = ""
	s.OldIP = ""
}
func (s *State) step(i int, state string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if i >= 0 && i < len(s.Steps) {
		s.Steps[i].State = state
	}
}
func (s *State) logf(format string, a ...any) {
	line := fmt.Sprintf("[%s] %s", time.Now().Format("15:04:05"), fmt.Sprintf(format, a...))
	if dir, err := os.UserConfigDir(); err == nil {
		d := filepath.Join(dir, "ONYX-IP-Changer")
		_ = os.MkdirAll(d, 0o700)
		if f, err := os.OpenFile(filepath.Join(d, "onyx-ip-changer.log"), os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600); err == nil {
			fmt.Fprintln(f, time.Now().Format("2006-01-02"), line)
			f.Close()
		}
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.Log = append(s.Log, fmt.Sprintf("[%s] %s", time.Now().Format("15:04:05"), fmt.Sprintf(format, a...)))
	if len(s.Log) > 200 {
		s.Log = s.Log[len(s.Log)-200:]
	}
}
func (s *State) snapshot() State {
	// Compute live mode/Tor/bypass/QUIC state BEFORE taking st.mu:
	// startTor holds torMu while logging (st.mu), so taking torMu
	// under st.mu here could deadlock.
	mode := currentMode()
	torOn := torRunningFast()
	bypassSetting := bypassSettingOn()
	bypassOn := effectiveBypassForPolicy() && torOn
	quic := readQuicState()
	prot := loadProtectionSettings()
	ksLive := killSwitchApplied()
	warpOn, warpSvc := warpStateCached()
	warpSvcLabel := warpSvc.State
	if warpCLI() == "" {
		warpSvcLabel = "not-installed"
	} else if warpSvc.StartMode == "disabled" && warpSvc.State != "running" {
		warpSvcLabel = "disabled"
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	return State{
		Running: s.Running, PublicIP: s.PublicIP, OldIP: s.OldIP,
		WANName: s.WANName, Result: s.Result,
		Steps:   append([]Step(nil), s.Steps...),
		Log:     append([]string(nil), s.Log...),
		History: append([]string(nil), s.History...), AutoMin: s.AutoMin, DevilOn: s.DevilOn, DevilUntil: s.DevilUntil, AdBlockOn: s.AdBlockOn,
		AccountOn: s.AccountOn, AccountBusy: s.AccountBusy, AccountCountry: s.AccountCountry,
		AccountChecks: append([]accountCheck(nil), s.AccountChecks...),
		Mode:          mode, ModeBusy: s.ModeBusy,
		ModeChecks: append([]speedCheck(nil), s.ModeChecks...),
		TorOn:      torOn, BypassSetting: bypassSetting, BypassOn: bypassOn, Quic: quic,
		BlocklistOn: prot.BlocklistOn, BlocklistCount: prot.BlocklistCount, BlocklistSource: prot.BlocklistSource,
		WarpOn: warpOn, WarpService: warpSvcLabel,
		KillSwitchOn: prot.KillSwitchOn, KillSwitchLive: ksLive,
	}
}

// publicIPFn is injectable for tests.
var publicIPFn = fetchPublicIP

func fetchPublicIP() (string, error) {
	client := &http.Client{Timeout: 8 * time.Second}
	for _, u := range []string{"https://api.ipify.org", "https://ifconfig.me/ip", "https://api4.ipify.org"} {
		resp, err := client.Get(u)
		if err != nil {
			continue
		}
		b, _ := io.ReadAll(io.LimitReader(resp.Body, 128))
		resp.Body.Close()
		ip := strings.TrimSpace(string(b))
		if net.ParseIP(ip) != nil {
			return ip, nil
		}
	}
	return "", fmt.Errorf("مش قادر أجيب الـIP العام — النت فاصل أو لسه مرجعش")
}

type changeReq struct {
	Router  string `json:"router"`
	User    string `json:"user"`
	Pass    string `json:"pass"`
	WaitSec int    `json:"wait_sec"`
	Save    bool   `json:"save"`
}

func runChange(req changeReq) { rotate(req) }

// rotate does one full disconnect/reconnect cycle. Returns the new IP and
// whether it actually changed.
func rotate(req changeReq) (string, bool) {
	st.mu.Lock()
	if st.Running {
		st.mu.Unlock()
		return "", false
	}
	st.Running = true
	st.mu.Unlock()
	defer func() {
		st.mu.Lock()
		st.Running = false
		st.mu.Unlock()
	}()
	st.reset()
	if req.WaitSec < 3 {
		req.WaitSec = 8
	}
	if req.WaitSec > 60 {
		req.WaitSec = 60
	}
	r := NewRouter(req.Router, req.User, req.Pass)

	oldIP, err := publicIPFn()
	if err == nil {
		st.mu.Lock()
		st.OldIP, st.PublicIP = oldIP, oldIP
		st.mu.Unlock()
		st.logf("الـIP الحالي: %s", oldIP)
	} else {
		st.logf("معرفتش أقرا الـIP الحالي قبل الفصل (%v) — هكمل وأقارن بعد الرجوع", err)
	}

	st.step(0, "run")
	if err := r.Login(); err != nil {
		st.step(0, "fail")
		st.logf("✗ %v", err)
		st.mu.Lock()
		st.Result = "فشل تسجيل الدخول"
		st.mu.Unlock()
		return "", false
	}
	st.step(0, "ok")
	st.logf("✓ دخلت الراوتر")

	wan, _, err := r.FindInternetWAN()
	if err != nil {
		st.step(1, "fail")
		st.logf("✗ %v", err)
		return "", false
	}
	st.mu.Lock()
	st.WANName = wan.Name
	st.mu.Unlock()
	st.logf("اتصال الإنترنت: %s (%s)", wan.Name, wan.Service)
	if req.Save {
		saveSettings(req)
	}

	st.step(1, "run")
	if err := r.SetWANEnabled(wan, false); err != nil {
		st.step(1, "fail")
		st.logf("✗ %v", err)
		st.logf("بحاول أوصّل تاني احتياطيًا عشان النت ميضلش فاصل…")
		_ = reconnect(r, wan)
		return "", false
	}
	st.step(1, "ok")
	st.logf("✓ فصلت اتصال الإنترنت، هستنى %d ثواني…", req.WaitSec)
	time.Sleep(time.Duration(req.WaitSec) * time.Second)

	st.step(2, "run")
	if err := reconnect(r, wan); err != nil {
		st.step(2, "fail")
		st.logf("✗ %v", err)
		st.logf("⚠ لو النت مرجعش: افتح صفحة الراوتر وفعّل اتصال الإنترنت يدويًا، أو ريستارت الراوتر")
		st.mu.Lock()
		st.Result = "التوصيل فشل — راجع اللوج"
		st.mu.Unlock()
		return "", false
	}
	st.step(2, "ok")
	st.logf("✓ بعت أمر التوصيل")

	st.step(3, "run")
	deadline := time.Now().Add(90 * time.Second)
	for time.Now().Before(deadline) {
		ip, err := publicIPFn()
		if err == nil {
			st.mu.Lock()
			st.PublicIP = ip
			st.mu.Unlock()
			if oldIP == "" || ip != oldIP {
				st.step(3, "ok")
				st.logf("✓ النت رجع بـIP جديد: %s", ip)
				st.mu.Lock()
				st.Result = "تمام — الـIP اتغير: " + ip
				st.History = append([]string{fmt.Sprintf("%s  %s ← %s", time.Now().Format("15:04"), ip, oldIP)}, st.History...)
				st.mu.Unlock()
				return ip, true
			}
			st.logf("النت رجع بس بنفس الـIP (%s) — الشركة رجّعت نفس العنوان، جرّب تاني بانتظار أطول", ip)
			st.step(3, "fail")
			st.mu.Lock()
			st.Result = "النت رجع بنفس الـIP"
			st.mu.Unlock()
			return ip, false
		}
		time.Sleep(2 * time.Second)
	}
	st.step(3, "fail")
	st.logf("✗ النت لسه مرجعش بعد 90 ثانية — استنى شوية ودوس فحص IP")
	st.mu.Lock()
	st.Result = "لسه مستني النت يرجع"
	st.mu.Unlock()
	return "", false
}

// huntIP rotates up to maxTries times until ping is at most targetMs —
// hunting for a fast route, not just any new IP.
func huntIP(req changeReq, targetMs, maxTries int) {
	if maxTries < 1 || maxTries > 10 {
		maxTries = 5
	}
	if targetMs < 5 {
		targetMs = 40
	}
	for i := 1; i <= maxTries; i++ {
		ip, changed := rotate(req)
		if ip == "" {
			return
		}
		ping := measurePing("1.1.1.1")
		st.logf("محاولة %d/%d: الـIP %s — البينج %dms (الهدف ≤%dms)", i, maxTries, ip, ping, targetMs)
		if changed && ping >= 0 && ping <= targetMs {
			st.mu.Lock()
			st.Result = fmt.Sprintf("🎯 صيدت IP سريع: %s ببينج %dms", ip, ping)
			st.mu.Unlock()
			return
		}
	}
	st.mu.Lock()
	st.Result = "خلصت المحاولات — ده آخر IP وصلتله"
	st.mu.Unlock()
}

var autoStop chan struct{}

func setAuto(req changeReq, minutes int) {
	if autoStop != nil {
		close(autoStop)
		autoStop = nil
	}
	st.mu.Lock()
	st.AutoMin = minutes
	st.mu.Unlock()
	if minutes <= 0 {
		st.logf("التغيير التلقائي وقف")
		return
	}
	stop := make(chan struct{})
	autoStop = stop
	st.logf("التغيير التلقائي شغال كل %d دقيقة", minutes)
	go func() {
		t := time.NewTicker(time.Duration(minutes) * time.Minute)
		defer t.Stop()
		for {
			select {
			case <-stop:
				return
			case <-t.C:
				rotate(req)
			}
		}
	}()
}

// reconnect retries enabling WAN, re-logging in if the session died.
func reconnect(r *Router, wan *WANConn) error {
	var last error
	for i := 1; i <= 4; i++ {
		st.logf("محاولة توصيل %d…", i)
		if err := r.SetWANEnabled(wan, true); err == nil {
			return nil
		} else {
			last = err
		}
		if err := r.Login(); err == nil {
			if w2, _, err := r.FindInternetWAN(); err == nil {
				*wan = *w2
			}
		}
		time.Sleep(3 * time.Second)
	}
	return fmt.Errorf("معرفتش أوصّل بعد 4 محاولات: %v", last)
}

// ---- settings (password via DPAPI on Windows, never plaintext there) ----

type settings struct {
	Router string `json:"router"`
	User   string `json:"user"`
	Pass   string `json:"pass,omitempty"` // DPAPI-base64 on Windows
}

func settingsPath() string {
	dir, err := os.UserConfigDir()
	if err != nil {
		dir = "."
	}
	d := filepath.Join(dir, "ONYX-IP-Changer")
	_ = os.MkdirAll(d, 0o700)
	return filepath.Join(d, "settings.json")
}

func saveSettings(req changeReq) {
	s := settings{Router: req.Router, User: req.User}
	if req.Pass == "" {
		// Empty password on save keeps the existing one: carry the
		// stored (DPAPI-encrypted) value over verbatim instead of
		// wiping it.
		if b, err := os.ReadFile(settingsPath()); err == nil {
			var old settings
			if json.Unmarshal(b, &old) == nil {
				s.Pass = old.Pass
			}
		}
	} else if enc, err := protectSecret(req.Pass); err == nil {
		s.Pass = enc
	}
	b, _ := json.Marshal(s)
	_ = os.WriteFile(settingsPath(), b, 0o600)
}

// fillSavedPass substitutes the saved router password when the UI
// sent an empty one (the password itself is never sent to the UI,
// so an untouched password field arrives empty). Returns false when
// there is no password at all.
func fillSavedPass(req *changeReq) bool {
	if req.Pass == "" {
		req.Pass = loadSettings().Pass
	}
	return req.Pass != ""
}

// publicSettings is what GET /api/settings may reveal: router and
// user, plus whether a password is saved — never the password.
func publicSettings() map[string]any {
	s := loadSettings()
	return map[string]any{
		"router":   s.Router,
		"user":     s.User,
		"pass_set": s.Pass != "",
	}
}

func loadSettings() settings {
	b, err := os.ReadFile(settingsPath())
	if err != nil {
		return settings{Router: "192.168.1.1", User: "vodafone"}
	}
	var s settings
	if json.Unmarshal(b, &s) != nil {
		return settings{Router: "192.168.1.1", User: "vodafone"}
	}
	if s.Pass != "" {
		if dec, err := unprotectSecret(s.Pass); err == nil {
			s.Pass = dec
		} else {
			s.Pass = ""
		}
	}
	if s.Router == "" {
		s.Router = "192.168.1.1"
	}
	if s.User == "" {
		s.User = "vodafone"
	}
	return s
}

// ---- HTTP UI server (loopback only) ----

func main() {
	if selfInstall() {
		return
	}
	if !acquireSingleInstance() {
		return // existing window focused; no second window/process
	}
	guard, err := newLocalGuard()
	if err != nil {
		// Fail closed: no token, no server. Never serve the API
		// unguarded because the RNG hiccuped.
		fmt.Println("مش قادر أولّد توكن حماية للسيرفر المحلي:", err)
		os.Exit(1)
	}
	st.reset()
	initSpeedState()
	initProtectionState()
	initAccountState()
	if loadAdBlockState() != nil {
		st.AdBlockOn = true
	}
	mux := http.NewServeMux()
	mux.HandleFunc("/", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		io.WriteString(w, uiHTML)
	})
	mux.HandleFunc("/api/state", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, st.snapshot())
	})
	mux.HandleFunc("/api/settings", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, publicSettings())
	})
	mux.HandleFunc("/api/ip", func(w http.ResponseWriter, r *http.Request) {
		ip, err := publicIPFn()
		if err != nil {
			writeJSON(w, map[string]any{"ok": false, "error": err.Error()})
			return
		}
		st.mu.Lock()
		st.PublicIP = ip
		st.mu.Unlock()
		writeJSON(w, map[string]any{"ok": true, "ip": ip})
	})
	mux.HandleFunc("/api/change", func(w http.ResponseWriter, r *http.Request) {
		var req changeReq
		if json.NewDecoder(r.Body).Decode(&req) != nil || !fillSavedPass(&req) {
			writeJSON(w, map[string]any{"ok": false, "error": "اكتب باسورد الراوتر"})
			return
		}
		go runChange(req)
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/reconnect", func(w http.ResponseWriter, r *http.Request) {
		var req changeReq
		if json.NewDecoder(r.Body).Decode(&req) != nil || !fillSavedPass(&req) {
			writeJSON(w, map[string]any{"ok": false, "error": "اكتب باسورد الراوتر"})
			return
		}
		go func() {
			st.reset()
			st.mu.Lock()
			st.Running = true
			st.mu.Unlock()
			defer func() { st.mu.Lock(); st.Running = false; st.mu.Unlock() }()
			rt := NewRouter(req.Router, req.User, req.Pass)
			st.step(0, "run")
			if err := rt.Login(); err != nil {
				st.step(0, "fail")
				st.logf("✗ %v", err)
				return
			}
			st.step(0, "ok")
			wan, _, err := rt.FindInternetWAN()
			if err != nil {
				st.logf("✗ %v", err)
				return
			}
			st.step(2, "run")
			if err := reconnect(rt, wan); err != nil {
				st.step(2, "fail")
				st.logf("✗ %v", err)
				return
			}
			st.step(2, "ok")
			st.logf("✓ اتصال الإنترنت مفعّل")
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/diagnose", func(w http.ResponseWriter, r *http.Request) {
		var req changeReq
		if json.NewDecoder(r.Body).Decode(&req) != nil || !fillSavedPass(&req) {
			writeJSON(w, map[string]any{"ok": false, "error": "اكتب باسورد الراوتر"})
			return
		}
		rt := NewRouter(req.Router, req.User, req.Pass)
		st.logf("🔎 بدء تشخيص الراوتر…")
		if err := rt.Login(); err != nil {
			lines := []string{"✗ تسجيل الدخول: " + err.Error(), "العنوان اللي اتجرب: " + rt.Base}
			lines = append(lines, rt.Diagnose()...)
			for _, l := range lines {
				st.logf("%s", l)
			}
			st.mu.Lock()
			st.Result = "التشخيص خلص — انسخ اللوج وابعهتولي"
			st.mu.Unlock()
			writeJSON(w, map[string]any{"ok": true, "lines": lines})
			return
		}
		st.logf("✓ دخلت الراوتر (%s)", rt.Kind)
		lines := rt.Diagnose()
		defer func() {
			for _, l := range lines {
				st.logf("%s", l)
			}
			st.mu.Lock()
			st.Result = "التشخيص خلص — انسخ اللوج وابعهتولي"
			st.mu.Unlock()
		}()
		if wan, _, err := rt.FindInternetWAN(); err == nil {
			lines = append(lines, fmt.Sprintf("WAN المختار: %s | %s | مفعّل=%v | الحالة=%s", wan.Name, wan.Domain, wan.Enabled, wan.Status))
		} else {
			lines = append(lines, "WAN: "+err.Error())
		}
		writeJSON(w, map[string]any{"ok": true, "lines": lines})
	})
	mux.HandleFunc("/api/hunt", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			changeReq
			TargetMs int `json:"target_ms"`
			Tries    int `json:"tries"`
		}
		if json.NewDecoder(r.Body).Decode(&req) != nil || !fillSavedPass(&req.changeReq) {
			writeJSON(w, map[string]any{"ok": false, "error": "اكتب باسورد الراوتر"})
			return
		}
		go huntIP(req.changeReq, req.TargetMs, req.Tries)
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/auto", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			changeReq
			Minutes int `json:"minutes"`
		}
		if json.NewDecoder(r.Body).Decode(&req) != nil || (req.Minutes > 0 && !fillSavedPass(&req.changeReq)) {
			writeJSON(w, map[string]any{"ok": false, "error": "اكتب باسورد الراوتر"})
			return
		}
		setAuto(req.changeReq, req.Minutes)
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/tor", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action  string `json:"action"`
			Country string `json:"country"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if req.Action == "stop" {
				_ = stopTor()
				return
			}
			setMode(modePrivacy)
			if res, err := startTor(req.Country); err != nil {
				setMode(modeNone)
				st.logf("✗ Tor: %v", err)
				st.mu.Lock()
				st.Result = "Tor فشل — راجع اللوج"
				st.mu.Unlock()
			} else {
				noteVerifiedTorExit(req.Country, res)
				st.mu.Lock()
				if res.Verified && countryMatches(req.Country, res.CountryCode) {
					st.Result = "Tor شغال ومتحقق — الخروج من " + res.Country + " بـIP " + res.IP
				} else if res.Verified {
					st.Result = "Tor شغال بس الخروج الفعلي " + res.Country + " مش البلد المختارة"
				} else {
					st.Result = "Tor شغال بـIP " + res.IP + " بس البلد غير مؤكدة"
				}
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/warp", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action string `json:"action"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		if req.Action == "download" {
			openBrowser("https://one.one.one.one/")
			writeJSON(w, map[string]any{"ok": true})
			return
		}
		go func() {
			if req.Action == "connect" || req.Action == "fix-service" {
				detail, err := ensureWarpConnected()
				if err != nil {
					st.logf("✗ WARP: %v", err)
					st.mu.Lock()
					st.Result = "WARP: " + err.Error()
					st.mu.Unlock()
				} else {
					st.logf("✓ %s", detail)
					st.mu.Lock()
					st.Result = "⚡ " + detail
					st.mu.Unlock()
				}
				return
			}
			if _, err := warpAction(req.Action); err != nil {
				st.logf("✗ %v", err)
			}
			warpCacheInvalidate()
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/dns", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Preset string `json:"preset"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			if err := setDNS(req.Preset); err != nil {
				st.logf("✗ DNS: %v", err)
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/check", func(w http.ResponseWriter, r *http.Request) {
		if torRunning() {
			if info, err := socksIPInfo(); err == nil {
				noteVerifiedTorExit(torCountryState(), torResult{IP: info.IP, Country: info.Country, CountryCode: info.CountryCode, Verified: true})
				writeJSON(w, info)
				return
			}
		}
		writeJSON(w, fetchIPInfo())
	})
	mux.HandleFunc("/api/devil", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			changeReq
			Action  string `json:"action"`
			Country string `json:"country"`
			Minutes int    `json:"minutes"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		_ = fillSavedPass(&req.changeReq)
		go func() {
			if req.Action == "off" {
				devilOff()
			} else {
				devilOn(req.changeReq, req.Country, req.Minutes)
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/adblock", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action string `json:"action"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		switch req.Action {
		case "on":
			go enableAdBlock()
		case "off":
			go disableAdBlock()
		case "store-chrome":
			st.logf("فتحت صفحة uBlock Origin Lite الرسمية في Chrome Web Store — دوس «إضافة إلى Chrome»")
			openBrowser(chromeStoreURL)
		case "store-edge":
			st.logf("فتحت صفحة uBlock Origin الرسمية في Edge Add-ons — دوس «Get»")
			openBrowser(edgeStoreURL)
		case "store-firefox":
			st.logf("فتحت صفحة uBlock Origin الرسمية في Firefox Add-ons — دوس «Add to Firefox»")
			openBrowser(firefoxStoreURL)
		}
		writeJSON(w, map[string]any{"ok": true})
	})
	mux.HandleFunc("/api/account", func(w http.ResponseWriter, r *http.Request) {
		var req struct {
			Action  string `json:"action"`
			Country string `json:"country"`
		}
		_ = json.NewDecoder(r.Body).Decode(&req)
		go func() {
			var err error
			if req.Action == "stop" {
				// stopAccountMode itself restores the mode that
				// matches reality (privacy when Tor stays on) —
				// never blank it here while Tor runs.
				err = stopAccountMode()
			} else {
				// Mark account mode BEFORE Tor starts so the streaming
				// bypass can never leak into its proxy policy.
				prevMode := currentMode()
				setModeState(modeAccount, []speedCheck{{"وضع بلد الحساب", "wait", "بيتبدّل وبيتحقق دلوقتي — الفحوصات القديمة اتشالت"}})
				err = startAccountMode(req.Country, prevMode)
				if err != nil {
					setMode(prevMode)
				} else if policyBypassHasStreaming() {
					// Tor was reused with a bypass list pinned earlier:
					// strip it (account mode aligns every signal).
					st.logf("شلت تجاوز بث يوتيوب من سياسة المتصفح — وضع بلد الحساب ما بيطبقوش")
					if rerr := reapplyTorProxyPolicy(); rerr != nil {
						st.logf("⚠ شيل التجاوز فشل: %v", rerr)
					}
				}
			}
			if err != nil {
				st.logf("✗ وضع بلد الحساب: %v", err)
				st.mu.Lock()
				st.Result = "وضع بلد الحساب: " + err.Error()
				st.mu.Unlock()
			}
		}()
		writeJSON(w, map[string]any{"ok": true})
	})
	registerSpeedEndpoints(mux)
	registerProtectionEndpoints(mux)
	registerSectionEndpoints(mux)
	mux.HandleFunc("/api/quit", func(w http.ResponseWriter, r *http.Request) {
		writeJSON(w, map[string]any{"ok": true})
		quitOnce.Do(func() {
			go func() {
				// Let the response flush, undo only the session
				// changes this app made, then exit. The restore
				// is time-capped so a stuck UAC prompt or browser
				// restart can never keep the app alive forever.
				time.Sleep(300 * time.Millisecond)
				done := make(chan struct{})
				go func() { restoreOnQuit(); close(done) }()
				select {
				case <-done:
				case <-time.After(90 * time.Second):
					st.logf("⚠ الاسترجاع عند الإغلاق خد وقت طويل — بقفل، وأي حاجة متبقية هتترجع عند الفتح الجاي أو من أزرار الإيقاف")
				}
				os.Exit(0)
			}()
		})
	})

	var ln net.Listener
	for _, port := range candidatePorts() {
		ln, err = net.Listen("tcp", fmt.Sprintf("127.0.0.1:%d", port))
		if err == nil {
			guard.port = port
			break
		}
	}
	if err != nil {
		fmt.Println("مش قادر أفتح منفذ محلي:", err)
		os.Exit(1)
	}
	// The URL we open carries the per-launch token once; the guard
	// plants it as an HttpOnly cookie and redirects to a clean "/".
	url := guard.launchURL(ln.Addr().String())
	fmt.Println("ONYX IP Changer", version, "->", url)
	go func() { _ = http.Serve(ln, guard.handler(mux)) }()
	if os.Getenv("ONYX_NO_BROWSER") != "" {
		select {}
	}
	if runDesktop(url) {
		return
	}
	openBrowser(url)
	select {}
}

var quitOnce sync.Once

// restoreOnQuit undoes only what this app changed in this session,
// in dependency order. Persistent user toggles that survive restarts
// by design (ad-block, blocklist, kill-switch setting, speed DNS,
// manual DNS preset, WARP) are deliberately left exactly as the user
// set them — quit is not an off switch for those, and each has its
// own stop button with its own snapshot.
func restoreOnQuit() {
	// Auto-rotate timer: ours, stop it.
	if autoStop != nil {
		setAuto(changeReq{}, 0)
	}
	st.mu.Lock()
	accountOn, devilOn := st.AccountOn, st.DevilOn
	st.mu.Unlock()
	// Account mode first: it restores Chrome Preferences byte-exact
	// and returns Tor to its prior state itself.
	if accountOn {
		if err := stopAccountMode(); err != nil {
			st.logf("⚠ إيقاف وضع بلد الحساب عند الإغلاق: %v — حالته محفوظة، افتح الأداة ووقّفه من زراره", err)
		}
	}
	// Devil mode: restores its exact proxy/DNS/WARP snapshot and
	// stops the Tor it started. Only when it is actually on —
	// devilOff also stops Tor unconditionally, so calling it while
	// devil is off would tear down things we did not change here.
	if devilOn {
		devilOff()
	}
	// Tor still running after the two modes above means this app
	// started it directly (privacy mode / Tor button): stop it,
	// which also restores the browser proxy policy snapshot, the
	// system proxy, WebRTC/QUIC policy and the kill switch.
	// torRunning only reports our own child process, never a Tor
	// the user runs themselves.
	if torRunning() {
		_ = stopTor()
	}
	// Browser proxy policy pinned by us but Tor already gone
	// (e.g. crashed): restore from snapshot. No snapshot = we
	// pinned nothing, and this is a no-op.
	if err := restoreBrowserProxyPolicy(); err != nil {
		st.logf("⚠ استرجاع سياسة بروكسي المتصفح عند الإغلاق: %v", err)
	}
	// Kill switch still applied with Tor off: our firewall rules,
	// restore the snapshotted policy. No state = no-op.
	if killSwitchApplied() {
		if err := restoreKillSwitch(); err != nil {
			st.logf("⚠ استرجاع الفايروول عند الإغلاق: %v — دوس الاسترجاع الطارئ من قسم الحماية", err)
		}
	}
	// Study mode silenced notifications: give them back, but only
	// if study is actually on (studyStop re-applies the snapshot).
	study.mu.Lock()
	studyOn := study.On
	study.mu.Unlock()
	if studyOn {
		studyStop()
	}
}

// candidatePorts lists local API ports, excluding 8770 (Myus Direct)
// and 8766 (Runner UI) so the app can never take their ports.
func candidatePorts() []int {
	var ports []int
	for port := 8765; port < 8785; port++ {
		if port == 8770 || port == 8766 {
			continue
		}
		ports = append(ports, port)
	}
	return ports
}

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json; charset=utf-8")
	_ = json.NewEncoder(w).Encode(v)
}

func openBrowser(url string) {
	// hiddenCommand, never a raw exec call: no CMD/console
	// window may flash on screen, even for a browser launch.
	switch runtime.GOOS {
	case "windows":
		if hiddenCommand("rundll32", "url.dll,FileProtocolHandler", url).Start() != nil {
			_ = hiddenCommand("explorer", url).Start()
		}
	case "darwin":
		_ = hiddenCommand("open", url).Start()
	default:
		_ = hiddenCommand("xdg-open", url).Start()
	}
}
