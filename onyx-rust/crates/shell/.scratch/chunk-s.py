import pathlib
root = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell')
p = root / 'cef-host/stage7_host.cc'
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:140]
    s = s.replace(old, new, 1)

# HARD-05: no cookies on favicon requests
rep('''  CefRefPtr<CefCookieAccessFilter> GetCookieAccessFilter(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request) override {
    std::string url = request->GetURL().ToString();''',
'''  CefRefPtr<CefCookieAccessFilter> GetCookieAccessFilter(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request) override {
    // HARD-05: جلب favicon بلا كوكيز النافذة إطلاقًا.
    if (request->GetResourceType() == RT_FAVICON)
      return new ShieldsCookieFilter();
    std::string url = request->GetURL().ToString();''')

# sidecar: 0600, no data URL (hash marker), unique tmp
rep('''    std::string path = dir + "/" + std::string(name_buf, nn);
    std::string tmp = path + ".tmp";''',
'''    std::string path = dir + "/" + std::string(name_buf, nn);
    static int tmp_counter = 0;
    std::string tmp = path + ".tmp." +
                      std::to_string(static_cast<long long>(getpid())) +
                      "." + std::to_string(++tmp_counter);''')
rep('''          if (i >= 0 && !tabs_[i].favicon_url.empty()) {
            std::ofstream side(path + ".url", std::ios::trunc);
            side << tabs_[i].favicon_url << "\\n";
          }''',
'''          if (i >= 0 && !tabs_[i].favicon_url.empty()) {
            // HARD-05: جانبي 0600 وبلا data URL كامل:
            // بصمة FNV قصيرة تكفي مطابقة الكاش.
            std::string stored = tabs_[i].favicon_url;
            if (stored.rfind("data:", 0) == 0) {
              unsigned long long h = 1469598103934665603ull;
              for (char c : stored) {
                h ^= static_cast<unsigned char>(c);
                h *= 1099511628211ull;
              }
              stored = "data-hash:" + std::to_string(h) + ":" +
                       std::to_string(stored.size());
            }
            WriteFile0600Atomic(path + ".url", stored + "\\n");
          }''')
# cache-used comparison must hash data urls the same way
rep('''      std::ifstream side(DataDir() + "/favicons/" +
                         std::string(name_buf, nn) + ".url");
      std::string stored;
      if (side && std::getline(side, stored) && stored == chosen) {''',
'''      std::string side_path = DataDir() + "/favicons/" +
                              std::string(name_buf, nn) + ".url";
      std::ifstream side(side_path);
      std::string stored;
      std::string expected = chosen;
      if (expected.rfind("data:", 0) == 0) {
        unsigned long long h = 1469598103934665603ull;
        for (char c : expected) {
          h ^= static_cast<unsigned char>(c);
          h *= 1099511628211ull;
        }
        expected = "data-hash:" + std::to_string(h) + ":" +
                   std::to_string(expected.size());
      }
      // HARD-05: كاش أقدم من 7 أيام يُعاد جلبه لا يُستعمل أبدًا.
      std::error_code sec;
      auto side_mtime = std::filesystem::last_write_time(side_path, sec);
      bool fresh = !sec && std::filesystem::file_time_type::clock::now() -
                                   side_mtime <
                               std::chrono::hours(24 * 7);
      if (fresh && side && std::getline(side, stored) &&
          stored == expected) {''')
# prune fetch list
rep('''  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FETCH", onyx::HostOf(tabs_[i].url));
  }''',
'''  auto fetch = CefURLRequest::Create(request, client, RequestContext());
  if (fetch) {
    if (favicon_fetches_.size() > 32)
      favicon_fetches_.erase(favicon_fetches_.begin(),
                             favicon_fetches_.begin() + 16);
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FETCH", onyx::HostOf(tabs_[i].url));
  }''')
# cache read size limit on navigation
rep('''      std::ifstream in(DataDir() + "/favicons/" + std::string(name_buf, nn),
                       std::ios::binary);
      if (in) {''',
'''      std::string cache_path =
          DataDir() + "/favicons/" + std::string(name_buf, nn);
      std::error_code cec;
      auto cache_size = std::filesystem::file_size(cache_path, cec);
      std::ifstream in(cache_path, std::ios::binary);
      if (in && !cec && cache_size <= (256u << 10)) {''')

p.write_text(s)

# Rust: JPEG dimension cap + group first color blue
v = root / 'src/visual_parity.rs'
t = v.read_text()
assert 'group_color_by_index(group_id.max(1) - 1)' in t
t = t.replace('group_color_by_index(group_id.max(1) - 1)',
              'group_color_by_index(group_id.max(1))  // أول مجموعة زرقاء لا رمادية خفية')
v.write_text(t)
print('chunk S ok')
