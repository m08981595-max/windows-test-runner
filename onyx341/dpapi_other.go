//go:build !windows

package main

import "fmt"

// Off Windows we refuse to persist the password at all.
func protectSecret(s string) (string, error)   { return "", fmt.Errorf("not windows") }
func unprotectSecret(s string) (string, error) { return "", fmt.Errorf("not windows") }
