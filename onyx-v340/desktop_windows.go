//go:build windows

package main

import "github.com/jchv/go-webview2"

// runDesktop shows the UI in its own native window (WebView2, built into
// Windows 11) instead of a browser tab. Returns false if WebView2 is
// unavailable so the caller can fall back to the browser.
func runDesktop(url string) bool {
	w := webview2.NewWithOptions(webview2.WebViewOptions{
		Debug:     false,
		AutoFocus: true,
		WindowOptions: webview2.WindowOptions{
			Title:  "ONYX IP Changer 👹",
			Width:  1320,
			Height: 880,
			Center: true,
		},
	})
	if w == nil {
		return false
	}
	defer w.Destroy()
	w.Navigate(url)
	w.Run()
	// Window closed: restore network settings if devil mode was on.
	devilOff()
	return true
}
