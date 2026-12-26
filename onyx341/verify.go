package main

// Multi-source Tor exit-country verification (v3.2.2).
//
// Observed on device 2026-12-25 14:10/14:12 Cairo: Tor bootstrapped 100%
// with real exits and the proxy/policy were pinned, but the single
// verification source (ip-api.com) timed out at 25s twice, so account
// mode honestly rolled back both times. One flaky endpoint must not
// decide success. Verification now tries several independent sources
// through the same Tor SOCKS tunnel, each with a short timeout, in
// bounded rounds with backoff. It accepts only when a source confirms
// the chosen country; disagreement or total timeout still fails
// honestly with the reason named.

import (
	"bufio"
	"crypto/tls"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"strings"
	"time"
)

type exitSource struct {
	name  string
	host  string
	path  string
	https bool
	parse func([]byte) (ipInfo, error)
}

func parseIPAPI(b []byte) (ipInfo, error) {
	var j struct {
		Country     string `json:"country"`
		CountryCode string `json:"countryCode"`
		City        string `json:"city"`
		ISP         string `json:"isp"`
		Query       string `json:"query"`
	}
	if err := json.Unmarshal(b, &j); err != nil {
		return ipInfo{}, err
	}
	return finishInfo(j.Query, j.Country, j.CountryCode, j.City, j.ISP)
}

func parseIPAPICo(b []byte) (ipInfo, error) {
	var j struct {
		IP          string `json:"ip"`
		CountryName string `json:"country_name"`
		CountryCode string `json:"country_code"`
		City        string `json:"city"`
		Org         string `json:"org"`
	}
	if err := json.Unmarshal(b, &j); err != nil {
		return ipInfo{}, err
	}
	return finishInfo(j.IP, j.CountryName, j.CountryCode, j.City, j.Org)
}

func parseIPInfoIO(b []byte) (ipInfo, error) {
	var j struct {
		IP      string `json:"ip"`
		Country string `json:"country"` // ISO code only
		City    string `json:"city"`
		Org     string `json:"org"`
	}
	if err := json.Unmarshal(b, &j); err != nil {
		return ipInfo{}, err
	}
	return finishInfo(j.IP, "", j.Country, j.City, j.Org)
}

func parseIPWho(b []byte) (ipInfo, error) {
	var j struct {
		IP          string `json:"ip"`
		Country     string `json:"country"`
		CountryCode string `json:"country_code"`
		City        string `json:"city"`
		Connection  struct {
			ISP string `json:"isp"`
		} `json:"connection"`
	}
	if err := json.Unmarshal(b, &j); err != nil {
		return ipInfo{}, err
	}
	return finishInfo(j.IP, j.Country, j.CountryCode, j.City, j.Connection.ISP)
}

// check.torproject.org confirms Tor + exit IP but not country; it can
// corroborate, never accept on its own.
func parseTorProject(b []byte) (ipInfo, error) {
	var j struct {
		IsTor bool   `json:"IsTor"`
		IP    string `json:"IP"`
	}
	if err := json.Unmarshal(b, &j); err != nil {
		return ipInfo{}, err
	}
	if !j.IsTor || net.ParseIP(j.IP) == nil {
		return ipInfo{}, fmt.Errorf("check.torproject: IsTor=%v", j.IsTor)
	}
	return ipInfo{PingMs: -1, IP: j.IP}, nil
}

func finishInfo(ip, country, code, city, isp string) (ipInfo, error) {
	code = strings.ToLower(strings.TrimSpace(code))
	if net.ParseIP(ip) == nil || len(code) != 2 {
		return ipInfo{}, fmt.Errorf("رد ناقص (ip=%q code=%q)", ip, code)
	}
	if country == "" {
		country = strings.ToUpper(code)
	}
	return ipInfo{
		PingMs: -1, IP: ip, City: city, ISP: isp,
		CountryCode: code,
		Country:     country + " (" + strings.ToUpper(code) + ")",
	}, nil
}

var exitSources = []exitSource{
	{"ip-api.com", "ip-api.com", "/json/?fields=status,country,countryCode,city,isp,query", false, parseIPAPI},
	{"ipapi.co", "ipapi.co", "/json/", true, parseIPAPICo},
	{"ipinfo.io", "ipinfo.io", "/json", true, parseIPInfoIO},
	{"ipwho.is", "ipwho.is", "/", true, parseIPWho},
	{"check.torproject.org", "check.torproject.org", "/api/ip", true, parseTorProject},
}

