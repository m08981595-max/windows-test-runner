# ONYX RUST installer - Windows CI checks (safe: installs nothing).
#
# Run on a Windows runner (pwsh or Windows PowerShell 5.1), from anywhere:
#   pwsh -NoProfile -File installer/windows/test-windows.ps1
#   pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke
#
# Default checks, none of which install or modify the machine:
#   1. Parse every .ps1 in this folder (syntax only).
#   2. cargo test for the pure-logic installer crate (-j 2 --offline).
#   3. cargo build --release; setup binary prints the dry-run plan,
#      refuses --execute (exit 2), refuses unknown args (exit 2).
#   4. build-windows.ps1 refuses an empty/missing browser binary and a
#      bad version, explicitly, producing nothing.
#   5. build-windows.ps1 -WhatIf with a real PE present validates and
#      writes nothing. The PE used here is the just-built installer
#      binary copied as onyx-rust.exe PLACEHOLDER for WhatIf/parse
#      checks only - it is not the browser and proves nothing about it.
#   6. install-onyx-rust.ps1 -WhatIf and uninstall-onyx-rust.ps1 -WhatIf
#      leave %LOCALAPPDATA%\ONYXRust exactly as found.
#
# -PackageSmoke additionally runs build-windows.ps1 for real into a
# temp folder with the placeholder PE, verifying the staging folder,
# zip, and payload-manifest.json hashes. That proves packaging logic
# only; the result is NOT a browser installer and must not be shipped.
# Pass -BrowserBuildDir <dir containing a real onyx-rust.exe> to run
# the WhatIf/package steps against the real browser binary instead.
[CmdletBinding()]
param(
    [switch]$PackageSmoke,
    [string]$BrowserBuildDir
)
$ErrorActionPreference = 'Stop'
$installerDir = Split-Path -Parent $PSScriptRoot
$script:failures = 0

