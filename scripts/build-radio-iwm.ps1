# Builds the Intel Wireless-AC 9560 (9000-series, 8086:A370) probe, radio daemon
# and offline self-test into build\iwmradio, then stages the firmware and its license.
# Links statically against the MSVC runtime (/MT).
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\toolchain.ps1"

$repo = Split-Path $PSScriptRoot -Parent
$tools = Initialize-Toolchain
$src = Join-Path $repo 'iwmradio'
$fwSource = Join-Path $repo 'third_party\linux-firmware-iwm9000'
$fwFiles = 'iwlwifi-9000-pu-b0-jf-b0-46.ucode', 'LICENCE.iwlwifi_firmware'
foreach ($file in $fwFiles) {
  if (-not (Test-Path -LiteralPath (Join-Path $fwSource $file) -PathType Leaf)) {
    throw "$file missing in $fwSource. Run scripts\fetch-deps.ps1 -IwmOnly."
  }
}
if (-not (Test-Path (Join-Path $src 'CMakeLists.txt'))) {
  throw "iwmradio sources missing at $src."
}

$build = Join-Path $repo 'build\iwmradio'
& $tools.CMake -S $src -B $build -G Ninja `
  "-DCMAKE_MAKE_PROGRAM=$($tools.Ninja)" `
  "-DCMAKE_CXX_COMPILER=$($tools.Cl)" `
  -DCMAKE_BUILD_TYPE=Release `
  -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded
if ($LASTEXITCODE -ne 0) { throw "cmake configure failed ($LASTEXITCODE)" }

& $tools.CMake --build $build
if ($LASTEXITCODE -ne 0) { throw "build failed ($LASTEXITCODE)" }

$selftest = Join-Path $build 'iwm_selftest.exe'
if (-not (Test-Path $selftest)) { throw "expected self-test missing: $selftest" }
& $selftest --fw-dir $fwSource
if ($LASTEXITCODE -ne 0) { throw 'iwm self-test failed' }

$probe = Join-Path $build 'iwm_probe.exe'
if (-not (Test-Path $probe)) { throw "expected probe missing: $probe" }
$radio = Join-Path $build 'nekodrop-radio-iwm.exe'
if (-not (Test-Path $radio)) { throw "expected daemon missing: $radio" }

$fwDest = Join-Path $build 'firmware'
New-Item -ItemType Directory -Force $fwDest | Out-Null
foreach ($file in $fwFiles) {
  Copy-Item -LiteralPath (Join-Path $fwSource $file) -Destination $fwDest -Force
}
Get-ChildItem $build -Filter *.exe | Select-Object Name, Length
