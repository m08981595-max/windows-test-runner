# ONYX RUST — تثبيت لكل مستخدم زي تجربة Brave (SPEC بنود 24-26)
# لا يُشغَّل إلا بثنائي ONYX RUST حقيقي مفحوص (ملف PE فعلي).
# بلا صلاحيات مدير، دون لمس Brave، ودون نشر.
# الاستعمال: powershell -ExecutionPolicy Bypass -File install-onyx-rust.ps1 -ExePath .\onyx-rust.exe -Version 0.1.0.0 [-WhatIf]
# ملحوظة: -WhatIf يتحقق من المدخلات ويعرض الخطة ولا يكتب شيئًا.
[CmdletBinding(SupportsShouldProcess = $true)]
param(
  [Parameter(Mandatory = $true)][string]$ExePath,
  [Parameter(Mandatory = $true)][string]$Version,
  [string]$IconPath = (Join-Path $PSScriptRoot 'onyx-rust-icon.ico')
)
$ErrorActionPreference = 'Stop'

# التحقق أولًا حتى يفشل -WhatIf بنفس صراحة التشغيل الفعلي.
if ($Version -notmatch '^\d+\.\d+\.\d+(\.\d+)?$') {
  throw "إصدار غير صالح (ثلاثة أو أربعة أجزاء رقمية فقط): $Version"
}
if (-not (Test-Path -LiteralPath $ExePath -PathType Leaf)) {
  throw "onyx-rust.exe غير موجود: $ExePath"
}
$exeItem = Get-Item -LiteralPath $ExePath
$stream = [System.IO.File]::OpenRead($exeItem.FullName)
try { $b0 = $stream.ReadByte(); $b1 = $stream.ReadByte() } finally { $stream.Dispose() }
if ($exeItem.Length -lt 2 -or $b0 -ne 0x4D -or $b1 -ne 0x5A) {
  throw "الملف الممرَّر ليس ثنائي ويندوز حقيقيًا (لا ترويسة MZ): $ExePath"
}
if (-not (Test-Path -LiteralPath $IconPath -PathType Leaf)) {
  throw "الأيقونة المعتمدة غير موجودة: $IconPath"
}
$uninstallScript = Join-Path $PSScriptRoot 'uninstall-onyx-rust.ps1'
if (-not (Test-Path -LiteralPath $uninstallScript -PathType Leaf)) {
  throw "سكربت إلغاء التثبيت غير موجود بجانب المثبت: $uninstallScript"
}
if (-not $env:LOCALAPPDATA -or -not $env:APPDATA) {
  throw 'LOCALAPPDATA/APPDATA غير معرّفة؛ هذا السكربت لويندوز فقط.'
}
$desktop = [Environment]::GetFolderPath('Desktop')
if (-not $desktop) { throw 'مجلد سطح المكتب غير معروف على هذا الجهاز.' }

$root = Join-Path $env:LOCALAPPDATA 'ONYXRust'
$appDir = Join-Path $root "Application\$Version"
$exeDest = Join-Path $appDir 'onyx-rust.exe'
$iconDest = Join-Path $appDir 'onyx-rust-icon.ico'
if ($PSCmdlet.ShouldProcess($appDir, 'Install ONYX RUST (per-user, like Brave)')) {
  New-Item -ItemType Directory -Force -Path $appDir | Out-Null
  Copy-Item -LiteralPath $ExePath -Destination $exeDest -Force
  Copy-Item -LiteralPath $IconPath -Destination $iconDest -Force
  # UninstallString يشير لهذا الملف، فيجب نسخه فعلًا داخل مجلد الإصدار.
  Copy-Item -LiteralPath $uninstallScript -Destination (Join-Path $appDir 'uninstall-onyx-rust.ps1') -Force
  $shell = New-Object -ComObject WScript.Shell
  foreach ($linkPath in @(
      (Join-Path $desktop 'ONYX RUST.lnk'),
      (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\ONYX RUST.lnk'))) {
    $linkDir = Split-Path -Parent $linkPath
    if (-not (Test-Path -LiteralPath $linkDir)) {
      New-Item -ItemType Directory -Force -Path $linkDir | Out-Null
    }
    $lnk = $shell.CreateShortcut($linkPath)
    $lnk.TargetPath = $exeDest
    $lnk.WorkingDirectory = $appDir
    $lnk.IconLocation = "$iconDest,0"
    $lnk.Description = 'ONYX RUST'
    $lnk.Save()
  }
  $unKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ONYXRust'
  New-Item -Path $unKey -Force | Out-Null
  Set-ItemProperty $unKey DisplayName 'ONYX RUST'
  Set-ItemProperty $unKey DisplayVersion $Version
  Set-ItemProperty $unKey Publisher 'ONYX RUST'
  Set-ItemProperty $unKey InstallLocation $root
  Set-ItemProperty $unKey DisplayIcon $iconDest
  Set-ItemProperty $unKey UninstallString "powershell -ExecutionPolicy Bypass -File `"$appDir\uninstall-onyx-rust.ps1`""
  Set-ItemProperty $unKey NoModify 1 -Type DWord
  Set-ItemProperty $unKey NoRepair 1 -Type DWord
  Write-Host "ONYX RUST $Version installed to $appDir"
} else {
  Write-Host "WhatIf: المدخلات صالحة. كان سيُثبَّت ONYX RUST $Version في $appDir مع اختصارين ومدخل إلغاء تثبيت. لم يُكتب شيء."
}
