package main

// Live metrics (v3.3.0): everything here is measured on the device with
// bounded timeouts and labelled for what it is. A failed measurement is
// reported as failed (ok=false + reason) — never as an invented number.
//
// Honesty notes baked into the labels:
//   - DNS benchmark queries go DIRECT to each resolver (UDP), even while
//     Tor is on, because that is the only way to time the resolvers
//     themselves. The query name is generic (www.google.com).
//   - The download sample is measured on the direct/WARP path (Go's HTTP
//     client does not use the WinINET/Tor proxy), capped in bytes and
//     time, and labelled approximate.
//   - Per-process "traffic" uses the Windows Process IO Data Bytes/sec
//     counter: Windows exposes no simple per-process network-byte
//     counter without ETW, and IO bytes include disk. It is labelled
//     as such, next to each process's established TCP connection count.

import (
	"context"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// ---- ping / jitter / loss ----

type pingStats struct {
	Target   string  `json:"target"`
	OK       bool    `json:"ok"`
	Sent     int     `json:"sent"`
	Received int     `json:"received"`
	LossPct  float64 `json:"loss_pct"`
	AvgMs    float64 `json:"avg_ms"`
	MinMs    float64 `json:"min_ms"`
	MaxMs    float64 `json:"max_ms"`
	JitterMs float64 `json:"jitter_ms"`
	Error    string  `json:"error,omitempty"`
}

var pingTimeRe = regexp.MustCompile(`time[=<]([\d.]+)\s*ms`)

// parsePingStats parses Windows and Linux ping output into real stats.
// Jitter is the mean absolute difference between successive replies.
func parsePingStats(out, target string) pingStats {
	s := pingStats{Target: target}
	var times []float64
	for _, m := range pingTimeRe.FindAllStringSubmatch(out, -1) {
		if f, err := strconv.ParseFloat(m[1], 64); err == nil {
			times = append(times, f)
		}
	}
	s.Received = len(times)
	// Loss: Windows "Lost = 2 (25% loss)", Linux "25% packet loss".
	if m := regexp.MustCompile(`Lost = (\d+) \((\d+)% loss\)`).FindStringSubmatch(out); m != nil {
		lost, _ := strconv.Atoi(m[1])
		s.Sent = s.Received + lost
		s.LossPct, _ = strconv.ParseFloat(m[2], 64)
	} else if m := regexp.MustCompile(`(\d+) packets transmitted, (\d+) (?:packets )?received`).FindStringSubmatch(out); m != nil {
		s.Sent, _ = strconv.Atoi(m[1])
		if s.Sent > 0 {
			s.LossPct = 100 * float64(s.Sent-s.Received) / float64(s.Sent)
		}
	} else if s.Received > 0 {
		s.Sent = s.Received
	}
	if s.Received == 0 {
		s.Error = "مفيش أي رد على البينج"
		if s.Sent > 0 {
			s.LossPct = 100
		}
		return s
	}
	s.OK = true
	s.MinMs, s.MaxMs = times[0], times[0]
	sum := 0.0
	for _, t := range times {
		sum += t
		if t < s.MinMs {
			s.MinMs = t
		}
		if t > s.MaxMs {
			s.MaxMs = t
		}
	}
	s.AvgMs = sum / float64(len(times))
	if len(times) > 1 {
		j := 0.0
		for i := 1; i < len(times); i++ {
			j += math.Abs(times[i] - times[i-1])
		}
		s.JitterMs = j / float64(len(times)-1)
	}
	return s
}

func runPingStats(target string) pingStats {
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	var cmd *exec.Cmd
	if runtime.GOOS == "windows" {
		cmd = hiddenCommandContext(ctx, "ping", "-n", "8", "-w", "1000", target)
	} else {
		cmd = hiddenCommandContext(ctx, "ping", "-c", "8", "-W", "1", "-i", "0.2", target)
	}
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if len(out) == 0 {
		return pingStats{Target: target, Error: fmt.Sprintf("أمر البينج فشل: %v", err)}
	}
	return parsePingStats(string(out), target)
}

// parseDefaultGateway extracts the IPv4 default gateway from ipconfig
// (Windows) or `ip route` (Linux) output.
func parseDefaultGateway(out string) string {
	for _, line := range strings.Split(out, "\n") {
		lower := strings.ToLower(line)
		if strings.Contains(lower, "default gateway") {
			if m := regexp.MustCompile(`(\d{1,3}(?:\.\d{1,3}){3})`).FindStringSubmatch(line); m != nil {
				return m[1]
			}
		}
		if strings.HasPrefix(strings.TrimSpace(lower), "default via ") {
			f := strings.Fields(line)
			if len(f) >= 3 && net.ParseIP(f[2]) != nil {
				return f[2]
			}
		}
	}
	return ""
}

func defaultGateway() string {
	var cmd *exec.Cmd
	if runtime.GOOS == "windows" {
		cmd = hiddenCommand("ipconfig")
	} else {
		cmd = hiddenCommand("ip", "route", "show", "default")
	}
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return ""
	}
	return parseDefaultGateway(string(out))
}

