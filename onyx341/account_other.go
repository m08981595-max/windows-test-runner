//go:build !windows

package main

import "fmt"

func closeMainChrome() (bool, bool) { return false, true }

func launchMainChrome(profileName string, sig countrySignal) error {
	return fmt.Errorf("وضع بلد الحساب لويندوز بس")
}

func relaunchNormalChrome(profileName string, wasRunning bool) {}

func mainChromeCmdlines(profileName string) []string { return nil }
