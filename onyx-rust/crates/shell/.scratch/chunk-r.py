import pathlib
root = pathlib.Path('/home/hatch/workspace/brave-rust/crates/shell')
p = root / 'cef-host/stage7_host.cc'
s = p.read_text()
def rep(old, new):
    global s
    assert old in s, old[:140]
    s = s.replace(old, new, 1)

# HARD-06 owner pid + startup leftover cleanup
rep('''// كتابة ملف جلسة 0600 منذ الإنشاء باسم مؤقت فريد (mkstemp،''',
'''// HARD-06: مجلدات خاصة تحمل pid مالكها؛ عند إقلاع لاحق
// تُمحى بقايا قتل/انهيار (مالك ميت) ولا تُلمس مجلدات
// عملية حية موازية. بلا pid (بقايا قديمة) تُمحى بعد
// 10 دقائق من آخر تعديل.
static void WritePrivateOwnerPid(const std::string& dir) {
  if (dir.empty()) return;
  int fd = open((dir + "/owner.pid").c_str(),
                O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
  if (fd < 0) return;
  std::string pid = std::to_string(static_cast<long long>(getpid()));
  ssize_t written = write(fd, pid.data(), pid.size());
  (void)written;
  close(fd);
}
static void CleanupPrivateLeftovers() {
  std::error_code ec;
  int removed = 0;
  for (auto& entry : std::filesystem::directory_iterator("/tmp", ec)) {
    std::string path = entry.path().string();
    if (path.rfind("/tmp/onyx-private-", 0) != 0) continue;
    if (!entry.is_directory(ec) || entry.is_symlink(ec)) continue;
    bool alive = false;
    {
      std::ifstream in(path + "/owner.pid");
      long long pid = 0;
      if (in >> pid && pid > 0)
        alive = kill(static_cast<pid_t>(pid), 0) == 0 || errno == EPERM;
      else {
        auto mtime = entry.last_write_time(ec);
        auto age = std::filesystem::file_time_type::clock::now() - mtime;
        alive = !ec && age < std::chrono::minutes(10);
      }
    }
    if (!alive && RemovePrivateTree(path)) ++removed;
  }
  if (removed > 0)
    Log("PRIVATE_LEFT_OVERS_REMOVED", std::to_string(removed));
}
// كتابة ملف جلسة 0600 منذ الإنشاء باسم مؤقت فريد (mkstemp،''')
# call cleanup in main after CefExecuteProcess check
rep('''  int exit_code = CefExecuteProcess(main_args, app, nullptr);
  if (exit_code >= 0) return exit_code;''',
'''  int exit_code = CefExecuteProcess(main_args, app, nullptr);
  if (exit_code >= 0) return exit_code;
  CleanupPrivateLeftovers();  // HARD-06 بقايا SIGKILL/انهيار''')
# write owner pid for startup private dirs
rep('''      Log("PRIVATE_WINDOW_REJECTED", "startup-private-dir-failed");''',
'''      Log("PRIVATE_WINDOW_REJECTED", "startup-private-dir-failed");''')
rep('''  std::string cache_dir = private_cache_dir.empty()''',
'''  WritePrivateOwnerPid(g_initial_private_dir);
  WritePrivateOwnerPid(private_cache_dir);
  std::string cache_dir = private_cache_dir.empty()''')
# window private dir owner
rep('''    if (!private_ok_) {
        Log("PRIVATE_WINDOW_REJECTED",''',
'''    if (private_ok_) WritePrivateOwnerPid(private_dir_);
    if (!private_ok_) {
        Log("PRIVATE_WINDOW_REJECTED",''')
# signal.h for kill
if '#include <csignal>' not in s:
    rep('#include <sys/stat.h>', '#include <csignal>\n#include <sys/stat.h>')

p.write_text(s)
print('chunk R ok')