// ---- DNS benchmark ----

type dnsCandidate struct {
	Name      string  `json:"name"`
	Server    string  `json:"server"`
	Secondary string  `json:"secondary,omitempty"`
	IsCurrent bool    `json:"is_current"`
	OK        bool    `json:"ok"`
	MedianMs  float64 `json:"median_ms"`
	Samples   int     `json:"samples"`
	Error     string  `json:"error,omitempty"`
}

// dnsCandidates builds the benchmark list: current resolver, Vodafone
// (the router's ISP defaults 62.240.110.197/198), AdGuard, Cloudflare,
// Google, Quad9. Duplicated servers are merged, keeping IsCurrent.
func dnsCandidates(current string) []dnsCandidate {
	all := []dnsCandidate{
		{Name: "الحالي", Server: current, IsCurrent: true},
		{Name: "Vodafone", Server: "62.240.110.197", Secondary: "62.240.110.198"},
		{Name: "AdGuard (حجب إعلانات)", Server: "94.140.14.14", Secondary: "94.140.15.15"},
		{Name: "Cloudflare", Server: "1.1.1.1", Secondary: "1.0.0.1"},
		{Name: "Google", Server: "8.8.8.8", Secondary: "8.8.4.4"},
		{Name: "Quad9", Server: "9.9.9.9", Secondary: "149.112.112.112"},
	}
	var out []dnsCandidate
	byServer := map[string]int{}
	for _, c := range all {
		if c.Server == "" || net.ParseIP(c.Server) == nil {
			continue
		}
		if i, dup := byServer[c.Server]; dup {
			if c.IsCurrent {
				out[i].IsCurrent = true
				out[i].Name += " (هو الحالي)"
			}
			continue
		}
		byServer[c.Server] = len(out)
		out = append(out, c)
	}
	return out
}

// currentResolverServer is the first configured DNS server on a connected
// adapter, or the gateway when DNS is DHCP (the router is the resolver).
func currentResolverServer() string {
	for _, d := range currentDNS() {
		if len(d.Servers) > 0 {
			return d.Servers[0]
		}
	}
	return defaultGateway()
}

// buildDNSQuery encodes a minimal A-record query (RD set).
func buildDNSQuery(id uint16, name string) []byte {
	buf := make([]byte, 12)
	binary.BigEndian.PutUint16(buf[0:2], id)
	binary.BigEndian.PutUint16(buf[2:4], 0x0100) // RD
	binary.BigEndian.PutUint16(buf[4:6], 1)      // QDCOUNT
	for _, label := range strings.Split(strings.TrimSuffix(name, "."), ".") {
		buf = append(buf, byte(len(label)))
		buf = append(buf, label...)
	}
	buf = append(buf, 0, 0, 1, 0, 1) // root, QTYPE A, QCLASS IN
	return buf
}

