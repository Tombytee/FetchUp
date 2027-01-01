# FetchUp installer for Windows.
# Usage:  irm https://raw.githubusercontent.com/Tombytee/FetchUp/main/install.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'   # Windows PowerShell downloads far faster without the bar
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'FetchUp needs 64-bit Windows.' }

    $releases = 'https://github.com/Tombytee/FetchUp/releases'
    $info = Invoke-RestMethod "$releases/latest/download/latest.json" -UseBasicParsing
    if ($info -is [string]) { $info = $info.TrimStart([char]0xFEFF) | ConvertFrom-Json }

    $setup = Join-Path $env:TEMP $info.installer.name
    try {
        Write-Host "Downloading FetchUp $($info.version)..."
        Invoke-WebRequest "$releases/download/$($info.tag)/$($info.installer.name)" -OutFile $setup -UseBasicParsing

        if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne $info.installer.sha256) {
            throw 'SHA-256 mismatch. Installation stopped.'
        }

        Write-Host 'Installing...'
        $run = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
        if ($run.ExitCode -ne 0) { throw "Installer failed (code $($run.ExitCode))." }
        Write-Host 'FetchUp installed. Open it from the Start menu.' -ForegroundColor Green
    }
    finally {
        Remove-Item $setup -ErrorAction SilentlyContinue
    }
}
