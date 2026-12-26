//go:build !windows

package main

func openChromeURL(url string) string {
	openBrowser(url)
	return "المتصفح الافتراضي"
}
