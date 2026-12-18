import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    if old not in s:
        raise SystemExit(f'NOT FOUND: {old[:160]!r}')
    s = s.replace(old, new, 1)

rep('''  char buf[16384];
  int n = onyx_omnibox_suggestions(query.c_str(), history_tsv.c_str(),
                                   bookmarks_tsv.c_str(), buf, sizeof(buf));''',
'''  // تبويبات هذه النافذة فقط (خاصة لا ترى تبويبات العادية
  // ولا سجلها/إشاراتها): اقتراح "التبديل إلى تبويب".
  std::string tabs_tsv;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_) continue;
    std::string title = tabs_[i].title, url = tabs_[i].url;
    for (auto& c : title) if (c == char(9) || c == char(10)) c = ' ';
    for (auto& c : url) if (c == char(9) || c == char(10)) c = ' ';
    tabs_tsv += title + char(9) + url + char(9) + std::to_string(i) +
                char(10);
  }
  char buf[16384];
  int n = onyx_omnibox_suggestions2(query.c_str(), history_tsv.c_str(),
                                    bookmarks_tsv.c_str(), tabs_tsv.c_str(),
                                    buf, sizeof(buf));''')
rep('''      size_t t1 = line.find(char(9));
      size_t t2 = t1 == std::string::npos ? t1 : line.find(char(9), t1 + 1);
      if (t2 == std::string::npos) continue;
      suggestions_.push_back({line.substr(0, t1),
                              line.substr(t1 + 1, t2 - t1 - 1),
                              line.substr(t2 + 1)});''',
'''      size_t t1 = line.find(char(9));
      size_t t2 = t1 == std::string::npos ? t1 : line.find(char(9), t1 + 1);
      size_t t3 = t2 == std::string::npos ? t2 : line.find(char(9), t2 + 1);
      if (t2 == std::string::npos) continue;
      int tab_index = -1;
      if (t3 != std::string::npos)
        tab_index = std::atoi(line.substr(t3 + 1).c_str());
      suggestions_.push_back(
          {line.substr(0, t1), line.substr(t1 + 1, t2 - t1 - 1),
           line.substr(t2 + 1, t3 == std::string::npos
                                   ? std::string::npos
                                   : t3 - t2 - 1),
           tab_index});''')
rep('''    else if (sug.kind == "typed") ic = icon::kGlobe;
    std::string label = sug.title;''',
'''    else if (sug.kind == "typed") ic = icon::kGlobe;
    else if (sug.kind == "tab") ic = icon::kTab;
    std::string label = sug.title;
    if (sug.kind == "tab")
      label = std::string(Rtl() ? "التبديل إلى تبويب: " : "Switch to tab: ") +
              sug.title;''')
rep('''void ShellWindow::ChooseSuggestion(size_t index) {
  if (index >= suggestions_.size()) return;
  std::string url = suggestions_[index].url;
  HideSuggestions();
  NavigateActive(url);''',
'''void ShellWindow::ChooseSuggestion(size_t index) {
  if (index >= suggestions_.size()) return;
  auto sug = suggestions_[index];
  HideSuggestions();
  if (sug.kind == "tab" && sug.tab_index >= 0 &&
      static_cast<size_t>(sug.tab_index) < tabs_.size()) {
    ActivateTab(static_cast<size_t>(sug.tab_index));
    Log("OMNIBOX_SWITCH_TAB", std::to_string(sug.tab_index));
    return;
  }
  NavigateActive(sug.url);''')
p.write_text(s)
print('chunk L ok')
