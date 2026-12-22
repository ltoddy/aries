$ErrorActionPreference = 'Stop'

cargo build --release --locked -p aries-cli -p aries-desktop
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$metadataJson = cargo metadata --no-deps --format-version 1 --locked
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$metadata = $metadataJson | ConvertFrom-Json
$binaryDir = Join-Path $metadata.target_directory 'release'
$installDir = Join-Path $env:LOCALAPPDATA 'Aries Desktop'

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Copy-Item -Force (Join-Path $binaryDir 'aries-desktop.exe') (Join-Path $installDir 'aries-desktop.exe')
Copy-Item -Force (Join-Path $binaryDir 'aries.exe') (Join-Path $installDir 'aries.exe')

$installedExe = Join-Path $installDir 'aries-desktop.exe'
Write-Output "Installed: $installedExe"
