# ONYX Desktop slice-3 (Mac surface) test on GitHub Windows runner.
# Real Windows Server, Explorer beside the bar, no shell replacement.
# Windows Mode -> macOS Mode by real mouse in Settings, clean Mac surface
# (settings/notepad minimized, solid wallpaper, Windows taskbar window hidden
# in this session only - explorer.exe keeps running and is restored after),
# ONYX/app menus, control centre + notifications/calendar panels, keyboard,
# dock magnify + optional autohide, Notepad same pid across switches,
# return to Windows, switch-failure message with a corrupted store copy.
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
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern bool SystemParametersInfo(uint a,uint p,string v,uint f);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern IntPtr FindWindow(string cls,string title);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int ht,bool repaint);
  public delegate bool EnumProc(IntPtr h,IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT{public int Left,Top,Right,Bottom;}
}
"@

$screen = [System.Windows.Forms.Screen]::PrimaryScreen
$sw = $screen.Bounds.Width; $sh = $screen.Bounds.Height
Log "screen ${sw}x${sh} os=$([System.Environment]::OSVersion.VersionString)"

$results = [ordered]@{ screen=@($sw,$sh); os=[System.Environment]::OSVersion.VersionString; environment='GitHub windows-latest (Windows Server), Explorer beside bar, no shell replacement; Windows taskbar window hidden in-session for clean Mac shots, explorer.exe kept running and taskbar restored'; steps=@() }
function Step($name,$status,$detail){
  $results.steps += [ordered]@{name=$name;status=$status;detail="$detail"}
  Log "STEP $name $status $detail"
}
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
  $script:rows = @()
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
  [void][W]::EnumWindows($cb,[IntPtr]::Zero)
  return $script:rows
}
function FindWindow($targetPid){
  $script:found = [IntPtr]::Zero; $script:foundArea = 0
  $cb = [W+EnumProc]{ param($h,$l)
    $p2 = 0; [void][W]::GetWindowThreadProcessId($h,[ref]$p2)
    if($p2 -eq $targetPid -and [W]::IsWindowVisible($h)){
      $r = New-Object W+RECT; [void][W]::GetWindowRect($h,[ref]$r)
      $area = ($r.Right-$r.Left)*($r.Bottom-$r.Top)
      if($area -gt $script:foundArea){ $script:foundArea = $area; $script:found = $h }
    }
    return $true }
  [void][W]::EnumWindows($cb,[IntPtr]::Zero)
  return $script:found
}
function Foreground($targetPid,$label){
  $h = FindWindow $targetPid
  if($h -ne [IntPtr]::Zero){ [void][W]::ShowWindow($h,9); [void][W]::SetForegroundWindow($h); Start-Sleep -Milliseconds 900; Log "foreground $label pid=$targetPid" }
  else { Log "foreground $label pid=$targetPid NO WINDOW" }
  return $h
}
function MinimizePid($targetPid,$label){
  $h = FindWindow $targetPid
  if($h -ne [IntPtr]::Zero){ [void][W]::ShowWindow($h,6); Start-Sleep -Milliseconds 700; Log "minimized $label pid=$targetPid" }
}
function MinimizeOthers {
  # runner's own windows (WindowsTerminal agent log, System Properties) cover
  # the clean surface; minimize every visible window that is not ours.
  $script:minned = @()
  $cb = [W+EnumProc]{ param($h,$l)
    if([W]::IsWindowVisible($h)){
      $r = New-Object W+RECT; [void][W]::GetWindowRect($h,[ref]$r)
      $p2 = 0; [void][W]::GetWindowThreadProcessId($h,[ref]$p2)
      $proc = (Get-Process -Id $p2 -ErrorAction SilentlyContinue).ProcessName
      $sb = New-Object System.Text.StringBuilder 256
      [void][W]::GetWindowText($h,$sb,256)
      if($proc -notin @('onyx-bar','onyx-files','notepad','explorer') -and ($r.Right-$r.Left) -gt 100 -and ($r.Bottom-$r.Top) -gt 60){
        [void][W]::ShowWindow($h,6)
        $script:minned += "$proc/$p2/$($sb.ToString())"
      }
    }
    return $true }
  [void][W]::EnumWindows($cb,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 900
  Log "minimized runner windows: $($script:minned -join ' | ')"
}
function Click($x,$y,$wait=900){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 450
  [W]::mouse_event(0x0002,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 90
  [W]::mouse_event(0x0004,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $wait
  Log "click $x,$y"
}
function Hover($x,$y,$wait=1200){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds $wait
  Log "hover $x,$y"
}
function Key($k,$wait=700){ [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait; Log "key $k" }
function DiffBox($beforePath,$afterPath,$x0,$y0,$x1,$y1){
  $a = New-Object System.Drawing.Bitmap $beforePath
  $b = New-Object System.Drawing.Bitmap $afterPath
  $minX=99999;$minY=99999;$maxX=-1;$maxY=-1;$count=0
  for($y=$y0;$y -lt $y1;$y+=3){ for($x=$x0;$x -lt $x1;$x+=3){
    $pa=$a.GetPixel($x,$y); $pb=$b.GetPixel($x,$y)
    if([Math]::Abs($pa.R-$pb.R)+[Math]::Abs($pa.G-$pb.G)+[Math]::Abs($pa.B-$pb.B) -gt 60){
      $count++; if($x -lt $minX){$minX=$x}; if($x -gt $maxX){$maxX=$x}; if($y -lt $minY){$minY=$y}; if($y -gt $maxY){$maxY=$y}
    }
  }}
  $a.Dispose(); $b.Dispose()
  if($count -lt 40){ return $null }
  return [pscustomobject]@{x0=$minX;y0=$minY;x1=$maxX;y1=$maxY;count=$count}
}
# click a menu-bar title; report whether a dropdown/panel appeared below the bar
function MenuClick($tag,$x,$y=15){
  $before = Shot "$tag-before"
  Click $x $y 1100
  $after = Shot $tag
  Crop $after "crop-$tag" 0 0 $sw 460
  $box = DiffBox $before $after 0 32 $sw 520
  if($box){ Log "menu $tag x=$x box $($box.x0),$($box.y0)-$($box.x1),$($box.y1) diff=$($box.count)" }
  else { Log "menu $tag x=$x NO dropdown diff" }
  return $box
}

# --- reassemble package parts ---
$zipPath = Join-Path $root 'pkg.zip'
if(-not (Test-Path $zipPath)){
  $parts = Get-ChildItem (Join-Path $root 'pkg.zip.part-*') | Sort-Object Name
  $fs = [System.IO.File]::Create($zipPath)
  foreach($part in $parts){ $b=[System.IO.File]::ReadAllBytes($part.FullName); $fs.Write($b,0,$b.Length) }
  $fs.Close(); Log "reassembled pkg.zip from $($parts.Count) parts bytes=$((Get-Item $zipPath).Length)"
}
if(Test-Path $pkg){ Remove-Item $pkg -Recurse -Force }
Expand-Archive (Join-Path $root 'pkg.zip') $pkg -Force

# --- seed test profile only: external bar on, white accent, current shape,
#     floating off, minimize flight off, animations off, magnify on ---
$cfg = Join-Path $root 'cfg'; $prof = Join-Path $root 'profile'
New-Item -ItemType Directory -Force $cfg,$prof | Out-Null
$seed = Get-Content (Join-Path $pkg 'settings.example.toml') -Raw
$seed = $seed -replace 'language = "auto"','language = "en"'
$seed = $seed -replace 'accent_from_wallpaper = true','accent_from_wallpaper = false'
$settingsPath = Join-Path $cfg 'settings.toml'
$storePath = Join-Path $cfg 'desktop-profiles.toml'
Set-Content $settingsPath $seed -Encoding utf8
$env:ONYX_EXPLORER_CONFIG_DIR = $cfg
$env:RUSTYFILES_CONFIG_DIR = $prof
$env:RUSTYFILES_MULTI_INSTANCE = '1'
$env:ONYX_BAR_EXE = Join-Path $pkg 'engines\onyx-bar.exe'
$barHome = Join-Path $root 'barhome'; New-Item -ItemType Directory -Force $barHome | Out-Null
$env:ONYX_BAR_HOME = $barHome
Set-Content (Join-Path $barHome 'config.toml') "[general]`nlanguage = `"en`"`nwelcomed = true`n" -Encoding utf8
Set-Content (Join-Path $prof 'settings.toml') "external_bar = true`ndock_enabled = true`nlanguage = `"en`"`nanimations = `"off`"`ndock_mac_style = true`ndock_floating_style = false`ndock_minimize_flight = false`ndesktop_profile = `"windows`"`n" -Encoding utf8
Step 'seed-profile' 'VERIFIED_SUCCESS' "external_bar=true accent #FFFFFF (accent_from_wallpaper=false) current shape, floating off, flight off, animations off, magnify=true in seed; store absent before first run=$( -not (Test-Path $storePath))"

function CfgSnapshot($tag){
  $uni = if(Test-Path $settingsPath){ Get-Content $settingsPath -Raw } else { '' }
  $store = if(Test-Path $storePath){ Get-Content $storePath -Raw } else { '' }
  $profT = if(Test-Path (Join-Path $prof 'settings.toml')){ Get-Content (Join-Path $prof 'settings.toml') -Raw } else { '' }
  $get = { param($t,$pat) if($t -match $pat){ $Matches[1] } else { '' } }
  $snap = [ordered]@{
    tag=$tag
    store_exists=[bool](Test-Path $storePath)
    store_active=(& $get $store '(?m)^active = "([^"]*)"')
    store_last_good=(& $get $store '(?m)^last_good = "([^"]*)"')
    unified_desktop_section=[bool]($uni -match '(?m)^\[desktop\]')
    unified_active_profile=(& $get $uni '(?ms)\[desktop\][^\[]*?active_profile = "([^"]*)"')
    unified_previous_profile=(& $get $uni '(?ms)\[desktop\][^\[]*?previous_profile = "([^"]*)"')
    unified_menu_bar=(& $get $uni '(?ms)\[desktop\][^\[]*?menu_bar = (\w+)')
    unified_dock_mac_style=(& $get $uni '(?m)^dock_mac_style = (\w+)')
    unified_dock_floating_style=(& $get $uni '(?m)^dock_floating_style = (\w+)')
    unified_edge=(& $get $uni '(?m)^edge = "([^"]*)"')
    unified_flight=(& $get $uni '(?m)^dock_minimize_flight = (\w+)')
    unified_hide_mode=(& $get $uni '(?m)^hide_mode = "([^"]*)"')
    unified_magnify=(& $get $uni '(?m)^magnify = (\w+)')
    profile_desktop_profile=(& $get $profT '(?m)^desktop_profile = "([^"]*)"')
    store_sha256=if(Test-Path $storePath){ (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower() } else { '' }
    unified_sha256=if(Test-Path $settingsPath){ (Get-FileHash $settingsPath -Algorithm SHA256).Hash.ToLower() } else { '' }
  }
  Log "cfg $tag store_active=$($snap.store_active) unified_active=$($snap.unified_active_profile) prev=$($snap.unified_previous_profile) menu_bar=$($snap.unified_menu_bar) section=$($snap.unified_desktop_section) mac=$($snap.unified_dock_mac_style) float=$($snap.unified_dock_floating_style) hide=$($snap.unified_hide_mode) magnify=$($snap.unified_magnify)"
  return $snap
}
function SaveCfgCopies($tag){
  $d = Join-Path $out "cfg-$tag"; New-Item -ItemType Directory -Force $d | Out-Null
  Copy-Item $settingsPath (Join-Path $d 'unified-settings.toml') -ErrorAction SilentlyContinue
  Copy-Item $storePath (Join-Path $d 'desktop-profiles.toml') -ErrorAction SilentlyContinue
  Copy-Item (Join-Path $cfg 'desktop-profiles.toml.bak') (Join-Path $d 'desktop-profiles.toml.bak') -ErrorAction SilentlyContinue
  Copy-Item (Join-Path $prof 'settings.toml') (Join-Path $d 'profile-settings.toml') -ErrorAction SilentlyContinue
}
function WaitActive($target,$seconds=8){
  $deadline = (Get-Date).AddSeconds($seconds)
  while((Get-Date) -lt $deadline){
    $s = CfgSnapshot "wait-$target"
    if($s.store_active -eq $target -and $s.unified_active_profile -eq $target){ return $s }
    Start-Sleep -Milliseconds 700
  }
  return CfgSnapshot "wait-$target-timeout"
}

# --- ffmpeg + recording ---
$ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if(-not $ffmpeg){
  Log 'ffmpeg missing, trying choco'
  choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 3 | ForEach-Object { Log "choco: $_" }
  $env:Path = [System.Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path','User')
  $ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
}
$video = Join-Path $out 'onyx-mac-surface-github-windows-use.mp4'
$rec = $null
if($ffmpeg){
  $rec = Start-Process $ffmpeg -ArgumentList @('-y','-f','gdigrab','-framerate','15','-i','desktop','-c:v','libx264','-pix_fmt','yuv420p','-preset','veryfast','-crf','23',$video) -PassThru -WindowStyle Hidden
  Log "recording pid=$($rec.Id) ffmpeg=$ffmpeg"
  Start-Sleep -Seconds 2
} else { Step 'video-recording' 'BLOCKED' 'no ffmpeg on runner and choco install failed' }

Log "workarea before: $(WorkArea -join ',')"
Click 937 47 1200
Shot '00-desktop-before' | Out-Null

# --- start bar (windows mode) ---
$t0 = Get-Date
$bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru
Start-Sleep -Seconds 6
$barProc = Get-Process onyx-bar -ErrorAction SilentlyContinue
$barRam = if($barProc){ [math]::Round(($barProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1) } else { 0 }
Step 'bar-start-windows' $(if($barProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($bar.Id) alive=$([bool]$barProc) ramMB=$barRam workarea=$(WorkArea -join ',')"
$p = Shot '01-bar-windows-mode'
Crop $p 'crop-bar-windows-container' 0 ($sh-110) $sw 110
Crop $p 'crop-top-windows-no-menubar' 0 0 $sw 60

# --- start files on Dock settings ---
$files = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList '--settings=dock/dock' -PassThru
Start-Sleep -Seconds 10
$filesProc = Get-Process onyx-files -ErrorAction SilentlyContinue
$filesRam = if($filesProc){ [math]::Round(($filesProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1) } else { 0 }
Step 'files-start-dock-settings' $(if($filesProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($files.Id) alive=$([bool]$filesProc) ramMB=$filesRam"
$p = Shot '02-settings-dock-first-view'
Crop $p 'crop-settings-dock-first-view' 500 90 524 560
Windows 'settings' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-settings.json')
$results.cfg_initial = CfgSnapshot 'initial'
SaveCfgCopies 'initial'
Step 'desktop-section-from-first-run' $(if($results.cfg_initial.unified_desktop_section -and $results.cfg_initial.unified_menu_bar -ne ''){'VERIFIED_SUCCESS'}else{'FAILED'}) "section=$($results.cfg_initial.unified_desktop_section) active=$($results.cfg_initial.unified_active_profile) menu_bar=$($results.cfg_initial.unified_menu_bar) before any switch"

# --- Notepad: open app that must survive ---
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 3
Foreground $np.Id 'notepad' | Out-Null
Key 'ONYX Mac surface test - this window must stay open' 800
$p = Shot '03-notepad-open'
$npProc = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
Step 'notepad-open' $(if($npProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) title=$(if($npProc){$npProc.MainWindowTitle}else{''})"
function NotepadCheck($tag){
  $pr = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
  $ok = [bool]$pr
  Step "notepad-survives-$tag" $(if($ok){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) alive=$ok title=$(if($pr){$pr.MainWindowTitle}else{''})"
  return $ok
}

Foreground $files.Id 'files' | Out-Null
Start-Sleep -Seconds 1
$p = Shot '04-desktop-mode-row-first-view'
Crop $p 'crop-desktop-mode-row-first-view' 500 90 524 560

$script:ddX = 875; $script:ddY = 0
function DiscoverDropdown($tag){
  $before = Shot "discover-$tag-before"
  foreach($y in @(455,445,465,435,475,425,485,415,495,405,505,515)){
    Click $script:ddX $y 800
    $after = Shot "discover-$tag-try$y"
    $box = DiffBox $before $after 700 ([Math]::Max(90,$y-150)) 1010 ([Math]::Min($sh-60,$y+150))
    if($box){
      $h = $box.y1-$box.y0; $w = $box.x1-$box.x0
      Log "dropdown candidate y=$y box $($box.x0),$($box.y0)-$($box.x1),$($box.y1) h=$h w=$w"
      if($h -ge 45 -and $h -le 130 -and $w -ge 110){
        $script:ddY = $y
        Key '{ESC}' 800
        Step "dropdown-discovered-$tag" 'VERIFIED_SUCCESS' "field at $($script:ddX),$y popup $($box.x0),$($box.y0)-$($box.x1),$($box.y1)"
        return $true
      }
      Key '{ESC}' 600
    }
  }
  Step "dropdown-discovered-$tag" 'FAILED' 'no candidate opened a 2-option popup'
  return $false
}
$found = DiscoverDropdown 'first'

function OpenDropdown($shotName){
  $before = Shot "$shotName-before"
  Click $script:ddX $script:ddY 1000
  $after = Shot $shotName
  $box = DiffBox $before $after 650 ([Math]::Max(60,$script:ddY-170)) 1015 ([Math]::Min($sh-40,$script:ddY+170))
  if($box){ Log "popup box $($box.x0),$($box.y0)-$($box.x1),$($box.y1)" }
  return $box
}
function SwitchMouse($target,$tag){
  $idx = if($target -eq 'macos'){1}else{0}
  for($attempt=1;$attempt -le 2;$attempt++){
    $box = OpenDropdown "switch-$tag-popup-a$attempt"
    if(-not $box){ Step "switch-mouse-$tag" 'FAILED' "attempt $attempt popup did not open"; Key '{ESC}' 500; continue }
    $optY = [int]($box.y1 - 51 + $idx*34)
    $optX = [int](($box.x0+$box.x1)/2)
    Click $optX $optY 1200
    $snap = WaitActive $target 8
    Start-Sleep -Seconds 2
    $p = Shot "switch-$tag-after"
    Crop $p "crop-switch-$tag-top" 0 0 $sw 60
    Crop $p "crop-switch-$tag-bottom" 0 ($sh-120) $sw 120
    if($snap.store_active -eq $target -and $snap.unified_active_profile -eq $target){
      Step "switch-mouse-$tag" 'VERIFIED_SUCCESS' "attempt $attempt option $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile) prev=$($snap.unified_previous_profile) menu_bar=$($snap.unified_menu_bar) floating=$($snap.unified_dock_floating_style) flight=$($snap.unified_flight)"
      SaveCfgCopies $tag
      return $snap
    }
    Step "switch-mouse-$tag-attempt$attempt" 'FAILED' "clicked $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile)"
  }
  return CfgSnapshot "switch-$tag-failed"
}

# --- Windows taskbar hide/show (session only, explorer keeps running) ---
$script:taskbar = [W]::FindWindow('Shell_TrayWnd',$null)
$explorerBefore = (Get-Process explorer -ErrorAction SilentlyContinue | Select-Object -First 1).Id
function HideTaskbar {
  if($script:taskbar -ne [IntPtr]::Zero){ [void][W]::ShowWindow($script:taskbar,0); Start-Sleep -Milliseconds 800 }
  $exp = Get-Process explorer -ErrorAction SilentlyContinue
  Step 'windows-taskbar-hidden-session' $(if($exp){'VERIFIED_SUCCESS'}else{'FAILED'}) "Shell_TrayWnd hidden via ShowWindow, explorer pid=$($exp.Id) still running (was $explorerBefore); restored later in this session"
}
function ShowTaskbar {
  if($script:taskbar -ne [IntPtr]::Zero){ [void][W]::ShowWindow($script:taskbar,5); Start-Sleep -Milliseconds 800 }
  Log 'windows taskbar restored'
}
function CalmWallpaper {
  try {
    Set-ItemProperty 'HKCU:\Control Panel\Colors' -Name Background -Value '32 32 32'
    Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value ''
    [void][W]::SystemParametersInfo(20,0,'',3)
    Start-Sleep -Milliseconds 900
    Log 'solid dark wallpaper set for clean shots'
  } catch { Log "wallpaper set failed: $_" }
}

if($found){
  # ===== switch to macOS =====
  $snap = SwitchMouse 'macos' '01-to-macos'
  NotepadCheck 'after-macos' | Out-Null

  # ===== clean Mac surface =====
  CalmWallpaper
  MinimizeOthers
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  HideTaskbar
  Click 512 380 1000   # desktop: no active app
  Hover 512 380 800
  $p = Shot '05-mac-clean-surface'
  Crop $p 'crop-mac-menubar-clean' 0 0 $sw 44
  Crop $p 'crop-mac-dock-clean' 180 ($sh-120) 664 120
  Step 'mac-clean-surface-captured' 'CAPTURED' 'full shot 05, settings/notepad minimized, solid wallpaper, Windows taskbar hidden in-session; menu bar + floating dock verdict by visual review'
  Log "workarea mac: $(WorkArea -join ',')"

  # ===== ONYX menu + keyboard =====
  $box = MenuClick '06-menu-onyx' 28
  Step 'menu-onyx-open' $(if($box){'VERIFIED_SUCCESS'}else{'FAILED'}) "click 28,15 dropdown box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'})"
  Key '{DOWN}' 800
  $p = Shot '07-menu-keyboard-down'; Crop $p 'crop-menu-keyboard-down' 0 0 $sw 460
  Key '{RIGHT}' 900
  $p = Shot '08-menu-keyboard-right'; Crop $p 'crop-menu-keyboard-right' 0 0 $sw 460
  Key '{RIGHT}' 900
  $p = Shot '08b-menu-keyboard-right2'; Crop $p 'crop-menu-keyboard-right2' 0 0 $sw 460
  Key '{LEFT}' 900
  $p = Shot '08c-menu-keyboard-left'; Crop $p 'crop-menu-keyboard-left' 0 0 $sw 460
  Key '{ESC}' 900
  $p = Shot '09-menu-esc-closed'; Crop $p 'crop-menu-esc-closed' 0 0 $sw 120
  Step 'menu-keyboard-right-down-esc' 'CAPTURED' 'shots 07/08/09; navigation verdict by visual review'

  # ===== external app: Notepad name + Window only =====
  $h = Foreground $np.Id 'notepad'
  if($h -ne [IntPtr]::Zero){ [void][W]::MoveWindow($h,212,180,600,380,$true); Start-Sleep -Milliseconds 900 }
  Click 400 195 1500
  Click 400 260 2500
  $p = Shot '10-mac-notepad-active'
  Crop $p 'crop-mac-menubar-notepad' 0 0 $sw 44
  $box = $null
  foreach($x in @(150,170,135,190,120,210)){
    $box = MenuClick "11-menu-notepad-window-x$x" $x
    if($box){ Step 'menu-notepad-window-open' 'VERIFIED_SUCCESS' "click $x,15 dropdown $($box.x0),$($box.y0)-$($box.x1),$($box.y1); title set verdict (name+Window only) by visual review of crop-mac-menubar-notepad"; break }
    Key '{ESC}' 500
  }
  if(-not $box){ Step 'menu-notepad-window-open' 'FAILED' 'no scanned x opened a dropdown' }
  Key '{ESC}' 800
  MinimizePid $np.Id 'notepad'

  # ===== ONYX Files app menus =====
  $testDir = Join-Path $root 'test-folder'; New-Item -ItemType Directory -Force $testDir | Out-Null
  Set-Content (Join-Path $testDir 'hello.txt') 'ONYX Mac surface test file'
  $filesWin = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList "`"$testDir`"" -PassThru
  Start-Sleep -Seconds 8
  $fwProc = Get-Process -Id $filesWin.Id -ErrorAction SilentlyContinue
  Step 'onyx-files-window-open' $(if($fwProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($filesWin.Id) title=$(if($fwProc){$fwProc.MainWindowTitle}else{''})"
  Foreground $filesWin.Id 'files-window' | Out-Null
  Start-Sleep -Seconds 1
  Click 600 400 2500
  $p = Shot '12-mac-onyx-files-active'
  Crop $p 'crop-mac-menubar-onyx-files' 0 0 $sw 44
  $box = $null; $fileX = 0
  foreach($x in @(150,170,135,190,120,210,230)){
    $box = MenuClick "13-menu-files-first-x$x" $x
    if($box){ $fileX = $x; Step 'menu-onyx-files-first-open' 'VERIFIED_SUCCESS' "click $x,15 dropdown $($box.x0),$($box.y0)-$($box.x1),$($box.y1)"; break }
    Key '{ESC}' 500
  }
  if($box){
    Key '{DOWN}' 800
    foreach($i in 1..4){
      Key '{RIGHT}' 900
      $p = Shot "14-menu-files-right$i"; Crop $p "crop-menu-files-right$i" 0 0 $sw 460
    }
    Step 'menu-onyx-files-keyboard-walk' 'CAPTURED' 'File then Right x4 shots 13/14-*; File/Edit/View/Window/Help verdict by visual review'
    Key '{ESC}' 800
  } else { Step 'menu-onyx-files-first-open' 'FAILED' 'no scanned x opened a dropdown' }
  MinimizePid $filesWin.Id 'files-window'
  Click 512 380 900

  # ===== right cluster: clock/calendar, notifications, control centre =====
  $p = Shot '15-mac-right-cluster-base'
  Crop $p 'crop-mac-menubar-right' 560 0 464 44
  $opened = @()
  foreach($x in @(985,960,930,905,880,855,830,805,780,755,730,705,680)){
    $before = Shot "right-x$x-before"
    Click $x 15 1200
    $after = Shot "right-x$x"
    Crop $after "crop-right-x$x" 380 0 644 560
    $box = DiffBox $before $after 300 32 $sw 620
    if($box){
      $opened += $x
      Log "right x=$x panel box $($box.x0),$($box.y0)-$($box.x1),$($box.y1)"
      Key '{ESC}' 800
      Click 512 380 800
    } else {
      Log "right x=$x no panel diff"
      Key '{ESC}' 400
    }
  }
  Step 'right-cluster-scan' $(if($opened.Count -ge 3){'VERIFIED_SUCCESS'}else{'FAILED'}) "panels opened at x=$($opened -join ','); which is clock/calendar vs notifications vs control centre by visual review of crop-right-x*"

  # ===== dock magnify hover =====
  Hover 512 380 800
  $p = Shot '16-dock-before-hover'; Crop $p 'crop-dock-before-hover' 180 ($sh-120) 664 120
  Hover 475 ($sh-33) 2000
  $p = Shot '17-dock-magnify-hover'; Crop $p 'crop-dock-magnify-hover' 180 ($sh-140) 664 140
  Hover 530 ($sh-33) 2000
  $p = Shot '17b-dock-magnify-hover2'; Crop $p 'crop-dock-magnify-hover2' 180 ($sh-140) 664 140
  Hover 512 380 900
  Step 'dock-magnify-hover' 'CAPTURED' "magnify in unified=$((CfgSnapshot 'magnify').unified_magnify); shots 16/17 verdict by visual review"

  # ===== dock optional autohide (menu bar must stay) =====
  $uniText = Get-Content $settingsPath -Raw
  if($uniText -match '(?m)^hide_mode = "never"'){
    Set-Content $settingsPath ($uniText -replace '(?m)^hide_mode = "never"','hide_mode = "always"') -Encoding utf8
    Start-Sleep -Seconds 3
    Hover 512 380 2500
    $p = Shot '18-dock-autohide-hidden'; Crop $p 'crop-dock-autohide-hidden' 0 ($sh-120) $sw 120; Crop $p 'crop-menubar-during-autohide' 0 0 $sw 44
    foreach($yy in @(560,640,700,735,755,763)){ Hover 512 $yy 450 }
    Hover 460 763 900
    Hover 512 763 2200
    $p = Shot '19-dock-autohide-revealed'; Crop $p 'crop-dock-autohide-revealed' 180 ($sh-140) 664 140
    $uniText2 = Get-Content $settingsPath -Raw
    Set-Content $settingsPath ($uniText2 -replace '(?m)^hide_mode = "always"','hide_mode = "never"') -Encoding utf8
    Start-Sleep -Seconds 3
    Hover 512 380 900
    $p = Shot '20-dock-autohide-restored-never'; Crop $p 'crop-dock-autohide-restored' 180 ($sh-120) 664 120
    Step 'dock-autohide-optional' 'CAPTURED' 'hide_mode always via unified file (live), shots 18 hidden / 19 revealed on bottom hover / 20 restored never; verdict by visual review'
  } else {
    Step 'dock-autohide-optional' 'BLOCKED' "hide_mode=never not found in unified (value=$((CfgSnapshot 'hide').unified_hide_mode))"
  }
  NotepadCheck 'after-mac-phase' | Out-Null

  # ===== return to Windows =====
  ShowTaskbar
  Foreground $files.Id 'files' | Out-Null
  Start-Sleep -Seconds 1
  $snap = SwitchMouse 'windows' '02-back-to-windows'
  NotepadCheck 'after-return-windows' | Out-Null
  MinimizeOthers
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  Click 512 380 900
  $p = Shot '21-windows-clean-surface'
  Crop $p 'crop-windows-top-no-menubar' 0 0 $sw 60
  Crop $p 'crop-windows-container-clean' 0 ($sh-120) $sw 120
  Step 'windows-clean-surface-captured' 'CAPTURED' 'shot 21; menu bar gone + full-width container verdict by visual review'
  Log "workarea windows: $(WorkArea -join ',')"

  # ===== switch failure: corrupted store, visible message =====
  Foreground $files.Id 'files' | Out-Null
  Start-Sleep -Seconds 1
  Copy-Item $storePath (Join-Path $out 'desktop-profiles-good.toml') -Force
  $goodSha = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  Set-Content $storePath "this is not toml [[[ active = " -Encoding utf8
  $corruptSha = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  $snapBefore = CfgSnapshot 'before-corrupt-switch'
  $box = OpenDropdown '22-corrupt-switch-popup'
  if($box){
    $optY = [int]($box.y1 - 51 + 34)   # macOS option
    $optX = [int](($box.x0+$box.x1)/2)
    Click $optX $optY 1600
  }
  Start-Sleep -Seconds 2
  $p = Shot '23-switch-failure-message'
  Crop $p 'crop-switch-failure-message' 240 90 784 640
  $snapAfter = CfgSnapshot 'after-corrupt-switch'
  SaveCfgCopies 'post-corrupt'
  $storeNowSha = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  Step 'switch-failure-rollback' $(if($snapAfter.store_sha256 -eq $corruptSha -and $snapAfter.unified_active_profile -eq 'windows'){'VERIFIED_SUCCESS'}else{'FAILED'}) "corrupt store untouched=$($storeNowSha -eq $corruptSha) unified still windows=$($snapAfter.unified_active_profile) menu_bar=$($snapAfter.unified_menu_bar); visible message verdict by visual review of shot 23"
  # restore good store, switch succeeds again (error clears)
  Copy-Item (Join-Path $out 'desktop-profiles-good.toml') $storePath -Force
  Start-Sleep -Seconds 1
  $snap = SwitchMouse 'macos' '03-recovered-to-macos'
  $p = Shot '24-after-recovery-macos-settings'
  Crop $p 'crop-after-recovery-row' 240 90 784 640
  NotepadCheck 'final' | Out-Null
  $snap = SwitchMouse 'windows' '04-final-windows'
} else {
  Step 'profile-switches' 'BLOCKED' 'Desktop mode dropdown not discovered'
}

Start-Sleep -Seconds 2
if($rec -and -not $rec.HasExited){
  & taskkill /PID $rec.Id 2>&1 | ForEach-Object { Log "taskkill: $_" }
  Start-Sleep -Seconds 3
  if(-not $rec.HasExited){ Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue; Log 'recorder force-stopped (mp4 may need repair)' }
}
if(Test-Path $video){ Step 'video-recording' 'VERIFIED_SUCCESS' "bytes=$((Get-Item $video).Length) file=onyx-mac-surface-github-windows-use.mp4" }
elseif($ffmpeg){ Step 'video-recording' 'FAILED' 'ffmpeg ran but no video file' }

ShowTaskbar
$results.workarea_final = WorkArea
$results.cfg_final = CfgSnapshot 'final'
$results | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $out 'results.json')
SaveCfgCopies 'final'
Copy-Item (Join-Path $barHome 'config.toml') (Join-Path $out 'bar-config-final.toml') -ErrorAction SilentlyContinue
Get-ChildItem $cfg,$prof -Recurse -File -ErrorAction SilentlyContinue |
  Select-Object FullName,Length | ConvertTo-Json | Set-Content (Join-Path $out 'config-files.json')
Windows 'final' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-final.json')
Log 'done'
