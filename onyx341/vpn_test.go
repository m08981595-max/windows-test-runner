package main

import (
	"bufio"
	"fmt"
	"net"
	"strings"
	"testing"
)

func TestParsePing(t *testing.T) {
	win := "Ping statistics for 1.1.1.1:\n    Minimum = 20ms, Maximum = 31ms, Average = 24ms"
	if got := parsePingMs(win); got != 24 {
		t.Fatalf("windows ping = %d, want 24", got)
	}
	lin := "rtt min/avg/max/mdev = 20.1/24.6/31.0/2.0 ms"
	if got := parsePingMs(lin); got != 25 {
		t.Fatalf("linux ping = %d, want 25", got)
	}
	if got := parsePingMs("request timed out"); got != -1 {
		t.Fatalf("timeout ping = %d, want -1", got)
	}
}

func TestParseAdapters(t *testing.T) {
	out := `
Admin State    State          Type             Interface Name
-------------------------------------------------------------------------
Enabled        Connected      Dedicated        Wi-Fi
Enabled        Disconnected   Dedicated        Ethernet
Enabled        Connected      Dedicated        Local Area Connection* 1
`
	got := parseAdapters(out)
	if len(got) != 2 || got[0] != "Wi-Fi" || got[1] != "Local Area Connection* 1" {
		t.Fatalf("adapters = %v", got)
	}
}

// Minimal SOCKS5 server that answers the ipify request itself.
func TestSocksPublicIP(t *testing.T) {
	ln, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer ln.Close()
	go func() {
		conn, err := ln.Accept()
		if err != nil {
			return
		}
		defer conn.Close()
		buf := make([]byte, 64)
		n, _ := conn.Read(buf) // greeting
		_ = n
		conn.Write([]byte{5, 0})
		n, _ = conn.Read(buf) // connect request
		_ = n
		conn.Write([]byte{5, 0, 0, 1, 127, 0, 0, 1, 0, 80})
		br := bufio.NewReader(conn)
		for {
			line, err := br.ReadString('\n')
			if err != nil || strings.TrimSpace(line) == "" {
				break
			}
		}
		fmt.Fprintf(conn, "HTTP/1.0 200 OK\r\nContent-Length: 12\r\n\r\n203.0.113.99")
	}()
	ip, err := socksPublicIP(ln.Addr().String())
	if err != nil {
		t.Fatal(err)
	}
	if ip != "203.0.113.99" {
		t.Fatalf("ip = %s", ip)
	}
}

func TestSnapshotParsers(t *testing.T) {
	if !parseWarpConnected("Status update: Connected\nNetwork: healthy") {
		t.Fatal("warp connected not detected")
	}
	if parseWarpConnected("Status update: Disconnected") {
		t.Fatal("warp disconnected misread as connected")
	}
	dhcp := "Configuration for interface \"Wi-Fi\"\n    DNS servers configured through DHCP:  192.168.1.1"
	if got := parseDNSServers(dhcp); got != nil {
		t.Fatalf("dhcp dns = %v, want nil (auto)", got)
	}
	static := "Statically Configured DNS Servers:    1.1.1.1\n                                      1.0.0.1"
	got := parseDNSServers(static)
	if len(got) != 2 || got[0] != "1.1.1.1" {
		t.Fatalf("static dns = %v", got)
	}
}

func TestParseWarpService(t *testing.T) {
	qc := "SERVICE_NAME: CloudflareWARP\n        START_TYPE         : 4   DISABLED\n"
	q := "SERVICE_NAME: CloudflareWARP\n        STATE              : 1  STOPPED\n"
	info := parseWarpService(qc, q)
	if !info.Installed || info.StartMode != "disabled" || info.State != "stopped" {
		t.Fatalf("disabled/stopped = %+v", info)
	}
	info = parseWarpService("SERVICE_NAME: CloudflareWARP\n START_TYPE : 2   AUTO_START\n",
		"SERVICE_NAME: CloudflareWARP\n STATE : 4  RUNNING\n")
	if info.StartMode != "auto" || info.State != "running" {
		t.Fatalf("auto/running = %+v", info)
	}
}