// fetchExitSource performs one HTTP(S) GET through the Tor SOCKS tunnel
// with a hard per-attempt deadline covering dial, TLS and body.
func fetchExitSource(src exitSource, timeout time.Duration) (ipInfo, error) {
	port := 80
	if src.https {
		port = 443
	}
	conn, err := socks5DialTimeout(torSocksAddr, src.host, port, timeout)
	if err != nil {
		return ipInfo{}, err
	}
	defer conn.Close()
	deadline := time.Now().Add(timeout)
	_ = conn.SetDeadline(deadline)
	if src.https {
		tconn := tls.Client(conn, &tls.Config{ServerName: src.host, MinVersion: tls.VersionTLS12})
		if err := tconn.Handshake(); err != nil {
			return ipInfo{}, err
		}
		conn = tconn
		_ = conn.SetDeadline(deadline)
	}
	fmt.Fprintf(conn, "GET %s HTTP/1.0\r\nHost: %s\r\nUser-Agent: ONYX-IP-Changer/%s\r\nAccept: application/json\r\n\r\n", src.path, src.host, version)
	br := bufio.NewReader(conn)
	status := ""
	for {
		line, err := br.ReadString('\n')
		if err != nil {
			return ipInfo{}, err
		}
		if status == "" {
			status = strings.TrimSpace(line)
		}
		if strings.TrimSpace(line) == "" {
			break
		}
	}
	if !strings.Contains(status, " 200") {
		return ipInfo{}, fmt.Errorf("HTTP %s", status)
	}
	body, err := io.ReadAll(io.LimitReader(br, 16384))
	if err != nil {
		return ipInfo{}, err
	}
	return src.parse(body)
}

type verifyConfig struct {
	perAttempt time.Duration
	rounds     int
	backoff    time.Duration // doubled each round
	budget     time.Duration
	sleep      func(time.Duration)
	fetch      func(exitSource, time.Duration) (ipInfo, error)
}

func defaultVerifyConfig() verifyConfig {
	return verifyConfig{
		perAttempt: 8 * time.Second,
		rounds:     3,
		backoff:    2 * time.Second,
		budget:     80 * time.Second,
		sleep:      time.Sleep,
		fetch:      fetchExitSource,
	}
}

// verifyExitCountry accepts only a source-confirmed chosen country
// (empty choice = any country). Two independent sources agreeing on a
// different country fail fast; a single wrong report is retried against
// the other sources and still fails honestly if nothing confirms.
func verifyExitCountry(country string, sources []exitSource, cfg verifyConfig) (ipInfo, error) {
	deadline := time.Now().Add(cfg.budget)
	wrong := map[string]int{}
	var wrongInfo ipInfo
	var lastErrs []string
	torConfirmedIP := ""
	backoff := cfg.backoff
	for round := 0; round < cfg.rounds; round++ {
		if round > 0 {
			remain := time.Until(deadline)
			if remain <= 0 {
				break
			}
			// Never sleep past the budget: verification runs under
			// torMu, so every extra second is a second the Tor
			// transition (and any blocking state reader) waits.
			if backoff > remain {
				cfg.sleep(remain)
				break
			}
			cfg.sleep(backoff)
			backoff *= 2
		}
		for _, src := range sources {
			remain := time.Until(deadline)
			if remain <= 0 {
				break
			}
			timeout := cfg.perAttempt
			if remain < timeout {
				timeout = remain
			}
			info, err := cfg.fetch(src, timeout)
			if err != nil {
				lastErrs = append(lastErrs, src.name+": "+err.Error())
				continue
			}
			if info.CountryCode == "" { // torproject corroboration only
				torConfirmedIP = info.IP
				continue
			}
			if countryMatches(country, info.CountryCode) {
				return info, nil
			}
			wrong[info.CountryCode]++
			wrongInfo = info
			if wrong[info.CountryCode] >= 2 {
				return wrongInfo, fmt.Errorf("مصدرين مستقلين أكدوا إن الخروج %s مش %s", info.Country, torCountries[country])
			}
		}
	}
	if len(wrong) > 0 {
		return wrongInfo, fmt.Errorf("الخروج الفعلي %s مش %s، ومفيش مصدر أكد البلد المختارة", wrongInfo.Country, torCountries[country])
	}
	if torConfirmedIP != "" {
		return ipInfo{PingMs: -1, IP: torConfirmedIP},
			fmt.Errorf("Tor نفسه مؤكد (IP %s) بس كل مصادر البلد فشلت: %s", torConfirmedIP, strings.Join(lastErrs, "؛ "))
	}
	return ipInfo{PingMs: -1},
		fmt.Errorf("كل مصادر تحقق البلد فشلت في %s: %s", cfg.budget, strings.Join(lastErrs, "؛ "))
}

// socksIPInfoFor verifies the Tor exit against the chosen country.
func socksIPInfoFor(country string) (ipInfo, error) {
	return verifyExitCountry(country, exitSources, defaultVerifyConfig())
}

// socksIPInfo reads the current Tor exit (any country), multi-source.
func socksIPInfo() (ipInfo, error) {
	return socksIPInfoFor("")
}
