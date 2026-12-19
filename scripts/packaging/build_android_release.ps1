[CmdletBinding()]
param(
    [ValidateSet("appbundle", "apk")]
    [string]$ArtifactType = "appbundle"
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path

Write-Output "=== Step 1: Verify Monorepo Version Synchronization ==="
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $RepoRoot "scripts\sync_versions.ps1") -Check
if ($LASTEXITCODE -ne 0) {
    throw "Version synchronization check failed."
}

Write-Output "`n=== Step 2: Pre-Flight JDK 17/21 Compatibility Check (Gradle 8.14 Gate) ==="
if (-not $env:JAVA_HOME) {
    $discoveredJdk = Get-ChildItem "$env:USERPROFILE\.jdks\jdk-21*","$env:USERPROFILE\.jdks\jdk-17*","C:\Program Files\Eclipse Adoptium\jdk-21*","C:\Program Files\Eclipse Adoptium\jdk-17*" -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending |
        Select-Object -First 1
    if ($discoveredJdk) {
        $env:JAVA_HOME = $discoveredJdk.FullName
    }
}
$javaExe = if ($env:JAVA_HOME -and (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
    $env:PATH = "$(Join-Path $env:JAVA_HOME 'bin');$env:PATH"
    Join-Path $env:JAVA_HOME "bin\java.exe"
} else {
    (Get-Command java -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue)
}
if (-not $javaExe) {
    throw "No Java runtime found. Install Temurin/Adoptium JDK 17 or 21 and set JAVA_HOME."
}

$verOutput = (& cmd /c "`"$javaExe`" -version 2>&1") -join "`n"
if ($verOutput -match 'version\s+"([0-9]+)(?:\.([0-9]+))?') {
    $major = [int]$Matches[1]
    if ($major -eq 1 -and $Matches[2]) { $major = [int]$Matches[2] }
    if ($major -lt 17 -or $major -ge 25) {
        throw "Unsupported JDK $major detected ($javaExe). Gradle 8.14's Kotlin DSL compiler fails on JDK 25+ (IllegalArgumentException: 25.0.2). Install JDK 17 or 21 and set JAVA_HOME before running Android builds."
    }
    Write-Output "[OK] Compatible JDK $major verified ($javaExe)"
} else {
    throw "Could not determine Java version from: $verOutput"
}

Write-Output "`n=== Step 3: Verify Android SDK / NDK / CMake & Pre-Build Rust FFI ABIs ==="
if (-not $env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT = "$env:LOCALAPPDATA\Android\Sdk" }
$env:ANDROID_SDK_HOME = $env:ANDROID_SDK_ROOT
$env:ANDROID_HOME = $env:ANDROID_SDK_ROOT
if (-not $env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME = "$env:ANDROID_SDK_ROOT\ndk\27.0.12077973" }
if (-not (Test-Path "$env:ANDROID_NDK_HOME\build\cmake\android.toolchain.cmake")) {
    throw "Android NDK toolchain missing at $env:ANDROID_NDK_HOME"
}
$env:PATH = "$env:ANDROID_SDK_ROOT\cmake\3.22.1\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"

& cargo ndk -t arm64-v8a -t armeabi-v7a -P 29 build -p rust_lib_audio_ffi --release
if ($LASTEXITCODE -ne 0) {
    throw "cargo-ndk Android Rust build failed."
}

Write-Output "`n=== Step 4: Build Flutter Android Release ($ArtifactType) ==="
$flutterBat = "C:\Users\Umer\fvm\versions\3.41.6\bin\flutter.bat"
$env:FLUTTER_ROOT = "C:\Users\Umer\fvm\versions\3.41.6"
Push-Location (Join-Path $RepoRoot "app")
try {
    & $flutterBat build $ArtifactType --release
    if ($LASTEXITCODE -ne 0) {
        throw "flutter build $ArtifactType --release failed."
    }
} finally {
    Pop-Location
}

Write-Output "[PASS] Android release ($ArtifactType) completed."
