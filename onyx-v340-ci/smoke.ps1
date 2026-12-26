$ErrorActionPreference = 'Stop'
$env:ONYX_NO_INSTALL = '1'
$env:ONYX_NO_BROWSER = '1'
$exe = Join-Path $PWD 'onyx-v340\ONYX-IP-Changer.exe'
$log = Join-Path $PWD 'smoke-log.txt'
function Log($m) { $m | Tee-Object -FilePath $log -Append }
Log "exe=$exe exists=$(Test-Path $exe)"
$p1 = Start-Process $exe -PassThru -RedirectStandardOutput app-out.txt -RedirectStandardError app-err.txt
Start-Sleep -Seconds 4
if ($p1.HasExited) { Log "app exited code=$($p1.ExitCode)"; Get-Content app-out.txt,app-err.txt -ErrorAction SilentlyContinue | ForEach-Object { Log $_ }; throw 'app exited early' }
Log "launch1 pid=$($p1.Id) alive"
$base = $null
foreach ($port in 8765..8784) {
  if ($port -eq 8770 -or $port -eq 8766) { continue }
  try {
    $r = Invoke-RestMethod "http://127.0.0.1:$port/api/home" -TimeoutSec 2
    if ($r.ok) { $base = "http://127.0.0.1:$port"; Log "home ok port=$port version=$($r.version)"; break }
  } catch {}
}
if (-not $base) { throw 'api/home not reachable on any candidate port' }
function Post($path, $body) {
  $json = $body | ConvertTo-Json -Compress
  Invoke-RestMethod "$base$path" -Method Post -Body $json -ContentType 'application/json' -TimeoutSec 60
}
$d = Post '/api/device' @{}; Log "device ok=$($d.ok)"
$c = Post '/api/cleanup' @{action='scan'}; Log "cleanup ok=$($c.ok) categories=$(@($c.categories).Count)"
$s = Post '/api/startup' @{action='list'}; Log "startup ok=$($s.ok)"
$a = Post '/api/apps' @{action='list'}; Log "apps(programs) ok=$($a.ok) error=$($a.error)"
$st = Post '/api/study' @{action='state'}; Log "study ok=$($st.ok) on=$($st.on)"
$t = Post '/api/tools' @{action='notes'}; Log "tools ok=$($t.ok) notes=$(@($t.notes).Count)"
foreach ($pair in @(@('device',$d),@('cleanup',$c),@('startup',$s),@('apps',$a),@('study',$st),@('tools',$t))) {
  if (-not $pair[1].ok) { throw "section $($pair[0]) not ok" }
}
$p2 = Start-Process $exe -PassThru
Start-Sleep -Seconds 3
$count = @(Get-Process 'ONYX-IP-Changer' -ErrorAction SilentlyContinue).Count
Log "after second launch processes=$count p2exited=$($p2.HasExited)"
if ($count -ne 1) { throw "single-instance failed: $count processes" }
try {
  Add-Type -AssemblyName System.Windows.Forms,System.Drawing
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $PWD 'smoke-screenshot.png'))
  Log "screenshot saved $($b.Width)x$($b.Height)"
} catch { Log "screenshot failed: $($_.Exception.Message)" }
try { Invoke-RestMethod "$base/api/quit" -Method Post -TimeoutSec 5 | Out-Null } catch {}
Start-Sleep -Seconds 2
Get-Process 'ONYX-IP-Changer' -ErrorAction SilentlyContinue | Stop-Process -Force
Log 'SMOKE PASS'
