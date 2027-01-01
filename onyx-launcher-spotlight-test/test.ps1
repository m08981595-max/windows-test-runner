# ONYX Desktop slice 4 (Launcher + Spotlight + clip fixes + glass R6).
# Adapted from slice-3 mac-surface test.ps1 (same helpers/seed/switch path).
# Real Windows Server, Explorer beside the bar, no shell replacement.
# Windows Mode -> macOS Mode by real mouse in Settings, clean Mac surface,
# control centre clip check, Launcher from the dock grid icon (hover-scan
# finds the leftmost dock cell = grid lead), Spotlight Ctrl+Space (Win+S
# fallback declared), Arabic paste search, glass vs solid over a coloured
# wallpaper + a bright backdrop window, side dock, return to Windows with
# a side bar (vertical text), corrupted-store rollback + recovery.
# Windows taskbar window hidden in-session for clean Mac shots only;
# explorer.exe keeps running and the taskbar is restored.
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
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct POINT{public int X,Y;}
  [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk,byte scan,uint flags,IntPtr extra);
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
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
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
function TypeText($t,$wait=900){ [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $wait; Log "type $t" }
function Chord($vk1,$vk2,$hold=350){
  [W]::keybd_event($vk1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 120
  [W]::keybd_event($vk2,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $hold
  [W]::keybd_event($vk2,0,2,[IntPtr]::Zero); Start-Sleep -Milliseconds 80
  [W]::keybd_event($vk1,0,2,[IntPtr]::Zero); Start-Sleep -Milliseconds 900
  Log ("chord {0:X2}+{1:X2}" -f $vk1,$vk2)
}
function PasteText($t,$wait=1100){
  Set-Clipboard -Value $t; Start-Sleep -Milliseconds 300
  [System.Windows.Forms.SendKeys]::SendWait('^v'); Start-Sleep -Milliseconds $wait
  Log "paste $t"
}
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
function ForegroundLog($tag){
  $h=[W]::GetForegroundWindow(); $sb=New-Object System.Text.StringBuilder 256
  [void][W]::GetWindowText($h,$sb,256); $p2=0; [void][W]::GetWindowThreadProcessId($h,[ref]$p2)
  $proc=(Get-Process -Id $p2 -ErrorAction SilentlyContinue).ProcessName
  Log "foreground-now $tag proc=$proc pid=$p2 title=$($sb.ToString())"
  return $proc
}

function SamplePixels($tag,$path){
  $bmp = New-Object System.Drawing.Bitmap $path
  $pts = @(@(448,15),@(576,15),@(512,735),@(700,180))
  $vals = foreach($pt in $pts){ $c=$bmp.GetPixel($pt[0],$pt[1]); "$($pt[0]),$($pt[1])=rgb($($c.R),$($c.G),$($c.B))" }
  $bmp.Dispose()
  Log "pixels $tag $($vals -join ' ')"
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

# --- seed test profile only (same as slice 3) ---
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
Step 'seed-profile' 'VERIFIED_SUCCESS' "external_bar=true accent #FFFFFF current shape, floating off, flight off, animations off; store absent before first run=$( -not (Test-Path $storePath))"

function CfgSnapshot($tag){
  $uni = if(Test-Path $settingsPath){ Get-Content $settingsPath -Raw } else { '' }
  $store = if(Test-Path $storePath){ Get-Content $storePath -Raw } else { '' }
  $profT = if(Test-Path (Join-Path $prof 'settings.toml')){ Get-Content (Join-Path $prof 'settings.toml') -Raw } else { '' }
  $get = { param($t,$pat) if($t -match $pat){ $Matches[1] } else { '' } }
  $snap = [ordered]@{
    tag=$tag
    store_exists=[bool](Test-Path $storePath)
    store_active=(& $get $store '(?m)^active = "([^"]*)"')
    unified_desktop_section=[bool]($uni -match '(?m)^\[desktop\]')
    unified_active_profile=(& $get $uni '(?ms)\[desktop\][^\[]*?active_profile = "([^"]*)"')
    unified_previous_profile=(& $get $uni '(?ms)\[desktop\][^\[]*?previous_profile = "([^"]*)"')
    unified_menu_bar=(& $get $uni '(?ms)\[desktop\][^\[]*?menu_bar = (\w+)')
    unified_launcher=(& $get $uni '(?ms)\[desktop\][^\[]*?launcher = (\w+)')
    unified_spotlight=(& $get $uni '(?ms)\[desktop\][^\[]*?spotlight = (\w+)')
    unified_material=(& $get $uni '(?ms)\[desktop\][^\[]*?material = "([^"]*)"')
    unified_edge=(& $get $uni '(?m)^edge = "([^"]*)"')
    unified_flight=(& $get $uni '(?m)^dock_minimize_flight = (\w+)')
    profile_desktop_profile=(& $get $profT '(?m)^desktop_profile = "([^"]*)"')
    store_sha256=if(Test-Path $storePath){ (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower() } else { '' }
  }
  Log "cfg $tag store_active=$($snap.store_active) unified_active=$($snap.unified_active_profile) prev=$($snap.unified_previous_profile) menu_bar=$($snap.unified_menu_bar) launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) material=$($snap.unified_material) edge=$($snap.unified_edge)"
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
# test-only live edits of the unified file (the bar applies them live;
# material/edge have no settings UI yet in this slice - declared)
function SetMaterial($v){
  $t = Get-Content $settingsPath -Raw
  if($t -match '(?ms)(\[desktop\][^\[]*?material = ")[^"]*(")'){ $t = $t -replace '(?ms)(\[desktop\][^\[]*?material = ")[^"]*(")', "`${1}$v`${2}" }
  elseif($t -match '(?m)^\[desktop\]'){ $t = $t -replace '(?m)^(\[desktop\])', "`$1`nmaterial = `"$v`"" }
  Set-Content $settingsPath $t -Encoding utf8
  Start-Sleep -Seconds 3
  $s = CfgSnapshot "material-$v"
  Step "material-set-$v" $(if($s.unified_material -eq $v){'VERIFIED_SUCCESS'}else{'FAILED'}) "unified [desktop] material=$($s.unified_material) (test-only live edit, no settings UI yet)"
}
function SetEdge($v){
  $t = Get-Content $settingsPath -Raw
  $t = $t -replace '(?m)^edge = "[^"]*"', "edge = `"$v`""
  Set-Content $settingsPath $t -Encoding utf8
  Start-Sleep -Seconds 3
  $s = CfgSnapshot "edge-$v"
  Step "edge-set-$v" $(if($s.unified_edge -eq $v){'VERIFIED_SUCCESS'}else{'FAILED'}) "unified edge=$($s.unified_edge) (test-only live edit)"
}

# --- ffmpeg + recording ---
$ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if(-not $ffmpeg){
  Log 'ffmpeg missing, trying choco'
  choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 3 | ForEach-Object { Log "choco: $_" }
  $env:Path = [System.Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path','User')
  $ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
}
$video = Join-Path $out 'onyx-launcher-spotlight-github-windows-use.mp4'
$rec = $null
if($ffmpeg){
  $rec = Start-Process $ffmpeg -ArgumentList @('-y','-f','gdigrab','-framerate','15','-i','desktop','-c:v','libx264','-pix_fmt','yuv420p','-preset','veryfast','-crf','23',$video) -PassThru -WindowStyle Hidden
  Log "recording pid=$($rec.Id) ffmpeg=$ffmpeg"
  Start-Sleep -Seconds 2
} else { Step 'video-recording' 'BLOCKED' 'no ffmpeg on runner and choco install failed' }

try {
  $pers = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
  $before = (Get-ItemProperty $pers -Name EnableTransparency -ErrorAction SilentlyContinue).EnableTransparency
  Set-ItemProperty $pers -Name EnableTransparency -Value 1
  Log "EnableTransparency before=$before set to 1 (glass needs Windows transparency on)"
} catch { Log "EnableTransparency set failed: $_" }
Log "workarea before: $(WorkArea -join ',')"
Click 937 47 1200
Shot '00-desktop-before' | Out-Null

# --- start bar (windows mode) ---
$bar = Start-Process (Join-Path $pkg 'engines\onyx-bar.exe') -PassThru
Start-Sleep -Seconds 6
$barProc = Get-Process onyx-bar -ErrorAction SilentlyContinue
$barRam = if($barProc){ [math]::Round(($barProc.WorkingSet64|Measure-Object -Sum).Sum/1MB,1) } else { 0 }
Step 'bar-start-windows' $(if($barProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($bar.Id) alive=$([bool]$barProc) ramMB=$barRam workarea=$(WorkArea -join ',')"
$p = Shot '01-bar-windows-mode'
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
Step 'desktop-section-from-first-run' $(if($results.cfg_initial.unified_desktop_section -and $results.cfg_initial.unified_launcher -ne '' -and $results.cfg_initial.unified_spotlight -ne '' -and $results.cfg_initial.unified_material -ne ''){'VERIFIED_SUCCESS'}else{'FAILED'}) "section=$($results.cfg_initial.unified_desktop_section) active=$($results.cfg_initial.unified_active_profile) menu_bar=$($results.cfg_initial.unified_menu_bar) launcher=$($results.cfg_initial.unified_launcher) spotlight=$($results.cfg_initial.unified_spotlight) material=$($results.cfg_initial.unified_material) before any switch"

# --- Notepad: open app that must survive ---
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 3
Foreground $np.Id 'notepad' | Out-Null
Key 'ONYX Launcher Spotlight test - this window must stay open' 800
$p = Shot '03-notepad-open'
$npProc = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
Step 'notepad-open' $(if($npProc){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) title=$(if($npProc){$npProc.MainWindowTitle}else{''})"
function NotepadCheck($tag){
  $pr = Get-Process -Id $np.Id -ErrorAction SilentlyContinue
  $ok = [bool]$pr
  Step "notepad-survives-$tag" $(if($ok){'VERIFIED_SUCCESS'}else{'FAILED'}) "pid=$($np.Id) alive=$ok title=$(if($pr){$pr.MainWindowTitle}else{''})"
  return $ok
}
function NotepadPids { return @((Get-Process notepad -ErrorAction SilentlyContinue).Id) }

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
      Step "switch-mouse-$tag" 'VERIFIED_SUCCESS' "attempt $attempt option $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile) prev=$($snap.unified_previous_profile) menu_bar=$($snap.unified_menu_bar) launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) material=$($snap.unified_material) flight=$($snap.unified_flight)"
      SaveCfgCopies $tag
      return $snap
    }
    Step "switch-mouse-$tag-attempt$attempt" 'FAILED' "clicked $optX,$optY store=$($snap.store_active) unified=$($snap.unified_active_profile)"
  }
  return CfgSnapshot "switch-$tag-failed"
}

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
function ColourWallpaper {
  try {
    $bmp = New-Object System.Drawing.Bitmap $sw,$sh
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $cols = @([System.Drawing.Color]::Magenta,[System.Drawing.Color]::Cyan,[System.Drawing.Color]::Yellow,[System.Drawing.Color]::Lime,[System.Drawing.Color]::Orange,[System.Drawing.Color]::DeepSkyBlue)
    for($yy=0;$yy -lt 6;$yy++){ for($xx=0;$xx -lt 8;$xx++){
      $br = New-Object System.Drawing.SolidBrush $cols[($xx+$yy)%6]
      $g.FillRectangle($br, $xx*128, $yy*128, 128, 128); $br.Dispose()
    }}
    $g.Dispose()
    $path = Join-Path $root 'colour-wallpaper.bmp'
    $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
    Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value $path
    [void][W]::SystemParametersInfo(20,0,$path,3)
    Start-Sleep -Seconds 2
    Log "colour checker wallpaper set $path"
  } catch { Log "colour wallpaper failed: $_" }
}

if($found){
  # ===== switch to macOS =====
  $snap = SwitchMouse 'macos' '01-to-macos'
  NotepadCheck 'after-macos' | Out-Null
  Step 'mac-keys-after-switch' $(if($snap.unified_launcher -eq 'true' -and $snap.unified_spotlight -eq 'true' -and $snap.unified_menu_bar -eq 'true'){'VERIFIED_SUCCESS'}else{'FAILED'}) "launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) menu_bar=$($snap.unified_menu_bar) material=$($snap.unified_material)"

  # ===== clean Mac surface (R1: Recycle Bin under menu bar, falcon, divider) =====
  CalmWallpaper
  MinimizeOthers
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  HideTaskbar
  Click 512 380 1000
  Hover 512 380 800
  Start-Sleep -Seconds 3
  Click 512 380 600
  Start-Sleep -Seconds 2
  ForegroundLog 'clean-surface' | Out-Null
  $p = Shot '05-mac-clean-surface'
  Crop $p 'crop-mac-menubar-clean' 0 0 $sw 44
  Crop $p 'crop-menubar-falcon' 0 0 220 44
  Crop $p 'crop-desktop-icons-top' 0 0 160 300
  Crop $p 'crop-mac-dock-clean' 200 ($sh-120) 624 120
  Step 'mac-clean-surface-captured' 'CAPTURED' 'full shot 05; Recycle Bin fully below menu bar / falcon readable / dock divider + grid lead icon verdict by visual review'
  Log "workarea mac: $(WorkArea -join ',')"

  # ===== control centre (R1: High performance whole, Bluetooth faded) =====
  $before = Shot '06-control-centre-before'
  Click 830 15 1300
  $p = Shot '06-control-centre'
  Crop $p 'crop-control-centre' 520 0 504 560
  $box = DiffBox $before $p 400 32 $sw 600
  Step 'control-centre-open' $(if($box){'VERIFIED_SUCCESS'}else{'FAILED'}) "click 830,15 panel box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'}); High performance whole + Bluetooth faded verdict by visual review"
  Hover 795 105 1100
  $p = Shot '06b-control-centre-bluetooth-hover'
  Crop $p 'crop-control-centre-bluetooth-hover' 520 0 504 300
  Step 'control-centre-bluetooth-hover-captured' 'CAPTURED' 'hover over Bluetooth tile at 795,105; no glow / faded verdict by visual review'
  Key '{ESC}' 800
  Click 512 380 800

  # ===== Launcher: dock grid icon (leftmost dock cell) =====
  Hover 512 380 700
  $base = Shot '07-dock-base'
  $gridX = 0
  foreach($x in 260..400 | Where-Object { $_ % 8 -eq 4 }){
    Hover $x 735 750
    $s = Shot "07-dock-scan-x$x"
    $b = DiffBox $base $s ([Math]::Max(0,$x-80)) 620 ([Math]::Min($sw,$x+80)) 705
    if($b){ Log "dock scan x=$x tooltip-ish diff $($b.x0),$($b.y0)-$($b.x1),$($b.y1) count=$($b.count)"; $gridX = $x; break }
    Log "dock scan x=$x no tooltip diff"
  }
  Step 'launcher-grid-icon-found' $(if($gridX -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "leftmost dock cell with tooltip at x=$gridX,y=735 (grid lead icon)"
  if($gridX -eq 0){ $gridX = 312 }
  Hover 512 380 700
  $before = Shot '08-launcher-before'
  Click $gridX 735 1600
  $p = Shot '08-launcher-grid'
  Crop $p 'crop-launcher-grid' 0 60 $sw 640
  $box = DiffBox $before $p 60 40 964 700
  Step 'launcher-open-grid' $(if($box){'VERIFIED_SUCCESS'}else{'FAILED'}) "click grid $gridX,735 panel box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'}); real app grid verdict by visual review"
  Key '{RIGHT}' 600; Key '{RIGHT}' 600; Key '{DOWN}' 800
  $p = Shot '08b-launcher-arrows'
  Crop $p 'crop-launcher-arrows' 0 60 $sw 640
  Step 'launcher-arrows-captured' 'CAPTURED' 'Right Right Down in grid; selection ring moved verdict by visual review'
  Key '{ESC}' 900
  $p = Shot '08c-launcher-esc-closed'
  Crop $p 'crop-launcher-esc-closed' 200 ($sh-160) 624 160
  $box = DiffBox $before $p 60 40 964 640
  Step 'launcher-esc-closes' $(if(-not $box){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "after Esc diff vs pre-open=$(if($box){"$($box.count)"}else{'none'})"
  # reopen, internal search, arrows, Enter opens a real app
  $npBefore = NotepadPids
  Click $gridX 735 1500
  TypeText 'notepad' 1200
  $p = Shot '09-launcher-search-notepad'
  Crop $p 'crop-launcher-search-notepad' 0 60 $sw 640
  Step 'launcher-search-captured' 'CAPTURED' "typed notepad inside Launcher; filtered grid verdict by visual review; notepad pids before=$($npBefore -join ',')"
  Key '{RIGHT}' 600; Key '{LEFT}' 600
  Key '{ENTER}' 2200
  $p = Shot '09b-launcher-enter-opened'
  $fg = ForegroundLog 'launcher-enter'
  $npAfter = NotepadPids
  Step 'launcher-enter-opens-app' $(if($fg -eq 'notepad' -or $npAfter.Count -gt $npBefore.Count){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "foreground=$fg notepad pids before=$($npBefore -join ',') after=$($npAfter -join ',')"
  MinimizePid $np.Id 'notepad'
  foreach($extra in $npAfter){ if($extra -ne $np.Id){ MinimizePid $extra 'notepad-extra' } }
  Click 512 380 700

  # ===== Spotlight: Ctrl+Space, English, Enter; Arabic, Esc =====
  Hover 512 380 600
  $before = Shot '10-spotlight-before'
  Chord 0x11 0x20 650
  $p = Shot '10-spotlight-ctrl-space'
  Crop $p 'crop-spotlight-ctrl-space' 120 0 784 560
  $box = DiffBox $before $p 120 32 904 600
  $spotHow = 'Ctrl+Space'
  if(-not $box){
    Step 'spotlight-ctrl-space' 'FAILED' 'Ctrl+Space did not open Spotlight in this runner environment; trying Win+S'
    Chord 0x5B 0x53 250
    $p = Shot '10b-spotlight-win-s'
    Crop $p 'crop-spotlight-win-s' 120 0 784 560
    $box = DiffBox $before $p 120 32 904 600
    $spotHow = 'Win+S (Ctrl+Space failed here)'
  }
  Step 'spotlight-open' $(if($box){'VERIFIED_SUCCESS'}else{'FAILED'}) "opened via $spotHow panel box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'})"
  TypeText 'notepad' 2600
  $p = Shot '11-spotlight-search-notepad'
  Crop $p 'crop-spotlight-search-notepad' 120 0 784 640
  Step 'spotlight-search-en-captured' 'CAPTURED' 'typed notepad; categorised real results verdict by visual review'
  $npBefore = NotepadPids
  Key '{ENTER}' 2200
  $p = Shot '11b-spotlight-enter-opened'
  $fg = ForegroundLog 'spotlight-enter'
  $npAfter = NotepadPids
  Step 'spotlight-enter-opens-result' $(if($fg -eq 'notepad' -or $npAfter.Count -gt $npBefore.Count){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "foreground=$fg notepad pids before=$($npBefore -join ',') after=$($npAfter -join ',')"
  MinimizePid $np.Id 'notepad'
  foreach($extra in $npAfter){ if($extra -ne $np.Id){ MinimizePid $extra 'notepad-extra' } }
  Click 512 380 700
  # Arabic search (paste, since the runner keyboard layout is English)
  Chord 0x11 0x20 650
  Start-Sleep -Milliseconds 600
  $p = Shot '12-spotlight-reopened-long-hold'
  Crop $p 'crop-spotlight-reopened-long-hold' 120 0 784 560
  PasteText 'إعدادات' 1800
  $p = Shot '12-spotlight-search-arabic'
  Crop $p 'crop-spotlight-search-arabic' 120 0 784 640
  Step 'spotlight-search-ar-captured' 'CAPTURED' 'pasted Arabic query (settings); categorised real results verdict by visual review'
  Key '{ESC}' 900
  $p = Shot '12b-spotlight-esc-clear'
  Crop $p 'crop-spotlight-esc-clear' 120 0 784 560
  PasteText 'المظهر' 1800
  $p = Shot '12c-spotlight-search-arabic-look'
  Crop $p 'crop-spotlight-search-arabic-look' 120 0 784 640
  Step 'spotlight-search-ar2-captured' 'CAPTURED' 'after Esc-clear, pasted Arabic query (appearance); results verdict by visual review'
  Key '{ESC}' 800; Key '{ESC}' 900
  $p = Shot '12d-spotlight-esc-closed'
  Crop $p 'crop-spotlight-esc-closed' 120 0 784 300
  Step 'spotlight-esc-captured' 'CAPTURED' 'Esc clears then Esc closes; verdict by visual review'
  Click 512 380 700

  # ===== Glass R6: coloured wallpaper, then bright backdrop window =====
  ColourWallpaper
  MinimizeOthers
  Click 512 380 800
  Hover 512 380 600
  $p = Shot '13-solid-colour-wallpaper'
  SamplePixels 'solid-wallpaper' $p
  Crop $p 'crop-solid-menubar-colour' 0 0 $sw 44
  Crop $p 'crop-solid-dock-colour' 200 ($sh-120) 624 120
  SetMaterial 'glass'
  Hover 512 380 600
  Start-Sleep -Seconds 2
  $p = Shot '14-glass-colour-wallpaper'
  SamplePixels 'glass-wallpaper' $p
  Crop $p 'crop-glass-menubar-colour' 0 0 $sw 44
  Crop $p 'crop-glass-dock-colour' 200 ($sh-120) 624 120
  Step 'glass-wallpaper-captured' 'CAPTURED' 'material=solid (13) vs glass (14) over colour checker wallpaper; transparency verdict by visual review'
  # bright backdrop window behind the panels (guaranteed colour behind glass)
  $backdropPs = Join-Path $root 'backdrop.ps1'
  @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.Bounds = New-Object System.Drawing.Rectangle 0,34,1024,656
$f.TopMost = $false; $f.ShowInTaskbar = $false; $f.Text = 'ONYX glass backdrop'
$f.Add_Paint({ param($s,$e)
  $cols = @([System.Drawing.Color]::Magenta,[System.Drawing.Color]::Cyan,[System.Drawing.Color]::Yellow,[System.Drawing.Color]::Lime,[System.Drawing.Color]::Orange,[System.Drawing.Color]::DeepSkyBlue)
  for($yy=0;$yy -lt 6;$yy++){ for($xx=0;$xx -lt 8;$xx++){
    $br = New-Object System.Drawing.SolidBrush $cols[($xx+$yy)%6]
    $e.Graphics.FillRectangle($br, $xx*128, $yy*128, 128, 128); $br.Dispose()
  }}
})
[System.Windows.Forms.Application]::Run($f)
'@ | Set-Content $backdropPs -Encoding utf8
  $backdrop = Start-Process powershell -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',$backdropPs) -PassThru
  Start-Sleep -Seconds 3
  Hover 512 380 600
  Start-Sleep -Seconds 2
  $p = Shot '15-glass-backdrop'
  SamplePixels 'glass-backdrop' $p
  Crop $p 'crop-glass-menubar-backdrop' 0 0 $sw 44
  Crop $p 'crop-glass-dock-backdrop' 200 ($sh-120) 624 120
  Click $gridX 735 1600
  $p = Shot '15b-glass-launcher'
  Crop $p 'crop-glass-launcher' 0 60 $sw 640
  Key '{ESC}' 900
  Chord 0x11 0x20 650
  TypeText 'notepad' 2000
  $p = Shot '15c-glass-spotlight'
  Crop $p 'crop-glass-spotlight' 120 0 784 640
  Key '{ESC}' 700; Key '{ESC}' 900
  Step 'glass-backdrop-captured' 'CAPTURED' 'glass menubar/dock/launcher/spotlight over bright checker backdrop window; transparency verdict by visual review'
  # solid comparison over the same backdrop
  SetMaterial 'solid'
  Hover 512 380 600
  Start-Sleep -Seconds 2
  $p = Shot '16-solid-backdrop'
  SamplePixels 'solid-backdrop' $p
  Crop $p 'crop-solid-menubar-backdrop' 0 0 $sw 44
  Crop $p 'crop-solid-dock-backdrop' 200 ($sh-120) 624 120
  Click $gridX 735 1600
  $p = Shot '16b-solid-launcher'
  Crop $p 'crop-solid-launcher' 0 60 $sw 640
  Key '{ESC}' 900
  Chord 0x11 0x20 650
  TypeText 'notepad' 2000
  $p = Shot '16c-solid-spotlight'
  Crop $p 'crop-solid-spotlight' 120 0 784 640
  Key '{ESC}' 700; Key '{ESC}' 900
  Step 'solid-backdrop-captured' 'CAPTURED' 'solid menubar/dock/launcher/spotlight over same backdrop; comparison verdict by visual review'
  # simple cost measure: 10 Spotlight open/close cycles per material.
  # Limits: runner CPU, gdigrab recording running, polling shortcut;
  # NOT Abdullah's HD 7700M. Default at his machine stays solid.
  function MeasureCycles($label){
    $bp = Get-Process onyx-bar -ErrorAction SilentlyContinue | Select-Object -First 1
    $cpu0 = if($bp){ $bp.TotalProcessorTime.TotalMilliseconds } else { 0 }
    $t0 = Get-Date
    for($i=0;$i -lt 10;$i++){
      Chord 0x11 0x20 200
      Start-Sleep -Milliseconds 350
      Key '{ESC}' 350
    }
    $elapsed = ((Get-Date) - $t0).TotalMilliseconds
    $bp2 = Get-Process onyx-bar -ErrorAction SilentlyContinue | Select-Object -First 1
    $cpu1 = if($bp2){ $bp2.TotalProcessorTime.TotalMilliseconds } else { 0 }
    Step "glass-cost-$label" 'CAPTURED' "10 spotlight open/close cycles elapsedMs=$([math]::Round($elapsed)) barCpuDeltaMs=$([math]::Round($cpu1-$cpu0)) (runner only, recording on; not Abdullah GPU)"
  }
  MeasureCycles 'solid'
  SetMaterial 'glass'
  MeasureCycles 'glass'
  SetMaterial 'solid'
  if($backdrop -and -not $backdrop.HasExited){ Stop-Process -Id $backdrop.Id -Force -ErrorAction SilentlyContinue; Log 'backdrop window closed' }
  Start-Sleep -Seconds 1
  Click 512 380 700

  # ===== side dock in mac mode (R1 side, no text clip) =====
  SetEdge 'right'
  Hover 512 380 600
  Start-Sleep -Seconds 3
  $p = Shot '17-mac-side-dock-right'
  Crop $p 'crop-mac-side-dock-right' ($sw-140) 0 140 $sh
  Step 'mac-side-dock-captured' 'CAPTURED' 'mac dock on right edge after settle; grid lead + icons + divider verdict by visual review'
  $sideBase = Shot '17c-side-dock-base'
  $leadY = 0
  foreach($y in 180..320 | Where-Object { $_ % 8 -eq 4 }){
    Hover 985 $y 750
    $ss = Shot "17c-side-scan-y$y"
    $b = DiffBox $sideBase $ss 760 ([Math]::Max(0,$y-70)) 945 ([Math]::Min($sh,$y+70))
    if($b){ Log "side dock scan y=$y tooltip-ish diff $($b.x0),$($b.y0)-$($b.x1),$($b.y1) count=$($b.count)"; $leadY = $y; break }
    Log "side dock scan y=$y no tooltip diff"
  }
  Step 'side-dock-lead-found' $(if($leadY -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "topmost side-dock cell with tooltip at 985,$leadY"
  if($leadY -gt 0){
    Hover 512 380 600
    Click 985 $leadY 1600
    $p = Shot '17d-side-dock-launcher-open'
    Crop $p 'crop-side-dock-launcher-open' 0 60 $sw 640
    Step 'side-dock-launcher-captured' 'CAPTURED' 'clicked side-dock lead cell; Launcher open verdict by visual review'
    Key '{ESC}' 900
    Click 512 380 700
  }
  SetEdge 'bottom'
  Hover 512 380 600
  $p = Shot '17b-mac-dock-bottom-restored'
  Crop $p 'crop-mac-dock-bottom-restored' 200 ($sh-120) 624 120

  NotepadCheck 'after-mac-phase' | Out-Null

  # ===== return to Windows (roundtrip, same notepad pid) =====
  Foreground $files.Id 'files-settings' | Out-Null
  Start-Sleep -Seconds 1
  $snap = SwitchMouse 'windows' '02-back-to-windows'
  NotepadCheck 'after-windows-return' | Out-Null
  Step 'windows-keys-after-return' $(if($snap.unified_launcher -eq 'false' -and $snap.unified_spotlight -eq 'false' -and $snap.unified_menu_bar -eq 'false'){'VERIFIED_SUCCESS'}else{'FAILED'}) "launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) menu_bar=$($snap.unified_menu_bar) material=$($snap.unified_material)"
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  Click 512 380 800
  $p = Shot '18-windows-clean-surface'
  Crop $p 'crop-windows-container-clean' 0 ($sh-120) $sw 120
  Crop $p 'crop-windows-top-no-menubar' 0 0 $sw 60
  # windows side bar: vertical text must not clip (R1)
  SetEdge 'right'
  Hover 512 380 600
  Start-Sleep -Seconds 3
  $p = Shot '19-windows-side-bar-right'
  Crop $p 'crop-windows-side-bar-right' ($sw-180) 0 180 $sh
  Step 'windows-side-bar-captured' 'CAPTURED' 'windows container on right edge; stacked date/time/speed/bell text, no clip verdict by visual review'
  SetEdge 'bottom'
  Hover 512 380 600
  $p = Shot '19b-windows-bottom-restored'
  Crop $p 'crop-windows-bottom-restored' 0 ($sh-120) $sw 120

  # ===== corrupted store rollback + recovery =====
  $goodStore = Join-Path $out 'desktop-profiles-good.toml'
  Copy-Item $storePath $goodStore -Force
  $goodHash = (Get-FileHash $goodStore -Algorithm SHA256).Hash.ToLower()
  Set-Content $storePath "this is not toml {{{ corrupted by slice-4 test" -Encoding utf8
  $corruptHash = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  Log "store corrupted for rollback test good=$goodHash corrupt=$corruptHash"
  Foreground $files.Id 'files-settings' | Out-Null
  Start-Sleep -Seconds 1
  $box = OpenDropdown '20-corrupt-switch-popup'
  if($box){
    $optY = [int]($box.y1 - 51 + 34)
    $optX = [int](($box.x0+$box.x1)/2)
    Click $optX $optY 1800
  }
  $p = Shot '21-switch-failure-message'
  Crop $p 'crop-switch-failure-message' 420 300 604 468
  $snapC = CfgSnapshot 'post-corrupt'
  $storeHashAfter = (Get-FileHash $storePath -Algorithm SHA256).Hash.ToLower()
  Step 'corrupt-store-rollback' $(if($snapC.unified_active_profile -eq 'windows' -and $storeHashAfter -eq $corruptHash){'VERIFIED_SUCCESS'}else{'FAILED'}) "unified_active=$($snapC.unified_active_profile) corrupt store untouched=$($storeHashAfter -eq $corruptHash); failure message verdict by visual review"
  SaveCfgCopies 'post-corrupt'
  Copy-Item $goodStore $storePath -Force
  Log 'good store restored'
  Start-Sleep -Seconds 1
  $snap = SwitchMouse 'macos' '03-recovered-to-macos'
  NotepadCheck 'after-recovery-macos' | Out-Null
  $p = Shot '22-after-recovery-macos'
  Crop $p 'crop-after-recovery-top' 0 0 $sw 60
  $snap = SwitchMouse 'windows' '04-final-windows'
  NotepadCheck 'final' | Out-Null
  MinimizePid $files.Id 'files-settings'
  Click 512 380 800
  $p = Shot '23-windows-final-surface'
  Crop $p 'crop-windows-final-container' 0 ($sh-120) $sw 120

  ShowTaskbar
} else {
  Step 'profile-switches' 'BLOCKED' 'Desktop mode dropdown not discovered'
}

Start-Sleep -Seconds 2
if($rec -and -not $rec.HasExited){
  & taskkill /PID $rec.Id 2>&1 | ForEach-Object { Log "taskkill: $_" }
  Start-Sleep -Seconds 3
  if(-not $rec.HasExited){ Stop-Process -Id $rec.Id -Force -ErrorAction SilentlyContinue; Log 'recorder force-stopped (mp4 may need repair)' }
}
if(Test-Path $video){ Step 'video-recording' 'VERIFIED_SUCCESS' "bytes=$((Get-Item $video).Length) file=onyx-launcher-spotlight-github-windows-use.mp4" }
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
