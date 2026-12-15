# Install the latest agent-guard release on Windows.
$Repo = "Low-Zi-Hong/agent-guard"
$Asset = "agent-guard-windows-x86_64.exe"
$Url = "https://github.com/$Repo/releases/latest/download/$Asset"

if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
    throw "LOCALAPPDATA is not set; cannot determine the install directory."
}

$InstallDir = Join-Path $env:LOCALAPPDATA "agent-guard\bin"
$Target = Join-Path $InstallDir "agent-guard.exe"
$Download = Join-Path $InstallDir "agent-guard.download.exe"

try {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

    Write-Host "Downloading $Asset..."
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $request = @{
        Uri = $Url
        OutFile = $Download
        ErrorAction = "Stop"
    }
    if ($PSVersionTable.PSVersion.Major -lt 6) {
        $request.UseBasicParsing = $true
    }
    Invoke-WebRequest @request
    Unblock-File -Path $Download -ErrorAction SilentlyContinue

    $version = (& $Download --version 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) {
        throw "the downloaded binary exited with code $LASTEXITCODE."
    }
    Move-Item -Force -Path $Download -Destination $Target
} catch {
    Remove-Item -Force -Path $Download -ErrorAction SilentlyContinue
    throw "Failed to install agent-guard: $($_.Exception.Message)"
}

$normalizedInstallDir = $InstallDir.TrimEnd("\")
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$entries = @()
if (-not [string]::IsNullOrWhiteSpace($userPath)) {
    $entries = @($userPath -split ";" | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
}
$inUserPath = @($entries | Where-Object { $_.TrimEnd("\") -ieq $normalizedInstallDir }).Count -gt 0
if ($inUserPath) {
    Write-Host "$InstallDir is already in your user PATH."
} else {
    $newPath = if ($entries.Count -gt 0) {
        ($entries -join ";") + ";" + $InstallDir
    } else {
        $InstallDir
    }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
    Write-Host "Added $InstallDir to your user PATH."
}

$sessionEntries = @($env:Path -split ";" | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
$inSessionPath = @($sessionEntries | Where-Object { $_.TrimEnd("\") -ieq $normalizedInstallDir }).Count -gt 0
if (-not $inSessionPath) {
    if ([string]::IsNullOrWhiteSpace($env:Path)) {
        $env:Path = $InstallDir
    } else {
        $env:Path = $env:Path.TrimEnd(";") + ";" + $InstallDir
    }
    Write-Host "Updated PATH for this PowerShell session."
}

Write-Host ""
Write-Host "agent-guard installed successfully."
Write-Host "  Binary:  $Target"
Write-Host "  Version: $version"
Write-Host ""
Write-Host "Open a new terminal if 'agent-guard' is not recognized."
