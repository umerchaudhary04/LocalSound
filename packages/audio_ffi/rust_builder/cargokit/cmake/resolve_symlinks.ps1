function Resolve-Symlinks {
    [CmdletBinding()]
    [OutputType([string])]
    param(
        [Parameter(Position = 0, Mandatory, ValueFromPipeline, ValueFromPipelineByPropertyName)]
        [string] $Path
    )

    [string] $separator = '/'
    [string[]] $parts = $Path.Split($separator)

    [string] $realPath = ''
    foreach ($part in $parts) {
        if ($realPath -and !$realPath.EndsWith($separator)) {
            $realPath += $separator
        }

        $realPath += $part.Replace('\', '/')

        # The slash is important when using Get-Item on Drive letters in pwsh.
        if (-not($realPath.Contains($separator)) -and $realPath.EndsWith(':')) {
            $realPath += '/'
        }

        $item = Get-Item $realPath -Force
        $linkTarget = $null
        if ($item.PSObject.Properties['LinkTarget'] -and $item.LinkTarget) {
            $linkTarget = $item.LinkTarget
        } elseif ($item.PSObject.Properties['Target'] -and $item.Target) {
            $linkTarget = if ($item.Target -is [array]) { $item.Target[0] } else { $item.Target }
        }
        if ($linkTarget) {
            $realPath = $linkTarget.Replace('\', '/')
        }
    }
    $realPath
}

$path = Resolve-Symlinks -Path $args[0]
Write-Host $path
