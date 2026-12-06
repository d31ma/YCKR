param(
    [string]$Dir = '',
    [string]$BaseUrl = ''
)

$ErrorActionPreference = 'Stop'

$YckrVersion = ''
$PinWindowsX64 = ''
$PinWindowsArm64 = ''

function Get-YckrBaseUrl {
    if ($BaseUrl) {
        return $BaseUrl.TrimEnd('/')
    }
    return 'https://github.com/d31ma/YCKR/releases/download'
}

function Get-YckrPlatform {
    $architecture = [string][System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    if ($architecture -eq 'Arm64') {
        return 'windows-arm64'
    }
    if ($architecture -eq 'X64') {
        return 'windows-x64'
    }
    throw "yckr installer: unsupported CPU: $architecture"
}

function Get-YckrPinnedChecksum {
    param([string]$Platform)
    switch ($Platform) {
        'windows-x64' { return $PinWindowsX64 }
        'windows-arm64' { return $PinWindowsArm64 }
    }
    return ''
}

function Test-YckrPinnedChecksum {
    param([string]$Checksum)
    return ($Checksum -match '^[0-9a-f]{64}$')
}

function Get-YckrReleasePin {
    param([string]$Platform)
    if (-not $YckrVersion) {
        throw 'yckr installer: this installer has no version pinned, so it is not a release build. Download install.ps1 from a YCKR release'
    }
    $pinned = Get-YckrPinnedChecksum -Platform $Platform
    if (-not $pinned) {
        throw "yckr installer: this installer has no SHA-256 pinned for $Platform. Nothing was installed"
    }
    if (-not (Test-YckrPinnedChecksum -Checksum $pinned)) {
        throw "yckr installer: the SHA-256 pinned for $Platform is not 64 lowercase hex digits. Nothing was installed"
    }
    return $pinned
}

function Get-YckrInstallDirectory {
    if ($Dir) {
        return $Dir
    }
    return (Join-Path $env:LOCALAPPDATA 'Programs\yckr')
}

function Get-YckrDownloadFile {
    param([string]$Url, [string]$Path)
    Invoke-WebRequest -Uri $Url -OutFile $Path -UseBasicParsing
}

function Get-YckrFileChecksum {
    param([string]$Path)
    return (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

function Get-YckrSidecarChecksum {
    param([string]$Path)
    $line = Get-Content -Path $Path -TotalCount 1
    return ($line.Trim() -split '\s+')[0].ToLowerInvariant()
}

function Test-YckrDownload {
    param([string]$Asset, [string]$Pinned, [string]$Downloaded, [string]$Sidecar)
    $actual = Get-YckrFileChecksum -Path $Downloaded
    $released = Get-YckrSidecarChecksum -Path $Sidecar
    if ($actual -ne $Pinned) {
        throw "yckr installer: SHA-256 mismatch with the pinned value for $Asset (pinned $Pinned, got $actual). Nothing was installed"
    }
    if ($actual -ne $released) {
        throw "yckr installer: SHA-256 mismatch with the release's $Asset.sha256 (released $released, got $actual). Nothing was installed"
    }
}

function Add-YckrToUserPath {
    param([string]$Directory)
    $current = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @()
    if ($current) {
        $entries = @($current -split ';' | Where-Object { $_ -ne '' })
    }
    if ($entries -contains $Directory) {
        Write-Host "$Directory is already on your user PATH."
        return
    }
    $updated = (@($entries) + $Directory) -join ';'
    [Environment]::SetEnvironmentVariable('Path', $updated, 'User')
    Write-Host "Added $Directory to your user PATH. This installer changed your user PATH. Open a new terminal to use yckr."
}

function Install-Yckr {
    $base = Get-YckrBaseUrl
    $platform = Get-YckrPlatform
    $asset = "yckr-$platform.exe"
    $pinned = Get-YckrReleasePin -Platform $platform
    $directory = Get-YckrInstallDirectory
    New-Item -ItemType Directory -Force -Path $directory | Out-Null

    $url = "$base/v$YckrVersion/$asset"
    $downloaded = Join-Path $directory ('.yckr.download.' + [guid]::NewGuid().ToString('N'))
    $sidecar = Join-Path $env:TEMP ('yckr-sidecar-' + [guid]::NewGuid().ToString('N') + '.sha256')
    try {
        Write-Host "Downloading $url"
        Get-YckrDownloadFile -Url $url -Path $downloaded
        Get-YckrDownloadFile -Url "$url.sha256" -Path $sidecar
        Test-YckrDownload -Asset $asset -Pinned $pinned -Downloaded $downloaded -Sidecar $sidecar
        Move-Item -Force -Path $downloaded -Destination (Join-Path $directory 'yckr.exe')
    } finally {
        Remove-Item -Force -ErrorAction SilentlyContinue -Path $downloaded, $sidecar
    }

    Write-Host "Installed yckr $YckrVersion to $directory\yckr.exe"
    & (Join-Path $directory 'yckr.exe') --version
    Add-YckrToUserPath -Directory $directory
}

Install-Yckr
