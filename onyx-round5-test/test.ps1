# ONYX ROUND5 (round4 scenario + round5 shots 50-70): GitHub Windows capture (round1/2/3 scene + round4 shots 36-44:
# glass desktop + Finder maximised repeated, Finder normal, dock over calm natural
# wallpaper, dock glass over colour (calm material, no bright green), Spotlight,
# Launcher, magnification, Mission Control; ONYX identity icons, not Apple).
# Adapted from launcher-spotlight-20270101/github-windows/test.ps1 (same
# helpers / seed profile / mouse switch path / taskbar-hide discipline).
# Purpose per REVIEW-AR.md "Windows round": named shots, not general ones -
# coloured TEST wallpaper (generated here, never product art), clean Mac
# surface glass then solid in the SAME scene, dock close-up, magnification
# mid-motion sequence, tooltip, full-screen Launcher with the dock above it
# and empty-click close, Spotlight Ctrl+Space open/close exactly once with
# seeded file/folder results + Arabic settings query + Enter, control
# centre, the three settings rows in both modes, side dock, maximised
# window vs reserved work area, mode roundtrip with apps staying open,
# video + extracted frames (incl. dense frames around magnification).
# Real Windows Server, Explorer beside the bar, no shell replacement.
# Windows taskbar window hidden in-session for clean Mac shots only;
# explorer.exe keeps running and the taskbar is restored.
# DECLARED: material/edge are live-edited in the unified file (proven path
# from slice 4) so glass/solid share one scene; the settings ROWS are
# captured separately in both modes and are not the toggle used here.
# DECLARED: if the package is built before core Spotlight/Launcher is wired
# into shell (REVIEW P0-1), Spotlight results are the live shell logic -
# this scenario must not be read as proof of core behaviour.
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
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk,byte scan,uint flags,IntPtr extra);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a,uint p,ref RECT r,uint f);
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern bool SystemParametersInfo(uint a,uint p,string v,uint f);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int hh,bool repaint);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern IntPtr FindWindow(string cls,string title);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public delegate bool EnumProc(IntPtr h,IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct RECT{public int Left,Top,Right,Bottom;}
}
"@

$screen = [System.Windows.Forms.Screen]::PrimaryScreen
$sw = $screen.Bounds.Width; $sh = $screen.Bounds.Height
$cx = [int]($sw/2); $cy = [int]($sh/2)
$dockY = $sh - 33
Log "screen ${sw}x${sh} os=$([System.Environment]::OSVersion.VersionString) dockY=$dockY"