// validDNSResponse checks id match, QR bit, rcode 0 and at least one answer.
func validDNSResponse(resp []byte, id uint16) bool {
	if len(resp) < 12 {
		return false
	}
	if binary.BigEndian.Uint16(resp[0:2]) != id {
		return false
	}
	flags := binary.BigEndian.Uint16(resp[2:4])
	if flags&0x8000 == 0 { // not a response
		return false
	}
	if flags&0x000f != 0 { // rcode != NOERROR
		return false
	}
	return binary.BigEndian.Uint16(resp[6:8]) >= 1 // ANCOUNT
}

func medianFloat(xs []float64) float64 {
	if len(xs) == 0 {
		return 0
	}
	sorted := append([]float64(nil), xs...)
	sort.Float64s(sorted)
	mid := len(sorted) / 2
	if len(sorted)%2 == 1 {
		return sorted[mid]
	}
	return (sorted[mid-1] + sorted[mid]) / 2
}

// measureDNS times 3 direct UDP queries to one resolver (1.5s timeout
// each). Median of the successful samples; all-failed = ok=false.
func measureDNS(server string) (float64, int, error) {
	var samples []float64
	var lastErr error
	for i := 0; i < 3; i++ {
		id := uint16(0x4f00 + i)
		start := time.Now()
		conn, err := net.DialTimeout("udp", net.JoinHostPort(server, "53"), 1500*time.Millisecond)
		if err != nil {
			lastErr = err
			continue
		}
		_ = conn.SetDeadline(time.Now().Add(1500 * time.Millisecond))
		if _, err := conn.Write(buildDNSQuery(id, "www.google.com")); err != nil {
			lastErr = err
			conn.Close()
			continue
		}
		buf := make([]byte, 2048)
		n, err := conn.Read(buf)
		conn.Close()
		if err != nil {
			lastErr = err
			continue
		}
		if !validDNSResponse(buf[:n], id) {
			lastErr = fmt.Errorf("رد DNS مش سليم")
			continue
		}
		samples = append(samples, float64(time.Since(start).Microseconds())/1000)
	}
	if len(samples) == 0 {
		if lastErr == nil {
			lastErr = fmt.Errorf("مفيش رد")
		}
		return 0, 0, lastErr
	}
	return medianFloat(samples), len(samples), nil
}

// benchmarkDNS measures every candidate in parallel (bounded: each
// resolver is capped at 3×1.5s).
func benchmarkDNS() []dnsCandidate {
	cands := dnsCandidates(currentResolverServer())
	var wg sync.WaitGroup
	for i := range cands {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			median, samples, err := measureDNS(cands[i].Server)
			if err != nil {
				cands[i].Error = err.Error()
				return
			}
			cands[i].OK = true
			cands[i].MedianMs = median
			cands[i].Samples = samples
		}(i)
	}
	wg.Wait()
	sort.SliceStable(cands, func(i, j int) bool {
		if cands[i].OK != cands[j].OK {
			return cands[i].OK
		}
		return cands[i].MedianMs < cands[j].MedianMs
	})
	return cands
}

func dnsBenchmarkNote() string {
	note := "القياس استعلامات DNS مباشرة لكل سيرفر (وسيط 3 محاولات، اسم عام www.google.com) — بيقيس سرعة رد السيرفر نفسه، مش سرعة النت كلها"
	if torRunning() {
		note += ". ⚠ Tor شغال: استعلامات القياس دي بتطلع مباشرة بره Tor عشان تتقاس صح"
	}
	return note
}

// chooseFastestDNS picks the lowest-median successful candidate. Ties
// (within 1ms) prefer the current resolver: no change without a real gain.
func chooseFastestDNS(results []dnsCandidate) (dnsCandidate, bool) {
	var best *dnsCandidate
	for i := range results {
		if !results[i].OK {
			continue
		}
		if best == nil || results[i].MedianMs < best.MedianMs-1 {
			best = &results[i]
		} else if results[i].IsCurrent && results[i].MedianMs <= best.MedianMs+1 {
			best = &results[i]
		}
	}
	if best == nil {
		return dnsCandidate{}, false
	}
	return *best, true
}

