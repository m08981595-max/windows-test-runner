import pathlib
root = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell')
p = root / 'cef-host/stage7_host.cc'
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:140]
    s = s.replace(old, new, 1)

# HARD-03 chip transparent foreground button (both strips)
s = s.replace('chip->SetBackgroundColor(chip_color);',
              'chip->SetBackgroundColor(CefColorSetARGB(0, 0, 0, 0));')

# HARD-04 drag: drop on target counts, stale drag expires
rep('''    // إفلات سحب: ضغط على مصدر ومرور فوق هدف أثناء الضغط
    // (إن وصلت حالات الأزرار) ثم إفلات على المصدر.
    if (drag_from_ == static_cast<int>(index) && drag_hover_ >= 0 &&
        drag_hover_ != drag_from_ &&
        drag_hover_ < static_cast<int>(tabs_.size())) {
      int from = drag_from_, to = drag_hover_;''',
'''    // إفلات سحب (HARD-04): الإفلات فوق الهدف ينقل،
    // والإفلات رجوعًا على المصدر بعد المرور فوق هدف ينقل
    // أيضًا؛ سحب قديم >10 ثوانٍ يلغى.
    if (drag_from_ >= 0 && NowS() - drag_start_s_ > 10) {
      drag_from_ = drag_hover_ = -1;
    }
    if (drag_from_ >= 0 && drag_hover_ >= 0 &&
        drag_hover_ != drag_from_ &&
        drag_hover_ < static_cast<int>(tabs_.size()) &&
        (static_cast<int>(index) == drag_hover_ ||
         static_cast<int>(index) == drag_from_)) {
      int from = drag_from_, to = drag_hover_;''')
rep('''  if (state == CEF_BUTTON_STATE_PRESSED) {
    drag_from_ = index;
    drag_hover_ = index;''',
'''  if (state == CEF_BUTTON_STATE_PRESSED) {
    drag_from_ = index;
    drag_hover_ = index;
    drag_start_s_ = NowS();''')
rep('''  int drag_from_ = -1;
  int drag_hover_ = -1;''',
'''  int drag_from_ = -1;
  int drag_hover_ = -1;
  double drag_start_s_ = 0;''')

# HARD-12 accessible fav name + Arabic New Tab title
rep('''  fav->SetAccessibleName(tab.title);''',
'''  fav->SetAccessibleName((Rtl() ? "أيقونة تبويب: " : "Tab icon: ") +
                         tab.title);''')
# localize default title at strip rebuild display level
rep('''  std::string title = tab.title;
  if (tab.audible && !tab.muted) title += " ♪";''',
'''  std::string title = tab.title;
  if (title == "New Tab" && Rtl()) title = "تبويب جديد";
  if (tab.audible && !tab.muted) title += " ♪";''')

# HARD-12 remove forced dark web content
rep('''    command_line->AppendSwitch("force-dark-mode");
''', '''    // لا فرض وضع داكن على محتوى الويب (HARD-12): نص أسود
    // على صفحات فاتحة يبقى مقروءًا؛ صفحاتنا الداخلية داكنة
    // بـCSSها نفسه.
''')

# HARD-01 attempt: no bfcache retaining suspended pages,
# close browser before removing its view.
rep('''        "disable-features",
        "HttpsFirstMode,HttpsFirstModeV2,HttpsFirstBalancedMode,"
        "AutomaticHttps");''',
'''        "disable-features",
        "HttpsFirstMode,HttpsFirstModeV2,HttpsFirstBalancedMode,"
        "AutomaticHttps,BackForwardCache");''')
rep('''  if (tab.view) {
    content_->RemoveChildView(tab.view);
    if (tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
    tab.view = nullptr;
  }
  tab.browser_id = 0;
  tab.suspended = true;''',
'''  if (tab.view) {
    if (tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
    content_->RemoveChildView(tab.view);
    tab.view = nullptr;
  }
  tab.browser_id = 0;
  tab.suspended = true;''')

p.write_text(s)
print('chunk Q ok')
