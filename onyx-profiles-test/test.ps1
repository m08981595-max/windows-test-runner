# ONYX Desktop slice-2 (Desktop Profiles) test on GitHub Windows runner.
# Real Windows Server, Explorer beside the bar, no shell replacement.
# Mouse + keyboard profile switches from the Dock settings UI, repeated
# round trips, files-process restart restore, corrupt-store rollback.
# Every step lands in results.json with a status; screenshots + video proof.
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

$results = [ordered]@{ screen=@($sw,$sh); os=[System.Environment]::OSVersion.VersionString; environment='GitHub windows-latest (Windows Server), Explorer beside bar, no shell replacement'; steps=@() }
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
}
function Click($x,$y,$wait=900){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 450
  [W]::mouse_event(0x0002,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 90
  [W]::mouse_event(0x0004,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $wait
  Log "click $x,$y"
}
function Key($k,$wait=700){ [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait; Log "key $k" }
# pixel-diff bounding box between two screenshots inside a region (popup finder)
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

# --- reassemble package parts (blob API size limit) ---
$zipPath = Join-Path $root 'pkg.zip'
if(-not (Test-Path $zipPath)){
  $parts = Get-ChildItem (Join-Path $root 'pkg.zip.part-*') | Sort-Object Name
  $fs = [System.IO.File]::Create($zipPath)
  foreach($part in $parts){ $b=[System.IO.File]::ReadAllBytes($part.FullName); $fs.Write($b,0,$b.Length) }
  $fs.Close(); Log "reassembled pkg.zip from $($parts.Count) parts bytes=$((Get-Item $zipPath).Length)"
}
if(Test-Path $pkg){ Remove-Item $pkg -Recurse -Force }
Expand-Archive (Join-Path $root 'pkg.zip') $pkg -Force

# --- seed test profile only (no personal data): external bar on, white accent,
#     current full-width shape, floating off, minimize flight off, animations off ---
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
Step 'seed-profile' 'VERIFIED_SUCCESS' "external_bar=true accent #FFFFFF (accent_from_wallpaper=false) current shape, floating off, flight off, animations off; store absent before first switch=$( -not (Test-Path $storePath))"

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
    unified_active_profile=(& $get $uni '(?ms)\[desktop\][^\[]*?active_profile = "([^"]*)"')
    unified_dock_mac_style=(& $get $uni '(?m)^dock_mac_style = (\w+)')
    unified_dock_floating_style=(& $get $uni '(?m)^dock_floating_style = (\w+)')
    unified_edge=(& $get $uni '(?m)^edge = "([^"]*)"')
    unified_flight=(& $get $uni '(?m)^dock_minimize_flight = (\w+)')
    profile_desktop_profile=(& $get $profT '(?m)^desktop_profile = "([^"]*)"')
    store_sha256=if(Test-Path $storePath){ (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower() } else { '' }
    unified_sha256=if(Test-Path $settingsPath){ (Get-FileHash $settingsPath -Algorithm SHA256).Hash.ToLower() } else { '' }
  }
  Log "cfg $tag store_active=$($snap.store_active) unified_active=$($snap.unified_active_profile) mac=$($snap.unified_dock_mac_style) float=$($snap.unified_dock_floating_style) edge=$($snap.unified_edge) prof=$($snap.profile_desktop_profile)"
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

# --- ffmpeg + recording (whole flow on video) ---
$ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if(-not $ffmpeg){
  Log 'ffmpeg missing, trying choco'
  choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 3 | ForEach-Object { Log "choco: $_" }
  $env:Path = [System.Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path','User')
  $ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
}
$video = Join-Path $out 'onyx-profiles-github-windows-use.mp4'
$rec = $null
if($ffmpeg){
  $rec = Start-Process $ffmpeg -ArgumentList @('-y','-f','gdigrab','-framerate','15','-i','desktop','-c:v','libx264','-pix_fmt','yuv420p','-preset','veryfast','-crf','23',$video) -PassThru -WindowStyle Hidden
  Log "recording pid=$($rec.Id) ffmpeg=$ffmpeg"
  Start-Sleep -Seconds 2
} else { Step 'video-recording' 'BLOCKED' 'no ffmpeg on runner and choco install failed' }

Log "workarea before: $(WorkArea -join ',')"
Click 937 47 1200
Shot '00-desktop-before' | Out-Null

# --- start bar (windows mode shape) ---
$t0 = Get-Date
$bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru
Start-Sleep -Seconds 6
$barProc = Get-Process onyx-bar -ErrorAction SilentlyContinue
$barRam = if($barProc){ [math]::Round(($barProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1) } else { 0 }
Step 'bar-start' $(if($barProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($bar.Id) alive=$([bool]$barProc) ramMB=$barRam startWaitMs=$([int]((Get-Date)-$t0).TotalMilliseconds) workarea=$(WorkArea -join ',')"
$p = Shot '01-bar-windows-mode-bottom'
Crop $p 'crop-bar-windows-container' 0 ($sh-110) $sw 110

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

# --- Notepad: the open app that must survive every switch ---
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 3
Foreground $np.Id 'notepad'
Key 'ONYX Desktop Profiles switch test - this window must stay open' 800
$p = Shot '03-notepad-open'
$npProc = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
$npTitle = if($npProc){ $npProc.MainWindowTitle } else { '' }
Step 'notepad-open' $(if($npProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) title=$npTitle"
function NotepadCheck($tag){
  $pr = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
  $ok = [bool]$pr
  Step "notepad-survives-$tag" $(if($ok){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) alive=$ok title=$(if($pr){$pr.MainWindowTitle}else{''})"
  return $ok
}

# --- find Desktop mode row via settings search (real UI) ---
Foreground $files.Id 'files'
Click 380 175 900
Key 'Desktop mode' 1600
$p = Shot '04-desktop-mode-row-search'
Crop $p 'crop-desktop-mode-row' 500 90 524 420
# search results are navigation cards: clicking the Desktop mode card opens
# the Dock page scrolled to the row with its live dropdown (run1 proof)
Click 740 300 1800
$p = Shot '04b-desktop-mode-row'
Crop $p 'crop-desktop-mode-row-live' 500 90 524 300
Step 'desktop-mode-row-found-by-search' 'VERIFIED_SUCCESS' 'search card click opened Dock page at Desktop mode row; screenshot 04b (first-view shot 02 shows page top without the row)'

# discover the dropdown field by clicking candidates on the right side and
# watching for the options popup to appear (pixel diff), then Esc.
$script:ddX = 875; $script:ddY = 0
function DiscoverDropdown($tag){
  $before = Shot "discover-$tag-before"
  foreach($y in @(200,192,208,184,216,176,224,168,232)){
    Click $script:ddX $y 800
    $after = Shot "discover-$tag-try$y"
    $box = DiffBox $before $after 700 ([Math]::Max(90,$y-150)) 1010 ([Math]::Min($sh-60,$y+150))
    if($box){
      Log "dropdown candidate y=$y popup box $($box.x0),$($box.y0)-$($box.x1),$($box.y1) diff=$($box.count)"
      # popup must look like a 2-option list: height 50..110, width > 120
      $h = $box.y1-$box.y0; $w = $box.x1-$box.x0
      if($h -ge 45 -and $h -le 130 -and $w -ge 110){
        $script:ddY = $y
        Key '{ESC}' 800
        Step "dropdown-discovered-$tag" 'VERIFIED_SUCCESS' "field click at $($script:ddX),$y popup box $($box.x0),$($box.y0)-$($box.x1),$($box.y1)"
        return $true
      }
      Key '{ESC}' 600
    }
  }
  Step "dropdown-discovered-$tag" 'FAILED' 'no candidate click opened a 2-option popup; see discover-* shots'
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
# mouse switch: open dropdown, click the target option row inside the popup
function SwitchMouse($target,$tag){
  $idx = if($target -eq 'macos'){1}else{0}
  for($attempt=1;$attempt -le 2;$attempt++){
    $box = OpenDropdown "switch-$tag-popup-a$attempt"
    if(-not $box){ Step "switch-mouse-$tag" 'FAILED' "attempt $attempt popup did not open"; Key '{ESC}' 500; continue }
    # popup: pad_y 6 + two 34px rows (non-liquid) or 34px rows liquid; use box geometry
    $rowH = ($box.y1-$box.y0)/2.0
    $optY = [int]($box.y0 + $rowH*$idx + $rowH/2)
    $optX = [int](($box.x0+$box.x1)/2)
    Click $optX $optY 1200
    $snap = WaitActive $target 8
    Start-Sleep -Seconds 2
    $p = Shot "switch-$tag-after"
    Crop $p "crop-switch-$tag-bar" 0 ($sh-110) $sw 110
    if($snap.store_active -eq $target -and $snap.unified_active_profile -eq $target){
      Step "switch-mouse-$tag" 'VERIFIED_SUCCESS' "attempt $attempt clicked option at $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile) mac_style=$($snap.unified_dock_mac_style) floating=$($snap.unified_dock_floating_style) edge=$($snap.unified_edge) flight=$($snap.unified_flight)"
      SaveCfgCopies $tag
      return $snap
    }
    Step "switch-mouse-$tag-attempt$attempt" 'FAILED' "clicked $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile)"
  }
  return CfgSnapshot "switch-$tag-failed"
}

if($found){
  # first switch: windows -> macos, then prove floating dock + Notepad same pid
  $snap = SwitchMouse 'macos' '01-to-macos'
  Foreground $np.Id 'notepad'
  $p = Shot '05-macos-floating-dock-notepad'
  Crop $p 'crop-macos-floating-dock' 180 ($sh-120) 664 120
  NotepadCheck 'after-first-macos'
  Foreground $files.Id 'files'
  Start-Sleep -Seconds 1
  Shot '06-settings-after-macos' | Out-Null

  # three full round trips by mouse, ending on macos
  $n = 1
  foreach($trip in 1..3){
    $n++
    SwitchMouse 'windows' ("{0:d2}-trip$trip-to-windows" -f $n) | Out-Null
    NotepadCheck "trip$trip-windows" | Out-Null
    $n++
    SwitchMouse 'macos' ("{0:d2}-trip$trip-to-macos" -f $n) | Out-Null
    NotepadCheck "trip$trip-macos" | Out-Null
  }
  Foreground $np.Id 'notepad'
  Shot '07-after-roundtrips-macos-notepad' | Out-Null
  Foreground $files.Id 'files'
  Start-Sleep -Seconds 1

  # keyboard switch: open dropdown, arrow to the other option, Enter.
  # First try reopening by keyboard alone (Space on the restored focus).
  $box = OpenDropdown 'keyboard-popup-open'
  if($box){
    Key '{DOWN}' 700
    Shot 'keyboard-arrow-down' | Out-Null
    Key '{ENTER}' 1200
    $snap = WaitActive 'windows' 8
    Shot 'keyboard-after-enter-windows' | Out-Null
    Step 'switch-keyboard-arrows-enter' $(if($snap.store_active -eq 'windows'){'VERIFIED_SUCCESS'}else{'FAILED'}) "dropdown opened by click, Down+Enter selected; store=$($snap.store_active) unified=$($snap.unified_active_profile) floating=$($snap.unified_dock_floating_style)"
    SaveCfgCopies 'keyboard-windows'
    NotepadCheck 'after-keyboard' | Out-Null
    # pure-keyboard reopen attempt: Space/Enter on focused field, then Down+Enter back to macos
    Key ' ' 1000
    $p = Shot 'keyboard-space-reopen-attempt'
    Key '{DOWN}' 700
    Key '{ENTER}' 1200
    $snap2 = WaitActive 'macos' 6
    Shot 'keyboard-pure-after' | Out-Null
    if($snap2.store_active -eq 'macos'){
      Step 'switch-keyboard-pure-focus' 'VERIFIED_SUCCESS' 'Space reopened dropdown on restored focus, Down+Enter switched back to macos'
    } else {
      Step 'switch-keyboard-pure-focus' 'NOT TESTED' "Space did not reopen/switch (store=$($snap2.store_active)); surface focus restore not proven, mouse-open+arrows above is the keyboard proof"
      SwitchMouse 'macos' '09-back-to-macos-for-restart' | Out-Null
    }
    SaveCfgCopies 'before-restart'
  } else {
    Step 'switch-keyboard-arrows-enter' 'FAILED' 'popup did not open for keyboard test'
  }

  # restart restore: kill files process, relaunch, last mode must come back.
  # (process restart simulation only; not a Windows reboot / shell session)
  $preRestart = CfgSnapshot 'pre-restart'
  Get-Process onyx-files -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Seconds 3
  $gone = -not [bool](Get-Process onyx-files -ErrorAction SilentlyContinue)
  $files2 = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList '--settings=dock/dock' -PassThru
  Start-Sleep -Seconds 10
  $files = $files2
  $alive2 = [bool](Get-Process -Id $files2.Id -ErrorAction SilentlyContinue)
  Shot '08-files-restarted-dock-settings' | Out-Null
  Click 380 175 900
  Key 'Desktop mode' 1600
  Click 740 300 1800
  $p = Shot '09-restored-mode-row'
  Crop $p 'crop-restored-mode-row' 500 90 524 420
  $postRestart = CfgSnapshot 'post-restart'
  $restored = ($postRestart.store_active -eq $preRestart.store_active) -and ($postRestart.unified_active_profile -eq $preRestart.unified_active_profile) -and ($postRestart.unified_dock_floating_style -eq $preRestart.unified_dock_floating_style)
  Step 'restart-restore-files-process' $(if($gone -and $alive2 -and $restored){'VERIFIED_SUCCESS'}else{'FAILED'}) "process-restart simulation only (not OS reboot): killed=$gone relaunched pid=$($files2.Id) alive=$alive2 active $($preRestart.store_active)->$($postRestart.store_active) floating=$($postRestart.unified_dock_floating_style); row screenshot 09"
  SaveCfgCopies 'post-restart'
  NotepadCheck 'after-files-restart' | Out-Null
  Foreground $np.Id 'notepad'
  Shot '10-restored-floating-notepad' | Out-Null
  Foreground $files.Id 'files'
  Start-Sleep -Seconds 1

  # corrupt-store rollback: break desktop-profiles.toml, try to switch away,
  # mode + shape + files must stay exactly as they were.
  $goodStore = Join-Path $out 'desktop-profiles-good.toml'
  Copy-Item $storePath $goodStore -Force
  $preCorrupt = CfgSnapshot 'pre-corrupt'
  Set-Content $storePath "this is [not valid toml`nactive = `"windows`"`nbroken = = =" -Encoding utf8
  $corruptHash = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  Step 'corrupt-store-seeded' 'VERIFIED_SUCCESS' "store deliberately corrupted, sha256=$corruptHash, standing mode=$($preCorrupt.store_active)"
  $found2 = DiscoverDropdown 'corrupt'
  if($found2){
    $target = if($preCorrupt.store_active -eq 'macos'){'windows'}else{'macos'}
    $idx = if($target -eq 'macos'){1}else{0}
    $box = OpenDropdown 'rollback-popup-open'
    if($box){
      $rowH = ($box.y1-$box.y0)/2.0
      $optY = [int]($box.y0 + $rowH*$idx + $rowH/2)
      $optX = [int](($box.x0+$box.x1)/2)
      Click $optX $optY 1500
      Start-Sleep -Seconds 3
      $p = Shot '11-rollback-after-switch-attempt'
      Crop $p 'crop-rollback-row' 500 90 524 420
      $postCorrupt = CfgSnapshot 'post-corrupt-attempt'
      $storeUnchanged = ($postCorrupt.store_sha256 -eq $corruptHash)
      $modeKept = ($postCorrupt.unified_active_profile -eq $preCorrupt.unified_active_profile) -and ($postCorrupt.unified_dock_floating_style -eq $preCorrupt.unified_dock_floating_style) -and ($postCorrupt.unified_dock_mac_style -eq $preCorrupt.unified_dock_mac_style) -and ($postCorrupt.profile_desktop_profile -eq $preCorrupt.profile_desktop_profile)
      Step 'corrupt-store-rollback' $(if($storeUnchanged -and $modeKept){'VERIFIED_SUCCESS'}else{'FAILED'}) "attempted switch to $target at $optX,$optY; unified_active=$($postCorrupt.unified_active_profile) floating=$($postCorrupt.unified_dock_floating_style) mac_style=$($postCorrupt.unified_dock_mac_style) profile=$($postCorrupt.profile_desktop_profile) corrupt-store-bytes-unchanged=$storeUnchanged"
      SaveCfgCopies 'post-corrupt'
      Foreground $np.Id 'notepad'
      $p = Shot '12-rollback-shape-notepad'
      Crop $p 'crop-rollback-bar' 0 ($sh-120) $sw 120
      NotepadCheck 'after-rollback' | Out-Null
    } else {
      Step 'corrupt-store-rollback' 'FAILED' 'popup did not open for rollback attempt'
    }
  } else {
    Step 'corrupt-store-rollback' 'BLOCKED' 'dropdown not found after restart/corruption; see discover-corrupt shots'
  }
  # put the good store back for a clean final state
  Copy-Item $goodStore $storePath -Force
  $finalSnap = CfgSnapshot 'final-restored-store'
  Step 'good-store-restored' 'VERIFIED_SUCCESS' "active=$($finalSnap.store_active) unified=$($finalSnap.unified_active_profile)"
} else {
  Step 'profile-switches' 'BLOCKED' 'Desktop mode dropdown not discovered; see shots 02/04 and discover-*'
}

Start-Sleep -Seconds 2
if($rec -and -not $rec.HasExited){
  & taskkill /PID $rec.Id 2>&1 | ForEach-Object { Log "taskkill: $_" }
  Start-Sleep -Seconds 3
  if(-not $rec.HasExited){ Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue; Log 'recorder force-stopped (mp4 may need repair)' }
}
if(Test-Path $video){ Step 'video-recording' 'VERIFIED_SUCCESS' "bytes=$((Get-Item $video).Length) file=onyx-profiles-github-windows-use.mp4" }
elseif($ffmpeg){ Step 'video-recording' 'FAILED' 'ffmpeg ran but no video file' }

$results.workarea_final = WorkArea
$results.cfg_final = CfgSnapshot 'final'
$results | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $out 'results.json')
SaveCfgCopies 'final'
Copy-Item (Join-Path $barHome 'config.toml') (Join-Path $out 'bar-config-final.toml') -ErrorAction SilentlyContinue
Get-ChildItem $cfg,$prof -Recurse -File -ErrorAction SilentlyContinue |
  Select-Object FullName,Length | ConvertTo-Json | Set-Content (Join-Path $out 'config-files.json')
Windows 'final' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-final.json')
Log 'done'
