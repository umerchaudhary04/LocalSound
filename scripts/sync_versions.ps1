[CmdletBinding()]
param(
    [switch]$Check,
    [string]$SetVersion,
    [Nullable[int]]$BuildNumber
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

$CargoRootPath = Join-Path $RepoRoot "Cargo.toml"
$CoreCargoPath = Join-Path $RepoRoot "packages\core\Cargo.toml"
$FfiCargoPath = Join-Path $RepoRoot "packages\audio_ffi\rust\Cargo.toml"
$AppPubspecPath = Join-Path $RepoRoot "app\pubspec.yaml"
$PackagePubspecs = @(
    (Join-Path $RepoRoot "packages\typed_isolates\pubspec.yaml"),
    (Join-Path $RepoRoot "packages\audio_isolates\pubspec.yaml"),
    (Join-Path $RepoRoot "packages\audio_ffi\pubspec.yaml")
)

function Get-TomlPackageVersion {
    param(
        [string]$Path,
        [string]$SectionHeader,
        [string]$WorkspaceVersion = $null
    )
    $lines = Get-Content -Path $Path -Encoding UTF8
    $inSection = $false
    foreach ($line in $lines) {
        if ($line -match '^\s*\[(.+?)\]\s*$') {
            $inSection = ($Matches[1].Trim() -eq $SectionHeader)
            continue
        }
        if ($inSection -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
            return $Matches[1].Trim()
        }
        if ($inSection -and $line -match '^\s*version\.workspace\s*=\s*true\b') {
            if ($WorkspaceVersion) {
                return $WorkspaceVersion
            }
            throw "version.workspace = true in $Path without a workspace version"
        }
    }
    throw "Failed to find version under [$SectionHeader] in $Path"
}

function Set-TomlPackageVersion {
    param([string]$Path, [string]$SectionHeader, [string]$NewVersion)
    $raw = Get-Content -Path $Path -Raw -Encoding UTF8
    $lines = $raw -split "`r?`n"
    $inSection = $false
    $updated = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*\[(.+?)\]\s*$') {
            $inSection = ($Matches[1].Trim() -eq $SectionHeader)
            continue
        }
        if ($inSection -and $lines[$i] -match '^\s*version\.workspace\s*=\s*true\b') {
            $updated = $true
            break
        }
        if ($inSection -and $lines[$i] -match '^(\s*version\s*=\s*")[^"]+(".*)$') {
            $lines[$i] = "$($Matches[1])$NewVersion$($Matches[2])"
            $updated = $true
            break
        }
    }
    if (-not $updated) {
        throw "Could not update version under [$SectionHeader] in $Path"
    }
    [System.IO.File]::WriteAllText($Path, ($lines -join "`r`n").TrimEnd("`r", "`n") + "`r`n", (New-Object System.Text.UTF8Encoding($false)))
}

function Get-PubspecVersion {
    param([string]$Path)
    $content = Get-Content -Path $Path -Raw -Encoding UTF8
    if ($content -match '(?m)^version:\s*([0-9]+\.[0-9]+\.[0-9]+)(?:\+([0-9]+))?\s*$') {
        return [pscustomobject]@{
            Full = if ($Matches[2]) { "$($Matches[1])+$($Matches[2])" } else { $Matches[1] }
            Semver = $Matches[1]
            Build = if ($Matches[2]) { [int]$Matches[2] } else { $null }
        }
    }
    throw "Failed to parse version in $Path"
}

function Set-PubspecVersion {
    param([string]$Path, [string]$NewSemver, [Nullable[int]]$OverrideBuild, [bool]$PreserveExistingBuild)
    $existing = Get-PubspecVersion -Path $Path
    $buildSuffix = ""
    if ($null -ne $OverrideBuild) {
        $buildSuffix = "+$OverrideBuild"
    } elseif ($PreserveExistingBuild -and $null -ne $existing.Build) {
        $buildSuffix = "+$($existing.Build)"
    }
    $target = "$NewSemver$buildSuffix"
    $content = Get-Content -Path $Path -Raw -Encoding UTF8
    $replaced = [regex]::Replace($content, '(?m)^version:\s*[^\r\n]+', "version: $target", 1)
    [System.IO.File]::WriteAllText($Path, $replaced, (New-Object System.Text.UTF8Encoding($false)))
}

if (-not [string]::IsNullOrWhiteSpace($SetVersion)) {
    if ($SetVersion -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$') {
        throw "SetVersion must be X.Y.Z semantic version (got '$SetVersion')"
    }
    Set-TomlPackageVersion -Path $CargoRootPath -SectionHeader "workspace.package" -NewVersion $SetVersion
    Set-TomlPackageVersion -Path $CoreCargoPath -SectionHeader "package" -NewVersion $SetVersion
    Set-TomlPackageVersion -Path $FfiCargoPath -SectionHeader "package" -NewVersion $SetVersion
    Set-PubspecVersion -Path $AppPubspecPath -NewSemver $SetVersion -OverrideBuild $BuildNumber -PreserveExistingBuild $true
    foreach ($pkg in $PackagePubspecs) {
        Set-PubspecVersion -Path $pkg -NewSemver $SetVersion -OverrideBuild $null -PreserveExistingBuild $false
    }
    Write-Output "Updated all Cargo and Pub manifests to version $SetVersion"
}

$workspaceVersion = Get-TomlPackageVersion -Path $CargoRootPath -SectionHeader "workspace.package"
$coreVersion = Get-TomlPackageVersion -Path $CoreCargoPath -SectionHeader "package" -WorkspaceVersion $workspaceVersion
$ffiVersion = Get-TomlPackageVersion -Path $FfiCargoPath -SectionHeader "package" -WorkspaceVersion $workspaceVersion

$records = @(
    [pscustomobject]@{ File = "Cargo.toml [workspace.package]"; Version = $workspaceVersion; Base = $workspaceVersion },
    [pscustomobject]@{ File = "packages/core/Cargo.toml"; Version = $coreVersion; Base = $coreVersion },
    [pscustomobject]@{ File = "packages/audio_ffi/rust/Cargo.toml"; Version = $ffiVersion; Base = $ffiVersion }
)

$appVer = Get-PubspecVersion -Path $AppPubspecPath
$records += [pscustomobject]@{ File = "app/pubspec.yaml"; Version = $appVer.Full; Base = $appVer.Semver }

foreach ($pkg in $PackagePubspecs) {
    $rel = $pkg.Substring($RepoRoot.Length + 1).Replace('\', '/')
    $v = Get-PubspecVersion -Path $pkg
    $records += [pscustomobject]@{ File = $rel; Version = $v.Full; Base = $v.Semver }
}

$records | Format-Table -AutoSize

$uniqueBases = @($records | Select-Object -ExpandProperty Base -Unique)
if ($uniqueBases.Count -ne 1) {
    Write-Error "Version mismatch across workspace manifests! Found bases: $($uniqueBases -join ', ')"
    exit 1
}

Write-Output "version_sync_ok=$($uniqueBases[0])"
