# ONYX Desktop slice-1 test on GitHub Windows runner (real Windows Server).
# Screenshots + screen recording + work-area measurements. No shell replacement:
# engines run directly beside Explorer, guard/optimizer/elevated not started.
$ErrorActionPreference = 'Continue'
$root = $PSScriptRoot
$pkg  = Join-Path $root 'pkg'
$out  = Join-Path $root 'out'
$shots = Join-Path $out 'shots'
New-Item -ItemType Directory -Force $shots | Out-Null
$log = Join-Path $out 'test.log'
function Log($m){ $line = "$(Get-Date -Format o) $m"; Add-Content $log $line; Write-Host $line }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public class W {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,IntPtr e);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a,uint p,ref RECT r,uint f);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  public delegate bool EnumProc(IntPtr h,IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT{public int Left,Top,Right,Bottom;}
}
"@

$screen = [System.Windows.Forms.Screen]::PrimaryScreen
$sw = $screen.Bounds.Width; $sh = $screen.Bounds.Height
Log "screen ${sw}x${sh} os=$([System.Environment]::OSVersion.VersionString)"

function WorkArea {
  $r = New-Object W+RECT
  [void][W]::SystemParametersInfo(0x0030,0,[ref]$r,0)
  return @($r.Left,$r.Top,$r.Right,$r.Bottom)
}
function Shot($name){
  $bmp = New-Object System.Drawing.Bitmap $sw,$sh
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen(0,0,0,0,$bmp.Size)
  $p = Join-Path $shots "$name.png"; $bmp.Save($p,[System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); Log "shot $name"
  return $p
}
function Crop($src,$name,$x,$y,$w,$h){
  $img = [System.Drawing.Image]::FromFile($src)
  $x=[Math]::Max(0,$x); $y=[Math]::Max(0,$y)
  $w=[Math]::Min($w,$img.Width-$x); $h=[Math]::Min($h,$img.Height-$y)
  if($w -le 0 -or $h -le 0){ $img.Dispose(); return }
  $bmp = New-Object System.Drawing.Bitmap $w,$h
  $g=[System.Drawing.Graphics]::FromImage($bmp)
  $g.DrawImage($img,(New-Object System.Drawing.Rectangle 0,0,$w,$h),(New-Object System.Drawing.Rectangle $x,$y,$w,$h),[System.Drawing.GraphicsUnit]::Pixel)
  $bmp.Save((Join-Path $shots "$name.png"),[System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose(); $img.Dispose()
}
function Windows($tag){
  $rows = @()
  $cb = [W+EnumProc]{ param($h,$l)
    if([W]::IsWindowVisible($h)){
      $sb = New-Object System.Text.StringBuilder 256
      [void][W]::GetWindowText($h,$sb,256)
      $r = New-Object W+RECT; [void][W]::GetWindowRect($h,[ref]$r)
      $pid2 = 0; [void][W]::GetWindowThreadProcessId($h,[ref]$pid2)
      $proc = (Get-Process -Id $pid2 -ErrorAction SilentlyContinue).ProcessName
      if(($r.Right-$r.Left) -gt 20 -and ($r.Bottom-$r.Top) -gt 10){
        $script:rows += [pscustomobject]@{tag=$tag;proc=$proc;pid=$pid2;title=$sb.ToString();rect=@($r.Left,$r.Top,$r.Right,$r.Bottom)}
      }
    }
    return $true }
  $script:rows = @()
  [void][W]::EnumWindows($cb,[IntPtr]::Zero)
  return $script:rows
}
function Click($x,$y,$wait=900){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 450
  [W]::mouse_event(0x0002,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 90
  [W]::mouse_event(0x0004,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $wait
  Log "click $x,$y"
}
function Key($k,$wait=700){ [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait; Log "key $k" }

# --- reassemble package parts (blob API size limit) ---
$zipPath = Join-Path $root 'pkg.zip'
if(-not (Test-Path $zipPath)){
  $parts = Get-ChildItem (Join-Path $root 'pkg.zip.part-*') | Sort-Object Name
  $fs = [System.IO.File]::Create($zipPath)
  foreach($part in $parts){ $b=[System.IO.File]::ReadAllBytes($part.FullName); $fs.Write($b,0,$b.Length) }
  $fs.Close(); Log "reassembled pkg.zip from $($parts.Count) parts bytes=$((Get-Item $zipPath).Length)"
}
# --- unpack + seed config (test profile only, no personal data) ---
if(Test-Path $pkg){ Remove-Item $pkg -Recurse -Force }
Expand-Archive (Join-Path $root 'pkg.zip') $pkg -Force
$cfg = Join-Path $root 'cfg'; $prof = Join-Path $root 'profile'
New-Item -ItemType Directory -Force $cfg,$prof | Out-Null
$seed = Get-Content (Join-Path $pkg 'settings.example.toml') -Raw
$seed = $seed -replace 'language = "auto"','language = "en"'
$seed = $seed -replace 'accent_from_wallpaper = true','accent_from_wallpaper = false'
$settingsPath = Join-Path $cfg 'settings.toml'
Set-Content $settingsPath $seed -Encoding utf8
$env:ONYX_EXPLORER_CONFIG_DIR = $cfg
$env:RUSTYFILES_CONFIG_DIR = $prof
$env:ONYX_BAR_EXE = Join-Path $pkg 'engines\onyx-bar.exe'
$barHome = Join-Path $root 'barhome'; New-Item -ItemType Directory -Force $barHome | Out-Null
$env:ONYX_BAR_HOME = $barHome
Set-Content (Join-Path $barHome 'config.toml') "[general]`nlanguage = `"en`"`nwelcomed = true`n" -Encoding utf8
Set-Content (Join-Path $prof 'settings.toml') "external_bar = true`ndock_enabled = true`nlanguage = `"en`"`n" -Encoding utf8
# minimize runner console windows so screenshots show desktop/bar cleanly
Get-Process WindowsTerminal,SystemPropertiesPerformance -ErrorAction SilentlyContinue | ForEach-Object { Log "runner window proc $($_.ProcessName) $($_.Id)" }

function Set-Unified($edge,$mac,$float,$flight,$hide,$scale){
  $t = Get-Content $settingsPath -Raw
  $t = $t -replace '(?m)^edge = "[^"]*".*$', "edge = `"$edge`""
  $t = $t -replace '(?m)^dock_mac_style = .*$', "dock_mac_style = $($mac.ToString().ToLower())"
  $t = $t -replace '(?m)^dock_floating_style = .*$', "dock_floating_style = $($float.ToString().ToLower())"
  $t = $t -replace '(?m)^dock_minimize_flight = .*$', "dock_minimize_flight = $($flight.ToString().ToLower())"
  $t = $t -replace '(?m)^minimize_flight = .*$', "minimize_flight = $($flight.ToString().ToLower())"
  if($hide){ $t = $t -replace '(?m)^hide_mode = "[^"]*".*$', "hide_mode = `"$hide`"" }
  if($scale){ $t = $t -replace '(?m)^ui_scale = .*$', "ui_scale = $scale" }
  Set-Content $settingsPath $t -Encoding utf8
  Log "unified edge=$edge mac=$mac float=$float flight=$flight hide=$hide scale=$scale fileEdge=" + ((Get-Content $settingsPath | Select-String "^edge =").Line)
}

$results = [ordered]@{ screen=@($sw,$sh); os=[System.Environment]::OSVersion.VersionString; matrix=@(); steps=@() }
Log "workarea before: $(WorkArea -join ',')"
Click 937 47 1200
Shot '00-desktop-before' | Out-Null

# --- start bar ---
$t0 = Get-Date
$bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru
Start-Sleep -Seconds 6
$barProc = Get-Process onyx-bar -ErrorAction SilentlyContinue
Log "bar pid=$($bar.Id) alive=$([bool]$barProc) ramMB=$([math]::Round(($barProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1)) startWaitMs=$([int]((Get-Date)-$t0).TotalMilliseconds)"
$results.steps += "bar-start alive=$([bool]$barProc)"
Shot '01-bar-current-bottom' | Out-Null
Log "workarea after bar: $(WorkArea -join ',')"
Windows 'bar-start' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-bar-start.json')

# --- matrix 3 shapes x 4 edges (bar restarted per cell with preset unified) ---
$shapes = @(
  @{name='original'; mac=$false; float=$false},
  @{name='current';  mac=$true;  float=$false},
  @{name='floating'; mac=$true;  float=$true}
)
foreach($s in $shapes){
  foreach($edge in @('bottom','top','left','right')){
    & (Join-Path $pkg 'engines\onyx-bar.exe') --quit 2>$null
    Start-Sleep -Seconds 1
    Set-Unified $edge $s.mac $s.float $false 'never' 85
    $bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru
    Start-Sleep -Seconds 5
    $wa = WorkArea
    $p = Shot "matrix-$($s.name)-$edge"
    switch($edge){
      'bottom' { Crop $p "crop-$($s.name)-$edge" 0 ($sh-140) $sw 140 }
      'top'    { Crop $p "crop-$($s.name)-$edge" 0 0 $sw 140 }
      'left'   { Crop $p "crop-$($s.name)-$edge" 0 0 220 $sh }
      'right'  { Crop $p "crop-$($s.name)-$edge" ($sw-220) 0 220 $sh }
    }
    $results.matrix += [ordered]@{shape=$s.name;edge=$edge;workarea=$wa}
    Log "matrix $($s.name)/$edge workarea=$($wa -join ',')"
  }
}
& (Join-Path $pkg 'engines\onyx-bar.exe') --quit 2>$null; Start-Sleep -Seconds 1
Set-Unified 'bottom' $true $false $false 'never' 85
Start-Sleep -Seconds 3
$bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru; Start-Sleep -Seconds 5
Shot '02-bar-restored-current-bottom' | Out-Null
Log "workarea restored: $(WorkArea -join ',')"

# --- files + Dock settings page ---
$t1 = Get-Date
$files = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList '--settings=dock/dock' -PassThru
Start-Sleep -Seconds 10
$filesProc = Get-Process onyx-files -ErrorAction SilentlyContinue
Log "files pid=$($files.Id) alive=$([bool]$filesProc) ramMB=$([math]::Round(($filesProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1))"
$results.steps += "files-start alive=$([bool]$filesProc)"
$p = Shot '03-settings-dock'
Crop $p 'crop-settings-dock' ([int]($sw*0.08)) ([int]($sh*0.05)) ([int]($sw*0.84)) ([int]($sh*0.9))
Windows 'settings' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-settings.json')
foreach($i in 1..4){
  [W]::SetCursorPos([int]($sw*0.72),[int]($sh*0.5)) | Out-Null
  [W]::mouse_event(0x0800,0,0,[uint32]4294966696,[IntPtr]::Zero)
  Start-Sleep -Seconds 1
  Shot "03b-settings-scroll$i" | Out-Null
}

# --- real clicks inside Dock settings UI ---
# scroll back up to Dock position cards (2 wheels up from scroll4 -> scroll2 view)
[W]::SetCursorPos([int]($sw*0.72),[int]($sh*0.5)) | Out-Null
[W]::mouse_event(0x0800,0,0,1200,[IntPtr]::Zero); Start-Sleep -Seconds 1
Shot '03c-settings-position-cards' | Out-Null
Click 650 400 4000
Shot '03d-settings-click-left-edge' | Out-Null
Log "workarea after UI left: $(WorkArea -join ',')"
Click 650 245 4000
Shot '03e-settings-click-bottom-edge' | Out-Null
Log "workarea after UI bottom: $(WorkArea -join ',')"
Click 330 605 2500
Shot '03f-settings-dock-look' | Out-Null
foreach($i in 1..3){
  [W]::SetCursorPos([int]($sw*0.72),[int]($sh*0.5)) | Out-Null
  [W]::mouse_event(0x0800,0,0,[uint32]4294966696,[IntPtr]::Zero)
  Start-Sleep -Seconds 1
  Shot "03g-dock-look-scroll$i" | Out-Null
}

# --- video: real use + buttons ---
$ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if(-not $ffmpeg){
  Log 'ffmpeg missing, trying choco'
  choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 3 | ForEach-Object { Log "choco: $_" }
  $env:Path = [System.Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path','User')
  $ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
}
$video = Join-Path $out 'onyx-github-windows-use.mp4'
$rec = $null
if($ffmpeg){
  $rec = Start-Process $ffmpeg -ArgumentList @('-y','-f','gdigrab','-framerate','15','-i','desktop','-c:v','libx264','-pix_fmt','yuv420p','-preset','veryfast','-crf','23',$video) -PassThru -WindowStyle Hidden
  Log "recording pid=$($rec.Id) ffmpeg=$ffmpeg"
  Start-Sleep -Seconds 2
} else { Log 'BLOCKED no ffmpeg for recording' }

# Notepad for minimize/restore
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 3
Shot '04-notepad-open' | Out-Null

# click status cluster area of bottom bar (right side), panel should open above it
Click ([int]($sw*0.90)) ($sh-24) 1600
Shot '05-panel-status-click' | Out-Null
Key '{ESC}' 900

# shape switching live (settings file = same path Dock page writes), visible in video
Set-Unified 'bottom' $false $true $false 'never' 85; Start-Sleep -Seconds 3
Shot '06-video-floating-bottom' | Out-Null
Set-Unified 'left' $false $true $false 'never' 85; Start-Sleep -Seconds 3
Shot '07-video-floating-left' | Out-Null
Set-Unified 'bottom' $true $false $false 'never' 110; Start-Sleep -Seconds 3
Shot '08-video-current-scale110' | Out-Null
Set-Unified 'bottom' $true $false $false 'always' 85
[W]::SetCursorPos(512,300) | Out-Null; Start-Sleep -Seconds 5
Shot '09-video-autohide-always' | Out-Null
[W]::SetCursorPos([int]($sw/2),($sh-2)) | Out-Null; Start-Sleep -Seconds 2
Shot '10-video-autohide-reveal' | Out-Null
Set-Unified 'bottom' $true $false $false 'never' 85; Start-Sleep -Seconds 3

# minimize flight off then on, Notepad minimize/restore
$npWin = (Windows 'notepad' | Where-Object { $_.proc -eq 'notepad' } | Select-Object -First 1)
Log "notepad window: $($npWin | ConvertTo-Json -Compress)"
if($npWin){
  $h = [IntPtr]::Zero
  # find handle again by pid
  $cb = [W+EnumProc]{ param($hh,$l)
    $p2=0; [void][W]::GetWindowThreadProcessId($hh,[ref]$p2)
    if($p2 -eq $np.Id -and [W]::IsWindowVisible($hh)){ $script:found=$hh }
    return $true }
  $script:found=[IntPtr]::Zero; [void][W]::EnumWindows($cb,[IntPtr]::Zero); $h=$script:found
  if($h -ne [IntPtr]::Zero){
    [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 800
    [void][W]::ShowWindow($h,6); Start-Sleep -Seconds 2   # SW_MINIMIZE, flight off
    Shot '11-notepad-minimized-flight-off' | Out-Null
    [void][W]::ShowWindow($h,9); Start-Sleep -Seconds 2   # SW_RESTORE
    Shot '12-notepad-restored-flight-off' | Out-Null
    Set-Unified 'bottom' $true $false $true 'never' 85; Start-Sleep -Seconds 2
    [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 800
    [void][W]::ShowWindow($h,6); Start-Sleep -Seconds 3   # minimize, flight on
    Shot '13-notepad-minimized-flight-on' | Out-Null
    [void][W]::ShowWindow($h,9); Start-Sleep -Seconds 3
    Shot '14-notepad-restored-flight-on' | Out-Null
    Set-Unified 'bottom' $true $false $false 'never' 85
  }
}
Start-Sleep -Seconds 2
if($rec -and -not $rec.HasExited){
  # graceful stop so mp4 finalizes: send q via stdin is not available; use taskkill /pid without /f first
  & taskkill /PID $rec.Id 2>&1 | ForEach-Object { Log "taskkill: $_" }
  Start-Sleep -Seconds 3
  if(-not $rec.HasExited){ Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue; Log 'recorder force-stopped (mp4 may need repair)' }
}
if(Test-Path $video){ Log "video bytes=$((Get-Item $video).Length)" } else { Log 'BLOCKED no video file' }

$results.workarea_final = WorkArea
$results | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $out 'results.json')
Copy-Item $settingsPath (Join-Path $out 'settings-final.toml') -ErrorAction SilentlyContinue
if(Test-Path (Join-Path $barHome 'config.toml')){ Copy-Item (Join-Path $barHome 'config.toml') (Join-Path $out 'bar-config-final.toml') -Force }
Get-ChildItem $cfg,$prof -Recurse -File -ErrorAction SilentlyContinue |
  Select-Object FullName,Length | ConvertTo-Json | Set-Content (Join-Path $out 'config-files.json')
Log 'done'
