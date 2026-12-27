# ONYX Task Manager — build & test on Windows (PowerShell)
$ErrorActionPreference = "Stop"
Write-Host "== ONYX Task Manager build =="
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
  Write-Error "Rust/Cargo not found. Install from https://rustup.rs then re-run."
}
cargo --version
cargo test --workspace
if ($LASTEXITCODE -ne 0) { Write-Error "Tests failed — see output above." }
cargo build --release -p otm-app
if ($LASTEXITCODE -ne 0) { Write-Error "Release build failed — see output above." }
$exe = "target\release\onyx-task-manager.exe"
Write-Host "Built: $exe"
Get-FileHash $exe -Algorithm SHA256
Write-Host "Run it: .\$exe   (no admin needed; database is created on first run)"
