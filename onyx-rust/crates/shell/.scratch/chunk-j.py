import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    if old not in s:
        raise SystemExit(f'NOT FOUND: {old[:160]!r}')
    s = s.replace(old, new, 1)

rep('''    case 'T': return HandleAccelerator(shift ? kAccelReopen : kAccelNewTab);
    case 'W': return HandleAccelerator(kAccelCloseTab);''',
'''    case 'T': return HandleAccelerator(shift ? kAccelReopen : kAccelNewTab);
    case 'W':
      if (shift) { CloseWindow(); return true; }
      return HandleAccelerator(kAccelCloseTab);
    case 'H': NavigateActive("onyx://history"); return true;
    case 'J': NavigateActive("onyx://downloads"); return true;
    case 'O':
      if (shift) { NavigateActive("onyx://bookmarks"); return true; }
      return false;
    case 'B':
      if (shift) {
        ApplySetting("bookmarks_bar_always",
                     g_profile.bookmarks_bar_always ? "false" : "true");
        return true;
      }
      return false;
    case 'I':
      if (shift) { OpenDevTools(); return true; }
      return false;
    case 'U': {
      Tab* t = ActiveTab();
      if (t && t->url.rfind("http", 0) == 0) OpenTab("view-source:" + t->url);
      return true;
    }
    case 'S': SavePageHtml(); return true;''')
rep('''    case 33:  // PageUp: نقل التبويب للخلف مع Shift
      if (shift && active_ > 0) MoveTab(active_, active_ - 1);
      return shift;
    case 34:  // PageDown: نقل التبويب للأمام مع Shift
      if (shift && active_ + 1 < tabs_.size()) MoveTab(active_, active_ + 1);
      return shift;''',
'''    case 33:  // PageUp: تبويب سابق، ومع Shift نقل للخلف
      if (shift) {
        if (active_ > 0) MoveTab(active_, active_ - 1);
      } else if (!tabs_.empty()) {
        ActivateTab((active_ + tabs_.size() - 1) % tabs_.size());
      }
      return true;
    case 34:  // PageDown: تبويب تالٍ، ومع Shift نقل للأمام
      if (shift) {
        if (active_ + 1 < tabs_.size()) MoveTab(active_, active_ + 1);
      } else if (!tabs_.empty()) {
        ActivateTab((active_ + 1) % tabs_.size());
      }
      return true;''')
rep('''  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 9 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا Tab (سابق) وR (قسرية).
  if (shift && vk != 9 && vk != 'R') ours = false;''',
'''  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 'H' ||
              vk == 'J' || vk == 'U' || vk == 'S' || vk == 9 ||
              vk == 33 || vk == 34 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا ما له معنى عندنا:
  // Tab سابق، R قسرية، T استعادة، N خاصة، W إغلاق نافذة،
  // O إشارات، B شريط إشارات، I أدوات مطور، PageUp/Down نقل.
  if (shift) {
    ours = vk == 9 || vk == 'R' || vk == 'T' || vk == 'N' || vk == 'W' ||
           vk == 'O' || vk == 'B' || vk == 'I' || vk == 33 || vk == 34;
  }''')
p.write_text(s)
print('chunk J ok')
