# Builds the gallery for Windows from a release build (which reads none of the WEFT_* variables
# of development), as a zip with no installer, `dist\weft-gallery-<version>-windows-x64.zip`:
#
#   powershell -File scripts\bundle-windows.ps1
#
# The program carries its icon and its manifest (per-monitor DPI, long paths, Windows 10 and
# later) as resources, which gallery\build.rs writes, so unzipping it anywhere is all there is to
# do. The zip also holds the icon as a file, for a shortcut, and a note.
#
# An unsigned program is stopped by SmartScreen the first time it runs ("More info", "Run
# anyway"). To sign it, set these, and the program is signed before it is zipped:
#
#   WEFT_SIGN_PFX       the certificate file (.pfx) of a code signing certificate
#   WEFT_SIGN_PASSWORD  its password (left out when it has none)
#   WEFT_SIGN_TIMESTAMP the address of a timestamp server (default http://timestamp.digicert.com)
#
# signtool.exe is the one of the Windows SDK, found on the PATH. WEFT_DIST (default `dist`) is
# the folder it makes things in.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$dist = if ($env:WEFT_DIST) { $env:WEFT_DIST } else { 'dist' }
$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([0-9.]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value

cargo build -p weft-gallery --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$exe = Join-Path $target 'release\weft-gallery.exe'

# A release build ignores the variables of development: this runs the program through a small
# script with one of them set, and looks for what it would have written.
$probe = Join-Path ([System.IO.Path]::GetTempPath()) ("weft-probe-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $probe | Out-Null
'expect page-structure w > 600' | Set-Content -Encoding ascii (Join-Path $probe 'probe.weft')
$env:WEFT_FRAME_TRACE = Join-Path $probe 'trace'
& $exe --script (Join-Path $probe 'probe.weft') | Out-Null
$ran = $LASTEXITCODE
Remove-Item Env:WEFT_FRAME_TRACE
if ($ran -ne 0) { throw 'the built program does not run its own first page' }
if ((Test-Path (Join-Path $probe 'trace')) -and ((Get-Item (Join-Path $probe 'trace')).Length -gt 0)) {
  throw 'the release build wrote a frame trace for WEFT_FRAME_TRACE'
}
Remove-Item -Recurse -Force $probe
Write-Host 'checked: the release build runs a script headless and ignores WEFT_FRAME_TRACE'

if ($env:WEFT_SIGN_PFX) {
  $stamp = if ($env:WEFT_SIGN_TIMESTAMP) { $env:WEFT_SIGN_TIMESTAMP } else { 'http://timestamp.digicert.com' }
  $sign = @('sign', '/fd', 'SHA256', '/f', $env:WEFT_SIGN_PFX, '/tr', $stamp, '/td', 'SHA256')
  if ($env:WEFT_SIGN_PASSWORD) { $sign += @('/p', $env:WEFT_SIGN_PASSWORD) }
  signtool @sign $exe
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  signtool verify /pa $exe
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$name = "weft-gallery-$version-windows-x64"
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage 'weft-gallery.exe')
Copy-Item 'gallery\assets\icon\weft.ico' (Join-Path $stage 'weft.ico')
@"
Weft Gallery $version

Run weft-gallery.exe. There is nothing to install and nothing is written outside this folder
except the window's remembered place. weft.ico is the icon, for a shortcut.
"@ | Set-Content -Encoding utf8 (Join-Path $stage 'README.txt')

$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "built $zip"
