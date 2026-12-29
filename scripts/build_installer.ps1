<#
.SYNOPSIS
    Builds release binary, stages a portable ZIP, and compiles the Inno Setup 6 installer
    for Mapveil Level Design (Windows x64).

.EXAMPLE
    .\scripts\build_installer.ps1
    .\scripts\build_installer.ps1 -SkipBuild
    .\scripts\build_installer.ps1 -PortableOnly
#>
param(
    [switch]$SkipBuild,
    [switch]$PortableOnly
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$cargoToml = Join-Path $repoRoot "Cargo.toml"
$issPath = Join-Path $repoRoot "installer\mapveil.iss"
$distDir = Join-Path $repoRoot "dist"
$releaseExe = Join-Path $repoRoot "target\release\mapveil.exe"

# Read workspace version from Cargo.toml
$versionMatch = Select-String -Path $cargoToml -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionMatch) {
    throw "Could not read workspace version from $cargoToml"
}
$version = $versionMatch.Matches[0].Groups[1].Value
Write-Host "Mapveil version: $version"

# Verify required installer assets exist
$requiredFiles = @(
    "assets\branding\app_icon.ico",
    "assets\file_icons\mvproj.ico",
    "assets\file_icons\mvw.ico",
    "assets\file_icons\mvlevel.ico",
    "assets\file_icons\mvl.ico",
    "assets\file_icons\mvt.ico",
    "assets\file_icons\mve.ico",
    "assets\file_icons\mvn.ico",
    "installer\mapveil.iss",
    "installer\THIRD_PARTY_NOTICES.txt"
)
foreach ($rel in $requiredFiles) {
    $full = Join-Path $repoRoot $rel
    if (-not (Test-Path $full)) {
        throw "Missing required installer file: $rel"
    }
}

# Build release binary
if (-not $SkipBuild) {
    Write-Host "Building release binary (cargo build --release -p mv_app)..."
    Push-Location $repoRoot
    try {
        cargo build --release -p mv_app
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release -p mv_app failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path $releaseExe)) {
    throw "Release binary not found at $releaseExe"
}

# Stage portable folder & zip
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
$portableDir = Join-Path $distDir "portable"
$portableZip = Join-Path $distDir "Mapveil-Portable-$version-x64.zip"
if (Test-Path $portableDir) { Remove-Item -Recurse -Force $portableDir }
New-Item -ItemType Directory -Path (Join-Path $portableDir "assets\file_icons") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $portableDir "assets\branding") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $portableDir "licenses") -Force | Out-Null

Copy-Item $releaseExe -Destination (Join-Path $portableDir "mapveil.exe") -Force
Copy-Item (Join-Path $repoRoot "assets\file_icons\*.ico") -Destination (Join-Path $portableDir "assets\file_icons") -Force
Copy-Item (Join-Path $repoRoot "assets\branding\app_icon.ico") -Destination (Join-Path $portableDir "assets\branding\app_icon.ico") -Force
Copy-Item (Join-Path $repoRoot "installer\THIRD_PARTY_NOTICES.txt") -Destination (Join-Path $portableDir "licenses") -Force
Copy-Item (Join-Path $repoRoot "assets\fonts\LICENSE-*.txt") -Destination (Join-Path $portableDir "licenses") -Force
Copy-Item (Join-Path $repoRoot "assets\fonts\*OFL*.txt") -Destination (Join-Path $portableDir "licenses") -Force
Copy-Item (Join-Path $repoRoot "scripts\register_file_associations.ps1") -Destination (Join-Path $portableDir "register_file_associations.ps1") -Force

if (Test-Path $portableZip) { Remove-Item -Force $portableZip }
Compress-Archive -Path "$portableDir\*" -DestinationPath $portableZip -CompressionLevel Optimal
Write-Host "Portable archive created: $portableZip"

if ($PortableOnly) {
    exit 0
}

# Locate Inno Setup 6 compiler (ISCC.exe)
$iscc = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue
if (-not $iscc) {
    $candidates = @(
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    )
    $iscc = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}

if (-not $iscc) {
    Write-Warning "Inno Setup 6 (ISCC.exe) is not installed on this machine."
    Write-Host "Install it with:  winget install JRSoftware.InnoSetup"
    Write-Host "Then re-run:      .\scripts\build_installer.ps1 -SkipBuild"
    exit 0
}

Write-Host "Compiling Inno Setup installer with $iscc ..."
& $iscc "/DMyAppVersion=$version" $issPath
if ($LASTEXITCODE -ne 0) {
    throw "ISCC failed with exit code $LASTEXITCODE"
}

Write-Host "Installer created in: $distDir\Mapveil-Setup-$version-x64.exe"
