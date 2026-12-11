# Makes Rust able to link Windows programs on a PC where it picks a Visual
# Studio install without the x64 C++ libraries. The symptom is:
#
#     LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'
#
# The script finds an install that has the libraries and writes its library
# folder to .cargo/local.toml. .cargo/config.toml includes that file and git
# ignores it. Run it again at any time; it changes nothing when linking works.

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$localConfig = Join-Path $root '.cargo\local.toml'

# Builds an empty program inside the repository, so the build uses the
# repository's Rust version and cargo configuration.
function Test-HostLink {
    $dir = Join-Path $root 'target\linktest'
    New-Item -ItemType Directory -Force (Join-Path $dir 'src') | Out-Null
    Set-Content (Join-Path $dir 'Cargo.toml') "[package]`nname = `"linktest`"`nversion = `"0.0.0`"`nedition = `"2024`"`n`n[workspace]`n"
    Set-Content (Join-Path $dir 'src\main.rs') 'fn main() {}'
    Push-Location $dir
    try {
        cmd /c 'cargo build --quiet >nul 2>&1'
        return $LASTEXITCODE -eq 0
    }
    finally {
        Pop-Location
    }
}

if (Test-HostLink) {
    Write-Host 'setup-windows: Rust links Windows programs. Nothing to do.'
    exit 0
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path $vswhere)) {
    throw 'setup-windows: no Visual Studio found. Install "Build Tools for Visual Studio" with the workload "Desktop development with C++".'
}

# Every install that has the x64 C++ tools, newest first.
$installs = & $vswhere -products * -sort -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
$libDir = $null
foreach ($install in $installs) {
    $versionFile = Join-Path $install 'VC\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt'
    if (-not (Test-Path $versionFile)) { continue }
    $version = (Get-Content $versionFile -TotalCount 1).Trim()
    $candidate = Join-Path $install "VC\Tools\MSVC\$version\lib\x64"
    if (Test-Path (Join-Path $candidate 'msvcrt.lib')) {
        $libDir = $candidate
        break
    }
}
if (-not $libDir) {
    throw 'setup-windows: no Visual Studio install has the x64 C++ libraries. Open Visual Studio Installer, choose Modify, and add the workload "Desktop development with C++".'
}

Set-Content $localConfig "# Written by tools/setup-windows.ps1. Not committed.`n[env]`nLIB = '$libDir'`n"
Write-Host "setup-windows: wrote $localConfig"
Write-Host "setup-windows: LIB = $libDir"

if (-not (Test-HostLink)) {
    throw 'setup-windows: linking still fails. Run "cargo build" in target\linktest to see the error.'
}
Write-Host 'setup-windows: Rust links Windows programs now.'
