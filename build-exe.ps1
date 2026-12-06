# Build single-file Native Rust Desktop Executable: dist\AETHER.exe (no Python or PyInstaller temp extraction!)
# Usage: .\build-exe.ps1
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$PythonExe = Join-Path $RepoRoot "backend\.venv\Scripts\python.exe"

Write-Host "`n=== [1/4] Building AETHER React/Three.js Production SPA ===" -ForegroundColor Cyan
Push-Location (Join-Path $RepoRoot "frontend")
try {
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend Vite build failed." }
} finally {
    Pop-Location
}

Write-Host "`n=== [2/4] Refreshing AETHER Dissolved Atomic Orb Windows Icon ===" -ForegroundColor Cyan
if (Test-Path $PythonExe) {
    & $PythonExe (Join-Path $RepoRoot "packaging\generate_icon.py")
    if ($LASTEXITCODE -ne 0) { throw "Icon generation failed." }
} elseif (-not (Test-Path (Join-Path $RepoRoot "packaging\aether.ico"))) {
    Write-Host "Icon script Python venv not present; continuing without regenerating .ico." -ForegroundColor Yellow
}

Write-Host "`n=== [3/4] Compiling Single-File Native Rust AETHER Binary (rust-embed + tao + wry) ===" -ForegroundColor Cyan
Push-Location (Join-Path $RepoRoot "backend-rs")
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed." }
} finally {
    Pop-Location
}

$BuiltBin = Join-Path $RepoRoot "backend-rs\target\release\aether-backend.exe"
if (-not (Test-Path $BuiltBin)) {
    throw "Expected compiled Rust binary not found: $BuiltBin"
}

$DistDir = Join-Path $RepoRoot "dist"
New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
$FinalExePath = Join-Path $DistDir "AETHER.exe"
$ExePath = $FinalExePath

if (Test-Path $FinalExePath) {
    try {
        $fs = [System.IO.File]::Open($FinalExePath, 'Open', 'ReadWrite', 'None')
        $fs.Close()
    } catch {
        Write-Host "WARNING: dist\AETHER.exe is currently open/running! Staging fresh native binary into dist\AETHER-latest.exe instead." -ForegroundColor Yellow
        $ExePath = Join-Path $DistDir "AETHER-latest.exe"
    }
}

Copy-Item -Path $BuiltBin -Destination $ExePath -Force
$SizeMb = [Math]::Round((Get-Item $ExePath).Length / 1MB, 2)
Write-Host "`nBuilt Single-File Native Rust Binary: $ExePath ($SizeMb MB)" -ForegroundColor Green

Write-Host "`n=== [4/4] Running Standalone Native-EXE Headless Smoke Verification ===" -ForegroundColor Cyan
$SmokeReport = Join-Path $DistDir "aether_smoke_report.json"
if (Test-Path $SmokeReport) { Remove-Item $SmokeReport -Force }
$env:NO_PROXY = "127.0.0.1,localhost"
$proc = Start-Process -FilePath $ExePath -ArgumentList @("--headless-smoke", "--smoke-out", $SmokeReport) -Wait -PassThru
if ($proc.ExitCode -ne 0) {
    if (Test-Path $SmokeReport) { Get-Content $SmokeReport }
    throw "Standalone $ExePath smoke test failed with exit code $($proc.ExitCode)"
}
Get-Content $SmokeReport
Remove-Item $SmokeReport -Force -ErrorAction SilentlyContinue
Write-Host "`n=== SUCCESS: Native Rust $ExePath ($SizeMb MB) is built and verified! ===" -ForegroundColor Green