// ---- apply fastest DNS with persisted snapshot/restore ----

type speedDNSSnapshot struct {
	DNS           map[string]adapterDNS `json:"dns"`
	AppliedName   string                `json:"applied_name"`
	AppliedServer string                `json:"applied_server"`
	AppliedAt     string                `json:"applied_at"`
}

func speedDNSSnapshotPath() string {
	return filepath.Join(appDir(), "speed-dns-snapshot.json")
}

func loadSpeedDNSSnapshot() *speedDNSSnapshot {
	b, err := os.ReadFile(speedDNSSnapshotPath())
	if err != nil {
		return nil
	}
	var s speedDNSSnapshot
	if json.Unmarshal(b, &s) != nil || len(s.DNS) == 0 {
		return nil
	}
	return &s
}

func dnsPairCommands(adapters []string, primary, secondary string) [][]string {
	var cmds [][]string
	for _, a := range adapters {
		cmds = append(cmds, []string{"interface", "ip", "set", "dns", "name=" + a, "static", primary})
		if secondary != "" {
			cmds = append(cmds, []string{"interface", "ip", "add", "dns", "name=" + a, secondary, "index=2"})
		}
	}
	return cmds
}

func dnsIsServer(server string) bool {
	snap := currentDNS()
	if len(snap) == 0 {
		return false
	}
	for _, d := range snap {
		found := false
		for _, s := range d.Servers {
			if s == server {
				found = true
			}
		}
		if !found {
			return false
		}
	}
	return true
}

// applyFastestDNS benchmarks, then applies the winner. The pre-change
// DNS is snapshotted to disk ONCE (re-entering speed mode never
// overwrites the original), so restoreSpeedDNS returns exactly to it.
func applyFastestDNS() (string, error) {
	if runtime.GOOS != "windows" {
		return "", fmt.Errorf("تغيير DNS لويندوز بس")
	}
	results := benchmarkDNS()
	for _, r := range results {
		if r.OK {
			st.logf("قياس DNS: %s (%s) وسيط %.1fms من %d محاولات", r.Name, r.Server, r.MedianMs, r.Samples)
		} else {
			st.logf("قياس DNS: %s (%s) فشل — %s", r.Name, r.Server, r.Error)
		}
	}
	best, ok := chooseFastestDNS(results)
	if !ok {
		return "", fmt.Errorf("كل سيرفرات DNS فشلت في القياس — ما غيّرتس حاجة")
	}
	if best.IsCurrent {
		return fmt.Sprintf("الـDNS الحالي (%s) هو الأسرع أصلًا بوسيط %.1fms — ما غيّرتس حاجة", best.Server, best.MedianMs), nil
	}
	adapters, err := connectedAdapters()
	if err != nil {
		return "", err
	}
	if loadSpeedDNSSnapshot() == nil {
		snap := &speedDNSSnapshot{
			DNS: currentDNS(), AppliedName: best.Name, AppliedServer: best.Server,
			AppliedAt: time.Now().Format("2006-01-02 15:04"),
		}
		b, _ := json.Marshal(snap)
		if err := os.WriteFile(speedDNSSnapshotPath(), b, 0o600); err != nil {
			return "", fmt.Errorf("معرفتش أحفظ صورة DNS الأصلي، فما غيّرتس حاجة: %v", err)
		}
		st.logf("حفظت DNS الأصلي قبل التغيير — زرار «رجّع DNS الأصلي» بيرجّعه بالظبط")
	}
	if st.snapshot().AdBlockOn {
		st.logf("⚠ منع الإعلانات شغال وDNS بتاعه AdGuard — أسرع DNS هيغطي طبقة DNS بتاعة منع الإعلانات (مانع المتصفح يفضل شغال)، واسترجاع DNS بيرجع لـAdGuard")
	}
	if err := applyNetsh(dnsPairCommands(adapters, best.Server, best.Secondary), func() bool {
		return dnsIsServer(best.Server)
	}); err != nil {
		return "", err
	}
	return fmt.Sprintf("أسرع DNS اتطبق واتأكدت منه: %s (%s) بوسيط %.1fms", best.Name, best.Server, best.MedianMs), nil
}

