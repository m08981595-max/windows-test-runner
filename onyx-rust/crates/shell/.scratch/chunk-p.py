import pathlib, re
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:120]
    s = s.replace(old, new, 1)

# filter class before ShellClient
rep('''// عميل محرك واحد لكل نافذة: اعتراض وحجب، عناوين، اختصارات صفحة.''',
'''// حجب سكربتات Shields للإطار الرئيسي: حقن meta CSP في
// أول جسم HTML قبل أي سكربت (ترويسة الاستجابة لا تُعدَّل
// في CEF، وإعداد المحتوى وحده لم يمنع inline تشغيلًا).
class CspMetaFilter : public CefResponseFilter {
 public:
  bool InitFilter() override { return true; }
  FilterStatus Filter(void* data_in, size_t data_in_size,
                      size_t& data_in_read, void* data_out,
                      size_t data_out_size,
                      size_t& data_out_written) override {
    if (!injected_) {
      pending_ = "<meta http-equiv=\\"Content-Security-Policy\\" "
                 "content=\\"script-src 'none'\\">";
      injected_ = true;
    }
    data_in_read = 0;
    data_out_written = 0;
    if (!pending_.empty()) {
      size_t n = std::min(pending_.size(), data_out_size);
      std::memcpy(data_out, pending_.data(), n);
      pending_.erase(0, n);
      data_out_written = n;
      return RESPONSE_FILTER_NEED_MORE_DATA;
    }
    if (data_in && data_in_size > 0) {
      size_t n = std::min(data_in_size, data_out_size);
      std::memcpy(data_out, data_in, n);
      data_in_read = n;
      data_out_written = n;
      return n < data_in_size ? RESPONSE_FILTER_NEED_MORE_DATA
                              : RESPONSE_FILTER_DONE;
    }
    return RESPONSE_FILTER_DONE;
  }

 private:
  bool injected_ = false;
  std::string pending_;
  IMPLEMENT_REFCOUNTING(CspMetaFilter);
};

// عميل محرك واحد لكل نافذة: اعتراض وحجب، عناوين، اختصارات صفحة.''')

# replace OnResourceResponse decl with filter decl
rep('''  bool OnResourceResponse(CefRefPtr<CefBrowser> browser,
                          CefRefPtr<CefFrame> frame,
                          CefRefPtr<CefRequest> request,
                          CefRefPtr<CefResponse> response) override;''',
'''  CefRefPtr<CefResponseFilter> GetResourceResponseFilter(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) override;''')

# replace impl
old = re.search(r'bool ShellClient::OnResourceResponse\(.*?\n\}\n\n', s, re.S)
assert old
new = '''CefRefPtr<CefResponseFilter> ShellClient::GetResourceResponseFilter(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
    CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) {
  if (request->GetResourceType() != RT_MAIN_FRAME) return nullptr;
  std::string url = request->GetURL().ToString();
  if (url.rfind("http", 0) != 0) return nullptr;
  std::string mime = response ? response->GetMimeType().ToString() : "";
  if (!mime.empty() && mime.find("html") == std::string::npos)
    return nullptr;
  onyx::SiteShields site = shell_->SiteShieldsFor(onyx::HostOf(url));
  if (site.enabled && site.scripts_blocked) {
    Log("SCRIPTS_CSP_APPLIED", onyx::HostOf(url));
    return new CspMetaFilter();
  }
  return nullptr;
}

'''
s = s[:old.start()] + new + s[old.end():]
p.write_text(s)
print('chunk P ok')
