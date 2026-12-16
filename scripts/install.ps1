# Install into a versioned directory without elevation or changing shell policy.
& {
    $ErrorActionPreference = 'Stop'
    $tag = 'v0.9.0-rc.12'
    $base = "https://github.com/blisspixel/fartapp/releases/download/$tag"
    if ($env:OS -ne 'Windows_NT' -or $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        throw 'Use 64-bit PowerShell on Windows x86-64'
    }
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor 12288
    } catch {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $root = Join-Path $env:LOCALAPPDATA 'FartLab'
    $dest = Join-Path $root $tag
    if ((Test-Path -LiteralPath $dest) -or (Get-Item -LiteralPath $dest -Force -ErrorAction SilentlyContinue)) {
        throw "Already present at $dest"
    }
    $tmp = Join-Path $root ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    try {
        $manifest = Join-Path $tmp 'SHA256SUMS'
        Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $manifest
        if ($env:FART_VERIFY_ATTESTATION -eq '1') {
            & gh attestation verify $manifest --repo blisspixel/fartapp --signer-workflow blisspixel/fartapp/.github/workflows/release.yml --source-ref refs/heads/main --deny-self-hosted-runners | Out-Null
            if ($LASTEXITCODE -ne 0) { throw 'Attestation verification failed for SHA256SUMS' }
        }
        $files = @{
            cli = "fartapp-$tag-x86_64-pc-windows-msvc.zip"
            desktop = "fart-lab-$tag-windows-x86_64.zip"
        }
        foreach ($part in $files.Keys) {
            $name = $files[$part]
            $path = Join-Path $tmp $name
            Invoke-WebRequest -UseBasicParsing -Uri "$base/$name" -OutFile $path
            $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
            if ((Get-Content -LiteralPath $manifest) -notcontains "$hash  $name") {
                throw "Bad checksum for $name"
            }
            if ($env:FART_VERIFY_ATTESTATION -eq '1') {
                & gh attestation verify $path --repo blisspixel/fartapp --signer-workflow blisspixel/fartapp/.github/workflows/release.yml --source-ref refs/heads/main --deny-self-hosted-runners | Out-Null
                if ($LASTEXITCODE -ne 0) { throw "Attestation verification failed for $name" }
            }
            $outDir = [IO.Path]::GetFullPath((Join-Path $tmp "package/$part"))
            New-Item -ItemType Directory -Path $outDir -Force | Out-Null
            $prefix = $outDir.TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
            $zip = [IO.Compression.ZipFile]::OpenRead($path)
            try {
                [int64]$extractedBytes = 0
                [int64]$maxExtractedBytes = 512MB
                foreach ($entry in $zip.Entries) {
                    $unixMode = ($entry.ExternalAttributes -shr 16) -band 0xF000
                    if ($unixMode -eq 0xA000) { throw "Refused symlink entry in $name" }
                    if ($entry.FullName -match '^[\\/]|:' ) { throw "Unsafe path in $name" }
                    $extractedBytes += $entry.Length
                    if ($extractedBytes -gt $maxExtractedBytes) { throw "Archive $name exceeds extraction size limit" }
                    $targetPath = [IO.Path]::GetFullPath((Join-Path $outDir $entry.FullName))
                    if (-not $targetPath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                        throw "Path traversal detected in $name"
                    }
                    if ($entry.FullName.EndsWith('/') -or $entry.FullName.EndsWith('\')) {
                        New-Item -ItemType Directory -Path $targetPath -Force | Out-Null
                    } else {
                        $parent = [IO.Path]::GetDirectoryName($targetPath)
                        if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
                        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $targetPath, $false)
                    }
                }
            } finally {
                $zip.Dispose()
            }
        }
        foreach ($file in 'cli/fart.exe','cli/fartapp.exe','desktop/Lab.exe','desktop/Lab.pck') {
            $item = Get-Item -LiteralPath (Join-Path $tmp "package/$file") -Force -ErrorAction SilentlyContinue
            if (!$item -or $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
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
