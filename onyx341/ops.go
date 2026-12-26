package main

// Shared action engine (ChatGPT advice, v3.4.0): conflicting ops
// serialize per key, global concurrency capped, every op logged
// with duration, long ops get a timeout. Confirm/rollback live in
// the individual features (cleanup quarantine, startup backup).

import (
	"fmt"
	"sync"
	"time"
)

var (
	opSem  = make(chan struct{}, 2)
	opKeys sync.Map // key -> *sync.Mutex
)

func runOp(key, label string, timeout time.Duration, fn func() error) error {
	muAny, _ := opKeys.LoadOrStore(key, &sync.Mutex{})
	mu := muAny.(*sync.Mutex)
	mu.Lock()
	defer mu.Unlock()
	opSem <- struct{}{}
	defer func() { <-opSem }()
	start := time.Now()
	done := make(chan error, 1)
	go func() { done <- fn() }()
	select {
	case err := <-done:
		if err != nil {
			st.logf("✗ %s (%s): %v", label, time.Since(start).Round(time.Millisecond), err)
		} else {
			st.logf("✓ %s (%s)", label, time.Since(start).Round(time.Millisecond))
		}
		return err
	case <-time.After(timeout):
		err := fmt.Errorf("مهلة %s خلصت — العملية ممكن تكون لسه شغالة في الخلفية", timeout)
		st.logf("⚠ %s: %v", label, err)
		return err
	}
}
