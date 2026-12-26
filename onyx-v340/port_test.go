package main

import "testing"

func TestCandidatePortsSkipDirectAndRunner(t *testing.T) {
	ports := candidatePorts()
	if len(ports) != 18 {
		t.Fatalf("expected 18 candidate ports, got %d: %v", len(ports), ports)
	}
	for _, p := range ports {
		if p == 8770 {
			t.Fatalf("candidate ports must never include 8770 (Myus Direct): %v", ports)
		}
		if p == 8766 {
			t.Fatalf("candidate ports must never include 8766 (Runner UI): %v", ports)
		}
		if p < 8765 || p >= 8785 {
			t.Fatalf("port %d outside 8765-8784", p)
		}
	}
	if ports[0] != 8765 {
		t.Fatalf("first candidate should be 8765, got %d", ports[0])
	}
}
