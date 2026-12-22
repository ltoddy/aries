$ErrorActionPreference = 'Stop'

cargo build --locked -p aries-cli -p aries-desktop
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$metadataJson = cargo metadata --no-deps --format-version 1 --locked
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

$metadata = $metadataJson | ConvertFrom-Json
$targetDir = $metadata.target_directory
$desktopExe = Join-Path $targetDir 'debug\aries-desktop.exe'

& $desktopExe
exit $LASTEXITCODE
