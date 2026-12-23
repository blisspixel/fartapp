# Use the exported Windows app with a tiny CLI fixture, entirely offline.
$ErrorActionPreference = 'Stop'
$fixture = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$originalPath = $env:Path
$originalLocal = $env:LOCALAPPDATA
New-Item -ItemType Directory -Path $fixture | Out-Null
try {
    $env:LOCALAPPDATA = Join-Path $fixture 'App Data'
    $desktop = Get-Item 'fart-lab-*-windows-x86_64.zip'
    $cli = Join-Path $fixture ($desktop.Name.Replace('fart-lab-', 'fartapp-').Replace('windows-x86_64', 'x86_64-pc-windows-msvc'))
    if ($env:FART_REAL_BIN -and (Test-Path -LiteralPath $env:FART_REAL_BIN)) {
        Copy-Item -LiteralPath $env:FART_REAL_BIN -Destination (Join-Path $fixture 'fart.exe')
    } else {
        Set-Content (Join-Path $fixture 'fart.exe') 'CLI fixture'
    }
    Compress-Archive -Path "$fixture/*.exe" -DestinationPath $cli
    Copy-Item $desktop.FullName $fixture
    function Invoke-WebRequest([switch]$UseBasicParsing, $Uri, $OutFile) {
        Copy-Item -LiteralPath (Join-Path $fixture ($Uri.Split('/')[-1])) -Destination $OutFile
    }
    $sums = Join-Path $fixture 'SHA256SUMS'
    Set-Content $sums 'invalid'
    try {
        & ./scripts/install.ps1
        throw 'Accepted corrupt checksum manifest'
    } catch {
        if ($_.Exception.Message -notmatch 'Bad checksum') { throw }
    }
    Get-ChildItem "$fixture/*.zip" | ForEach-Object {
        "$((Get-FileHash $_.FullName).Hash.ToLowerInvariant())  $($_.Name)"
    } | Set-Content $sums
    & ./scripts/install.ps1
    $app = Get-Item "$env:LOCALAPPDATA/FartLab/*/desktop/Lab.exe"
    $env:FART_BIN = Join-Path (Split-Path (Split-Path $app.FullName -Parent) -Parent) 'cli/fart.exe'
    python scripts/smoke_desktop.py $app.FullName
    if ($LASTEXITCODE -ne 0) { throw 'Installed app failed smoke test' }
} finally {
    Remove-Item Env:FART_BIN -ErrorAction SilentlyContinue
    $env:LOCALAPPDATA = $originalLocal
    $env:Path = $originalPath
    Remove-Item -LiteralPath $fixture -Recurse -Force
}
