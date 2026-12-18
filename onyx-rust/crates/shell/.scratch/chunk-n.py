import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    if old not in s:
        raise SystemExit(f'NOT FOUND: {old[:160]!r}')
    s = s.replace(old, new, 1)

# suspend minutes wiring
rep('''    long long idle = static_cast<long long>(NowS() - tabs_[i].last_active_s);
    int flags = SuspendFlags(tabs_[i]);
    if (onyx_tab_should_suspend(idle, flags, mode, pressure ? 1 : 0,
                                g_opt.suspend_idle_override) == 1)''',
'''    long long idle = static_cast<long long>(NowS() - tabs_[i].last_active_s);
    int flags = SuspendFlags(tabs_[i]);
    // إعداد المستخدم (دقائق خمول) عتبة صريحة ما لم يكن
    // موفر الذاكرة موقوفًا؛ تجاوز الاختبار يسبقه.
    int idle_override = g_opt.suspend_idle_override;
    if (idle_override <= 0 && mode != 0 && g_profile.suspend_idle_minutes > 0)
      idle_override = g_profile.suspend_idle_minutes * 60;
    if (onyx_tab_should_suspend(idle, flags, mode, pressure ? 1 : 0,
                                idle_override) == 1)''')

# favicon fallback method decl + impl + calls
rep('''  void FaviconFetched(int browser_id, const std::string& page_url,''',
'''  void FetchFaviconFallback(size_t index, const std::string& page_url);
  void FaviconFetched(int browser_id, const std::string& page_url,''')
rep('''void ShellWindow::FaviconFetched(int browser_id, const std::string& page_url,''',
'''void ShellWindow::FetchFaviconFallback(size_t index,
                                       const std::string& page_url) {
  // أيقونة معلنة غير قابلة للفك: محاولة واحدة لأصل
  // الموقع /favicon.ico قبل بلاطة الحرف.
  if (index >= tabs_.size() || tabs_[index].favicon_fallback_tried) return;
  size_t scheme_end = page_url.find("://");
  if (scheme_end == std::string::npos) return;
  size_t path = page_url.find('/', scheme_end + 3);
  std::string origin = path == std::string::npos
                           ? page_url
                           : page_url.substr(0, path);
  std::string fallback = origin + "/favicon.ico";
  if (tabs_[index].favicon_url == fallback) return;
  tabs_[index].favicon_fallback_tried = true;
  tabs_[index].favicon_url = fallback;
  auto request = CefRequest::Create();
  request->SetURL(fallback);
  request->SetMethod("GET");
  auto client = new FaviconFetchClient(CefRefPtr<ShellWindow>(this),
                                       tabs_[index].browser_id, page_url);
  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FALLBACK_FETCH", onyx::HostOf(page_url));
  }
}

void ShellWindow::FaviconFetched(int browser_id, const std::string& page_url,''')
rep('''  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || truncated || status < 200 || status >= 300) {
    if (i >= 0) Log("FAVICON_REJECTED", "status=" + std::to_string(status));
    return;
  }''',
'''  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || truncated || status < 200 || status >= 300) {
    if (i >= 0) {
      Log("FAVICON_REJECTED", "status=" + std::to_string(status));
      FetchFaviconFallback(static_cast<size_t>(i), page_url);
    }
    return;
  }''')
rep('''  if (m <= 0) {
    Log("FAVICON_REJECTED", "format");
    return;
  }''',
'''  if (m <= 0) {
    Log("FAVICON_REJECTED", "format");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }''')
rep('''  if (!image) {
    Log("FAVICON_REJECTED", "decode");
    return;
  }''',
'''  if (!image) {
    Log("FAVICON_REJECTED", "decode");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }''')
rep('''    tabs_[i].favicon_image = nullptr;
    tabs_[i].favicon_url.clear();
    tabs_[i].favicon_origin = onyx::HostOf(url);''',
'''    tabs_[i].favicon_image = nullptr;
    tabs_[i].favicon_url.clear();
    tabs_[i].favicon_fallback_tried = false;
    tabs_[i].favicon_origin = onyx::HostOf(url);''')
rep('''    if (m > 0) {
      std::string bytes(reinterpret_cast<char*>(out.data()), m);
      FaviconFetched(browser_id, tabs_[i].url, 200, bytes, false);
    }
    return;''',
'''    if (m > 0) {
      std::string bytes(reinterpret_cast<char*>(out.data()), m);
      FaviconFetched(browser_id, tabs_[i].url, 200, bytes, false);
    } else {
      Log("FAVICON_REJECTED", "data-format");
      FetchFaviconFallback(static_cast<size_t>(i), tabs_[i].url);
    }
    return;''')

# screenshot states
rep('''  } else if (g_opt.state == "shields") {
    ShowShieldsPanel();''',
'''  } else if (g_opt.state == "shields") {
    ShowShieldsPanel();
  } else if (g_opt.state == "groupeditor") {
    while (tabs_.size() < 3) OpenTab("onyx://newtab", false);
    if (tabs_[1].group_id == 0) GroupTabNew(1);
    JoinGroup(2, tabs_[1].group_id);
    ShowGroupEditor(tabs_[1].group_id);
  } else if (g_opt.state == "siteinfo") {
    ShowSiteInfo();''')

# ONYX_SELF_PATH
rep('''int main(int argc, char* argv[]) {
  g_t0 = std::chrono::steady_clock::now();''',
'''int main(int argc, char* argv[]) {
  g_t0 = std::chrono::steady_clock::now();
  // أرشفة الحزمة الحالية قبل أول تحديث (إغلاق فجوة
  // الرجوع الأول): مسار التنفيذي الحقيقي لRust.
  {
    char self_buf[4096];
    ssize_t len = readlink("/proc/self/exe", self_buf, sizeof(self_buf) - 1);
    if (len > 0) {
      self_buf[len] = '\\0';
      setenv("ONYX_SELF_PATH", self_buf, 1);
    }
  }''')

p.write_text(s)
print('chunk N ok')
