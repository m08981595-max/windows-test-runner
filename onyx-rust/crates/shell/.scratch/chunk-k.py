import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    if old not in s:
        raise SystemExit(f'NOT FOUND: {old[:160]!r}')
    s = s.replace(old, new, 1)

rep('  void CopyTextViaPage(const std::string& text);',
'''  void CopyTextViaPage(const std::string& text);
  void SearchSelection(const std::string& text) {
    if (!text.empty()) OpenTab(ResolveInput(text));
  }''')
rep('''  kCtxShields = 29000, kCtxReader, kCtxTranslate, kCtxPlaylist,
  kCtxLeo, kCtxBookmark, kCtxSavePdf, kCtxOpenLinkTab,''',
'''  kCtxShields = 29000, kCtxReader, kCtxTranslate, kCtxPlaylist,
  kCtxLeo, kCtxBookmark, kCtxSavePdf, kCtxOpenLinkTab,
  kCtxOpenLinkPrivate, kCtxCopyLink, kCtxSaveLink, kCtxOpenImageTab,
  kCtxSaveImage, kCtxCopyImage, kCtxSearchSelection, kCtxViewSource,
  kCtxInspect, kCtxSavePage,''')
rep('''  std::string link = params->GetLinkUrl().ToString();
  if (!link.empty() && link.rfind("http", 0) == 0)
    model->AddItem(kCtxOpenLinkTab,
                   t("فتح الرابط في تبويب جديد", "Open link in new tab"));''',
'''  std::string link = params->GetLinkUrl().ToString();
  if (!link.empty() && link.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenLinkTab,
                   t("فتح الرابط في تبويب جديد", "Open link in new tab"));
    model->AddItem(kCtxOpenLinkPrivate,
                   t("فتح الرابط في نافذة خاصة",
                     "Open link in private window"));
    model->AddItem(kCtxCopyLink, t("نسخ عنوان الرابط", "Copy link address"));
    model->AddItem(kCtxSaveLink, t("حفظ الرابط كملف", "Save link as"));
  }
  std::string source = params->GetSourceUrl().ToString();
  if (params->GetMediaType() == CM_MEDIATYPE_IMAGE &&
      source.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenImageTab,
                   t("فتح الصورة في تبويب جديد", "Open image in new tab"));
    model->AddItem(kCtxSaveImage, t("حفظ الصورة", "Save image as"));
    model->AddItem(kCtxCopyImage,
                   t("نسخ عنوان الصورة", "Copy image address"));
  }
  if (!params->GetSelectionText().ToString().empty())
    model->AddItem(kCtxSearchSelection,
                   t("بحث عن التحديد", "Search for selection"));''')
rep('''  model->AddItem(kCtxBookmark, t("إضافة إشارة لهذه الصفحة",
                                 "Bookmark this page"));
  model->AddItem(kCtxSavePdf, t("حفظ كـPDF", "Save as PDF"));''',
'''  model->AddItem(kCtxBookmark, t("إضافة إشارة لهذه الصفحة",
                                 "Bookmark this page"));
  model->AddItem(kCtxSavePdf, t("حفظ كـPDF", "Save as PDF"));
  model->AddItem(kCtxSavePage, t("حفظ الصفحة HTML", "Save page as HTML"));
  model->AddSeparator();
  model->AddItem(kCtxViewSource, t("مصدر الصفحة", "View page source"));
  model->AddItem(kCtxInspect, t("فحص العنصر", "Inspect"));''')
rep('''    case kCtxOpenLinkTab: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) shell_->OpenTab(link, false);
      return true;
    }''',
'''    case kCtxOpenLinkTab: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) shell_->OpenTab(link, false);
      return true;
    }
    case kCtxOpenLinkPrivate: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) {
        auto* priv = new ShellWindow(true, {{link, "", false, false}});
        priv->Create();
        Log("PRIVATE_WINDOW", "opened-link");
      }
      return true;
    }
    case kCtxCopyLink:
      shell_->CopyTextViaPage(params->GetLinkUrl().ToString());
      return true;
    case kCtxSaveLink: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) browser->GetHost()->StartDownload(link);
      return true;
    }
    case kCtxOpenImageTab: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0) shell_->OpenTab(source, false);
      return true;
    }
    case kCtxSaveImage: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0)
        browser->GetHost()->StartDownload(source);
      return true;
    }
    case kCtxCopyImage:
      shell_->CopyTextViaPage(params->GetSourceUrl().ToString());
      return true;
    case kCtxSearchSelection:
      shell_->SearchSelection(params->GetSelectionText().ToString());
      return true;
    case kCtxSavePage: shell_->SavePageHtml(); return true;
    case kCtxViewSource: {
      std::string page = params->GetPageUrl().ToString();
      if (page.rfind("http", 0) == 0) shell_->OpenTab("view-source:" + page);
      return true;
    }
    case kCtxInspect: shell_->OpenDevTools(); return true;''')
p.write_text(s)
print('chunk K ok')
