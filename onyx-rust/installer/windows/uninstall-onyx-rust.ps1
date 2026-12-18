# ONYX RUST — إلغاء تثبيت لكل مستخدم (يزيل ONYX RUST فقط، لا يلمس Brave)
# افتراضيًا يحفظ بيانات المستخدم: يزيل مجلد Application والاختصارات
# ومدخل التسجيل فقط، ويبقي باقي %LOCALAPPDATA%\ONYXRust.
# حذف البيانات صراحة فقط: -DeleteUserData
# الاستعمال: powershell -ExecutionPolicy Bypass -File uninstall-onyx-rust.ps1 [-DeleteUserData] [-WhatIf]
[CmdletBinding(SupportsShouldProcess = $true)]
param(
  [switch]$DeleteUserData
)
$ErrorActionPreference = 'Stop'
if (-not $env:LOCALAPPDATA -or -not $env:APPDATA) {
  throw 'LOCALAPPDATA/APPDATA غير معرّفة؛ هذا السكربت لويندوز فقط.'
}
$root = Join-Path $env:LOCALAPPDATA 'ONYXRust'
$appRoot = Join-Path $root 'Application'
# حارس قبل أي حذف متكرر: المسار يجب أن يكون جذرنا بالضبط.
$rootFull = [System.IO.Path]::GetFullPath($root)
$localFull = [System.IO.Path]::GetFullPath($env:LOCALAPPDATA)
if ((Split-Path -Parent $rootFull) -ne $localFull -or
    (Split-Path -Leaf $rootFull) -ne 'ONYXRust') {
  throw "مسار غير متوقع، أوقف الحذف: $rootFull"
}
$desktop = [Environment]::GetFolderPath('Desktop')
$linkPaths = @()
if ($desktop) { $linkPaths += (Join-Path $desktop 'ONYX RUST.lnk') }
$linkPaths += (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\ONYX RUST.lnk')
foreach ($linkPath in $linkPaths) {
  if ((Test-Path -LiteralPath $linkPath) -and $PSCmdlet.ShouldProcess($linkPath, 'Remove shortcut')) {
    Remove-Item -LiteralPath $linkPath -Force
  }
}
$unKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ONYXRust'
if ((Test-Path $unKey) -and $PSCmdlet.ShouldProcess($unKey, 'Remove uninstall entry')) {
  Remove-Item $unKey -Recurse -Force
}
if ($DeleteUserData) {
  if ((Test-Path -LiteralPath $root) -and $PSCmdlet.ShouldProcess($root, 'Remove ONYX RUST including user data')) {
    Remove-Item -LiteralPath $root -Recurse -Force
  }
} else {
  if ((Test-Path -LiteralPath $appRoot) -and $PSCmdlet.ShouldProcess($appRoot, 'Remove ONYX RUST application files (user data preserved)')) {
    Remove-Item -LiteralPath $appRoot -Recurse -Force
  }
}
if ($WhatIfPreference) {
  Write-Host 'WhatIf: لم يُحذف شيء.'
} elseif ($DeleteUserData) {
  Write-Host 'ONYX RUST uninstalled, user data deleted.'
} else {
  Write-Host 'ONYX RUST uninstalled, user data preserved.'
}
