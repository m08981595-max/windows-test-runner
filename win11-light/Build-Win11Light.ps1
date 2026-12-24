<#
.SYNOPSIS
  Build-Win11Light.ps1 — تخفيف محافظ لصورة Windows 11 الرسمية بـ DISM الحقيقي.
  يعمل على Windows (GitHub Windows runner خاص أو جهاز عبد الله).
  لا يحذف مكونات نظام ولا WinSxS ولا Update/Defender/Store/WinRE.
  يزيل Provisioned Appx المحددة فقط + سياسات تعطيل (Widgets/Copilot/Ads/Telemetry).
  الناتج install.esd بضغط recovery لتقليل حجم التنزيل من غير حذف مكونات؛
  النظام بعد التثبيت مطابق، والتحديثات لا تتأثر بصيغة ضغط وسائط التثبيت.
  لا تجاوز تفعيل، لا مفاتيح، ISO رسمي من Microsoft فقط، استعمال شخصي.
.EXAMPLE
  .\Build-Win11Light.ps1 -IsoPath D:\Win11.iso -OutIso D:\Win11Pro-Light.iso -WorkDir D:\work
#>
param(
  [Parameter(Mandatory=$true)][string]$IsoPath,
  [int]$EditionIndex = 0,
  [string]$OutIso = ".\Win11Pro-Light.iso",
  [string]$WorkDir = ".\work"
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

function Invoke-Native([string]$Exe, [string[]]$ArgList) {
  & $Exe @ArgList
  if ($LASTEXITCODE -ne 0) { throw "$Exe $($ArgList -join ' ') failed with exit code $LASTEXITCODE" }
}
function Invoke-Dism([string[]]$ArgList) { Invoke-Native 'dism.exe' $ArgList }

if (-not (Test-Path $IsoPath)) { throw "ISO not found: $IsoPath" }
$IsoPath = (Resolve-Path $IsoPath).Path
$isoSizeGB = [math]::Round((Get-Item $IsoPath).Length / 1GB, 2)
Write-Host "Source ISO: $IsoPath ($isoSizeGB GB)"
Write-Host "Source SHA256: $((Get-FileHash $IsoPath -Algorithm SHA256).Hash)"

New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
$WorkDir = (Resolve-Path $WorkDir).Path
$drive = Get-PSDrive -Name $WorkDir.Substring(0,1)
$freeGB = [math]::Round($drive.Free / 1GB, 1)
$needGB = [math]::Ceiling($isoSizeGB * 3.5)
Write-Host "Free disk on $($drive.Name): $freeGB GB (need >= $needGB GB)"
if ($freeGB -lt $needGB) { throw "Not enough free disk. Aborting before touching anything." }

$media = "$WorkDir\media"; $mount = "$WorkDir\mount"
New-Item -ItemType Directory -Force -Path $media,$mount | Out-Null

# --- فك ISO ---
$mounted = Mount-DiskImage -ImagePath $IsoPath -PassThru
try {
  $letter = ($mounted | Get-Volume).DriveLetter
  if (-not $letter) { throw "Mounted ISO has no drive letter." }
  # robocopy: exit codes 0-7 = success
  & robocopy.exe "$letter`:\" $media /E /NFL /NDL /NJH /NJS /NP | Out-Null
  if ($LASTEXITCODE -gt 7) { throw "robocopy failed with exit code $LASTEXITCODE" }
} finally {
  Dismount-DiskImage -ImagePath $IsoPath | Out-Null
}
Get-ChildItem $media -Recurse -File | ForEach-Object { $_.IsReadOnly = $false }

# --- كشف Windows 11 Pro تلقائيًا ورفض أي إصدار آخر ---
$srcImage = if (Test-Path "$media\sources\install.wim") { "$media\sources\install.wim" }
            elseif (Test-Path "$media\sources\install.esd") { "$media\sources\install.esd" }
            else { throw "No install.wim/install.esd in ISO media." }
$wimInfo = & dism.exe /Get-WimInfo /WimFile:$srcImage
if ($LASTEXITCODE -ne 0) { throw "dism /Get-WimInfo failed ($LASTEXITCODE)" }
Write-Host ($wimInfo -join "`n")
if ($EditionIndex -eq 0) {
  $currentIndex = 0; $foundPro = 0
  foreach ($line in $wimInfo) {
    if ($line -match '^Index\s*:\s*(\d+)') { $currentIndex = [int]$Matches[1] }
    if ($line -match '^Name\s*:\s*Windows 11 Pro\s*$') { $foundPro = $currentIndex }
  }
  if ($foundPro -eq 0) { throw "Windows 11 Pro edition not found in this ISO. Aborting (Pro is required)." }
  $EditionIndex = $foundPro
  Write-Host "Detected Windows 11 Pro at Index $EditionIndex"
}

# تصدير Pro وحدها إلى WIM عمل (سواء كان المصدر WIM أو ESD) — أبسط وأأمن من حذف الفهارس
$workWim = "$WorkDir\install-work.wim"
Invoke-Dism @('/Export-Image', "/SourceImageFile:$srcImage", "/SourceIndex:$EditionIndex",
              "/DestinationImageFile:$workWim", '/Compress:max', '/CheckIntegrity')
Invoke-Dism @('/Get-WimInfo', "/WimFile:$workWim")

# --- تركيب الصورة وتعديلها ---
Invoke-Dism @('/Mount-Wim', "/WimFile:$workWim", '/Index:1', "/MountDir:$mount")
$committed = $false
try {
  $remove = @(
    'Clipchamp.Clipchamp','Microsoft.BingNews','Microsoft.BingWeather',
    'Microsoft.GamingApp','Microsoft.XboxGamingOverlay','Microsoft.XboxGameOverlay',
    'Microsoft.XboxSpeechToTextOverlay','Microsoft.Xbox.TCUI',
    'Microsoft.MicrosoftSolitaireCollection','Microsoft.GetHelp','Microsoft.Getstarted',
    'Microsoft.WindowsFeedbackHub','Microsoft.People','Microsoft.WindowsMaps',
    'Microsoft.YourPhone','MicrosoftTeams','MSTeams','Microsoft.OutlookForWindows',
    'Microsoft.Copilot','Microsoft.549981C3F5F10','Microsoft.QuickAssist',
    'Microsoft.MixedReality.Portal','Microsoft.ZuneMusic','Microsoft.ZuneVideo',
    'Microsoft.Todos','Microsoft.PowerAutomateDesktop','MicrosoftCorporationII.QuickAssist'
  )
  # لا تُزال أبدًا: WindowsStore, DesktopAppInstaller, StorePurchaseApp, SecHealthUI,
  # VCLibs, NET.Native, UI.Xaml, ShellExperienceHost, StartMenuExperienceHost, XboxIdentityProvider
  $provOut = & dism.exe /Image:$mount /Get-ProvisionedAppxPackages
  if ($LASTEXITCODE -ne 0) { throw "dism /Get-ProvisionedAppxPackages failed ($LASTEXITCODE)" }
  $prov = $provOut | Select-String '^PackageName : (.+)$' |
          ForEach-Object { $_.Matches[0].Groups[1].Value.Trim() }
  Write-Host "Provisioned packages before: $($prov.Count)"
  $removed = 0
  foreach ($pkg in $prov) {
    $short = ($pkg -split '_')[0]
    if ($remove -contains $short) {
      Write-Host "Removing provisioned: $pkg"
      Invoke-Dism @("/Image:$mount", '/Remove-ProvisionedAppxPackage', "/PackageName:$pkg")
      $removed++
    }
  }
  Write-Host "Removed provisioned packages: $removed"

  # تحقق: الحزم الأساسية باقية
  $provAfter = (& dism.exe /Image:$mount /Get-ProvisionedAppxPackages) -join "`n"
  foreach ($keep in 'Microsoft.WindowsStore','Microsoft.DesktopAppInstaller','Microsoft.SecHealthUI') {
    if ($provAfter -notmatch [regex]::Escape($keep)) { throw "Required package missing after debloat: $keep" }
    Write-Host "Kept (verified): $keep"
  }

  # --- سياسات تعطيل في الريجستري أوفلاين (SOFTWARE hive) ---
  Invoke-Native 'reg.exe' @('load','HKLM\OFFSOFT',"$mount\Windows\System32\config\SOFTWARE")
  try {
    $pol = 'HKLM\OFFSOFT\Policies\Microsoft'
    $regs = @(
      @("$pol\Dsh",'AllowNewsAndInterests',0),
      @("$pol\Windows\WindowsCopilot",'TurnOffWindowsCopilot',1),
      @("$pol\Windows\WindowsAI",'DisableAIDataAnalysis',1),
      @("$pol\Windows\CloudContent",'DisableWindowsConsumerFeatures',1),
      @("$pol\Windows\DataCollection",'AllowTelemetry',1),
      @("$pol\Edge",'StartupBoostEnabled',0),
      @("$pol\Edge",'BackgroundModeEnabled',0),
      @("$pol\Windows\Explorer",'DisableSearchBoxSuggestions',1)
    )
    foreach ($id in 338387,338388,338389,338393,353694,353696) {
      $regs += ,@('HKLM\OFFSOFT\Microsoft\Windows\CurrentVersion\ContentDeliveryManager',"SubscribedContent-$id`Enabled",0)
    }
    foreach ($r in $regs) {
      Invoke-Native 'reg.exe' @('add',$r[0],'/v',$r[1],'/t','REG_DWORD','/d',"$($r[2])",'/f')
    }
  } finally {
    [gc]::Collect(); Start-Sleep -Seconds 2
    Invoke-Native 'reg.exe' @('unload','HKLM\OFFSOFT')
  }

  # تنظيف مكونات آمن (لا ResetBase: يمنع إلغاء التحديثات لاحقًا)
  Invoke-Dism @("/Image:$mount", '/Cleanup-Image', '/StartComponentCleanup')
  $committed = $true
}
finally {
  if ($committed) {
    Invoke-Dism @('/Unmount-Wim', "/MountDir:$mount", '/Commit')
  } else {
    Write-Host "Build failed inside mount; discarding changes."
    & dism.exe /Unmount-Wim /MountDir:$mount /Discard | Out-Null
  }
}

# --- تصدير ESD بضغط recovery: أصغر حجم تنزيل من غير حذف مكونات ---
Remove-Item "$media\sources\install.wim","$media\sources\install.esd" -Force -ErrorAction SilentlyContinue
Invoke-Dism @('/Export-Image', "/SourceImageFile:$workWim", '/SourceIndex:1',
              "/DestinationImageFile:$media\sources\install.esd", '/Compress:recovery', '/CheckIntegrity')
Invoke-Dism @('/Get-WimInfo', "/WimFile:$media\sources\install.esd")
Write-Host "install.esd size: $([math]::Round((Get-Item "$media\sources\install.esd").Length/1GB,2)) GB"

Copy-Item "$PSScriptRoot\autounattend.xml" "$media\autounattend.xml" -Force

# --- بناء ISO قابل للإقلاع UEFI+BIOS ---
$oscdimg = Get-Command oscdimg.exe -ErrorAction SilentlyContinue
if (-not $oscdimg) { throw "oscdimg.exe not found. Install Windows ADK Deployment Tools." }
$bootData = "-bootdata:2#p0,e,b$media\boot\etfsboot.com#pEF,e,b$media\efi\microsoft\boot\efisys.bin"
& oscdimg.exe -m -o -u2 -udfver102 $bootData $media $OutIso
if ($LASTEXITCODE -ne 0) { throw "oscdimg failed with exit code $LASTEXITCODE" }
$outItem = Get-Item $OutIso
Write-Host "Built: $OutIso ($($outItem.Length) bytes = $([math]::Round($outItem.Length/1GB,2)) GB)"
Write-Host "Output SHA256: $((Get-FileHash $OutIso -Algorithm SHA256).Hash)"
Write-Host "NEXT: VM test + Windows Update proof (see PROOF-PLAN-AR.md). Do NOT install on the real PC before that."
