import pathlib
p = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell/cef-host/stage7_host.cc')
s = p.read_text()
def rep(old, new):
    global s
    if old not in s:
        raise SystemExit(f'NOT FOUND: {old[:160]!r}')
    s = s.replace(old, new, 1)

rep('''  bool DownloadControl(const std::map<std::string, std::string>& params);''',
'''  bool DownloadControl(const std::map<std::string, std::string>& params);
  // مجلد تنزيلات النافذة: خاصة في Downloads المستخدم،
  // والعادية في download_dir المضبوط المطلق أو مجلدها.
  std::string DownloadDir() const {
    if (private_window_)
      return std::string(std::getenv("HOME") ? std::getenv("HOME")
                                              : "/tmp") +
             "/Downloads";
    if (!g_profile.download_dir.empty() &&
        g_profile.download_dir[0] == '/')
      return g_profile.download_dir;
    return DataDir() + "/downloads";
  }''')

# OnBeforeDownload dir + ask path
rep('''  std::string dir = shell_->IsPrivate()
                        ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                          : "/tmp") +
                              "/Downloads"
                        : shell_->DataDir() + "/downloads";''',
'''  std::string dir = shell_->DownloadDir();''')
rep('''  callback->Continue(path, false);
  return true;
}

void ShellClient::OnDownloadUpdated(''',
'''  callback->Continue(path, g_profile.ask_download_path &&
                               !shell_->IsPrivate());
  return true;
}

void ShellClient::OnDownloadUpdated(''')

# DownloadControl: open/reveal/resume-range
rep('''  if (action != "pause" && action != "resume" && action != "cancel" &&
      action != "confirm-dangerous")
    return false;''',
'''  if (action != "pause" && action != "resume" && action != "cancel" &&
      action != "confirm-dangerous" && action != "open" &&
      action != "reveal")
    return false;''')
rep('''  if (action == "resume" && !record_url.empty() && ActiveBrowser()) {
    // S6-08: الصف القديم لا يبقى in_progress كاذبًا،
    // والتنزيل المعاد يستعمل الصف نفسه بمعرّفه فلا ازدواج.
    UpsertDownloadRecord(DataDir(), id, record_url, record_name,
                         record_received, record_total, "interrupted");
    g_resume_reuse.push_back(
        {DataDir(), record_url, id,
         static_cast<long long>(std::time(nullptr))});
    Log("DOWNLOAD_RESUME_RESTART", SafeUrlForLog(record_url));
    ActiveBrowser()->GetHost()->StartDownload(record_url);
    return true;
  }''',
'''  if (action == "open" || action == "reveal") {
    DownloadOpenReveal(id, record_name, action == "reveal");
    return true;
  }
  if (action == "resume" && !record_url.empty()) {
    // استئناف نطاق بايت حقيقي عند وجود جزئي على القرص،
    // وإلا إعادة تنزيل كاملة بالصف نفسه (S6-08).
    std::string partial = DownloadDir() + "/" + record_name;
    std::error_code ec;
    auto size = std::filesystem::file_size(partial, ec);
    if (!ec && size > 0 && record_name.find('/') == std::string::npos &&
        record_name.find("..") == std::string::npos) {
      StartRangeResume(id, record_url, record_name,
                       static_cast<int64_t>(size));
      return true;
    }
    if (!ActiveBrowser()) return true;
    UpsertDownloadRecord(DataDir(), id, record_url, record_name,
                         record_received, record_total, "interrupted");
    g_resume_reuse.push_back(
        {DataDir(), record_url, id,
         static_cast<long long>(std::time(nullptr))});
    Log("DOWNLOAD_RESUME_RESTART", SafeUrlForLog(record_url));
    ActiveBrowser()->GetHost()->StartDownload(record_url);
    return true;
  }''')

