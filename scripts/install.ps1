# Install into a versioned directory without elevation or changing shell policy.
& {
    $ErrorActionPreference = 'Stop'
    $tag = 'v0.9.0-rc.14'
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
        $fetchFile = {
            param([string]$Uri, [string]$OutFile)
            $cmd = Get-Command Invoke-WebRequest -ErrorAction SilentlyContinue
            if ($cmd -and $cmd.CommandType -eq 'Function') {
                Invoke-WebRequest -UseBasicParsing -Uri $Uri -OutFile $OutFile
                return
            }
            $curUri = $Uri
            for ($hop = 0; $hop -le 5; $hop++) {
                $req = [System.Net.HttpWebRequest]::CreateHttp($curUri)
                $req.AllowAutoRedirect = $false
                $req.Timeout = 60000
                try {
                    $resp = [System.Net.HttpWebResponse]$req.GetResponse()
                } catch [System.Net.WebException] {
                    $resp = [System.Net.HttpWebResponse]$_.Exception.Response
                    if (-not $resp) { throw }
                }
                try {
                    $code = [int]$resp.StatusCode
                    if ($code -in 301, 302, 303, 307, 308) {
                        $loc = $resp.Headers['Location']
                        if (-not $loc) { throw "Redirect without Location header from $curUri" }
                        $nextUri = ([Uri]::new([Uri]::new($curUri), $loc)).AbsoluteUri
                        if ($Uri.StartsWith('https://', [StringComparison]::OrdinalIgnoreCase) -and -not $nextUri.StartsWith('https://', [StringComparison]::OrdinalIgnoreCase)) {
                            throw "Refused insecure redirect from HTTPS to $nextUri"
                        }
                        $curUri = $nextUri
                        continue
                    }
                    if ($code -lt 200 -or $code -ge 300) {
                        throw "Download failed with HTTP $code from $curUri"
                    }
                    $rs = $resp.GetResponseStream()
                    $fs = [IO.File]::Open($OutFile, [IO.FileMode]::Create, [IO.FileAccess]::Write)
                    try {
                        $dlBuf = New-Object byte[] 65536
                        while (($n = $rs.Read($dlBuf, 0, $dlBuf.Length)) -gt 0) {
                            $fs.Write($dlBuf, 0, $n)
                        }
                    } finally {
                        $fs.Dispose()
                        $rs.Dispose()
                    }
                    return
                } finally {
                    $resp.Dispose()
                }
            }
            throw "Too many HTTP redirects fetching $Uri"
        }
        $manifest = Join-Path $tmp 'SHA256SUMS'
        & $fetchFile "$base/SHA256SUMS" $manifest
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
            & $fetchFile "$base/$name" $path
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
                $copyBuf = New-Object byte[] 65536
                foreach ($entry in $zip.Entries) {
                    $unixMode = ($entry.ExternalAttributes -shr 16) -band 0xF000
                    if ($unixMode -eq 0xA000) { throw "Refused symlink entry in $name" }
                    if ($entry.FullName -match '^[\\/]|:' ) { throw "Unsafe path in $name" }
                    if ($extractedBytes + $entry.Length -gt $maxExtractedBytes) { throw "Archive $name exceeds extraction size limit" }
                    $targetPath = [IO.Path]::GetFullPath((Join-Path $outDir $entry.FullName))
                    if (-not $targetPath.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
                        throw "Path traversal detected in $name"
                    }
                    if ($entry.FullName.EndsWith('/') -or $entry.FullName.EndsWith('\')) {
                        New-Item -ItemType Directory -Path $targetPath -Force | Out-Null
                    } else {
                        $parent = [IO.Path]::GetDirectoryName($targetPath)
                        if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
                        $es = $entry.Open()
                        $fs = [IO.File]::Open($targetPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
                        try {
                            while (($read = $es.Read($copyBuf, 0, $copyBuf.Length)) -gt 0) {
                                $extractedBytes += $read
                                if ($extractedBytes -gt $maxExtractedBytes) {
                                    throw "Archive $name exceeds actual extraction size limit"
                                }
                                $fs.Write($copyBuf, 0, $read)
                            }
                        } finally {
                            $fs.Dispose()
                            $es.Dispose()
                        }
                    }
                }
            } finally {
                $zip.Dispose()
            }
        }
        foreach ($file in 'cli/fart.exe','desktop/Lab.exe','desktop/Lab.pck') {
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
