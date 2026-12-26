//go:build !windows

package main

func newRegStore() regStore { return nil }

func proxyPermissionExtensions() []string { return nil }
