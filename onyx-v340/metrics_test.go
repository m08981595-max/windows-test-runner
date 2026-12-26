package main

import (
	"encoding/binary"
	"strings"
	"testing"
)

func TestParsePingStatsWindows(t *testing.T) {
	out := "Pinging 1.1.1.1 with 32 bytes of data:\r\n" +
		"Reply from 1.1.1.1: bytes=32 time=20ms TTL=55\r\n" +
		"Reply from 1.1.1.1: bytes=32 time=30ms TTL=55\r\n" +
		"Reply from 1.1.1.1: bytes=32 time=25ms TTL=55\r\n" +
		"Request timed out.\r\n" +
		"Ping statistics for 1.1.1.1:\r\n" +
		"    Packets: Sent = 4, Received = 3, Lost = 1 (25% loss),\r\n"
	s := parsePingStats(out, "1.1.1.1")
	if !s.OK || s.Sent != 4 || s.Received != 3 || s.LossPct != 25 {
		t.Fatalf("stats = %+v", s)
	}
	if s.AvgMs != 25 || s.MinMs != 20 || s.MaxMs != 30 {
		t.Fatalf("avg/min/max = %v/%v/%v", s.AvgMs, s.MinMs, s.MaxMs)
	}
	// jitter: (|30-20| + |25-30|) / 2 = 7.5
	if s.JitterMs != 7.5 {
		t.Fatalf("jitter = %v, want 7.5", s.JitterMs)
	}
}

func TestParsePingStatsLinuxAndFailure(t *testing.T) {
	out := "64 bytes from 1.1.1.1: icmp_seq=1 ttl=55 time=20.0 ms\n" +
		"64 bytes from 1.1.1.1: icmp_seq=2 ttl=55 time=22.0 ms\n" +
		"8 packets transmitted, 2 received, 75% packet loss, time 1400ms\n"
	s := parsePingStats(out, "1.1.1.1")
	if !s.OK || s.Sent != 8 || s.Received != 2 || s.LossPct != 75 || s.AvgMs != 21 {
		t.Fatalf("linux stats = %+v", s)
	}
	dead := parsePingStats("Request timed out.\nPackets: Sent = 8, Received = 0, Lost = 8 (100% loss),", "x")
	if dead.OK || dead.Error == "" || dead.LossPct != 100 {
		t.Fatalf("dead ping must fail honestly, got %+v", dead)
	}
}

func TestParseDefaultGateway(t *testing.T) {
	win := "   IPv4 Address. . . . . . . . . . . : 192.168.1.5\r\n   Default Gateway . . . . . . . . . : 192.168.1.1\r\n"
	if got := parseDefaultGateway(win); got != "192.168.1.1" {
		t.Fatalf("windows gateway = %q", got)
	}
	if got := parseDefaultGateway("default via 10.0.0.1 dev eth0 proto dhcp\n"); got != "10.0.0.1" {
		t.Fatalf("linux gateway = %q", got)
	}
	if got := parseDefaultGateway("no gateway here"); got != "" {
		t.Fatalf("gateway invented: %q", got)
	}
}

func TestDNSCandidatesAndChoice(t *testing.T) {
	cands := dnsCandidates("1.1.1.1") // current == Cloudflare: merged
	servers := map[string]dnsCandidate{}
	for _, c := range cands {
		if _, dup := servers[c.Server]; dup {
			t.Fatalf("duplicate server %s", c.Server)
		}
		servers[c.Server] = c
	}
	for _, want := range []string{"62.240.110.197", "94.140.14.14", "1.1.1.1", "8.8.8.8", "9.9.9.9"} {
		if _, ok := servers[want]; !ok {
			t.Fatalf("candidate %s missing from %v", want, cands)
		}
	}
	if !servers["1.1.1.1"].IsCurrent {
		t.Fatal("merged Cloudflare must keep IsCurrent")
	}
	if got := dnsCandidates(""); len(got) != 5 {
		t.Fatalf("no-current candidates = %d, want 5 presets", len(got))
	}

	results := []dnsCandidate{
		{Name: "الحالي", Server: "192.168.1.1", IsCurrent: true, OK: true, MedianMs: 40},
		{Name: "Cloudflare", Server: "1.1.1.1", OK: true, MedianMs: 12},
		{Name: "Google", Server: "8.8.8.8", OK: false, Error: "timeout"},
	}
	best, ok := chooseFastestDNS(results)
	if !ok || best.Server != "1.1.1.1" {
		t.Fatalf("fastest = %+v ok=%v", best, ok)
	}
	// Tie within 1ms: keep current, no pointless change.
	results[1].MedianMs = 39.5
	best, _ = chooseFastestDNS(results)
	if !best.IsCurrent {
		t.Fatalf("tie must prefer current, got %+v", best)
	}
	// All failed: no choice, never a fake winner.
	for i := range results {
		results[i].OK = false
	}
	if _, ok := chooseFastestDNS(results); ok {
		t.Fatal("all-failed benchmark must not choose a winner")
	}
}

