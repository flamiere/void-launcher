#Requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

try {
    Write-Host "==> [1/4] Сборка релизного бинарника Void Launcher (Tauri v2)..." -ForegroundColor Magenta
    if (Get-Command npx -ErrorAction SilentlyContinue) {
        npx tauri build --no-bundle --config src-tauri/tauri.conf.json
    } else {
        cargo build --release -p void-launcher
    }

    $TargetRelease = Join-Path $RepoRoot "target\release"
    $LauncherExe = Join-Path $TargetRelease "void-launcher.exe"
    if (-not (Test-Path $LauncherExe)) {
        $AltLauncherExe = Join-Path $RepoRoot "src-tauri\target\release\void-launcher.exe"
        if (Test-Path $AltLauncherExe) {
            $LauncherExe = $AltLauncherExe
            $TargetRelease = Split-Path $AltLauncherExe -Parent
        } else {
            throw "Не найден собранный бинарник void-launcher.exe"
        }
    }

    Write-Host "==> [2/4] Упаковка релизного payload-архива для установщика..." -ForegroundColor Magenta
    $PayloadDir = Join-Path $RepoRoot "src-installer\payload"
    New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
    $PayloadZip = Join-Path $PayloadDir "void-launcher-win64.zip"

    $StageDir = Join-Path ([System.IO.Path]::GetTempPath()) ("void-launcher-stage-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
    try {
        Copy-Item -Path $LauncherExe -Destination (Join-Path $StageDir "void-launcher.exe") -Force
        $WebViewDll = Join-Path $TargetRelease "WebView2Loader.dll"
        if (Test-Path $WebViewDll) {
            Copy-Item -Path $WebViewDll -Destination (Join-Path $StageDir "WebView2Loader.dll") -Force
        }
        if (Test-Path $PayloadZip) {
            Remove-Item -Path $PayloadZip -Force
        }
        Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $PayloadZip -CompressionLevel Optimal -Force
    } finally {
        if (Test-Path $StageDir) {
            Remove-Item -Path $StageDir -Recurse -Force
        }
    }

    Write-Host "==> [3/4] Сборка кастомного установщика VoidLauncher-Setup.exe..." -ForegroundColor Magenta
    $env:VOID_INSTALLER_PAYLOAD_ZIP = $PayloadZip
    cargo build --release -p void-launcher-installer --bin VoidLauncher-Setup

    $SetupExe = Join-Path $RepoRoot "target\release\VoidLauncher-Setup.exe"
    if (-not (Test-Path $SetupExe)) {
        throw "Не найден собранный установщик: $SetupExe"
    }

    Write-Host "==> [4/4] Публикация артефакта в dist\windows\..." -ForegroundColor Magenta
    $DistDir = Join-Path $RepoRoot "dist\windows"
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
    $OutSetup = Join-Path $DistDir "VoidLauncher-Setup.exe"
    Copy-Item -Path $SetupExe -Destination $OutSetup -Force

    $Hash = (Get-FileHash -Path $OutSetup -Algorithm SHA256).Hash
    $SizeMb = [Math]::Round((Get-Item $OutSetup).Length / 1MB, 2)
    Write-Host ""
    Write-Host "Готово: $OutSetup ($SizeMb МБ)" -ForegroundColor Green
    Write-Host "SHA256: $Hash" -ForegroundColor Cyan
} finally {
    Pop-Location
}
