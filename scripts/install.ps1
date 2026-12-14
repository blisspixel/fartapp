# Install into a versioned directory without elevation or changing shell policy.
& {
    $ErrorActionPreference = 'Stop'
    $tag = 'v0.9.0-rc.6'
    $base = "https://github.com/blisspixel/fartapp/releases/download/$tag"
    if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        throw 'Use 64-bit PowerShell on Windows x86-64'
    }
    $root = Join-Path $env:LOCALAPPDATA 'FartLab'
    $dest = Join-Path $root $tag
    if (Test-Path -LiteralPath $dest) { throw "Already present at $dest" }
    $tmp = Join-Path $root ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    try {
        $manifest = Join-Path $tmp 'SHA256SUMS'
        Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $manifest
        $files = @{
            cli = "fartapp-$tag-x86_64-pc-windows-msvc.zip"
            desktop = "fart-lab-$tag-windows-x86_64.zip"
        }
        foreach ($part in $files.Keys) {
            $name = $files[$part]
            $path = Join-Path $tmp $name
            Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $path
            $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
            if ((Get-Content -LiteralPath $manifest) -notcontains "$hash  $name") {
                throw "Bad checksum for $name"
            }
            Expand-Archive -LiteralPath $path -DestinationPath (Join-Path $tmp "package/$part")
        }
        foreach ($file in 'cli/fart.exe','cli/fartapp.exe','desktop/Lab.exe','desktop/Lab.pck') {
            if (!(Test-Path -LiteralPath (Join-Path $tmp "package/$file") -PathType Leaf)) {
                throw "Missing $file"
            }
        }
        [IO.Directory]::Move((Join-Path $tmp 'package'), $dest)
        $env:Path = "$(Join-Path $dest 'cli');$env:Path"
        Write-Output "Open $dest\desktop\Lab.exe"
        Write-Output "Run fart tui --live in this shell. CLI files are in $dest\cli"
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force
    }
}