func TestDNSQueryAndResponseValidation(t *testing.T) {
	q := buildDNSQuery(0x1234, "www.google.com")
	if binary.BigEndian.Uint16(q[0:2]) != 0x1234 || binary.BigEndian.Uint16(q[4:6]) != 1 {
		t.Fatalf("query header wrong: % x", q[:12])
	}
	if !strings.Contains(string(q), "google") {
		t.Fatal("query missing name labels")
	}
	resp := make([]byte, 12)
	binary.BigEndian.PutUint16(resp[0:2], 0x1234)
	binary.BigEndian.PutUint16(resp[2:4], 0x8180) // QR+RD+RA, rcode 0
	binary.BigEndian.PutUint16(resp[6:8], 1)      // one answer
	if !validDNSResponse(resp, 0x1234) {
		t.Fatal("valid response rejected")
	}
	if validDNSResponse(resp, 0x9999) {
		t.Fatal("wrong-id response accepted")
	}
	binary.BigEndian.PutUint16(resp[2:4], 0x8183) // NXDOMAIN
	if validDNSResponse(resp, 0x1234) {
		t.Fatal("NXDOMAIN accepted as success")
	}
	binary.BigEndian.PutUint16(resp[2:4], 0x8180)
	binary.BigEndian.PutUint16(resp[6:8], 0)
	if validDNSResponse(resp, 0x1234) {
		t.Fatal("zero-answer response accepted")
	}
	if medianFloat([]float64{30, 10, 20}) != 20 || medianFloat([]float64{10, 20}) != 15 {
		t.Fatal("median wrong")
	}
}

func TestParseAdapterLines(t *testing.T) {
	out := "Wi-Fi|Up|866.7 Mbps|Enabled\r\nEthernet|Up|1 Gbps|Disabled\r\nWARP|Up|100 Gbps|Unsupported\r\ngarbage line\r\n"
	infos := parseAdapterLines(out)
	if len(infos) != 3 {
		t.Fatalf("adapters = %+v", infos)
	}
	if !strings.Contains(infos[0].PowerSave, "مفعّل") {
		t.Fatalf("power-save enabled label = %q", infos[0].PowerSave)
	}
	if !strings.Contains(infos[1].PowerSave, "مقفول") {
		t.Fatalf("power-save disabled label = %q", infos[1].PowerSave)
	}
}

func TestParseProcessTraffic(t *testing.T) {
	out := "chrome|5000000|12\r\nsvchost|9000000|30\r\nidleproc|0|0\r\nbroken|xx|1\r\nsteam|2000000|3\r\n"
	procs := parseProcessTraffic(out, 2)
	if len(procs) != 2 || procs[0].Name != "svchost" || procs[1].Name != "chrome" {
		t.Fatalf("top processes = %+v", procs)
	}
	if procs[0].Connections != 30 {
		t.Fatalf("connections = %d", procs[0].Connections)
	}
}

func TestMbpsFromSample(t *testing.T) {
	// 5 MB in 4s = 10 Mbps.
	if got := mbpsFromSample(5_000_000, 4); got != 10 {
		t.Fatalf("mbps = %v, want 10", got)
	}
	if mbpsFromSample(0, 4) != 0 || mbpsFromSample(100, 0) != 0 {
		t.Fatal("zero sample must not invent a rate")
	}
}

func TestDNSPairCommands(t *testing.T) {
	cmds := dnsPairCommands([]string{"Wi-Fi"}, "1.1.1.1", "1.0.0.1")
	if len(cmds) != 2 || cmds[0][6] != "1.1.1.1" || cmds[1][5] != "1.0.0.1" {
		t.Fatalf("pair commands = %v", cmds)
	}
	single := dnsPairCommands([]string{"Wi-Fi"}, "192.168.1.1", "")
	if len(single) != 1 {
		t.Fatalf("single-server commands = %v", single)
	}
}