func restoreSpeedDNS() error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("تغيير DNS لويندوز بس")
	}
	snap := loadSpeedDNSSnapshot()
	if snap == nil {
		return fmt.Errorf("مفيش صورة DNS محفوظة من وضع السرعة — مفيش حاجة أرجّعها")
	}
	if err := applyNetsh(dnsRestoreCommands(snap.DNS), func() bool {
		return !dnsIsServer(snap.AppliedServer) || snap.AppliedServer == ""
	}); err != nil {
		return err
	}
	_ = os.Remove(speedDNSSnapshotPath())
	st.logf("✓ DNS رجع زي ما كان قبل وضع السرعة بالظبط")
	return nil
}

func flushDNS() error {
	if runtime.GOOS != "windows" {
		return fmt.Errorf("مسح كاش DNS بالأمر ده لويندوز بس")
	}
	cmd := hiddenCommand("ipconfig", "/flushdns")
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	if err != nil {
		return fmt.Errorf("%s", strings.TrimSpace(string(out)))
	}
	return nil
}

// ---- adapter power-save status ----

type adapterInfo struct {
	Name      string `json:"name"`
	Status    string `json:"status"`
	LinkSpeed string `json:"link_speed"`
	PowerSave string `json:"power_save"` // arabic label
}

// parseAdapterLines parses "Name|Status|LinkSpeed|AllowTurnOff" lines
// from the PowerShell probe. AllowTurnOff: Enabled = Windows may power
// the adapter down to save energy (can add wake-up latency/spikes).
func parseAdapterLines(out string) []adapterInfo {
	var infos []adapterInfo
	for _, line := range strings.Split(out, "\n") {
		parts := strings.Split(strings.TrimRight(line, "\r"), "|")
		if len(parts) != 4 || strings.TrimSpace(parts[0]) == "" {
			continue
		}
		power := "مش معروف"
		switch strings.TrimSpace(parts[3]) {
		case "Enabled":
			power = "مفعّل — ويندوز ممكن ينام الكارت لتوفير الطاقة (ممكن يعمل تقطيع/تأخير صحيان)"
		case "Disabled":
			power = "مقفول — الكارت صاحي دايمًا (أحسن للثبات)"
		case "Unsupported", "":
			power = "غير مدعوم/مش مقروء على الكارت ده"
		}
		infos = append(infos, adapterInfo{
			Name: strings.TrimSpace(parts[0]), Status: strings.TrimSpace(parts[1]),
			LinkSpeed: strings.TrimSpace(parts[2]), PowerSave: power,
		})
	}
	return infos
}

func adapterInfos() ([]adapterInfo, error) {
	if runtime.GOOS != "windows" {
		return nil, fmt.Errorf("فحص كروت الشبكة لويندوز بس")
	}
	script := `Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object { $pm = Get-NetAdapterPowerManagement -Name $_.Name -ErrorAction SilentlyContinue; "$($_.Name)|$($_.Status)|$($_.LinkSpeed)|$($pm.AllowComputerToTurnOffDevice)" }`
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	infos := parseAdapterLines(string(out))
	if len(infos) == 0 {
		return nil, fmt.Errorf("معرفتش أقرا كروت الشبكة: %v %s", err, strings.TrimSpace(string(out)))
	}
	return infos, nil
}

// ---- top background-traffic processes (Windows counters) ----

type processTraffic struct {
	Name        string  `json:"name"`
	IOBytesSec  float64 `json:"io_bytes_sec"`
	Connections int     `json:"connections"`
}