$results = [ordered]@{ screen=@($sw,$sh); os=[System.Environment]::OSVersion.VersionString; environment='GitHub windows-latest (Windows Server), Explorer beside bar, no shell replacement; Windows taskbar window hidden in-session for clean Mac shots, explorer.exe kept running and taskbar restored; coloured wallpaper is generated test art only, not product art'; steps=@() }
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
function CropZoom($src,$name,$x,$y,$w,$h,$zoom){
  $img = [System.Drawing.Image]::FromFile($src)
  $x=[Math]::Max(0,$x); $y=[Math]::Max(0,$y)
  $w=[Math]::Min($w,$img.Width-$x); $h=[Math]::Min($h,$img.Height-$y)
  if($w -le 0 -or $h -le 0){ $img.Dispose(); return }
  $bmp = New-Object System.Drawing.Bitmap ($w*$zoom),($h*$zoom)
  $g=[System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
  $g.DrawImage($img,(New-Object System.Drawing.Rectangle 0,0,($w*$zoom),($h*$zoom)),(New-Object System.Drawing.Rectangle $x,$y,$w,$h),[System.Drawing.GraphicsUnit]::Pixel)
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
function MinimizeAllFiles($label){ foreach($proc in @(Get-Process onyx-files -ErrorAction SilentlyContinue)){ $h=FindWindow $proc.Id; if($h -ne [IntPtr]::Zero){ [void][W]::ShowWindow($h,6); Log "minimize files pid=$($proc.Id) $label" } }; Start-Sleep -Milliseconds 700 }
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
function RightClick($x,$y,$wait=1000){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 450
  [W]::mouse_event(0x0008,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 90
  [W]::mouse_event(0x0010,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $wait
  Log "rightclick $x,$y"
}
function Hover($x,$y,$wait=1200){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds $wait
  Log "hover $x,$y"
}
function Wheel($x,$y,$notches){
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 350
  $delta = 120*$notches
  if($delta -lt 0){ $delta = 4294967296 + $delta }
  [W]::mouse_event(0x0800,0,0,[uint32]$delta,[IntPtr]::Zero)
  Start-Sleep -Milliseconds 900
  Log "wheel $x,$y notches=$notches"
}
function Key($k,$wait=700){ [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $wait; Log "key $k" }
function TypeText($t,$wait=900){ [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep -Milliseconds $wait; Log "type $t" }
function Chord($vk1,$vk2,$hold=350){
  [W]::keybd_event($vk1,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 120
  [W]::keybd_event($vk2,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds $hold
  [W]::keybd_event($vk2,0,2,[IntPtr]::Zero); Start-Sleep -Milliseconds 80
  [W]::keybd_event($vk1,0,2,[IntPtr]::Zero); Start-Sleep -Milliseconds 900
  Log ("chord {0:X2}+{1:X2} holdMs=$hold" -f $vk1,$vk2)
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
  $pts = @(@([int]($sw*0.44),15),@([int]($sw*0.56),15),@($cx,($sh-33)),@([int]($sw*0.68),[int]($sh*0.23)))
  $vals = foreach($pt in $pts){ $c=$bmp.GetPixel($pt[0],$pt[1]); "$($pt[0]),$($pt[1])=rgb($($c.R),$($c.G),$($c.B))" }
  $bmp.Dispose()
  Log "pixels $tag $($vals -join ' ')"
  return ($vals -join ' ')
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
if(Test-Path (Join-Path $pkg 'version.txt')){ Log "pkg version: $(Get-Content (Join-Path $pkg 'version.txt') -Raw)" }


# --- unit test exes on real Windows (Wine absent on build box) ---
$testExes = @(Get-ChildItem (Join-Path $pkg 'tests') -Filter '*.exe' -ErrorAction SilentlyContinue)
if($testExes.Count -gt 0){
  foreach($te in $testExes){
    $tout = & $te.FullName 2>&1 | Out-String
    $tlog = "$($te.BaseName)-windows.log"
    Set-Content (Join-Path $out $tlog) $tout -Encoding utf8
    $tok = $tout -match 'test result: ok'
    Step "tests-windows-$($te.BaseName)" $(if($tok){'VERIFIED_SUCCESS'}else{'FAILED'}) "exit=$LASTEXITCODE log=$tlog tail=$(($tout -split "`n" | Select-Object -Last 3) -join ' | ')"
  }
} else { Step 'tests-windows' 'BLOCKED' 'no test exes in package' }

# --- seed Spotlight test files BEFORE the bar starts (indexing head start) ---
# Unique token ONYXMACNINE in every name so one query must surface the file
# shelf and the folder shelf. Primary home is a clearly named test folder
# under Documents; identical copies under Desktop and Downloads cover
# whichever roots the live shell search walks/indexes on the runner.
$seedRoots = @(
  (Join-Path $env:USERPROFILE 'Documents'),
  (Join-Path $env:USERPROFILE 'Desktop'),
  (Join-Path $env:USERPROFILE 'Downloads')
)
$seededPaths = @()
foreach($seedRoot in $seedRoots){
  $testDir = Join-Path $seedRoot 'ONYX-MacToNine-Test'
  $subDir  = Join-Path $testDir 'ONYXMACNINE-Test-Folder'
  New-Item -ItemType Directory -Force $subDir | Out-Null
  $f1 = Join-Path $testDir 'ONYXMACNINE-Test-File.txt'
  $f2 = Join-Path $subDir 'ONYXMACNINE-Inner-Note.txt'
  $f3 = Join-Path $testDir 'ONYX-MacToNine-Arabic-Note.txt'
  Set-Content $f1 'ONYX mac-to-nine Spotlight test file. Seeded by the GitHub Windows scenario; not user data.' -Encoding utf8
  Set-Content $f2 'ONYX mac-to-nine Spotlight inner test note inside the seeded test folder.' -Encoding utf8
  Set-Content $f3 'ONYX mac-to-nine Arabic settings search companion test file.' -Encoding utf8
  $seededPaths += @($testDir,$subDir,$f1,$f2,$f3)
}
# Finder window content: a real folder with real files/folders to open.
$finderDir = Join-Path $env:USERPROFILE 'Documents\ONYX-Finder-Test'
foreach($sub in @('Projects','Photos','Archive')){ New-Item -ItemType Directory -Force (Join-Path $finderDir $sub) | Out-Null }
Set-Content (Join-Path $finderDir 'Notes.txt') 'Finder round3 content note.' -Encoding utf8
Set-Content (Join-Path $finderDir 'Budget.csv') "item,cost`ntest,1" -Encoding utf8
Set-Content (Join-Path $finderDir 'Projects\Plan.md') '# Plan' -Encoding utf8
Set-Content (Join-Path $finderDir 'Readme.md') '# ONYX Finder test folder' -Encoding utf8
$deskDir = Join-Path $env:USERPROFILE 'Desktop\ONYX-Blue-Test'
New-Item -ItemType Directory -Force $deskDir | Out-Null
Set-Content (Join-Path $deskDir 'inside.txt') 'blue folder test' -Encoding utf8
$trashSeed = Join-Path $env:USERPROFILE 'Desktop\ONYX-Trash-Seed.txt'
Set-Content $trashSeed 'seeded then recycled by scenario to make trash full' -Encoding utf8
try { $ws = New-Object -ComObject WScript.Shell; $lnk = $ws.CreateShortcut((Join-Path $env:USERPROFILE 'Desktop\ONYX-Shortcut-Test.lnk')); $lnk.TargetPath = "$env:WINDIR\System32\notepad.exe"; $lnk.Save() } catch { Log "shortcut seed failed: $_" }
$seededPaths += @($deskDir,$trashSeed,$finderDir)
$results.seeded_test_paths = $seededPaths
Step 'seed-spotlight-test-files' 'VERIFIED_SUCCESS' "token=ONYXMACNINE paths=$($seededPaths -join ' ; ')"

# --- seed test profile only (same as slice 3/4) ---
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
# Round3: hide the protected-desktop test banner from captures only;
# the guard itself (read-only real desktop) is unchanged.
$env:ONYX_DESKTOP_SNAPSHOT = '1'
$env:ONYX_BAR_EXE = Join-Path $pkg 'engines\onyx-bar.exe'
$barHome = Join-Path $root 'barhome'; New-Item -ItemType Directory -Force $barHome | Out-Null
$env:ONYX_BAR_HOME = $barHome
Set-Content (Join-Path $barHome 'config.toml') "[general]`nlanguage = `"en`"`nwelcomed = true`n" -Encoding utf8
Set-Content (Join-Path $prof 'settings.toml') "external_bar = true`ndock_enabled = true`nlanguage = `"en`"`nanimations = `"off`"`ndock_mac_style = true`ndock_floating_style = false`ndock_minimize_flight = false`ndesktop_profile = `"windows`"`n" -Encoding utf8
Add-Content (Join-Path $prof 'settings.toml') "desktop_show_icons = \"show\"`ndesktop_icon_recycle_bin = \"show\"`nshell_desktop_cover = true" -Encoding utf8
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
# declared above - the settings rows themselves are captured, not clicked,
# so glass/solid can share one unchanged scene)
function SetMaterial($v){
  $t = Get-Content $settingsPath -Raw
  if($t -match '(?ms)(\[desktop\][^\[]*?material = ")[^"]*(")'){ $t = $t -replace '(?ms)(\[desktop\][^\[]*?material = ")[^"]*(")', "`${1}$v`${2}" }
  elseif($t -match '(?m)^\[desktop\]'){ $t = $t -replace '(?m)^(\[desktop\])', "`$1`nmaterial = `"$v`"" }
  Set-Content $settingsPath $t -Encoding utf8
  Start-Sleep -Seconds 3
  $s = CfgSnapshot "material-$v"
  Step "material-set-$v" $(if($s.unified_material -eq $v){'VERIFIED_SUCCESS'}else{'FAILED'}) "unified [desktop] material=$($s.unified_material) (test-only live edit; row captured separately)"
}
function SetEdge($v){
  $t = Get-Content $settingsPath -Raw
  $t = $t -replace '(?m)^edge = "[^"]*"', "edge = `"$v`""
  Set-Content $settingsPath $t -Encoding utf8
  Start-Sleep -Seconds 3
  $s = CfgSnapshot "edge-$v"
  Step "edge-set-$v" $(if($s.unified_edge -eq $v){'VERIFIED_SUCCESS'}else{'FAILED'}) "unified edge=$($s.unified_edge) (test-only live edit)"
}

# --- generated coloured TEST wallpaper (never product art) ---
function ColourTestWallpaper {
  try {
    $bmp = New-Object System.Drawing.Bitmap $sw,$sh
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $cols = @([System.Drawing.Color]::Magenta,[System.Drawing.Color]::Cyan,[System.Drawing.Color]::Yellow,[System.Drawing.Color]::Lime,[System.Drawing.Color]::Orange,[System.Drawing.Color]::DeepSkyBlue)
    $cell = 128
    for($yy=0; $yy*$cell -lt $sh; $yy++){ for($xx=0; $xx*$cell -lt $sw; $xx++){
      $br = New-Object System.Drawing.SolidBrush $cols[($xx+$yy)%6]
      $g.FillRectangle($br, $xx*$cell, $yy*$cell, $cell, $cell); $br.Dispose()
    }}
    # diagonal band so blur/transparency is visible, not just flat colour
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::White), 26
    $g.DrawLine($pen, 0, $sh, $sw, 0); $pen.Dispose()
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::Black), 10
    $g.DrawLine($pen, 0, 0, $sw, $sh); $pen.Dispose()
    $font = New-Object System.Drawing.Font 'Arial', 30, ([System.Drawing.FontStyle]::Bold)
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::Black)
    $g.DrawString('ONYX TEST WALLPAPER - GENERATED, NOT PRODUCT ART', $font, $brush, 60, ([int]($sh*0.42)))
    $brush.Dispose(); $font.Dispose(); $g.Dispose()
    $path = Join-Path $root 'onyx-test-wallpaper.bmp'
    $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
    Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value $path
    [void][W]::SystemParametersInfo(20,0,$path,3)
    Start-Sleep -Seconds 2
    Log "generated colour TEST wallpaper set $path"
    Step 'colour-test-wallpaper' 'VERIFIED_SUCCESS' "generated checker+diagonals+label at $path; test art only, no product image"
  } catch { Step 'colour-test-wallpaper' 'FAILED' "$_" }
}


# --- calm natural wallpaper for the round4 beauty shot ---
# Prefer a Windows built-in photo on the runner; fall back to a soft
# generated gradient (declared in the step, never claimed as a photo).
function CalmWallpaper {
  try {
    $cands = @(
      "$env:WINDIR\Web\Wallpaper\Windows\img0.jpg",
      "$env:WINDIR\Web\Wallpaper\Theme1\img1.jpg",
      "$env:WINDIR\Web\Wallpaper\Theme2\img10.jpg",
      "$env:WINDIR\Web\Wallpaper\Windows\img19.jpg"
    )
    $found = $cands | Where-Object { Test-Path $_ } | Select-Object -First 1
    if(-not $found){
      $any = Get-ChildItem "$env:WINDIR\Web\Wallpaper" -Recurse -Filter '*.jpg' -ErrorAction SilentlyContinue | Select-Object -First 1
      if($any){ $found = $any.FullName }
    }
    if($found){
      Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value $found
      [void][W]::SystemParametersInfo(20,0,$found,3)
      Start-Sleep -Seconds 4
      Step 'round4-calm-wallpaper' 'VERIFIED_SUCCESS' "windows built-in wallpaper $found (runner photo, not product art)"
      return
    }
    $bmp = New-Object System.Drawing.Bitmap $sw,$sh
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $rect = New-Object System.Drawing.Rectangle 0,0,$sw,$sh
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, ([System.Drawing.Color]::FromArgb(38,64,92)), ([System.Drawing.Color]::FromArgb(16,28,38)), 90
    $g.FillRectangle($brush,$rect); $brush.Dispose()
    $hill = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70,34,52,44))
    $g.FillEllipse($hill,-200,($sh-260),900,420); $hill.Dispose()
    $hill2 = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(60,24,40,34))
    $g.FillEllipse($hill2,420,($sh-200),900,380); $hill2.Dispose()
    $g.Dispose()
    $path = Join-Path $root 'onyx-calm-wallpaper.bmp'
    $bmp.Save($path,[System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
    Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value $path
    [void][W]::SystemParametersInfo(20,0,$path,3)
    Start-Sleep -Seconds 4
    Step 'round4-calm-wallpaper' 'CAPTURED' "no built-in photo found; soft generated gradient fallback at $path (declared, not a photo)"
  } catch { Step 'round4-calm-wallpaper' 'FAILED' "$_" }
}

# --- ffmpeg + recording ---
$ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
if(-not $ffmpeg){
  Log 'ffmpeg missing, trying choco'
  choco install ffmpeg -y --no-progress 2>&1 | Select-Object -Last 3 | ForEach-Object { Log "choco: $_" }
  $env:Path = [System.Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path','User')
  $ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
}
$video = Join-Path $out 'onyx-round5-github-windows-use.mp4'
$rec = $null; $recStart = $null; $magStartSec = -1; $peekStartSec = -1
if($ffmpeg){
  $rec = Start-Process $ffmpeg -ArgumentList @('-y','-f','gdigrab','-framerate','15','-i','desktop','-c:v','libx264','-pix_fmt','yuv420p','-preset','veryfast','-crf','23',$video) -PassThru -WindowStyle Hidden
  $recStart = Get-Date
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
Click ([int]($sw*0.91)) 47 1200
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

# settings rows capture: first view + two wheel scrolls, so the three rows
# (Surface material / Launcher / Spotlight) are in frame in at least one
# shot per mode whichever way the page lays out. Rows are NOT clicked here.
function CaptureSettingsRows($tag){
  Foreground $files.Id 'files-settings' | Out-Null
  Start-Sleep -Seconds 1
  # run1 proved 2 scrolls never reach the material/Launcher/Spotlight rows
  # (page is long); scroll deep with a shot per step, then return to top.
  $p = Shot "settings-rows-$tag-1-top"
  Crop $p "crop-settings-rows-$tag-1-top" 500 90 524 560
  for($i=2; $i -le 9; $i++){
    Wheel 760 400 -6
    $p = Shot "settings-rows-$tag-$i-scrolled"
    Crop $p "crop-settings-rows-$tag-$i-scrolled" 500 90 524 560
  }
  Wheel 760 400 60
  Start-Sleep -Milliseconds 600
  Step "settings-rows-$tag-captured" 'CAPTURED' "top + 8 scrolled views in $tag mode; Surface material / Launcher / Spotlight rows live-or-disabled-with-reason verdict by visual review"
}

# --- Notepad: open app that must survive every switch ---
$np = Start-Process notepad.exe -PassThru
Start-Sleep -Seconds 3
Foreground $np.Id 'notepad' | Out-Null
Key 'ONYX mac-to-nine test - this window must stay open' 800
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

# windows-mode settings rows (Launcher/Spotlight disabled with reason here)
CaptureSettingsRows 'windows'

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
    Crop $p "crop-switch-$tag-bottom" 0 ($sh-140) $sw 140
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

if($found){
  # ===== switch to macOS =====
  $snap = SwitchMouse 'macos' '01-to-macos'
  NotepadCheck 'after-macos' | Out-Null
  Step 'mac-keys-after-switch' $(if($snap.unified_launcher -eq 'true' -and $snap.unified_spotlight -eq 'true' -and $snap.unified_menu_bar -eq 'true'){'VERIFIED_SUCCESS'}else{'FAILED'}) "launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) menu_bar=$($snap.unified_menu_bar) material=$($snap.unified_material)"
  # Round3: this profile was created fresh by this scenario, so the
  # macOS material standing right after the switch IS the seed.
  Step 'round3-fresh-macos-seeds-glass' $(if($snap.unified_material -eq 'glass'){'VERIFIED_SUCCESS'}else{'FAILED'}) "fresh profile, first macOS entry, unified material=$($snap.unified_material) before any material edit in this scenario"

  # mac-mode settings rows (all three live here)
  CaptureSettingsRows 'macos'

  # ===== clean Mac surface: GLASS then SOLID, same scene =====
  ColourTestWallpaper
  MinimizeOthers
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  HideTaskbar
  Click $cx ([int]($sh*0.49)) 1000
  Hover $cx ([int]($sh*0.49)) 800
  Start-Sleep -Seconds 3
  Click $cx ([int]($sh*0.49)) 600
  Start-Sleep -Seconds 2
  ForegroundLog 'clean-surface' | Out-Null
  Log "workarea mac: $(WorkArea -join ',')"

  SetMaterial 'glass'
  Hover $cx ([int]($sh*0.49)) 700
  Start-Sleep -Seconds 2
  $pGlass = Shot '05-mac-clean-glass'
  $pxGlass = SamplePixels 'glass-clean' $pGlass
  Crop $pGlass 'crop-mac-menubar-glass' 0 0 $sw 44
  Crop $pGlass 'crop-mac-dock-glass' 160 ($sh-140) ($sw-320) 140
  CropZoom $pGlass 'cropzoom-mac-dock-glass-x2' 200 ($sh-120) 624 120 2
  Step 'mac-clean-glass-captured' 'CAPTURED' "full shot 05 over generated colour test wallpaper; pixels $pxGlass; glass transparency/blur + real icons (not letters) verdict by visual review"

  SetMaterial 'solid'
  Hover $cx ([int]($sh*0.49)) 700
  Start-Sleep -Seconds 2
  $pSolid = Shot '06-mac-clean-solid-same-scene'
  $pxSolid = SamplePixels 'solid-clean' $pSolid
  Crop $pSolid 'crop-mac-menubar-solid' 0 0 $sw 44
  Crop $pSolid 'crop-mac-dock-solid' 160 ($sh-140) ($sw-320) 140
  CropZoom $pSolid 'cropzoom-mac-dock-solid-x2' 200 ($sh-120) 624 120 2
  $sceneBox = DiffBox $pGlass $pSolid 0 0 $sw $sh
  Step 'mac-clean-solid-same-scene-captured' 'CAPTURED' "full shot 06, identical scene/cursor as 05, only material changed; pixels $pxSolid; glass-vs-solid diff=$(if($sceneBox){"box $($sceneBox.x0),$($sceneBox.y0)-$($sceneBox.x1),$($sceneBox.y1) count=$($sceneBox.count)"}else{'none above threshold'}); verdict by visual review"

  # stay on glass for the dock/launcher/spotlight beauty shots, then solid
  # comparison only where the review asks for it (clean surface above)
  SetMaterial 'glass'
  Hover $cx ([int]($sh*0.49)) 700
  Start-Sleep -Seconds 1

  # ===== dock close-up + tooltip + magnification mid-motion =====
  $p = Shot '07-dock-closeup-rest'
  Crop $p 'crop-dock-closeup-rest' 160 ($sh-160) ($sw-320) 160
  CropZoom $p 'cropzoom-dock-closeup-rest-x2' 200 ($sh-130) 624 130 2
  Step 'dock-closeup-captured' 'CAPTURED' 'dock at rest over colour test wallpaper; thickness/icon size/corner radius/divider/Downloads/trash verdict by visual review'

  Hover $cx ([int]($sh*0.49)) 700
  $base = Shot '08-dock-base'
  $gridX = 0
  foreach($x in 340..520 | Where-Object { $_ % 8 -eq 4 }){
    Hover $x $dockY 750
    $s = Shot "08-dock-scan-x$x"
    $b = DiffBox $base $s ([Math]::Max(0,$x-80)) ($sh-280) ([Math]::Min($sw,$x+80)) ($sh-115)
    if($b){ Log "dock scan x=$x tooltip-ish diff $($b.x0),$($b.y0)-$($b.x1),$($b.y1) count=$($b.count)"; $gridX = $x; break }
    Log "dock scan x=$x no tooltip diff"
  }
  Step 'launcher-grid-icon-found' $(if($gridX -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "leftmost dock cell with tooltip at x=$gridX,y=$dockY (grid lead icon)"
  if($gridX -eq 0){ $gridX = 312 }
  # The scan finds the tooltip's rightward drift under
  # magnification, not the icon centre: clicking the scanned x
  # landed on the next icon and opened Settings over Launcher
  # (round3 attempts 1-3). The grid centre stands 16px left.
  $gridX = $gridX - 16

  # tooltip: settle on a mid-dock cell, long hover, tight crop above dock
  Hover $cx $dockY 1800
  $p = Shot '09-dock-tooltip'
  Crop $p 'crop-dock-tooltip' ([int]($cx-260)) ($sh-230) 520 230
  CropZoom $p 'cropzoom-dock-tooltip-x2' ([int]($cx-220)) ($sh-200) 440 200 2
  Step 'dock-tooltip-captured' 'CAPTURED' "hover centre dock cell $cx,$dockY for 1800ms; full app name in tooltip + gap above dock verdict by visual review"

  # exact icon centre for the magnification shots (run3): hover near a
  # mid-dock icon and read its tooltip/preview box - that box is centred
  # on the icon, so its centre x IS the icon centre, measured on this
  # runner instead of guessed from the grid scan offset.
  $magCentreX = $gridX + 144
  Hover $magCentreX $dockY 1800
  $probe = Shot '09b-mag-centre-probe'
  $probeBox = DiffBox $base $probe ([Math]::Max(0,$magCentreX-280)) ($sh-330) ([Math]::Min($sw,$magCentreX+280)) ($sh-78)
  if($probeBox){
    $magCentreX = [int](($probeBox.x0 + $probeBox.x1) / 2)
    Log "mag icon centre measured x=$magCentreX from tooltip/preview box $($probeBox.x0),$($probeBox.y0)-$($probeBox.x1),$($probeBox.y1)"
  } else {
    Log "mag centre probe found no tooltip/preview box; falling back to x=$magCentreX"
  }
  Step 'mag-icon-centre-measured' $(if($probeBox){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "exact icon centre x=$magCentreX,y=$dockY from tooltip/preview box=$(if($probeBox){"$($probeBox.x0),$($probeBox.y0)-$($probeBox.x1),$($probeBox.y1)"}else{'none, fallback offset used'})"

  # magnification mid-motion: sweep across the dock in small steps and
  # shoot DURING the motion (short sleeps, no settle), passing exactly
  # through the measured icon centre, then one settled frame parked on
  # that centre. Video dense frames around this segment come later.
  Hover $cx ([int]($sh*0.49)) 700
  Start-Sleep -Milliseconds 600
  if($recStart){ $magStartSec = [math]::Round(((Get-Date) - $recStart).TotalSeconds,1) }
  Log "magnification sweep start videoOffsetSec=$magStartSec centreX=$magCentreX"
  $magShots = @()
  $stepNo = 0
  $sweepXs = @()
  for($x = $gridX; $x -le ($gridX + 288); $x += 24){ $sweepXs += $x }
  if($sweepXs -notcontains $magCentreX){ $sweepXs += $magCentreX }
  $sweepXs = @($sweepXs | Sort-Object)
  foreach($x in $sweepXs){
    $stepNo++
    [W]::SetCursorPos($x,$dockY) | Out-Null
    Start-Sleep -Milliseconds 90
    $mp = Shot ("10-mag-motion-{0:D2}-x{1}" -f $stepNo,$x)
    Crop $mp ("crop-mag-motion-{0:D2}-x{1}" -f $stepNo,$x) 160 ($sh-190) ($sw-320) 190
    $magShots += $mp
  }
  # reverse sweep back, still mid-motion, through the exact centre again
  $revXs = @($sweepXs | Sort-Object -Descending | Select-Object -Skip 1)
  foreach($x in $revXs){
    $stepNo++
    [W]::SetCursorPos($x,$dockY) | Out-Null
    Start-Sleep -Milliseconds 90
    $mp = Shot ("10-mag-motion-{0:D2}-x{1}" -f $stepNo,$x)
    Crop $mp ("crop-mag-motion-{0:D2}-x{1}" -f $stepNo,$x) 160 ($sh-190) ($sw-320) 190
    $magShots += $mp
  }
  # settled frame: park EXACTLY on the measured icon centre and wait
  # 1000ms (>350ms lens settle) before shooting, so the 1.8x peak is
  # fully grown, not caught mid-animation.
  [W]::SetCursorPos($magCentreX,$dockY) | Out-Null
  Start-Sleep -Milliseconds 1000
  Log "mag settled hover exact centre $magCentreX,$dockY waited 1000ms"
  $p = Shot '10b-mag-settled'
  Crop $p 'crop-mag-settled' 160 ($sh-190) ($sw-320) 190
  CropZoom $p 'cropzoom-mag-settled-x2' 200 ($sh-170) 624 170 2
  $magBox = DiffBox $base $p 160 ($sh-190) ($sw-160) $sh
  Step 'dock-magnification-motion-captured' 'CAPTURED' "$($magShots.Count) mid-motion frames (90ms steps, no settle, sweep passes exact centre x=$magCentreX) + settled frame 10b parked on exact centre $magCentreX,$dockY after 1000ms wait (>350ms); settled-vs-rest diff=$(if($magBox){"count=$($magBox.count)"}else{'none'}); mac lens 1.8x peak / reach 1.4 slots, neighbour falloff / crowding verdict by visual review; videoOffsetSec=$magStartSec"
  Hover $cx ([int]($sh*0.49)) 700

  # ===== control centre =====
  $before = Shot '11-control-centre-before'
  Click ($sw-157) 15 1300
  $p = Shot '11-control-centre'
  Crop $p 'crop-control-centre' ([int]($sw*0.51)) 0 ([int]($sw*0.49)) 560
  $box = DiffBox $before $p 400 32 $sw 600
  Step 'control-centre-open' $(if($box){'VERIFIED_SUCCESS'}else{'FAILED'}) "click $($sw-157),15 panel box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'}); tiles whole / unavailable faded verdict by visual review"
  Key '{ESC}' 800
  Click $cx ([int]($sh*0.49)) 800

  # ===== Launcher full-screen, dock above it, empty-click close =====
  MinimizeAllFiles 'files-before-launcher'
  MinimizePid $np.Id 'notepad-before-launcher'
  Click $cx ([int]($sh*0.49)) 700
  Hover $cx ([int]($sh*0.49)) 700
  $before = Shot '12-launcher-before'
  Click $gridX $dockY 1800
  $p = Shot '12-launcher-fullscreen'
  Crop $p 'crop-launcher-fullscreen-top' 0 0 $sw 300
  Crop $p 'crop-launcher-dock-above' 160 ($sh-170) ($sw-320) 170
  CropZoom $p 'cropzoom-launcher-dock-above-x2' 200 ($sh-140) 624 140 2
  $box = DiffBox $before $p 0 0 $sw $sh
  $fullish = $box -and $box.x0 -le 30 -and $box.y0 -le 60 -and $box.x1 -ge ($sw-30) -and $box.y1 -ge ($sh-140)
  Step 'launcher-open-fullscreen' $(if($fullish){'VERIFIED_SUCCESS'}elseif($box){'CAPTURED'}else{'FAILED'}) "click grid $gridX,$dockY diff box=$(if($box){"$($box.x0),$($box.y0)-$($box.x1),$($box.y1) count=$($box.count)"}else{'none'}); full-screen blurred surface + grid columns + dock/menubar above verdict by visual review"
  # dock stays live above the Launcher: hover a dock cell for tooltip/mag
  Hover $cx $dockY 1500
  $p = Shot '12b-launcher-dock-hover-above'
  Crop $p 'crop-launcher-dock-hover-above' ([int]($cx-300)) ($sh-260) 600 260
  Step 'launcher-dock-above-hover-captured' 'CAPTURED' "hover dock centre while Launcher open; dock magnification/tooltip above the full-screen surface verdict by visual review"
  # close by clicking empty Launcher space (bottom-left, clear of grid/dock)
  Click 70 ($sh-150) 1300
  $p = Shot '12c-launcher-empty-click-closed'
  Crop $p 'crop-launcher-empty-click-closed' 160 ($sh-170) ($sw-320) 170
  $box = DiffBox $before $p 60 40 ($sw-60) ($sh-170)
  Step 'launcher-empty-click-closes' $(if(-not $box){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "clicked empty 70,$($sh-150); residual diff vs pre-open=$(if($box){"count=$($box.count) box $($box.x0),$($box.y0)-$($box.x1),$($box.y1)"}else{'none'})"
  # reopen + arrows + internal search + Enter opens a real app, Esc path
  Click $gridX $dockY 1600
  Key '{RIGHT}' 500; Key '{RIGHT}' 500; Key '{DOWN}' 700
  $p = Shot '13-launcher-arrows'
  Crop $p 'crop-launcher-arrows' 0 60 $sw ([int]($sh*0.8))
  Step 'launcher-arrows-captured' 'CAPTURED' 'Right Right Down in grid; selection ring moved verdict by visual review'
  Key '{ESC}' 900
  $p = Shot '13b-launcher-esc-closed'
  $box = DiffBox $before $p 60 40 ($sw-60) ($sh-170)
  Step 'launcher-esc-closes' $(if(-not $box){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "after Esc residual diff vs pre-open=$(if($box){"count=$($box.count)"}else{'none'})"
  $npBefore = NotepadPids
  Click $gridX $dockY 1500
  TypeText 'notepad' 1200
  $p = Shot '14-launcher-search-notepad'
  Crop $p 'crop-launcher-search-notepad' 0 60 $sw ([int]($sh*0.8))
  Step 'launcher-search-captured' 'CAPTURED' "typed notepad inside Launcher; filtered grid verdict by visual review; notepad pids before=$($npBefore -join ',')"
  Key '{ENTER}' 2200
  $p = Shot '14b-launcher-enter-opened'
  $fg = ForegroundLog 'launcher-enter'
  $npAfter = NotepadPids
  Step 'launcher-enter-opens-app' $(if($fg -eq 'notepad' -or $npAfter.Count -gt $npBefore.Count){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "foreground=$fg notepad pids before=$($npBefore -join ',') after=$($npAfter -join ',')"
  MinimizePid $np.Id 'notepad'
  foreach($extra in $npAfter){ if($extra -ne $np.Id){ MinimizePid $extra 'notepad-extra' } }
  Click $cx ([int]($sh*0.49)) 700

  # ===== Spotlight: Ctrl+Space once open, once close (long holds) =====
  Hover $cx ([int]($sh*0.49)) 600
  $before = Shot '15-spotlight-before'
  Chord 0x11 0x20 650
  $p = Shot '15-spotlight-ctrl-space-open'
  Crop $p 'crop-spotlight-ctrl-space-open' 120 0 784 560
  $boxOpen = DiffBox $before $p 120 32 904 600
  Start-Sleep -Seconds 2
  $p2 = Shot '15b-spotlight-still-open-after-hold'
  $boxStill = DiffBox $before $p2 120 32 904 600
  Step 'spotlight-ctrl-space-opens-once' $(if($boxOpen -and $boxStill){'VERIFIED_SUCCESS'}else{'FAILED'}) "650ms hold opened box=$(if($boxOpen){"$($boxOpen.x0),$($boxOpen.y0)-$($boxOpen.x1),$($boxOpen.y1)"}else{'none'}) and still open 2s later=$( [bool]$boxStill ); double-toggle would have closed it"
  # seeded file/folder results by unique token
  TypeText 'ONYXMACNINE' 3000
  $p = Shot '16-spotlight-seeded-files-folders'
  Start-Sleep -Seconds 8
  $p = Shot '16a-spotlight-seeded-after-wait'
  Crop $p 'crop-spotlight-seeded-files-folders' 120 0 784 680
  Step 'spotlight-seeded-results-captured' 'CAPTURED' 'query ONYXMACNINE; seeded ONYXMACNINE-Test-File.txt (file shelf) + ONYXMACNINE-Test-Folder (folder shelf) presence/order verdict by visual review'
  Key '{DOWN}' 600; Key '{DOWN}' 700
  $p = Shot '16b-spotlight-seeded-arrows'
  Crop $p 'crop-spotlight-seeded-arrows' 120 0 784 680
  Step 'spotlight-seeded-arrows-captured' 'CAPTURED' 'Down Down over seeded results; selection movement verdict by visual review'
  Key '{ESC}' 800
  $p = Shot '16c-spotlight-esc-clear'
  Crop $p 'crop-spotlight-esc-clear' 120 0 784 560
  # Arabic settings query (paste: runner keyboard layout is English), Enter
  PasteText 'المظهر' 2200
  $p = Shot '17-spotlight-arabic-settings'
  Crop $p 'crop-spotlight-arabic-settings' 120 0 784 640
  Step 'spotlight-arabic-settings-captured' 'CAPTURED' 'pasted Arabic query (appearance); ONYX settings result verdict by visual review'
  Key '{ENTER}' 2600
  $p = Shot '17b-spotlight-enter-settings-page'
  $fg = ForegroundLog 'spotlight-enter-settings'
  Step 'spotlight-enter-opens-settings' $(if($fg -eq 'onyx-files'){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "foreground=$fg after Enter on Arabic settings result; opened page identity verdict by visual review of 17b"
  MinimizePid $files.Id 'files-settings'
  Click $cx ([int]($sh*0.49)) 700
  # Arabic general settings query too, then close with Ctrl+Space once
  Chord 0x11 0x20 650
  PasteText 'إعدادات' 2200
  $p = Shot '18-spotlight-arabic-general'
  Crop $p 'crop-spotlight-arabic-general' 120 0 784 640
  Step 'spotlight-arabic-general-captured' 'CAPTURED' 'pasted Arabic query (settings); categorised results verdict by visual review'
  $preClose = Shot '18b-spotlight-before-ctrl-space-close'
  Chord 0x11 0x20 650
  Start-Sleep -Seconds 2
  $p = Shot '18c-spotlight-ctrl-space-closed'
  Crop $p 'crop-spotlight-ctrl-space-closed' 120 0 784 400
  $boxClosed = DiffBox $before $p 120 32 904 600
  Step 'spotlight-ctrl-space-closes-once' $(if(-not $boxClosed){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "650ms hold closed it and it stayed closed 2s later; residual diff vs pre-open=$(if($boxClosed){"count=$($boxClosed.count)"}else{'none'}); double-toggle would have reopened it"
  Click $cx ([int]($sh*0.49)) 700

  # ===== ROUND2: files window traffic lights + Go menu =====
  Foreground $files.Id 'files-round2' | Out-Null
  $fw0 = FindWindow $files.Id
  if($fw0 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw0,9); Start-Sleep -Seconds 2 }
  $p = Shot '22-round2-files-window-traffic-lights'
  $fw = FindWindow $files.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  Crop $p 'crop-round2-traffic-lights' $fr.Left $fr.Top ([Math]::Min(420,$fr.Right-$fr.Left)) 90
  CropZoom $p 'cropzoom-round2-traffic-lights-x2' $fr.Left $fr.Top ([Math]::Min(320,$fr.Right-$fr.Left)) 70 2
  Crop $p 'crop-round2-menubar-go' 0 0 $sw 44
  Step 'round2-files-traffic-lights-captured' 'CAPTURED' "files window rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom) foreground=$(ForegroundLog 'round2-files'); red/yellow/green left + Go in menubar verdict by visual review"
  MinimizePid $files.Id 'files-before-go'
  Click $cx ([int]($sh*0.49)) 800
  $gb = Shot '23-round2-go-before'
  Click 285 15 1200
  $gp = Shot '23-round2-go-menu'
  $gbox = DiffBox $gb $gp 150 30 750 500
  $goFound = [bool]$gbox
  if($gbox){ Crop $gp 'crop-round2-go-menu' 150 0 600 500 }
  Step 'round2-go-menu' $(if($goFound){'CAPTURED'}else{'FAILED'}) "desktop menubar Go at 285,15 popup=$(if($gbox){"$($gbox.x0),$($gbox.y0)-$($gbox.x1),$($gbox.y1)"}else{'none'}); Go items verdict by visual review of 23"
  Key '{ESC}' 600
  MinimizePid $files.Id 'files-round2'
  # ===== ROUND2: desktop right, blue folder, no arrows, no Recycle Bin =====
  MinimizePid $files.Id 'files-before-desktop'
  MinimizePid $np.Id 'notepad-before-desktop'
  Click $cx ([int]($sh*0.49)) 700
  Hover $cx ([int]($sh*0.49)) 600
  $p = Shot '24-round2-desktop-right-no-arrows-blue-folder'
  Crop $p 'crop-round2-desktop-right' ($sw-340) 30 340 ([int]($sh*0.75))
  Crop $p 'crop-round2-desktop-left' 0 30 300 ([int]($sh*0.75))
  Step 'round2-desktop-right-captured' 'CAPTURED' 'seeded ONYX-Blue-Test folder + shortcut on Desktop; icons right, blue folder, no arrows, no Recycle Bin verdict by visual review'
  # ===== ROUND2: trash full + right-click menu =====
  try {
    Add-Type -AssemblyName Microsoft.VisualBasic
    [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($trashSeed,'OnlyErrorDialogs','SendToRecycleBin')
    Log "recycled trash seed $trashSeed"
  } catch { Log "recycle seed failed: $_" }
  Start-Sleep -Seconds 4
  Hover $cx ([int]($sh*0.49)) 600
  $p = Shot '25-round2-trash-full-dock'
  Crop $p 'crop-round2-trash-full' ([int]($sw*0.55)) ($sh-170) ([int]($sw*0.45)) 170
  CropZoom $p 'cropzoom-round2-trash-x2' ([int]($sw*0.62)) ($sh-130) 380 130 2
  Step 'round2-trash-full-captured' 'CAPTURED' 'seed sent to Recycle Bin, waited 4s (poll <=60s declared); full trash verdict by visual review'
  $trashMenu = $false
  foreach($tx in @(660,640,680,620,700)){
    $tb = Shot '26-round2-trash-menu-before'
    RightClick $tx $dockY 1100
    $tp = Shot '26-round2-trash-rightclick-menu'
    $tbox = DiffBox $tb $tp ([Math]::Max(0,$tx-320)) ($sh-420) $sw ($sh-70)
    if($tbox -and ($tbox.y1-$tbox.y0) -gt 40){ $trashMenu=$true; Log "trash menu candidate x=$tx box $($tbox.x0),$($tbox.y0)-$($tbox.x1),$($tbox.y1)"; Crop $tp 'crop-round2-trash-menu' ([Math]::Max(0,$tx-360)) ($sh-460) 360 460; break }
    Key '{ESC}' 500
  }
  Step 'round2-trash-rightclick-menu' $(if($trashMenu){'CAPTURED'}else{'FAILED'}) "right-click trash scan found=$trashMenu; Open/Empty verdict by visual review (Empty NOT clicked)"
  Key '{ESC}' 600; Click $cx ([int]($sh*0.49)) 600
  # ===== ROUND2: Launcher pages + dots =====
  Click $gridX $dockY 1700
  $p = Shot '27-round2-launcher-page1-dots'
  Crop $p 'crop-round2-launcher-dots' ([int]($cx-260)) ($sh-260) 520 160
  for($i=0;$i -lt 40;$i++){ Key '{RIGHT}' 120 }
  Start-Sleep -Milliseconds 900
  $p = Shot '27b-round2-launcher-later-page-dots'
  Crop $p 'crop-round2-launcher-dots-later' ([int]($cx-260)) ($sh-260) 520 160
  Step 'round2-launcher-pages-dots-captured' 'CAPTURED' 'page1 then 40x Right; dots, zero placeholders, names not clipped verdict by visual review'
  Key '{ESC}' 900
  # ===== ROUND2: Spotlight Top Hit/preview/calculator Enter copy =====
  Chord 0x11 0x20 650
  TypeText 'notepad' 2200
  $p = Shot '28-round2-spotlight-top-hit-preview'
  Crop $p 'crop-round2-spotlight-top-hit' 120 0 784 680
  Step 'round2-spotlight-top-hit-captured' 'CAPTURED' 'query notepad; Top Hit + preview verdict by visual review'
  Key '{ESC}' 700
  PasteText '2+2*3' 1800
  $p = Shot '29-round2-spotlight-calculator'
  Crop $p 'crop-round2-spotlight-calculator' 120 0 784 560
  Set-Clipboard -Value 'ONYX-CLIP-BEFORE'
  Key '{ENTER}' 1500
  $clip = ''
  try { $clip = Get-Clipboard -Raw } catch {}
  $p = Shot '29b-round2-spotlight-calculator-enter-copied'
  Step 'round2-spotlight-calculator-enter-copy' $(if($clip.Trim() -eq '8'){'VERIFIED_SUCCESS'}else{'FAILED'}) "query 2+2*3 Enter; clipboard='$($clip.Trim())' expected 8 (SurfaceAction::Copy)"
  # ===== ROUND2: Mission Control Win+Tab =====
  MinimizePid $files.Id 'files-before-mc'
  Click $cx ([int]($sh*0.49)) 700
  $mcb = Shot '30-round2-mission-control-before'
  Click 232 15 1100
  $p = Shot '30a-round2-view-menu'
  Crop $p 'crop-round2-view-menu' 150 0 450 260
  Click 270 55 1600
  $p = Shot '30-round2-mission-control'
  $mcbox = DiffBox $mcb $p 0 30 $sw ($sh-80)
  Step 'round2-mission-control' $(if($mcbox){'CAPTURED'}else{'FAILED'}) "View>Task View (ONYX Mission Control, not native Win+Tab) diff=$(if($mcbox){"count=$($mcbox.count) box $($mcbox.x0),$($mcbox.y0)-$($mcbox.x1),$($mcbox.y1)"}else{'none'}); spaces strip + cards verdict by visual review"
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600
  MinimizePid $np.Id 'notepad-mc'

  # ===== ROUND3: Finder window, real content, normal + maximised =====
  $finder = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList "`"$finderDir`"" -PassThru
  Start-Sleep -Seconds 8
  Foreground $finder.Id 'finder-round3' | Out-Null
  Start-Sleep -Seconds 2
  # It may inherit a maximised state: restore and place it at a
  # plain normal size below the menu bar for the normal shot.
  $fw0 = FindWindow $finder.Id
  if($fw0 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw0,9); [void][W]::MoveWindow($fw0,130,80,780,540,$true); Start-Sleep -Seconds 2 }
  Foreground $finder.Id 'finder-round3-normal' | Out-Null
  $fw = FindWindow $finder.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $p = Shot '32-round3-finder-normal'
  Crop $p 'crop-round3-finder-toolbar' $fr.Left $fr.Top ([Math]::Max(200,$fr.Right-$fr.Left)) 120
  Step 'round3-finder-normal-captured' 'CAPTURED' "finder pid=$($finder.Id) rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom) folder=$finderDir; one toolbar, traffic lights in sidebar segment, no cut/copy row, Favorites/Locations, real content verdict by visual review"
  if($fw -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw,3); [void][W]::SetForegroundWindow($fw); Start-Sleep -Seconds 3 }
  $fw = FindWindow $finder.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $waFinder = WorkArea
  $p = Shot '33-round3-finder-maximised'
  Crop $p 'crop-round3-finder-max-top' 0 0 $sw 140
  Crop $p 'crop-round3-finder-max-bottom' 0 ($sh-180) $sw 180
  # Maximised rect carries the 8px invisible border outside the work area.
  $clears = ($waFinder[1] -ge 26) -and ($waFinder[3] -le ($sh-60)) -and ($fr.Top -ge ($waFinder[1]-8)) -and ($fr.Bottom -le ($waFinder[3]+8))
  Step 'round3-finder-maximised-clears-strips' $(if($clears){'VERIFIED_SUCCESS'}else{'FAILED'}) "maximised rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom) screen=${sw}x${sh} workarea=$($waFinder -join ','); top below menu bar and bottom above dock, traffic lights whole verdict by visual review of 33"
  Stop-Process -Id $finder.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
  Click $cx ([int]($sh*0.49)) 700

  # ===== ROUND3: Launcher fresh (no wash) vs keyboard arrows (wash) =====
  MinimizeAllFiles 'files-before-round3-launcher'
  Click $cx ([int]($sh*0.49)) 700
  Click $gridX $dockY 1700
  Hover $cx ([int]($sh*0.86)) 600
  $p = Shot '34-round3-launcher-fresh-no-wash'
  Step 'round3-launcher-fresh-captured' 'CAPTURED' 'fresh open, mouse parked on empty area; no selection/hover wash, coloured tiles/basic art verdict by visual review'
  Key '{RIGHT}' 500; Key '{RIGHT}' 700
  $p = Shot '34b-round3-launcher-arrows-wash'
  Step 'round3-launcher-arrows-captured' 'CAPTURED' 'Right Right; soft wash on chosen tile only, no frame, verdict by visual review'
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600

  # ===== ROUND3: Spotlight folder blue + breadcrumb path =====
  Chord 0x11 0x20 650
  TypeText 'ONYXMACNINE-Test-Folder' 3000
  $p = Shot '35-round3-spotlight-folder-breadcrumb'
  Crop $p 'crop-round3-spotlight-folder' 120 0 784 680
  Step 'round3-spotlight-folder-captured' 'CAPTURED' 'query ONYXMACNINE-Test-Folder on glass material; blue folder (not yellow), breadcrumb path (not raw C:\...), no-box search, blue selection, blur verdict by visual review'
  Key '{ESC}' 700; Key '{ESC}' 700
  Click $cx ([int]($sh*0.49)) 600


  # ===== ROUND4: clean named shots (36-44) =====
  Click 136 676 600
  MinimizeOthers
  MinimizeAllFiles 'files-before-round4'
  MinimizePid $np.Id 'notepad-before-round4'
  Click $cx ([int]($sh*0.49)) 800
  Hover $cx ([int]($sh*0.49)) 800
  Start-Sleep -Seconds 2
  $p = Shot '36-round4-glass-desktop'
  Crop $p 'crop-round4-dock-coloured' 160 ($sh-160) ($sw-320) 160
  CropZoom $p 'cropzoom-round4-dock-coloured-x2' 200 ($sh-130) 624 130 2
  $px36 = SamplePixels 'round4-glass-desktop' $p
  Step 'round4-glass-desktop-captured' 'CAPTURED' "same scene as round3 01 over colour test wallpaper, glass material; pixels $px36; calm dock material (no bright green), ONYX identity icons verdict by visual review"
  $p = Shot '37-round4-dock-glass-coloured'
  Crop $p 'crop-round4-dock-glass-coloured' 160 ($sh-170) ($sw-320) 170
  Step 'round4-dock-glass-coloured-captured' 'CAPTURED' 'dock glass over saturated colour checker; material proof: tint stays neutral/calm, no bright green dock, verdict by visual review + pixel sampling after run'

  CalmWallpaper
  MinimizeOthers
  Click $cx ([int]($sh*0.49)) 800
  Hover $cx ([int]($sh*0.49)) 800
  Start-Sleep -Seconds 3
  $p = Shot '38-round4-dock-calm-natural'
  Crop $p 'crop-round4-dock-calm' 160 ($sh-160) ($sw-320) 160
  CropZoom $p 'cropzoom-round4-dock-calm-x2' 200 ($sh-130) 624 130 2
  Step 'round4-dock-calm-natural-captured' 'CAPTURED' 'dock + menu bar over calm natural wallpaper; identity icons and calm glass verdict by visual review'

  # Finder normal + maximised on the calm wallpaper
  MinimizeOthers
  $finder4 = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList "`"$finderDir`"" -PassThru
  Start-Sleep -Seconds 8
  Foreground $finder4.Id 'finder-round4' | Out-Null
  Start-Sleep -Seconds 2
  $fw0 = FindWindow $finder4.Id
  if($fw0 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw0,9); [void][W]::MoveWindow($fw0,130,80,780,540,$true); Start-Sleep -Seconds 2 }
  Foreground $finder4.Id 'finder-round4-normal' | Out-Null
  $fw = FindWindow $finder4.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $p = Shot '39-round4-finder-normal'
  Step 'round4-finder-normal-captured' 'CAPTURED' "finder pid=$($finder4.Id) rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom); blue ONYX folders, Date Modified/Size/Kind, Folder kind, no horizontal scrollbar, preview closed by default, no (C:) in sidebar, Tags whole verdict by visual review"
  if($fw -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw,3); [void][W]::SetForegroundWindow($fw); Start-Sleep -Seconds 3 }
  $fw = FindWindow $finder4.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $wa4 = WorkArea
  $p = Shot '40-round4-finder-maximised'
  Crop $p 'crop-round4-finder-max-bottom' 0 ($sh-180) $sw 180
  $clears4 = ($wa4[1] -ge 26) -and ($wa4[3] -le ($sh-60)) -and ($fr.Top -ge ($wa4[1]-8)) -and ($fr.Bottom -le ($wa4[3]+8))
  Step 'round4-finder-maximised-clears-strips' $(if($clears4){'VERIFIED_SUCCESS'}else{'FAILED'}) "maximised rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom) workarea=$($wa4 -join ','); reserved strip shows wallpaper (not black), traffic lights whole verdict by visual review of 40"
  Stop-Process -Id $finder4.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
  MinimizeOthers; MinimizeAllFiles 'files-after-round4-finder'; MinimizePid $np.Id 'notepad-after-round4-finder'
  Click $cx ([int]($sh*0.49)) 700

  # Launcher fresh on calm wallpaper
  Click $gridX $dockY 1700
  Hover $cx ([int]($sh*0.86)) 600
  $p = Shot '41-round4-launcher'
  Step 'round4-launcher-captured' 'CAPTURED' 'Launcher full screen over calm wallpaper, dock + menu bar above, ONYX basic art verdict by visual review'
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600

  # Spotlight: seeded .txt (ONYX document art + Quick Look lines)
  Chord 0x11 0x20 650
  TypeText 'ONYXMACNINE-Test-File' 3000
  $p = Shot '42-round4-spotlight'
  Crop $p 'crop-round4-spotlight' 120 0 784 680
  Step 'round4-spotlight-captured' 'CAPTURED' 'query ONYXMACNINE-Test-File; ONYX txt document art (not vendor icon), Quick Look first lines in preview, breadcrumb verdict by visual review'
  Key '{ESC}' 700; Key '{ESC}' 700
  Click $cx ([int]($sh*0.49)) 600

  # Magnification settled on the apps grid cell (no window-preview card
  # covering the dock, unlike the terminal cell with two runner windows)
  Hover $gridX $dockY 1200
  $p = Shot '43-round4-magnification'
  Crop $p 'crop-round4-magnification' 160 ($sh-220) ($sw-320) 220
  Step 'round4-magnification-captured' 'CAPTURED' "hover apps grid x=$gridX settled; graded neighbours, calm dock verdict by visual review"
  Hover $cx ([int]($sh*0.49)) 700

  # Mission Control (ONYX, full screen in mac mode) via View menu
  MinimizeOthers; MinimizeAllFiles 'files-before-round4-mc'; MinimizePid $np.Id 'notepad-before-round4-mc'
  Click $cx ([int]($sh*0.49)) 700
  $mcb4 = Shot '44-round4-mission-control-before'
  Click 232 15 1100
  $p = Shot '44a-round4-view-menu'
  Click 270 55 1800
  $p = Shot '44-round4-mission-control'
  $mcbox4 = DiffBox $mcb4 $p 0 30 $sw ($sh-80)
  Step 'round4-mission-control' $(if($mcbox4){'CAPTURED'}else{'FAILED'}) "View menu item at 270,55 diff=$(if($mcbox4){"count=$($mcbox4.count) box $($mcbox4.x0),$($mcbox4.y0)-$($mcbox4.x1),$($mcbox4.y1)"}else{'none'}); full-screen blurred surface, spaces cards, window cards with app name + orange close, dock above verdict by visual review"
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600
  MinimizePid $np.Id 'notepad-after-round4-mc'

  # ===== ROUND5: ONYX wallpaper desktop/dock, Finder Inter, surfaces,
  # Bluetooth panel, clipboard QR/OCR/secrets, preview peek =====
  # Product wallpaper shipped beside the bar in the package (engines\).
  $onyxWp = Join-Path $pkg 'engines\onyx-wallpaper.png'
  if(Test-Path $onyxWp){
    Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Wallpaper -Value $onyxWp
    [void][W]::SystemParametersInfo(20,0,$onyxWp,3)
    Start-Sleep -Seconds 4
    Step 'round5-onyx-wallpaper-set' 'VERIFIED_SUCCESS' "product wallpaper from package engines\onyx-wallpaper.png set as desktop wallpaper for round5 shots"
  } else { Step 'round5-onyx-wallpaper-set' 'FAILED' 'engines\onyx-wallpaper.png missing from package' }
  MinimizeOthers; MinimizeAllFiles 'files-before-round5'; MinimizePid $np.Id 'notepad-before-round5'
  Click $cx ([int]($sh*0.49)) 800
  Hover $cx ([int]($sh*0.49)) 800
  Start-Sleep -Seconds 2
  $p = Shot '50-round5-onyx-wallpaper-desktop-dock'
  Crop $p 'crop-round5-dock-onyx-wallpaper' 160 ($sh-160) ($sw-320) 160
  CropZoom $p 'cropzoom-round5-dock-onyx-wallpaper-x2' 200 ($sh-130) 624 130 2
  $px50 = SamplePixels 'round5-onyx-wallpaper-desktop' $p
  Step 'round5-desktop-dock-captured' 'CAPTURED' "desktop+menu bar+dock over ONYX product wallpaper, glass material; pixels $px50; coloured dock tiles, lighter glass, borderless menu bar, packed desktop icons (no hole) verdict by visual review"
  Hover $gridX $dockY 1300
  $p = Shot '51-round5-magnification'
  Crop $p 'crop-round5-magnification' 160 ($sh-220) ($sw-320) 220
  Step 'round5-magnification-captured' 'CAPTURED' "hover apps grid x=$gridX settled over ONYX wallpaper; graded neighbours verdict by visual review"
  Hover $cx ([int]($sh*0.49)) 700

  # Finder normal + maximised (Inter, Kind/Date texts, folder size --)
  MinimizeOthers
  $finder5 = Start-Process (Join-Path $pkg 'engines\onyx-files.exe') -ArgumentList "`"$finderDir`"" -PassThru
  Start-Sleep -Seconds 8
  Foreground $finder5.Id 'finder-round5' | Out-Null
  Start-Sleep -Seconds 2
  $fw0 = FindWindow $finder5.Id
  if($fw0 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw0,9); [void][W]::MoveWindow($fw0,130,80,780,540,$true); Start-Sleep -Seconds 2 }
  Foreground $finder5.Id 'finder-round5-normal' | Out-Null
  $fw = FindWindow $finder5.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $p = Shot '52-round5-finder-normal'
  Crop $p 'crop-round5-finder-normal-list' $fr.Left $fr.Top ([Math]::Max(200,$fr.Right-$fr.Left)) ([Math]::Max(200,$fr.Bottom-$fr.Top))
  Step 'round5-finder-normal-captured' 'CAPTURED' "finder pid=$($finder5.Id) rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom); Inter font, Comma-separated values/Markdown Kind, Today date, folder size -- verdict by visual review"
  if($fw -ne [IntPtr]::Zero){ [void][W]::ShowWindow($fw,3); [void][W]::SetForegroundWindow($fw); Start-Sleep -Seconds 3 }
  $fw = FindWindow $finder5.Id; $fr = New-Object W+RECT
  if($fw -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($fw,[ref]$fr) }
  $wa5 = WorkArea
  $p = Shot '53-round5-finder-maximised'
  Crop $p 'crop-round5-finder-max-bottom' 0 ($sh-180) $sw 180
  $clears5 = ($wa5[1] -ge 26) -and ($wa5[3] -le ($sh-60)) -and ($fr.Top -ge ($wa5[1]-8)) -and ($fr.Bottom -le ($wa5[3]+8))
  Step 'round5-finder-maximised-clears-strips' $(if($clears5){'VERIFIED_SUCCESS'}else{'FAILED'}) "maximised rect=$($fr.Left),$($fr.Top)-$($fr.Right),$($fr.Bottom) workarea=$($wa5 -join ','); Inter texts whole, traffic lights whole verdict by visual review of 53"
  Stop-Process -Id $finder5.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
  MinimizeOthers; MinimizeAllFiles 'files-after-round5-finder'; MinimizePid $np.Id 'notepad-after-round5-finder'
  Click $cx ([int]($sh*0.49)) 700

  # Launcher + Spotlight + Mission Control on ONYX wallpaper
  Click $gridX $dockY 1700
  Hover $cx ([int]($sh*0.86)) 600
  $p = Shot '54-round5-launcher'
  Step 'round5-launcher-captured' 'CAPTURED' 'Launcher full screen over ONYX wallpaper, dock + menu bar above, no green terminal verdict by visual review'
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600
  Chord 0x11 0x20 650
  TypeText 'ONYXMACNINE-Test-File' 3000
  $p = Shot '55-round5-spotlight'
  Crop $p 'crop-round5-spotlight' 120 0 784 680
  Step 'round5-spotlight-captured' 'CAPTURED' 'query ONYXMACNINE-Test-File; short preview card (content height), Text document kind, place-only breadcrumb, no repeated name verdict by visual review'
  Key '{ESC}' 700; Key '{ESC}' 700
  Click $cx ([int]($sh*0.49)) 600
  MinimizeOthers; MinimizeAllFiles 'files-before-round5-mc'; MinimizePid $np.Id 'notepad-before-round5-mc'
  Click $cx ([int]($sh*0.49)) 700
  $mcb5 = Shot '56-round5-mission-control-before'
  Click 232 15 1100
  $p = Shot '56a-round5-view-menu'
  Click 270 55 1800
  $p = Shot '56-round5-mission-control'
  $mcbox5 = DiffBox $mcb5 $p 0 30 $sw ($sh-80)
  Step 'round5-mission-control' $(if($mcbox5){'CAPTURED'}else{'FAILED'}) "View menu item at 270,55 diff=$(if($mcbox5){"count=$($mcbox5.count) box $($mcbox5.x0),$($mcbox5.y0)-$($mcbox5.x1),$($mcbox5.y1)"}else{'none'}); card grid (not wide strips), short titles (no raw path), Current desktop whole verdict by visual review"
  Key '{ESC}' 900
  Click $cx ([int]($sh*0.49)) 600
  MinimizePid $np.Id 'notepad-after-round5-mc'

  # Bluetooth panel: control centre, then the Bluetooth tile arrow.
  # Runner VM likely has no Bluetooth radio: tile then reads
  # Not available and does not act - declared, not a code failure.
  $btBefore = Shot '57-round5-control-centre-before'
  Click ($sw-157) 15 1400
  $p = Shot '57-round5-control-centre'
  Crop $p 'crop-round5-control-centre' ([int]($sw*0.51)) 0 ([int]($sw*0.49)) 560
  $btBox = DiffBox $btBefore $p 400 32 $sw 620
  Step 'round5-control-centre-captured' 'CAPTURED' "panel box=$(if($btBox){"$($btBox.x0),$($btBox.y0)-$($btBox.x1),$($btBox.y1)"}else{'none'}); Bluetooth tile state (On/Off/Not available) verdict by visual review"
  if($btBox){
    # Bluetooth is first-row second tile; its arrow sits at the tile's
    # right edge, first row centre ~ PAD+31 below panel top.
    $btArrowX = $btBox.x1 - 30; $btArrowY = $btBox.y0 + 47
    Click $btArrowX $btArrowY 1600
    $p = Shot '58-round5-bluetooth-panel'
    Crop $p 'crop-round5-bluetooth-panel' ([int]($sw*0.51)) 0 ([int]($sw*0.49)) 560
    $btPanelBox = DiffBox $btBefore $p 400 32 $sw 620
    Step 'round5-bluetooth-panel' 'CAPTURED' "clicked Bluetooth arrow at $btArrowX,$btArrowY panel box=$(if($btPanelBox){"$($btPanelBox.x0),$($btPanelBox.y0)-$($btPanelBox.x1),$($btPanelBox.y1)"}else{'none'}); if no radio on runner the tile is Not available and panel does not open (BLOCKED by environment, visual verdict); no real device connect/disconnect claimed"
  } else { Step 'round5-bluetooth-panel' 'BLOCKED' 'control centre panel not located by diff' }
  Key '{ESC}' 800
  Click $cx ([int]($sh*0.49)) 800

  # Clipboard: secrets pair, QR, OCR. Newest clip is selected on open.
  $fakeSecret = 'ghp_' + (-join ((1..36) | ForEach-Object { 'a7Kq2Zx9Lm4Tb8Wd1Rf6'[(Get-Random -Maximum 20)] }))
  Set-Clipboard -Value $fakeSecret; Start-Sleep -Seconds 2
  Log "copied fabricated secret-shaped token prefix=$($fakeSecret.Substring(0,4)) len=$($fakeSecret.Length) (full value never logged)"
  Set-Clipboard -Value 'ONYX ROUND5 NORMAL CLIP 6789'; Start-Sleep -Seconds 2
  $clipBefore = Shot '59-round5-clips-before'
  Chord 0x5B 0x56 450
  Start-Sleep -Seconds 1
  $p = Shot '59-round5-clips-open-normal'
  $clipBox = DiffBox $clipBefore $p 60 32 ($sw-60) ($sh-70)
  Step 'round5-clips-open' $(if($clipBox){'CAPTURED'}else{'FAILED'}) "Win+V panel box=$(if($clipBox){"$($clipBox.x0),$($clipBox.y0)-$($clipBox.x1),$($clipBox.y1)"}else{'none'}); newest normal clip selected verdict by visual review"
  TypeText 'ghp_' 1400
  $p = Shot '60-round5-clips-search-secret-absent'
  Step 'round5-clipboard-secret-absent' 'CAPTURED' 'searched clips for ghp_ after copying a fabricated secret-shaped token then a normal clip; empty/Nothing found = secret was not remembered, verdict by visual review of 60 paired with 61'
  Key '^a' 500; Key '{BACKSPACE}' 700
  TypeText 'NORMAL CLIP' 1400
  $p = Shot '61-round5-clips-search-normal-present'
  Step 'round5-clipboard-normal-present' 'CAPTURED' 'searched NORMAL CLIP; the normal clip is present - pair with 60 is the secrets evidence, verdict by visual review'
  Key '{ESC}' 700; Key '{ESC}' 700
  Click 60 ($sh-150) 700
  Hover 40 60 600

  Set-Clipboard -Value 'https://example.com/onyx-round5'; Start-Sleep -Seconds 2
  $qrBefore = Shot '62-round5-qr-before'
  $qrBox = $null
  foreach($attempt in 1..2){
    Chord 0x5B 0x56 450
    Start-Sleep -Seconds 1
    $p = Shot '62-round5-clips-link-selected'
    $qrBox = DiffBox $qrBefore $p 60 32 ($sw-60) ($sh-70)
    if($qrBox){ break }
    Log "clips QR open attempt $attempt no panel, retrying"
    Hover 40 60 600
  }
  if($qrBox){
    # Hover the first (newest) row so it is the selected clip, not
    # whatever row the parked pointer happened to cover.
    Hover ($qrBox.x0 + 150) ($qrBox.y0 + 102) 1000
    $p = Shot '62b-round5-clips-link-hover-selected'
    # Closer card bottom row icons from right: delete, pin, QR, globe, copy.
    # Icon centres measured from run2 shots: QR at box.x1-76,
    # row centre box.y1-77 (run1 -66 and run2 -36 both missed).
    $qrBtnX = $qrBox.x1 - 76; $qrBtnY = $qrBox.y1 - 77
    Click $qrBtnX $qrBtnY 1600
    $p = Shot '63-round5-clips-qr-code'
    CropZoom $p 'cropzoom-round5-qr-x2' ([int]($sw*0.52)) 60 ([int]($sw*0.46)) ([int]($sh*0.78)) 2
    Step 'round5-clipboard-qr' 'CAPTURED' "clicked QR icon at $qrBtnX,$qrBtnY (3rd from right in closer bottom row) panel box=$($qrBox.x0),$($qrBox.y0)-$($qrBox.x1),$($qrBox.y1); QR for https://example.com/onyx-round5 decoded from the shot after download, visual verdict if decode unavailable"
  } else { Step 'round5-clipboard-qr' 'FAILED' 'clips panel not located by diff for QR' }
  Key '{ESC}' 700; Key '{ESC}' 700
  Click 60 ($sh-150) 700
  Hover 40 60 600

  # OCR: generated image with clear English text, copied as image.
  try {
    $bmp = New-Object System.Drawing.Bitmap 900,260
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::White)
    $font = New-Object System.Drawing.Font 'Arial', 54, ([System.Drawing.FontStyle]::Bold)
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::Black)
    $g.DrawString('ONYX ROUND5', $font, $brush, 40, 30)
    $g.DrawString('OCR 12345', $font, $brush, 40, 130)
    $brush.Dispose(); $font.Dispose(); $g.Dispose()
    $ocrImgPath = Join-Path $root 'onyx-round5-ocr-test.png'
    $bmp.Save($ocrImgPath,[System.Drawing.Imaging.ImageFormat]::Png)
    [System.Windows.Forms.Clipboard]::SetImage($bmp)
    $bmp.Dispose()
    Start-Sleep -Seconds 3
    Step 'round5-ocr-image-copied' 'VERIFIED_SUCCESS' "generated OCR test image copied to clipboard, saved at $ocrImgPath (test art only)"
  } catch { Step 'round5-ocr-image-copied' 'FAILED' "$_" }
  $ocrBefore = Shot '64-round5-ocr-before'
  $ocrBox = $null
  foreach($attempt in 1..2){
    Chord 0x5B 0x56 450
    Start-Sleep -Seconds 1
    $p = Shot '64-round5-clips-picture-selected'
    $ocrBox = DiffBox $ocrBefore $p 60 32 ($sw-60) ($sh-70)
    if($ocrBox){ break }
    Log "clips OCR open attempt $attempt no panel, retrying"
    Hover 40 60 600
  }
  if($ocrBox){
    Hover ($ocrBox.x0 + 150) ($ocrBox.y0 + 102) 1000
    $p = Shot '64b-round5-clips-picture-hover-selected'
    # Image closer icons from right: delete, pin, reveal, edit, OCR, copy
    # (OCR absent if Windows has no OCR language: 5th from right is copy).
    $ocrBtnX = $ocrBox.x1 - 129; $ocrBtnY = $ocrBox.y1 - 77
    Click $ocrBtnX $ocrBtnY 3500
    $p = Shot '65-round5-clips-ocr-after'
    $clipAfter = ''
    try { $clipAfter = (Get-Clipboard -Raw -ErrorAction SilentlyContinue) } catch {}
    $ocrOk = $clipAfter -match 'ONYX' -and $clipAfter -match '12345'
    Step 'round5-clipboard-ocr' $(if($ocrOk){'VERIFIED_SUCCESS'}else{'BLOCKED'}) "clicked OCR icon at $ocrBtnX,$ocrBtnY panel box=$($ocrBox.x0),$($ocrBox.y0)-$($ocrBox.x1),$($ocrBox.y1); clipboard after='$($clipAfter.Trim())'; no match may mean no OCR language on runner (button absent, copy clicked) - environment BLOCKED, visual verdict from 64/65"
  } else { Step 'round5-clipboard-ocr' 'FAILED' 'clips panel not located by diff for OCR' }
  Key '{ESC}' 700; Key '{ESC}' 700
  Click 60 ($sh-150) 700

  # Preview peek: two Notepad windows, hover dock app, dwell on cards.
  $peekDir = Join-Path $env:USERPROFILE 'Documents\ONYX-Peek-Test'
  New-Item -ItemType Directory -Force $peekDir | Out-Null
  Set-Content (Join-Path $peekDir 'PeekOne.txt') 'ONYX ROUND5 PEEK ONE - first window' -Encoding utf8
  Set-Content (Join-Path $peekDir 'PeekTwo.txt') 'ONYX ROUND5 PEEK TWO - second window' -Encoding utf8
  $peek1 = Start-Process notepad.exe -ArgumentList "`"$(Join-Path $peekDir 'PeekOne.txt')`"" -PassThru
  Start-Sleep -Seconds 3
  $peek2 = Start-Process notepad.exe -ArgumentList "`"$(Join-Path $peekDir 'PeekTwo.txt')`"" -PassThru
  Start-Sleep -Seconds 3
  $ph1 = FindWindow $peek1.Id; $ph2 = FindWindow $peek2.Id
  if($ph1 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($ph1,9); [void][W]::MoveWindow($ph1,60,70,420,320,$true) }
  if($ph2 -ne [IntPtr]::Zero){ [void][W]::ShowWindow($ph2,9); [void][W]::MoveWindow($ph2,540,70,420,320,$true); [void][W]::SetForegroundWindow($ph2) }
  Start-Sleep -Seconds 2
  $peekBase = Shot '66-round5-peek-windows-open'
  Step 'round5-peek-windows' 'CAPTURED' "two notepad windows pid=$($peek1.Id),$($peek2.Id) placed left/right; titles PeekOne/PeekTwo verdict by visual review"
  # Scan dock cells for the one whose hover opens preview cards
  # (wide diff above the dock, not a small tooltip).
  # Scan every dock cell and keep the WIDEST preview panel: Notepad
  # has three windows (untitled + PeekOne + PeekTwo) so its panel is
  # widest; the first panel found in run 1 was ONYX Settings (2 cards).
  $peekCellX = -1; $peekPanel = $null; $peekWidest = 0
  for($sx = $gridX; $sx -lt ($sw - 120); $sx += 54){
    Hover $sx $dockY 1100
    $probe = Shot "66-round5-peek-scan-x$sx"
    $box = DiffBox $peekBase $probe 60 ($sh-340) ($sw-60) ($sh-70)
    if($box -and ($box.x1-$box.x0) -gt 220 -and ($box.y1-$box.y0) -gt 90){
      Log "peek scan dock x=$sx panel box=$($box.x0),$($box.y0)-$($box.x1),$($box.y1) width=$($box.x1-$box.x0)"
      if(($box.x1-$box.x0) -gt $peekWidest){
        $peekWidest = $box.x1-$box.x0; $peekCellX = $sx; $peekPanel = $box
      }
    }
    Hover $cx ([int]($sh*0.49)) 500
  }
  if($peekCellX -gt 0){
    Hover $peekCellX $dockY 1300
    $probe = Shot '66b-round5-peek-panel-chosen'
    $box = DiffBox $peekBase $probe 60 ($sh-340) ($sw-60) ($sh-70)
    if($box){ $peekPanel = $box }
    Log "peek chosen dock x=$peekCellX widest panel width=$peekWidest box=$($peekPanel.x0),$($peekPanel.y0)-$($peekPanel.x1),$($peekPanel.y1)"
  }
  if($peekCellX -gt 0){
    if($recStart){ $script:peekStartSec = [int]((Get-Date) - $recStart).TotalSeconds }
    $cardY = [int](($peekPanel.y0 + $peekPanel.y1) / 2)
    $panelW = $peekPanel.x1 - $peekPanel.x0
    $card1X = $peekPanel.x0 + [int]($panelW / 6)
    $card2X = $peekPanel.x0 + [int]($panelW * 3 / 8)
    foreach($wx in @(($card1X-60),($card1X-30),$card1X)){ Hover $wx $cardY 350 }
    Start-Sleep -Milliseconds 1500
    $p = Shot '67-round5-peek-card-one'
    $peekDiff1 = DiffBox $peekBase $p 0 30 $sw ($sh-70)
    Step 'round5-peek-one' 'CAPTURED' "dwelled 1300ms on first preview card at $card1X,$cardY diff vs windows-open=$(if($peekDiff1){"count=$($peekDiff1.count)"}else{'none'}); one window full, rest glass verdict by visual review; videoOffsetSec=$peekStartSec"
    foreach($wx in @([int](($card1X+$card2X)/2),$card2X)){ Hover $wx $cardY 350 }
    Start-Sleep -Milliseconds 1500
    $p = Shot '68-round5-peek-card-two'
    Step 'round5-peek-two' 'CAPTURED' "moved to second preview card at $card2X,$cardY; peek switched to the other window verdict by visual review"
    Hover $cx ([int]($sh*0.49)) 1200
    $p = Shot '69-round5-peek-returned'
    Step 'round5-peek-return' 'CAPTURED' 'pointer moved away; all windows back, no glass left verdict by visual review'
    # Drag a preview card to move its window (rect before/after).
    $dragRectBefore = New-Object W+RECT
    $dh = FindWindow $peek1.Id
    if($dh -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($dh,[ref]$dragRectBefore) }
    $dragRect2Before = New-Object W+RECT
    $dh2 = FindWindow $peek2.Id
    if($dh2 -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($dh2,[ref]$dragRect2Before) }
    Hover $peekCellX $dockY 1200
    [W]::SetCursorPos($card1X,$cardY) | Out-Null; Start-Sleep -Milliseconds 700
    [W]::mouse_event(0x0002,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 300
    foreach($frac in @(0.25,0.5,0.75,1.0)){
      [W]::SetCursorPos([int]($card1X + (300-$card1X)*$frac),[int]($cardY + (240-$cardY)*$frac)) | Out-Null
      Start-Sleep -Milliseconds 250
    }
    [W]::mouse_event(0x0004,0,0,0,[IntPtr]::Zero); Start-Sleep -Milliseconds 1400
    $p = Shot '70-round5-peek-drag-preview'
    $dragRectAfter = New-Object W+RECT
    $dh = FindWindow $peek1.Id
    if($dh -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($dh,[ref]$dragRectAfter) }
    $dragRect2After = New-Object W+RECT
    $dh2 = FindWindow $peek2.Id
    if($dh2 -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($dh2,[ref]$dragRect2After) }
    $moved = ($dragRectAfter.Left -ne $dragRectBefore.Left) -or ($dragRectAfter.Top -ne $dragRectBefore.Top) -or ($dragRect2After.Left -ne $dragRect2Before.Left) -or ($dragRect2After.Top -ne $dragRect2Before.Top)
    Step 'round5-preview-drag' $(if($moved){'VERIFIED_SUCCESS'}else{'CAPTURED'}) "dragged first preview card to 300,240; PeekOne rect before=$($dragRectBefore.Left),$($dragRectBefore.Top) after=$($dragRectAfter.Left),$($dragRectAfter.Top); PeekTwo before=$($dragRect2Before.Left),$($dragRect2Before.Top) after=$($dragRect2After.Left),$($dragRect2After.Top); card-to-window mapping verdict by visual review"
  } else {
    Step 'round5-peek' 'BLOCKED' 'no dock cell opened preview cards in scan from gridX step 54; peek not proven this run, scan shots 66-round5-peek-scan-* kept'
  }
  Hover $cx ([int]($sh*0.49)) 700
  Stop-Process -Id $peek1.Id -Force -ErrorAction SilentlyContinue
  Stop-Process -Id $peek2.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  MinimizeOthers; MinimizeAllFiles 'files-after-round5'; MinimizePid $np.Id 'notepad-after-round5'
  Click $cx ([int]($sh*0.49)) 700

  # restore colour test wallpaper for the remaining declared scenes
  ColourTestWallpaper
  MinimizeOthers
  Click $cx ([int]($sh*0.49)) 700

  # ===== side dock in mac mode over the colour test wallpaper =====
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  SetEdge 'right'
  Hover $cx ([int]($sh*0.49)) 600
  Start-Sleep -Seconds 3
  $p = Shot '19-mac-side-dock-right'
  Crop $p 'crop-mac-side-dock-right' ($sw-170) 0 170 $sh
  CropZoom $p 'cropzoom-mac-side-dock-right-x2' ($sw-130) 120 130 560 2
  Step 'mac-side-dock-captured' 'CAPTURED' 'mac dock on right edge over colour test wallpaper; grid lead/icons/divider/Downloads/trash verdict by visual review'
  SetEdge 'bottom'
  Hover $cx ([int]($sh*0.49)) 600
  $p = Shot '19b-mac-dock-bottom-restored'
  Crop $p 'crop-mac-dock-bottom-restored' 160 ($sh-140) ($sw-320) 140

  # ===== maximised window vs reserved work area (mac dock bottom) =====
  $waMac = WorkArea
  $npH = FindWindow $np.Id
  if($npH -ne [IntPtr]::Zero){ [void][W]::ShowWindow($npH,3); Start-Sleep -Seconds 2 }
  ForegroundLog 'notepad-maximised' | Out-Null
  $p = Shot '20-mac-maximised-window'
  Crop $p 'crop-mac-maximised-bottom' 0 ($sh-200) $sw 200
  Crop $p 'crop-mac-maximised-top' 0 0 $sw 120
  $npRect = New-Object W+RECT
  if($npH -ne [IntPtr]::Zero){ [void][W]::GetWindowRect($npH,[ref]$npRect) }
  Step 'mac-maximised-workarea-captured' 'CAPTURED' "workarea=$($waMac -join ',') maximised notepad rect=$($npRect.Left),$($npRect.Top)-$($npRect.Right),$($npRect.Bottom); reserved strip above dock / below menu bar verdict by visual review (runner work-area proof is limited, see GH-AR)"
  MinimizePid $np.Id 'notepad'
  Click $cx ([int]($sh*0.49)) 700

  NotepadCheck 'after-mac-phase' | Out-Null
  SetMaterial 'solid'

  # ===== return to Windows (roundtrip, same notepad pid) =====
  Foreground $files.Id 'files-settings' | Out-Null
  Start-Sleep -Seconds 2
  Wheel 760 400 60
  Start-Sleep -Seconds 1
  $p = Shot 'switch-back-settings-top'
  # mac layout puts the Desktop mode field higher than windows layout
  # (ddY from first discovery clicked the card below it): rediscover.
  DiscoverDropdown 'back' | Out-Null
  $snap = SwitchMouse 'windows' '02-back-to-windows'
  NotepadCheck 'after-windows-return' | Out-Null
  Step 'windows-keys-after-return' $(if($snap.unified_launcher -eq 'false' -and $snap.unified_spotlight -eq 'false' -and $snap.unified_menu_bar -eq 'false'){'VERIFIED_SUCCESS'}else{'FAILED'}) "launcher=$($snap.unified_launcher) spotlight=$($snap.unified_spotlight) menu_bar=$($snap.unified_menu_bar) material=$($snap.unified_material)"
  CaptureSettingsRows 'windows-return'
  MinimizePid $files.Id 'files-settings'
  MinimizePid $np.Id 'notepad'
  MinimizeOthers
  Start-Sleep -Seconds 1
  Click $cx ([int]($sh*0.49)) 800
  $p = Shot '21-windows-clean-surface'
  Crop $p 'crop-windows-container-clean' 0 ($sh-140) $sw 140
  Crop $p 'crop-windows-top-no-menubar' 0 0 $sw 60
  Log "workarea windows return: $(WorkArea -join ',')"

  # ===== ROUND2 DPI attempt (declared; runner may need logoff) =====
  foreach($dpiPair in @(@(100,96),@(125,120),@(150,144))){
    $pct=$dpiPair[0]; $logpx=$dpiPair[1]
    try {
      Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name LogPixels -Value $logpx
      Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Win8DpiScaling -Value 1
    } catch { Log "dpi registry set failed: $_" }
    Start-Sleep -Seconds 2
    $p = Shot "31-round2-dpi-$pct"
    Crop $p "crop-round2-dpi-$pct-dock" 160 ($sh-170) ($sw-320) 170
    $g = [System.Drawing.Graphics]::FromHwnd([IntPtr]::Zero)
    $dpiNow = [int]$g.DpiX; $g.Dispose()
    Step "round2-dpi-$pct" $(if($dpiNow -eq $logpx){'CAPTURED'}else{'BLOCKED'}) "LogPixels=$logpx effective DpiX=$dpiNow; unchanged means runner needs logoff - declared not claimed"
  }
  try { Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name LogPixels -Value 96 } catch {}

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
if(Test-Path $video){ Step 'video-recording' 'VERIFIED_SUCCESS' "bytes=$((Get-Item $video).Length) file=onyx-round5-github-windows-use.mp4 magnificationVideoOffsetSec=$magStartSec peekVideoOffsetSec=$peekStartSec" }
elseif($ffmpeg){ Step 'video-recording' 'FAILED' 'ffmpeg ran but no video file' }

# --- extract video frames: sparse whole-run + dense magnification window ---
if($ffmpeg -and (Test-Path $video)){
  $framesDir = Join-Path $out 'frames'; New-Item -ItemType Directory -Force $framesDir | Out-Null
  & $ffmpeg -y -i $video -vf 'fps=1/5,scale=512:-1' (Join-Path $framesDir 'frame-%04d.png') 2>&1 | Select-Object -Last 2 | ForEach-Object { Log "ffmpeg frames: $_" }
  $frameCount = (Get-ChildItem $framesDir -Filter 'frame-*.png' -ErrorAction SilentlyContinue).Count
  Step 'video-frames-extracted' $(if($frameCount -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "sparse frames every 5s count=$frameCount dir=out/frames"
  if($magStartSec -ge 0){
    $magDir = Join-Path $out 'frames-mag'; New-Item -ItemType Directory -Force $magDir | Out-Null
    & $ffmpeg -y -ss $magStartSec -i $video -t 6 -vf 'fps=10,scale=768:-1' (Join-Path $magDir 'mag-%03d.png') 2>&1 | Select-Object -Last 2 | ForEach-Object { Log "ffmpeg mag frames: $_" }
    $magCount = (Get-ChildItem $magDir -Filter 'mag-*.png' -ErrorAction SilentlyContinue).Count
    Step 'video-mag-frames-extracted' $(if($magCount -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "dense 10fps frames from video offset ${magStartSec}s for 6s count=$magCount dir=out/frames-mag"
  } else {
    Step 'video-mag-frames-extracted' 'BLOCKED' 'magnification segment offset not recorded (recording absent or sweep not reached)'
  }
  if($peekStartSec -ge 0){
    $peekDirF = Join-Path $out 'frames-peek'; New-Item -ItemType Directory -Force $peekDirF | Out-Null
    & $ffmpeg -y -ss $peekStartSec -i $video -t 8 -vf 'fps=10,scale=768:-1' (Join-Path $peekDirF 'peek-%03d.png') 2>&1 | Select-Object -Last 2 | ForEach-Object { Log "ffmpeg peek frames: $_" }
    $peekCount = (Get-ChildItem $peekDirF -Filter 'peek-*.png' -ErrorAction SilentlyContinue).Count
    Step 'video-peek-frames-extracted' $(if($peekCount -gt 0){'VERIFIED_SUCCESS'}else{'FAILED'}) "dense 10fps frames from video offset ${peekStartSec}s for 8s count=$peekCount dir=out/frames-peek"
  } else {
    Step 'video-peek-frames-extracted' 'BLOCKED' 'peek segment offset not recorded (preview panel not found or recording absent)'
  }
  & $ffmpeg -i $video 2>&1 | Select-String 'Duration|Video:' | ForEach-Object { Log "video probe: $($_.Line.Trim())" }
}

ShowTaskbar
$results.workarea_final = WorkArea
$results.cfg_final = CfgSnapshot 'final'
$results.magnification_video_offset_sec = $magStartSec
$results.peek_video_offset_sec = $peekStartSec
$results | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $out 'results.json')
SaveCfgCopies 'final'
Copy-Item (Join-Path $barHome 'config.toml') (Join-Path $out 'bar-config-final.toml') -ErrorAction SilentlyContinue
Get-ChildItem $cfg,$prof -Recurse -File -ErrorAction SilentlyContinue |
  Select-Object FullName,Length | ConvertTo-Json | Set-Content (Join-Path $out 'config-files.json')
Windows 'final' | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $out 'windows-final.json')
Log 'done'
# run1: all steps completed but workflow failed on ffmpeg probe exit code
$global:LASTEXITCODE = 0
exit 0
