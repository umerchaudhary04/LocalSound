[CmdletBinding()]
param(
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path

Write-Output "=== Step 1: Verify Monorepo Version Synchronization ==="
$syncScript = Join-Path $RepoRoot "scripts\sync_versions.ps1"
$syncOutput = & powershell -NoProfile -ExecutionPolicy Bypass -File $syncScript -Check
$syncOutput | ForEach-Object { Write-Output $_ }
if ($LASTEXITCODE -ne 0) {
    throw "Version synchronization check failed."
}

$versionMatch = ($syncOutput | Select-String -Pattern 'version_sync_ok=([0-9]+\.[0-9]+\.[0-9]+)').Matches
if ($versionMatch.Count -eq 0) {
    throw "Could not parse synchronized version from sync_versions.ps1 output."
}
$appVersion = $versionMatch[0].Groups[1].Value

Write-Output "`n=== Step 2: Configure CMake, Cargo & Pinned Flutter 3.41.6 Toolchain ==="
$cmakeCandidates = @(
    "C:\Program Files\Microsoft Visual Studio\18\Professional\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin",
    "C:\Program Files\Microsoft Visual Studio\2022\Community\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin",
    "C:\Program Files\Microsoft Visual Studio\2022\Professional\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin",
    "$env:LOCALAPPDATA\Android\Sdk\cmake\3.22.1\bin"
)
foreach ($c in $cmakeCandidates) {
    if (Test-Path $c) {
        $env:PATH = "$c;$env:PATH"
        break
    }
}
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

$flutterBat = "C:\Users\Umer\fvm\versions\3.41.6\bin\flutter.bat"
if (-not (Test-Path $flutterBat)) {
    $flutterBat = "fvm flutter"
} else {
    $env:FLUTTER_ROOT = "C:\Users\Umer\fvm\versions\3.41.6"
}

Write-Output "`n=== Step 3: Build Flutter Windows Release ($appVersion) ==="
Push-Location (Join-Path $RepoRoot "app")
try {
    if ($flutterBat -eq "fvm flutter") {
        & fvm flutter build windows --release
    } else {
        & $flutterBat build windows --release
    }
    if ($LASTEXITCODE -ne 0) {
        throw "flutter build windows --release failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

$releaseDir = Join-Path $RepoRoot "app\build\windows\x64\runner\Release"
$exePath = Join-Path $releaseDir "localsound_app.exe"
if (-not (Test-Path $exePath)) {
    throw "Expected Windows executable missing: $exePath"
}
Write-Output "[OK] Built Windows release executable: $exePath"

if ($SkipInstaller) {
    Write-Output "SkipInstaller requested — skipping Inno Setup compilation."
    exit 0
}

Write-Output "`n=== Step 4: Compile Inno Setup 6 Installer ==="
$isccCandidates = @(@(
    (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) })

if ($isccCandidates.Count -eq 0) {
    throw "Inno Setup 6 ISCC.exe not found. Install Inno Setup 6 or run with -SkipInstaller."
}
$iscc = $isccCandidates[0]
$issPath = Join-Path $PSScriptRoot "windows\localsound.iss"
$distDir = Join-Path $RepoRoot "dist\windows"
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

& $iscc "/DMyAppVersion=$appVersion" "/DReleaseDir=$releaseDir" "/DOutputDir=$distDir" $issPath
if ($LASTEXITCODE -ne 0) {
    throw "ISCC.exe failed with exit code $LASTEXITCODE"
}

$installer = Join-Path $distDir "LocalSound-Setup-$appVersion-x64.exe"
Write-Output "[PASS] Created Windows installer: $installer"
