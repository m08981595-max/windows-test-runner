import pathlib
root = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell')
p = root / 'cef-host/stage7_host.cc'
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:140]
    s = s.replace(old, new, 1)

rep('''  void OnWindowCreated(CefRefPtr<CefWindow> window) override;
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override;''',
'''  void OnWindowCreated(CefRefPtr<CefWindow> window) override;
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override;
  void OnWindowBoundsChanged(CefRefPtr<CefWindow>,
                             const CefRect& bounds) override {
    // HARD-02: حد 1080 نافذ عبر عرض مفضل لحاوية العنوان.
    if (!omnibox_delegate_) return;
    int avail = bounds.width - 560 -
                (vertical_tabs_ ? (vertical_collapsed_ ? 72 : 220) : 0) -
                (sidebar_on_ ? 48 : 0);
    int w = std::clamp(avail, 240, 1080);
    if (w != omnibox_width_) {
      omnibox_width_ = w;
      omnibox_delegate_->SetWidth(w);
      if (toolbar_) toolbar_->Layout();
      Log("OMNIBOX_WIDTH", std::to_string(w));
    }
  }''')
rep('''  CefRefPtr<CefLabelButton> site_info_btn_;''',
'''  CefRefPtr<CefLabelButton> site_info_btn_;
  CefRefPtr<CefPanel> omnibox_panel_;
  SizedPanelDelegate* omnibox_delegate_ = nullptr;
  int omnibox_width_ = 0;
''')
# track sidebar_on_ in SetSidebar
# wrap omnibox
rep('''  omnibox_->SetFontList("sans-serif, 14px");''',
'''  omnibox_->SetFontList("sans-serif, 14px");
  omnibox_width_ = std::clamp(g_opt.width - 560, 240, 1080);
  omnibox_delegate_ =
      new SizedPanelDelegate(omnibox_width_, 32, color::kSurface);
  omnibox_panel_ = CefPanel::CreatePanel(omnibox_delegate_);
  omnibox_panel_->SetBackgroundColor(color::kSurface);
  omnibox_panel_->SetToFillLayout();
  omnibox_panel_->AddChildView(omnibox_);
  auto bar_spacer = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, 1, color::kBg));
  bar_spacer->SetBackgroundColor(color::kBg);''')
rep('''  std::vector<CefRefPtr<CefView>> bar_views = {
      vertical_btn, back_btn_, forward_btn_, reload_btn, home_btn,
      site_info_btn_, omnibox_, star_btn_, shields_btn_, wallet_btn,
      leo_btn,      sidebar_btn, menu_btn_};
  if (rtl) std::reverse(bar_views.begin(), bar_views.end());
  for (auto& v : bar_views) toolbar_->AddChildView(v);
  bar_layout->SetFlexForView(omnibox_, 1);''',
'''  std::vector<CefRefPtr<CefView>> bar_views = {
      vertical_btn, back_btn_, forward_btn_, reload_btn, home_btn,
      site_info_btn_, omnibox_panel_, bar_spacer, star_btn_, shields_btn_,
      wallet_btn,   leo_btn,      sidebar_btn, menu_btn_};
  if (rtl) std::reverse(bar_views.begin(), bar_views.end());
  for (auto& v : bar_views) toolbar_->AddChildView(v);
  bar_layout->SetFlexForView(bar_spacer, 1);''')
p.write_text(s)
print('chunk T ok')
