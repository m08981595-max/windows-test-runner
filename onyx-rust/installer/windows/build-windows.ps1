# ONYX RUST - Windows installer package build (CI / Windows gate).
#
# Builds the installer binary (setup.exe, currently plan-only dry-run:
# --execute is refused in src/main.rs) with cargo and packages it with a
# REAL, caller-supplied browser binary (onyx-rust.exe), the approved
# icon, and the install/uninstall scripts into a staging folder + zip
# with a SHA-256 payload-manifest.json.
#
# Hard refusals (explicit failure, nothing produced):
#   - no onyx-rust.exe in -BrowserBuildDir, empty file, or not a PE
#     image (missing MZ header): no real browser binary, no package.
#   - version is not four numeric components.
#   - approved icon missing or its SHA-256 differs from the pinned hash.
#
# -WhatIf validates every input and prints the plan without building
# or writing anything, so CI can check the script safely.
#
# This script never installs anything, never touches Brave, never
# publishes, and does not sign: the package is a test artifact until
# the browser is complete/proven/reviewed and delivery is approved
# (SPEC-AR.md clauses 24-26). Version-resource/icon embedding into
# setup.exe (version.rc.template / onyx-rust-setup.manifest) is not
# wired yet; the icon ships beside the binaries.
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [Parameter(Mandatory = $true)][string]$BrowserBuildDir,
    [Parameter(Mandatory = $true)][string]$Version,
    [ValidateSet('stable', 'beta', 'dev', 'nightly')]
    [string]$Channel = 'stable',
    [string]$OutputDir = (Join-Path $PSScriptRoot 'out'),
    [switch]$Force
)
$ErrorActionPreference = 'Stop'

function Assert-PeFile([string]$Path, [string]$What) {
    $item = Get-Item -LiteralPath $Path
    if ($item.Length -lt 2) {
        throw "REFUSED: $What is empty/truncated: $Path"
    }
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $b0 = $stream.ReadByte(); $b1 = $stream.ReadByte()
    } finally {
        $stream.Dispose()
    }
    if ($b0 -ne 0x4D -or $b1 -ne 0x5A) {   # 'M','Z'
        throw "REFUSED: $What is not a Windows PE executable (no MZ header): $Path"
    }
}

# ---- Validate inputs first: -WhatIf must fail the same way. ----
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') {
    throw "REFUSED: Version must be four numeric components, got: $Version"
}
$browserExe = Join-Path $BrowserBuildDir 'onyx-rust.exe'
if (-not (Test-Path -LiteralPath $browserExe -PathType Leaf)) {
    throw "REFUSED: browser executable not found: $browserExe (no real browser binary, no installer package)"
}
Assert-PeFile $browserExe 'browser executable'

$installerDir = Split-Path -Parent $PSScriptRoot
if (-not (Test-Path -LiteralPath (Join-Path $installerDir 'Cargo.toml') -PathType Leaf)) {
    throw "REFUSED: installer Cargo.toml not found next to windows/: $installerDir"
}
foreach ($script in @('install-onyx-rust.ps1', 'uninstall-onyx-rust.ps1')) {
    if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot $script) -PathType Leaf)) {
        throw "REFUSED: required script missing: $script"
    }
}

# Approved icon: hash-pinned, shipped as-is, never modified. The copy in
# windows/ makes the installer dir self-contained for CI; the assets/
# copy (when the full repo is present) must match the same hash.
$expectedIconHash = '83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751'
$icon = Join-Path $PSScriptRoot 'onyx-rust-icon.ico'
if (-not (Test-Path -LiteralPath $icon -PathType Leaf)) {
    throw "REFUSED: approved icon not found: $icon"
}
$iconHash = (Get-FileHash -LiteralPath $icon -Algorithm SHA256).Hash.ToLower()
if ($iconHash -ne $expectedIconHash) {
    throw 'REFUSED: approved icon hash mismatch. Icon changes need an explicit decision, not a silent rebuild.'
}
$assetsIcon = Join-Path (Split-Path -Parent $installerDir) 'assets\onyx-rust-icon.ico'
if (Test-Path -LiteralPath $assetsIcon -PathType Leaf) {
    $assetsHash = (Get-FileHash -LiteralPath $assetsIcon -Algorithm SHA256).Hash.ToLower()
    if ($assetsHash -ne $expectedIconHash) {
        throw 'REFUSED: assets/onyx-rust-icon.ico differs from the approved pinned icon.'
    }
}