function Step([string]$Name, [scriptblock]$Body) {
    Write-Host "== $Name"
    try {
        & $Body
        Write-Host "[PASS] $Name"
    } catch {
        $script:failures++
        Write-Host "[FAIL] $Name : $($_.Exception.Message)"
    }
}
function Assert([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
}
function Invoke-ExpectThrow([scriptblock]$Body, [string]$Pattern, [string]$What) {
    $threw = $false
    try { & $Body | Out-Null } catch {
        $threw = $true
        Assert ($_.Exception.Message -match $Pattern) `
            "$What threw, but message did not match /$Pattern/: $($_.Exception.Message)"
    }
    Assert $threw "$What should have thrown but succeeded"
}

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("onyx-installer-ci-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $tempRoot | Out-Null
$onyxRoot = Join-Path $env:LOCALAPPDATA 'ONYXRust'
$onyxRootExistedBefore = Test-Path -LiteralPath $onyxRoot

try {
    Step 'parse all PowerShell scripts' {
        foreach ($file in (Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.ps1')) {
            $tokens = $null; $errors = $null
            [void][System.Management.Automation.Language.Parser]::ParseFile(
                $file.FullName, [ref]$tokens, [ref]$errors)
            Assert ($errors.Count -eq 0) "$($file.Name) parse errors: $($errors[0].Message)"
            Write-Host "  parsed $($file.Name)"
        }
    }

    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'cargo not found on PATH; install Rust (stable, MSVC) on the runner first.'
    }
    $manifestPath = Join-Path $installerDir 'Cargo.toml'

    Step 'cargo test (pure logic, offline)' {
        & cargo test -j 2 --offline --manifest-path $manifestPath
        Assert ($LASTEXITCODE -eq 0) "cargo test exit code $LASTEXITCODE"
    }

    $setupExe = $null
    Step 'cargo build installer binary (release, offline)' {
        & cargo build --release --offline -j 2 --manifest-path $manifestPath
        Assert ($LASTEXITCODE -eq 0) "cargo build exit code $LASTEXITCODE"
        $targetDir = $env:CARGO_TARGET_DIR
        if (-not $targetDir) { $targetDir = Join-Path $installerDir 'target' }
        $script:setupExe = Join-Path $targetDir 'release\onyx-rust-installer.exe'
        Assert (Test-Path -LiteralPath $script:setupExe -PathType Leaf) "built binary missing: $script:setupExe"
    }
    $setupExe = $script:setupExe

    Step 'setup binary: dry-run plan, --execute refused, unknown arg refused' {
        Assert ($null -ne $setupExe) 'setup binary not built (previous step failed)'
        $prev = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
        try {
            $out = & $setupExe 2>&1 | Out-String; $code = $LASTEXITCODE
            Assert ($code -eq 0) "dry-run exit code $code"
            Assert ($out -match 'dry-run, nothing installed') 'dry-run banner missing'
            $out = & $setupExe --execute 2>&1 | Out-String; $code = $LASTEXITCODE
            Assert ($code -eq 2) "--execute exit code $code, expected 2"
            Assert ($out -match 'REFUSED') '--execute refusal message missing'
            $out = & $setupExe --bogus 2>&1 | Out-String; $code = $LASTEXITCODE
            Assert ($code -eq 2) "unknown-arg exit code $code, expected 2"
        } finally { $ErrorActionPreference = $prev }
    }

    $buildScript = Join-Path $PSScriptRoot 'build-windows.ps1'
    Step 'build-windows refuses missing browser binary and bad version' {
        $emptyDir = Join-Path $tempRoot 'empty-browser'
        New-Item -ItemType Directory -Force -Path $emptyDir | Out-Null
        $outDir = Join-Path $tempRoot 'out-refused'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $emptyDir -Version '0.1.0.0' -OutputDir $outDir
        } 'REFUSED: browser executable not found' 'build without browser binary'
        Assert (-not (Test-Path -LiteralPath $outDir)) 'refused build still created output'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $emptyDir -Version '1.2' -OutputDir $outDir
        } 'REFUSED: Version' 'build with bad version'
        # A text file renamed .exe is not a real binary.
        $fakeDir = Join-Path $tempRoot 'fake-browser'
        New-Item -ItemType Directory -Force -Path $fakeDir | Out-Null
        Set-Content -LiteralPath (Join-Path $fakeDir 'onyx-rust.exe') -Value 'not a pe'
        Invoke-ExpectThrow {
            & $buildScript -BrowserBuildDir $fakeDir -Version '0.1.0.0' -OutputDir $outDir
        } 'not a Windows PE' 'build with fake browser binary'
    }

    # Browser dir for WhatIf/package steps: real one if supplied, else
    # the built installer binary as a clearly-labelled placeholder PE.
    $browserDir = $BrowserBuildDir
    $usingPlaceholder = $false
    if (-not $browserDir) {
        Assert ($null -ne $setupExe) 'setup binary not built; cannot make placeholder PE'
        $browserDir = Join-Path $tempRoot 'placeholder-browser'
        New-Item -ItemType Directory -Force -Path $browserDir | Out-Null
        Copy-Item -LiteralPath $setupExe -Destination (Join-Path $browserDir 'onyx-rust.exe')
        $usingPlaceholder = $true
        Write-Host 'NOTE: using built installer binary as placeholder PE for WhatIf/package checks only (not the browser).'
    }
    $browserExe = Join-Path $browserDir 'onyx-rust.exe'

    Step 'build-windows -WhatIf validates and writes nothing' {
        $outDir = Join-Path $tempRoot 'out-whatif'
        & $buildScript -BrowserBuildDir $browserDir -Version '0.1.0.0' -OutputDir $outDir -WhatIf | Out-Null
        Assert (-not (Test-Path -LiteralPath $outDir)) 'WhatIf build created output'
    }

    Step 'install/uninstall -WhatIf change nothing' {
        & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
            -ExePath $browserExe -Version '0.1.0.0' -WhatIf | Out-Null
        & (Join-Path $PSScriptRoot 'uninstall-onyx-rust.ps1') -WhatIf | Out-Null
        Assert ((Test-Path -LiteralPath $onyxRoot) -eq $onyxRootExistedBefore) `
            'WhatIf install/uninstall changed %LOCALAPPDATA%\ONYXRust existence'
        Invoke-ExpectThrow {
            & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
                -ExePath (Join-Path $tempRoot 'nope.exe') -Version '0.1.0.0' -WhatIf
        } '.' 'install -WhatIf with missing exe'
        Invoke-ExpectThrow {
            & (Join-Path $PSScriptRoot 'install-onyx-rust.ps1') `
                -ExePath $browserExe -Version '..\..\evil' -WhatIf
        } '.' 'install -WhatIf with traversal version'
    }

    if ($PackageSmoke) {
        Step 'package smoke: staging + zip + manifest hashes' {
            if ($usingPlaceholder) {
                Write-Host 'WARNING: placeholder PE package - proves packaging logic only, NOT a browser installer. Do not ship.'
            }
            $outDir = Join-Path $tempRoot 'out-package'
            $result = & $buildScript -BrowserBuildDir $browserDir -Version '0.1.0.0' -OutputDir $outDir
            $staging = Join-Path $outDir 'OnyxRust-0.1.0.0-stable'
            Assert (Test-Path -LiteralPath (Join-Path $staging 'setup.exe') -PathType Leaf) 'staging setup.exe missing'
            Assert (Test-Path -LiteralPath (Join-Path $staging 'onyx-rust.exe') -PathType Leaf) 'staging browser exe missing'
            Assert (Test-Path -LiteralPath "$staging.zip" -PathType Leaf) 'package zip missing'
            $manifest = Get-Content -LiteralPath (Join-Path $staging 'payload-manifest.json') -Raw | ConvertFrom-Json
            Assert ($manifest.version -eq '0.1.0.0') 'manifest version mismatch'
            Assert ($manifest.signed -eq $false) 'manifest must state signed=false'
            foreach ($entry in $manifest.files) {
                $actual = (Get-FileHash -LiteralPath (Join-Path $staging $entry.name) -Algorithm SHA256).Hash.ToLower()
                Assert ($actual -eq $entry.sha256) "manifest hash mismatch for $($entry.name)"
            }
            Assert ($result.ZipSha256 -match '^[0-9a-f]{64}$') 'zip sha256 not reported'
        }
    }
} finally {
    if (Test-Path -LiteralPath $tempRoot) {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($script:failures -gt 0) {
    Write-Host "FAILED: $script:failures step(s) failed."
    exit 1
}
Write-Host 'ALL CHECKS PASSED (nothing was installed).'
exit 0
