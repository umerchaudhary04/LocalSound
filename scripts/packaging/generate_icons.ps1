<#
.SYNOPSIS
    Regenerates all LocalSound master PNGs, Android mipmaps/adaptive/vector icons,
    Windows multi-resolution .ico, iOS opaque PNGs, and macOS PNGs.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $RepoRoot
try {
    python "$PSScriptRoot\generate_icons.py"
    if ($LASTEXITCODE -ne 0) {
        throw "generate_icons.py failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}