$packageName = "OnyxRust-$Version-$Channel"
$staging = Join-Path $OutputDir $packageName
$zipPath = "$staging.zip"

if (-not $PSCmdlet.ShouldProcess($staging, "Build setup.exe and package ONYX RUST $Version ($Channel)")) {
    Write-Host "WhatIf: inputs valid (browser exe, version, icon hash). Would build setup.exe with cargo and package to $staging and $zipPath. Nothing written."
    return
}

# ---- Build the installer binary. ----
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargo) {
    throw 'REFUSED: cargo not found on PATH; install Rust (stable, MSVC toolchain) on the runner first.'
}
& cargo build --release --offline -j 2 --manifest-path (Join-Path $installerDir 'Cargo.toml')
if ($LASTEXITCODE -ne 0) {
    throw "cargo build failed with exit code $LASTEXITCODE"
}
$targetDir = $env:CARGO_TARGET_DIR
if (-not $targetDir) { $targetDir = Join-Path $installerDir 'target' }
$builtSetup = Join-Path $targetDir 'release\onyx-rust-installer.exe'
if (-not (Test-Path -LiteralPath $builtSetup -PathType Leaf)) {
    throw "REFUSED: cargo succeeded but installer binary not found: $builtSetup"
}
Assert-PeFile $builtSetup 'built installer binary'

# ---- Stage the package. ----
if ((Test-Path -LiteralPath $staging) -or (Test-Path -LiteralPath $zipPath)) {
    if (-not $Force) {
        throw "REFUSED: output already exists (use -Force to overwrite): $staging"
    }
    # Guard the recursive delete: only our own named staging folder
    # directly under the requested output directory.
    $outputFull = [System.IO.Path]::GetFullPath($OutputDir)
    $stagingFull = [System.IO.Path]::GetFullPath($staging)
    if ((Split-Path -Parent $stagingFull) -ne $outputFull -or
        (Split-Path -Leaf $stagingFull) -ne $packageName) {
        throw "REFUSED: refusing to delete unexpected path: $stagingFull"
    }
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
}
New-Item -ItemType Directory -Force -Path $staging | Out-Null

Copy-Item -LiteralPath $browserExe -Destination (Join-Path $staging 'onyx-rust.exe')
Copy-Item -LiteralPath $builtSetup -Destination (Join-Path $staging 'setup.exe')
Copy-Item -LiteralPath $icon -Destination (Join-Path $staging 'onyx-rust-icon.ico')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') -Destination $staging
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'uninstall-onyx-rust.ps1') -Destination $staging

$files = @()
foreach ($name in @('onyx-rust.exe', 'setup.exe', 'onyx-rust-icon.ico',
                    'install-onyx-rust.ps1', 'uninstall-onyx-rust.ps1')) {
    $path = Join-Path $staging $name
    $files += [ordered]@{
        name   = $name
        sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower()
        size   = (Get-Item -LiteralPath $path).Length
    }
}
$manifest = [ordered]@{
    product       = 'ONYX RUST'
    version       = $Version
    channel       = $Channel
    createdUtc    = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    signed        = $false
    setupExeMode  = 'plan-only-dry-run (--execute refused until the Windows gate)'
    deliveryGate  = 'Test package only. No install/publish/delivery until the browser is complete, proven and reviewed (SPEC clauses 24-26).'
    icon          = [ordered]@{ path = 'onyx-rust-icon.ico'; sha256 = $iconHash }
    files         = $files
    manifestNote  = 'payload-manifest.json itself is not listed in files.'
}
$manifestJson = $manifest | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText(
    (Join-Path $staging 'payload-manifest.json'),
    $manifestJson,
    (New-Object System.Text.UTF8Encoding($false)))

Compress-Archive -Path (Join-Path $staging '*') -DestinationPath $zipPath
$zipHash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLower()

Write-Host 'ONYX RUST test package built (not signed, not installed, not published):'
Write-Host "  staging : $staging"
Write-Host "  zip     : $zipPath"
Write-Host "  zip sha256: $zipHash"
[pscustomobject]@{
    StagingDir = $staging
    ZipPath    = $zipPath
    ZipSha256  = $zipHash
    Version    = $Version
    Channel    = $Channel
}
