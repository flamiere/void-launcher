#Requires -Version 5.1
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $RepoRoot

try {
    # Определение версии релиза из src-tauri/Cargo.toml
    $CargoTomlPath = Join-Path $RepoRoot "src-tauri\Cargo.toml"
    $CargoTomlText = Get-Content -Path $CargoTomlPath -Raw -Encoding UTF8
    $Version = "1.0.0"
    if ($CargoTomlText -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    }

    Write-Host "=== Сборка релиза Void Launcher v$Version (Windows) ===" -ForegroundColor Cyan

    Write-Host "==> [1/5] Сборка релизного бинарника Void Launcher (Tauri v2)..." -ForegroundColor Magenta
    if (Get-Command npx -ErrorAction SilentlyContinue) {
        npx tauri build --no-bundle --config src-tauri/tauri.conf.json
    } else {
        cargo build --release -p void-launcher
    }
    if ($LASTEXITCODE -ne 0) {
        throw "Ошибка сборки void-launcher (код выхода: $LASTEXITCODE)"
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

    Write-Host "==> [2/5] Сборка графического деинсталлятора uninstall.exe..." -ForegroundColor Magenta
    cargo build --release -p void-launcher-uninstaller --bin uninstall
    if ($LASTEXITCODE -ne 0) {
        throw "Ошибка сборки void-launcher-uninstaller (код выхода: $LASTEXITCODE)"
    }

    $UninstallerExe = Join-Path $RepoRoot "target\release\uninstall.exe"
    if (-not (Test-Path $UninstallerExe)) {
        throw "Не найден собранный деинсталлятор: $UninstallerExe"
    }

    Write-Host "==> [3/5] Подготовка payload-архива и встроенного деинсталлятора..." -ForegroundColor Magenta
    $PayloadDir = Join-Path $RepoRoot "src-installer\payload"
    New-Item -ItemType Directory -Force -Path $PayloadDir | Out-Null
    $PayloadZip = Join-Path $PayloadDir "void-launcher-win64.zip"
    $PayloadUninstaller = Join-Path $PayloadDir "uninstall.exe"
    Copy-Item -Path $UninstallerExe -Destination $PayloadUninstaller -Force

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

    Write-Host "==> [4/5] Сборка кастомного установщика VoidLauncher-Setup.exe..." -ForegroundColor Magenta
    $env:VOID_INSTALLER_PAYLOAD_ZIP = $PayloadZip
    $env:VOID_UNINSTALLER_EXE = $PayloadUninstaller
    cargo build --release -p void-launcher-installer --bin VoidLauncher-Setup
    if ($LASTEXITCODE -ne 0) {
        throw "Ошибка сборки void-launcher-installer (код выхода: $LASTEXITCODE)"
    }

    $SetupExe = Join-Path $RepoRoot "target\release\VoidLauncher-Setup.exe"
    if (-not (Test-Path $SetupExe)) {
        throw "Не найден собранный установщик: $SetupExe"
    }

    Write-Host "==> [5/5] Публикация артефактов v$Version в dist\windows\..." -ForegroundColor Magenta
    $DistDir = Join-Path $RepoRoot "dist\windows"
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    $OutSetup = Join-Path $DistDir "VoidLauncher-Setup-$Version.exe"
    $OutPortableZip = Join-Path $DistDir "void-launcher-$Version-win64.zip"
    $OutUninstaller = Join-Path $DistDir "uninstall-$Version.exe"

    Copy-Item -Path $SetupExe -Destination $OutSetup -Force
    Copy-Item -Path $PayloadZip -Destination $OutPortableZip -Force
    Copy-Item -Path $UninstallerExe -Destination $OutUninstaller -Force

    Write-Host ""
    Write-Host "Релизные артефакты Windows v$Version ($DistDir):" -ForegroundColor Green
    foreach ($Artifact in @($OutSetup, $OutPortableZip, $OutUninstaller)) {
        $Item = Get-Item $Artifact
        $SizeMb = [Math]::Round($Item.Length / 1MB, 2)
        $Hash = (Get-FileHash -Path $Artifact -Algorithm SHA256).Hash
        Write-Host ("  - {0} ({1} МБ)" -f $Item.Name, $SizeMb) -ForegroundColor Green
        Write-Host ("    SHA256: {0}" -f $Hash) -ForegroundColor Cyan
    }
} finally {
    Pop-Location
}
