import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:120]
    s = s.replace(old, new, 1)

rep('''  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;''',
'''  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;
  bool OnResourceResponse(CefRefPtr<CefBrowser> browser,
                          CefRefPtr<CefFrame> frame,
                          CefRefPtr<CefRequest> request,
                          CefRefPtr<CefResponse> response) override;''')
rep('''CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(''',
'''bool ShellClient::OnResourceResponse(CefRefPtr<CefBrowser>,
                                     CefRefPtr<CefFrame>,
                                     CefRefPtr<CefRequest> request,
                                     CefRefPtr<CefResponse> response) {
  // حجب سكربتات Shields: CSP على الإطار الرئيسي يمنع
  // inline والشبكي معًا (إعداد محتوى Chromium وحده لم
  // يمنع inline في CEF كما أثبت اختبار الإغلاق).
  if (request->GetResourceType() == RT_MAIN_FRAME) {
    std::string url = request->GetURL().ToString();
    if (url.rfind("http", 0) == 0) {
      onyx::SiteShields site =
          shell_->SiteShieldsFor(onyx::HostOf(url));
      if (site.enabled && site.scripts_blocked) {
        response->SetHeaderByName("Content-Security-Policy",
                                  "script-src 'none'", false);
        Log("SCRIPTS_CSP_APPLIED", onyx::HostOf(url));
      }
    }
  }
  return false;
}

CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(''')
p.write_text(s)

t = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/test-closure.py')
u = t.read_text()
u = u.replace('''            is_png = bool(cached) and open(cached[0], "rb").read(8) == \\
                b"\\x89PNG\\r\\n\\x1a\\n"''',
'''            head = open(cached[0], "rb").read(8) if cached else b""
            is_png = head == b"\\x89PNG\\r\\n\\x1a\\n" or \\
                head[:2] == b"\\xff\\xd8"  # JPEG يبقى JPEG مخزنًا''')
u = u.replace('''    "/audio": ("<title>AudioSite</title><audio id=a loop src=/tone.wav>"
               "</audio><script>var a=document.getElementById('a');"
               "a.muted=true;a.play().then(function(){a.muted=false;"
               "a.volume=1;setTimeout(function(){fetch('/beacon?audio='"
               "+(!a.paused)+','+a.muted+','+a.volume+','+a.readyState)"
               "},1500)}).catch(function(e){fetch('/beacon?audio=err')})"
               "</script><h1>audio</h1>"),''',
'''    "/audio": ("<title>AudioSite</title>"
               "<audio id=a loop autoplay muted src=/tone.wav></audio>"
               "<script>var a=document.getElementById('a');"
               "function report(tag){fetch('/beacon?audio='+tag+','"
               "+(!a.paused)+','+a.muted+','+a.volume+','+a.readyState)}"
               "a.addEventListener('playing',function(){a.muted=false;"
               "a.volume=1;setTimeout(function(){report('true')},1200)});"
               "a.play().catch(function(e){report('err-'+e.name)});"
               "setTimeout(function(){report('late')},4000)"
               "</script><h1>audio</h1>"),''')
t.write_text(u)
print('chunk O ok')