// parseProcessTraffic parses "name|ioBytesSec|connections" lines, sorts
// by IO rate descending and keeps the top n with real activity.
func parseProcessTraffic(out string, n int) []processTraffic {
	var procs []processTraffic
	for _, line := range strings.Split(out, "\n") {
		parts := strings.Split(strings.TrimRight(line, "\r"), "|")
		if len(parts) != 3 {
			continue
		}
		name := strings.TrimSpace(parts[0])
		ioBps, err1 := strconv.ParseFloat(strings.TrimSpace(parts[1]), 64)
		conns, err2 := strconv.Atoi(strings.TrimSpace(parts[2]))
		if name == "" || err1 != nil || err2 != nil {
			continue
		}
		if ioBps <= 0 && conns == 0 {
			continue
		}
		procs = append(procs, processTraffic{Name: name, IOBytesSec: ioBps, Connections: conns})
	}
	sort.SliceStable(procs, func(i, j int) bool { return procs[i].IOBytesSec > procs[j].IOBytesSec })
	if len(procs) > n {
		procs = procs[:n]
	}
	return procs
}

func topProcessTraffic() ([]processTraffic, error) {
	if runtime.GOOS != "windows" {
		return nil, fmt.Errorf("عدادات العمليات لويندوز بس")
	}
	// IO Data Bytes/sec per process (2 samples, 1s apart; second sample
	// is the rate) + established TCP connections per process name.
	script := `
$conns = @{}
Get-NetTCPConnection -State Established -ErrorAction SilentlyContinue | ForEach-Object {
  $p = Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue
  if ($p) { $conns[$p.ProcessName] = 1 + [int]$conns[$p.ProcessName] }
}
$samples = (Get-Counter '\Process(*)\IO Data Bytes/sec' -SampleInterval 1 -MaxSamples 2 -ErrorAction SilentlyContinue).CounterSamples
$samples | Where-Object { $_.InstanceName -notin @('_total','idle') -and $_.CookedValue -gt 0 } | ForEach-Object {
  $base = $_.InstanceName -replace '#\d+$',''
  "$base|$([math]::Round($_.CookedValue))|$([int]$conns[$base])"
}`
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	cmd := hiddenCommandContext(ctx, "powershell", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script)
	hideWindow(cmd)
	out, err := cmd.CombinedOutput()
	procs := parseProcessTraffic(string(out), 8)
	if len(procs) == 0 {
		return nil, fmt.Errorf("معرفتش أقرا عدادات العمليات: %v", err)
	}
	return procs, nil
}

// ---- download speed sample (approximate, bounded) ----

type downloadSample struct {
	OK      bool    `json:"ok"`
	Mbps    float64 `json:"mbps"`
	Bytes   int64   `json:"bytes"`
	Seconds float64 `json:"seconds"`
	Label   string  `json:"label"`
	Error   string  `json:"error,omitempty"`
}

// mbpsFromSample is the pure rate calculation.
func mbpsFromSample(bytes int64, seconds float64) float64 {
	if bytes <= 0 || seconds <= 0 {
		return 0
	}
	return float64(bytes) * 8 / seconds / 1e6
}

func measureDownload() downloadSample {
	label := "قياس تقريبي: عينة تنزيل واحدة لحد 5 ميجا من Cloudflare على المسار المباشر/WARP (مش من Tor) — الرقم الحقيقي بيختلف حسب السيرفر والوقت"
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, "GET", "https://speed.cloudflare.com/__down?bytes=5000000", nil)
	if err != nil {
		return downloadSample{Label: label, Error: err.Error()}
	}
	start := time.Now()
	resp, err := (&http.Client{}).Do(req)
	if err != nil {
		return downloadSample{Label: label, Error: "معرفتش أوصل لسيرفر القياس: " + err.Error()}
	}
	defer resp.Body.Close()
	if resp.StatusCode != 200 {
		return downloadSample{Label: label, Error: fmt.Sprintf("سيرفر القياس رد %d", resp.StatusCode)}
	}
	// Read with a hard 15s measurement window; a partial sample over a
	// slow line still yields an honest rate from bytes actually received.
	deadline := start.Add(15 * time.Second)
	buf := make([]byte, 64*1024)
	var total int64
	for time.Now().Before(deadline) {
		n, rerr := resp.Body.Read(buf)
		total += int64(n)
		if rerr == io.EOF {
			break
		}
		if rerr != nil {
			break
		}
	}
	secs := time.Since(start).Seconds()
	if total < 256*1024 {
		return downloadSample{Label: label, Bytes: total, Seconds: secs,
			Error: "العينة صغيرة قوي عشان يتحسب منها رقم يعتمد عليه — الخط بطيء جدًا أو القياس اتقطع"}
	}
	return downloadSample{
		OK: true, Mbps: mbpsFromSample(total, secs),
		Bytes: total, Seconds: secs, Label: label,
	}
}

