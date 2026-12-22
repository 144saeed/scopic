# ScOpic installer for Windows (§16.2).
#
#   irm https://github.com/144saeed/scopic/releases/latest/download/install.ps1 | iex
#
# Environment:
#   SCOPIC_VERSION        version to install, e.g. 0.1.0 (default: the latest release)
#   SCOPIC_INSTALL_DIR    where to put scopic.exe (default: %LOCALAPPDATA%\scopic\bin)
#   SCOPIC_DOWNLOAD_BASE  release download URL prefix (testing and mirrors)
#
# Downloads the release zip for this machine, checks it against SHA256SUMS, copies
# the binary and adds its folder to the user PATH. No administrator rights needed.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Repo = '144saeed/scopic'
$Base = if ($env:SCOPIC_DOWNLOAD_BASE) { $env:SCOPIC_DOWNLOAD_BASE } else { "https://github.com/$Repo/releases" }
$Dest = if ($env:SCOPIC_INSTALL_DIR) { $env:SCOPIC_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'scopic\bin' }

$arch = switch ($env:PROCESSOR_ARCHITECTURE) {
    'AMD64' { 'x86_64' }
    'ARM64' { 'aarch64' }
    default { throw "scopic-install: unsupported CPU $($env:PROCESSOR_ARCHITECTURE)" }
}
$target = "$arch-pc-windows-msvc"

$version = $env:SCOPIC_VERSION
if (-not $version) {
    $resp = Invoke-WebRequest -Uri "$Base/latest" -Method Head -MaximumRedirection 5 -UseBasicParsing
    $final = $resp.BaseResponse.ResponseUri
    if (-not $final) { $final = $resp.BaseResponse.RequestMessage.RequestUri }
    $version = ($final.AbsoluteUri -split '/v')[-1]
    if ($version -notmatch '^\d') { throw 'scopic-install: could not find the latest release (set SCOPIC_VERSION)' }
}
$version = $version.TrimStart('v')

$name = "scopic-$version-$target"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("scopic-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    Write-Host "scopic-install: downloading $name.zip"
    Invoke-WebRequest -Uri "$Base/download/v$version/$name.zip" -OutFile "$tmp\$name.zip" -UseBasicParsing
    Invoke-WebRequest -Uri "$Base/download/v$version/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing

    $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match " $([regex]::Escape($name)).zip$" }
    if (-not $line) { throw "scopic-install: $name.zip is not listed in SHA256SUMS" }
    $want = ($line -split ' ')[0].ToLower()
    $got = (Get-FileHash "$tmp\$name.zip" -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $want) { throw "scopic-install: checksum mismatch for $name.zip" }

    Expand-Archive -Path "$tmp\$name.zip" -DestinationPath $tmp -Force
    New-Item -ItemType Directory -Path $Dest -Force | Out-Null
    Copy-Item "$tmp\$name\scopic.exe" (Join-Path $Dest 'scopic.exe') -Force
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $Dest)) {
    [Environment]::SetEnvironmentVariable('Path', (($userPath, $Dest) -join ';').Trim(';'), 'User')
    Write-Host "scopic-install: added $Dest to your user PATH (open a new terminal)"
}
Write-Host "scopic-install: installed $(& (Join-Path $Dest 'scopic.exe') version)"
