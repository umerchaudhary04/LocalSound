[CmdletBinding()]
param(
    [int]$Port = 53317
)

$ErrorActionPreference = "Stop"

Write-Output "=== LocalSound Windows Host Preflight & WASAPI Verification ==="
$arch = $env:PROCESSOR_ARCHITECTURE
Write-Output "Host Architecture: $arch"
if ($arch -eq "ARM64") {
    Write-Warning "Windows on ARM64 detected — watch HUD telemetry for Arm64MixerBypassSuspected if GetNextPacketSize() stays empty."
}

Write-Output "`n--- Network Profiles (Private vs. Public) ---"
$profiles = Get-NetConnectionProfile -ErrorAction SilentlyContinue
if ($profiles) {
    $profiles | Select-Object Name, InterfaceAlias, NetworkCategory | Format-Table -AutoSize
    $publicActive = @($profiles | Where-Object { $_.NetworkCategory -eq "Public" })
    if ($publicActive.Count -gt 0) {
        Write-Warning "One or more adapters are set to 'Public'. Multicast/HTTPS may be blocked; switch LAN adapter to 'Private'."
    }
} else {
    Write-Warning "Could not query Get-NetConnectionProfile."
}

Write-Output "`n--- Windows Defender Firewall Rules (Port $Port) ---"
$fwRules = @(Get-NetFirewallRule -ErrorAction SilentlyContinue | Where-Object {
    $_.Enabled -eq "True" -and ($_.DisplayName -like "*LocalSound*" -or $_.LocalPort -eq "$Port")
})
if ($fwRules.Count -eq 0) {
    Write-Warning "No explicit enabled LocalSound firewall rule found for port $Port."
    Write-Output "To allow LAN discovery & streaming manually, run elevated PowerShell:"
    Write-Output "  New-NetFirewallRule -DisplayName 'LocalSound TCP $Port' -Direction Inbound -Protocol TCP -LocalPort $Port -Action Allow -Profile Private"
    Write-Output "  New-NetFirewallRule -DisplayName 'LocalSound UDP $Port' -Direction Inbound -Protocol UDP -LocalPort $Port -Action Allow -Profile Private"
} else {
    $fwRules | Select-Object DisplayName, Direction, Action, Profile | Format-Table -AutoSize
}

Write-Output "`n--- Running Windows Rust Capture & Playout Integration Tests ---"
$cmakePath = "$env:LOCALAPPDATA\Android\Sdk\cmake\3.22.1\bin"
if (Test-Path $cmakePath) {
    $env:PATH = "$cmakePath;$env:PATH"
}
& cargo test -p localsound_core --features full --test windows_wasapi_smoke_test --test capture_pipeline_test --test playout_pipeline_test
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

Write-Output "`n[PASS] Windows host preflight and capture/playout test suite succeeded."