// ---- aggregate ----

type metricsReport struct {
	MeasuredAt  string           `json:"measured_at"`
	Mode        string           `json:"mode"`
	TorOn       bool             `json:"tor_on"`
	Quic        string           `json:"quic"`
	Gateway     string           `json:"gateway"`
	PingGW      pingStats        `json:"ping_gateway"`
	PingCF      pingStats        `json:"ping_cloudflare"`
	DNS         []dnsCandidate   `json:"dns"`
	DNSNote     string           `json:"dns_note"`
	Adapters    []adapterInfo    `json:"adapters"`
	AdapterErr  string           `json:"adapter_error,omitempty"`
	Processes   []processTraffic `json:"processes"`
	ProcessErr  string           `json:"process_error,omitempty"`
	ProcessNote string           `json:"process_note"`
	Download    *downloadSample  `json:"download,omitempty"`
}

var metricsMu sync.Mutex

func collectMetrics(withDownload bool) metricsReport {
	metricsMu.Lock() // one measurement at a time: never pile up work
	defer metricsMu.Unlock()
	rep := metricsReport{
		MeasuredAt:  time.Now().Format("15:04:05"),
		Mode:        currentMode(),
		TorOn:       torRunning(),
		Quic:        readQuicState(),
		Gateway:     defaultGateway(),
		DNSNote:     dnsBenchmarkNote(),
		ProcessNote: "الرقم من عداد ويندوز IO Data Bytes/sec (شبكة + ديسك مع بعض — ويندوز ما بيديش بايتات شبكة لكل عملية بسهولة)، وجنبه عدد اتصالات TCP المفتوحة. اللي ساحب كتير هنا وانت مش بتستخدمه هو اللي بيخنق يوتيوب",
	}
	var wg sync.WaitGroup
	wg.Add(4)
	go func() {
		defer wg.Done()
		if rep.Gateway != "" {
			rep.PingGW = runPingStats(rep.Gateway)
		} else {
			rep.PingGW = pingStats{Target: "البوابة", Error: "معرفتش أحدد عنوان الراوتر/البوابة"}
		}
	}()
	go func() { defer wg.Done(); rep.PingCF = runPingStats("1.1.1.1") }()
	go func() { defer wg.Done(); rep.DNS = benchmarkDNS() }()
	go func() {
		defer wg.Done()
		var inner sync.WaitGroup
		inner.Add(2)
		go func() {
			defer inner.Done()
			infos, err := adapterInfos()
			rep.Adapters = infos
			if err != nil {
				rep.AdapterErr = err.Error()
			}
		}()
		go func() {
			defer inner.Done()
			procs, err := topProcessTraffic()
			rep.Processes = procs
			if err != nil {
				rep.ProcessErr = err.Error()
			}
		}()
		inner.Wait()
	}()
	if withDownload {
		wg.Add(1)
		go func() {
			defer wg.Done()
			d := measureDownload()
			rep.Download = &d
		}()
	}
	wg.Wait()
	st.logf("📊 قياس %s: بينج البوابة %s، بينج 1.1.1.1 %s", rep.MeasuredAt, pingSummary(rep.PingGW), pingSummary(rep.PingCF))
	return rep
}

func pingSummary(p pingStats) string {
	if !p.OK {
		return "فشل (" + p.Error + ")"
	}
	return fmt.Sprintf("متوسط %.0fms، اهتزاز %.0fms، فقد %.0f%%", p.AvgMs, p.JitterMs, p.LossPct)
}
