[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$PhoneLanIp,
    [string]$PackageId = "com.localsound.localsound_app",
    [int]$SoakSeconds = 60,
    [int]$WatchdogWaitSeconds = 35
)

$ErrorActionPreference = "Stop"
$WakeLockTag = "localsound:audio_stream"

function Assert-AdbReady {
    $adb = Get-Command adb -ErrorAction SilentlyContinue
    if (-not $adb) {
        throw "adb.exe not found on PATH. Add Android SDK platform-tools to PATH."
    }
    $devices = @(& adb devices | Where-Object { $_ -match '\tdevice$' })
    if ($devices.Count -eq 0) {
        throw "No authorized Android device detected over USB/ADB (`adb devices`)."
    }
    $pkgCheck = & adb shell pm path $PackageId 2>$null
    if (-not $pkgCheck) {
        throw "Package '$PackageId' is not installed on the connected Android device."
    }
    Write-Output "[OK] Connected Android device ready ($($devices[0])), package installed."
}

function Restore-DeviceState {
    Write-Output "`n--- Restoring Android Power, Wi-Fi & Standby State ---"
    & adb shell dumpsys deviceidle unforce 2>$null | Out-Null
    & adb shell dumpsys battery reset 2>$null | Out-Null
    & adb shell cmd wifi force-low-latency-mode disabled 2>$null | Out-Null
    & adb shell am set-standby-bucket $PackageId active 2>$null | Out-Null
    Write-Output "[OK] Device state restored."
}

Assert-AdbReady

try {
    Write-Output "`n=== Step 1: Wi-Fi Low-Latency Ping Baseline (Screen-On) ==="
    & adb shell cmd wifi force-low-latency-mode enabled | Out-Null
    & ping -n 20 $PhoneLanIp

    Write-Output "`n=== Step 2: Start Foreground Playback on Device (Option A) ==="
    Read-Host "Ensure LocalSound stream is actively playing in the foreground (Option A), then press ENTER"

    Write-Output "`n=== Step 3: Forced Doze & Restricted Standby ('rare') Soak ($SoakSeconds s) ==="
    & adb shell dumpsys battery unplug
    & adb shell dumpsys deviceidle force-idle
    & adb shell am set-standby-bucket $PackageId rare

    $svcSnapshot = & adb shell dumpsys activity services "$PackageId/.MediaPlaybackService"
    $svcSnapshot | Select-String -Pattern "MediaPlaybackService|isForeground|foregroundServiceType" | ForEach-Object { $_.Line }

    Write-Output "Lock the phone screen now and monitor continuous LAN audio for $SoakSeconds s..."
    Start-Sleep -Seconds $SoakSeconds

    Write-Output "`n=== Step 4: Active Wake-Lock Check (Should hold '$WakeLockTag' while streaming) ==="
    $activeLocks = & adb shell dumpsys power | Select-String -Pattern ([regex]::Escape($WakeLockTag))
    $activeLocks | ForEach-Object { $_.Line }

    Write-Output "`n=== Step 5: 30 s Dead-Peer Inactivity Watchdog & Wake-Lock Leak Audit ==="
    Read-Host "Force-close / kill PC sender WITHOUT sending /stop, then press ENTER to begin $WatchdogWaitSeconds s watchdog wait"
    Start-Sleep -Seconds $WatchdogWaitSeconds

    $leakedLocks = @(& adb shell dumpsys power | Select-String -Pattern ([regex]::Escape($WakeLockTag)))
    if ($leakedLocks.Count -gt 0) {
        Write-Warning "Potential wake-lock retention detected after $WatchdogWaitSeconds s:"
        $leakedLocks | ForEach-Object { Write-Warning $_.Line }
        exit 1
    }

    Write-Output "[PASS] Zero '$WakeLockTag' PARTIAL_WAKE_LOCK leaks detected after watchdog expiry."
} finally {
    Restore-DeviceState
}
