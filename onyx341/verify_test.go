package main

import (
	"errors"
	"strings"
	"testing"
	"time"
)

func testCfg(fetch func(exitSource, time.Duration) (ipInfo, error)) verifyConfig {
	return verifyConfig{
		perAttempt: time.Second, rounds: 3, backoff: time.Millisecond,
		budget: 30 * time.Second, sleep: func(time.Duration) {}, fetch: fetch,
	}
}

func usInfo() ipInfo {
	return ipInfo{PingMs: -1, IP: "203.0.113.7", Country: "United States (US)", CountryCode: "us"}
}

// First source times out (the observed ip-api failure), second confirms.
func TestVerifyFirstTimeoutSecondSucceeds(t *testing.T) {
	fetch := func(src exitSource, _ time.Duration) (ipInfo, error) {
		if src.name == "ip-api.com" {
			return ipInfo{}, errors.New("i/o timeout")
		}
		return usInfo(), nil
	}
	info, err := verifyExitCountry("us", exitSources, testCfg(fetch))
	if err != nil || info.CountryCode != "us" {
		t.Fatalf("want US confirmed via second source, got %+v err=%v", info, err)
	}
}

// Every source times out: honest failure naming the sources, bounded.
func TestVerifyAllTimeoutFails(t *testing.T) {
	calls := 0
	fetch := func(src exitSource, _ time.Duration) (ipInfo, error) {
		calls++
		return ipInfo{}, errors.New("i/o timeout")
	}
	_, err := verifyExitCountry("us", exitSources, testCfg(fetch))
	if err == nil || !strings.Contains(err.Error(), "ip-api.com") {
		t.Fatalf("want named all-sources failure, got %v", err)
	}
	if calls != len(exitSources)*3 {
		t.Fatalf("want bounded %d attempts, got %d", len(exitSources)*3, calls)
	}
}

// Wrong country from two independent sources: fail fast, never accept.
func TestVerifyWrongCountryFails(t *testing.T) {
	calls := 0
	fetch := func(src exitSource, _ time.Duration) (ipInfo, error) {
		calls++
		return ipInfo{PingMs: -1, IP: "203.0.113.9", Country: "Germany (DE)", CountryCode: "de"}, nil
	}
	info, err := verifyExitCountry("us", exitSources, testCfg(fetch))
	if err == nil || info.CountryCode != "de" {
		t.Fatalf("want wrong-country failure, got %+v err=%v", info, err)
	}
	if calls != 2 {
		t.Fatalf("want fail-fast after 2 agreeing sources, got %d calls", calls)
	}
}

// One wrong report, rest timeout: still fails, wrong country named.
func TestVerifySingleWrongRestTimeoutFails(t *testing.T) {
	fetch := func(src exitSource, _ time.Duration) (ipInfo, error) {
		if src.name == "ip-api.com" {
			return ipInfo{PingMs: -1, IP: "203.0.113.9", Country: "Germany (DE)", CountryCode: "de"}, nil
		}
		return ipInfo{}, errors.New("i/o timeout")
	}
	_, err := verifyExitCountry("us", exitSources, testCfg(fetch))
	if err == nil || !strings.Contains(err.Error(), "Germany") {
		t.Fatalf("want named wrong-country failure, got %v", err)
	}
}

// Tor confirmed but no country source answers: fail, Tor named.
func TestVerifyTorOnlyFailsHonestly(t *testing.T) {
	fetch := func(src exitSource, _ time.Duration) (ipInfo, error) {
		if src.name == "check.torproject.org" {
			return ipInfo{PingMs: -1, IP: "203.0.113.7"}, nil
		}
		return ipInfo{}, errors.New("i/o timeout")
	}
	_, err := verifyExitCountry("us", exitSources, testCfg(fetch))
	if err == nil || !strings.Contains(err.Error(), "Tor") {
		t.Fatalf("want Tor-confirmed-country-unconfirmed failure, got %v", err)
	}
}

func TestExitSourceParsers(t *testing.T) {
	cases := []struct {
		src  exitSource
		body string
		code string
	}{
		{exitSources[0], `{"country":"United States","countryCode":"US","city":"NYC","isp":"X","query":"203.0.113.7"}`, "us"},
		{exitSources[1], `{"ip":"203.0.113.7","country_name":"United States","country_code":"US","city":"NYC","org":"X"}`, "us"},
		{exitSources[2], `{"ip":"203.0.113.7","country":"US","city":"NYC","org":"X"}`, "us"},
		{exitSources[3], `{"ip":"203.0.113.7","country":"United States","country_code":"US","city":"NYC","connection":{"isp":"X"}}`, "us"},
	}
	for _, c := range cases {
		info, err := c.src.parse([]byte(c.body))
		if err != nil || info.CountryCode != c.code || info.IP != "203.0.113.7" {
			t.Errorf("%s: got %+v err=%v", c.src.name, info, err)
		}
	}
	if _, err := exitSources[4].parse([]byte(`{"IsTor":true,"IP":"203.0.113.7"}`)); err != nil {
		t.Errorf("torproject parse: %v", err)
	}
	if _, err := exitSources[0].parse([]byte(`{"countryCode":"","query":""}`)); err == nil {
		t.Error("empty ip-api reply must not parse as success")
	}
}

// Backoff must never sleep past the verification budget: verify
// runs under torMu, so overshoot extends the Tor transition.
func TestVerifySleepCappedByBudget(t *testing.T) {
	var slept time.Duration
	cfg := verifyConfig{
		perAttempt: time.Millisecond, rounds: 5,
		backoff: 10 * time.Second, budget: 50 * time.Millisecond,
		sleep: func(d time.Duration) { slept += d },
		fetch: func(exitSource, time.Duration) (ipInfo, error) {
			return ipInfo{}, errors.New("i/o timeout")
		},
	}
	_, err := verifyExitCountry("us", exitSources, cfg)
	if err == nil {
		t.Fatal("all-timeout must fail")
	}
	if slept > cfg.budget {
		t.Fatalf("slept %s past budget %s", slept, cfg.budget)
	}
}