# implementations before HandleShieldsAction
rep('''void ShellWindow::HandleShieldsAction(int action) {''',
'''void ShellWindow::DownloadOpenReveal(uint32_t id, const std::string& name,
                                     bool reveal) {
  // اسم أساسي فقط وملف داخل مجلد تنزيلات النافذة فعلًا.
  if (name.empty() || name.find('/') != std::string::npos ||
      name.find("\\\\") != std::string::npos || name == "." || name == "..") {
    Log("DOWNLOAD_OPEN_REJECTED", name);
    return;
  }
  std::error_code ec;
  auto dir = std::filesystem::weakly_canonical(DownloadDir(), ec);
  auto path = std::filesystem::weakly_canonical(dir / name, ec);
  if (ec || path.parent_path() != dir ||
      !std::filesystem::is_regular_file(path, ec)) {
    Log("DOWNLOAD_OPEN_REJECTED", name);
    return;
  }
  std::string target = reveal ? dir.string() : path.string();
  pid_t pid = fork();
  if (pid == 0) {
    execlp("xdg-open", "xdg-open", target.c_str(),
           static_cast<char*>(nullptr));
    _exit(127);
  }
  Log(reveal ? "DOWNLOAD_REVEAL" : "DOWNLOAD_OPEN",
      "id=" + std::to_string(id) + " " + target);
}

namespace {
// استئناف تنزيل بنطاق بايت عبر CefURLRequest على سياق
// النافذة (كوكيزها هي): 206 يلحق، 200 يعيد من الصفر
// بصدق، غيرهما متوقف بسبب مسجل.
class RangeResumeClient : public CefURLRequestClient {
 public:
  RangeResumeClient(std::string data_dir, uint32_t id, std::string url,
                    std::string path, std::string name, int64_t have)
      : data_dir_(std::move(data_dir)), id_(id), url_(std::move(url)),
        path_(std::move(path)), name_(std::move(name)), have_(have) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    if (!opened_) Finish(false, "no-response");
    else if (status_ == 206 || status_ == 200) {
      out_.flush();
      out_.close();
      int64_t total = total_ > 0 ? total_ : have_ + received_;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                           total, "complete");
      Log("DOWNLOAD_RANGE_COMPLETE",
          "id=" + std::to_string(id_) + " status=" +
              std::to_string(status_) + " bytes=" +
              std::to_string(have_ + received_));
    } else {
      Finish(false, "http-" + std::to_string(status_));
    }
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadData(CefRefPtr<CefURLRequest> request, const void* data,
                      size_t data_length) override {
    if (!opened_) {
      auto response = request->GetResponse();
      status_ = response ? response->GetStatus() : 0;
      if (status_ == 206) {
        // Content-Range: bytes <start>-<end>/<total>
        std::string range =
            response->GetHeaderByName("Content-Range").ToString();
        long long start = -1, total = -1;
        if (std::sscanf(range.c_str(), "bytes %lld-%*lld/%lld", &start,
                        &total) >= 1) {
          if (start != have_) {
            Finish(false, "range-start-mismatch");
            request->Cancel();
            return;
          }
          total_ = total;
        }
        out_.open(path_, std::ios::binary | std::ios::app);
      } else if (status_ == 200) {
        // الخادم تجاهل النطاق: إعادة كتابة كاملة لا إلحاق
        // مفسد، والسجل يبدأ من الصفر.
        have_ = 0;
        out_.open(path_, std::ios::binary | std::ios::trunc);
        Log("DOWNLOAD_RANGE_IGNORED_200", "id=" + std::to_string(id_));
      } else {
        Finish(false, "http-" + std::to_string(status_));
        request->Cancel();
        return;
      }
      if (!out_) {
        Finish(false, "open-failed");
        request->Cancel();
        return;
      }
      opened_ = true;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_, total_,
                           "in_progress");
    }
    out_.write(static_cast<const char*>(data),
               static_cast<std::streamsize>(data_length));
    received_ += static_cast<int64_t>(data_length);
    if (received_ - last_written_ >= 65536) {
      last_written_ = received_;
      UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                           total_, "in_progress");
    }
  }
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;
  }

 private:
  void Finish(bool, const std::string& reason) {
    if (out_.is_open()) out_.close();
    UpsertDownloadRecord(data_dir_, id_, url_, name_, have_ + received_,
                         total_, "interrupted");
    Log("DOWNLOAD_RANGE_FAILED",
        "id=" + std::to_string(id_) + " " + reason);
  }
  std::string data_dir_, url_, path_, name_;
  uint32_t id_;
  int64_t have_, received_ = 0, total_ = -1, last_written_ = 0;
  int status_ = 0;
  bool opened_ = false;
  std::ofstream out_;
  IMPLEMENT_REFCOUNTING(RangeResumeClient);
};
}  // namespace

void ShellWindow::StartRangeResume(uint32_t id, const std::string& url,
                                   const std::string& name, int64_t have) {
  if (onyx_is_dangerous_file(name.c_str())) {
    Log("DOWNLOAD_RANGE_DANGEROUS_HELD", name);
    UpsertDownloadRecord(DataDir(), id, url, name, have, -1,
                         "pending-danger");
    return;
  }
  auto request = CefRequest::Create();
  request->SetURL(url);
  request->SetMethod("GET");
  CefRequest::HeaderMap headers;
  headers.insert(std::make_pair(
      CefString("Range"),
      CefString("bytes=" + std::to_string(have) + "-")));
  request->SetHeaderMap(headers);
  auto client = new RangeResumeClient(DataDir(), id, url,
                                      DownloadDir() + "/" + name, name,
                                      have);
  CefURLRequest::Create(request, client, RequestContext());
  Log("DOWNLOAD_RANGE_START", "id=" + std::to_string(id) + " from=" +
                                  std::to_string(have) + " " +
                                  SafeUrlForLog(url));
}

void ShellWindow::HandleShieldsAction(int action) {''')

p.write_text(s)
print('chunk M ok')
