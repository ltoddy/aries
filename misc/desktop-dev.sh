#!/bin/bash
set -euo pipefail

cargo build --locked -p aries-cli -p aries-desktop
target_dir=$(cargo metadata --no-deps --format-version 1 --locked | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
app="$target_dir/dev/Aries Desktop Dev.app"
bin="$app/Contents/MacOS"
plist="$app/Contents/Info.plist"
mkdir -p "$bin"
install -m 755 "$target_dir/debug/aries-desktop" "$bin/aries-desktop"
install -m 755 "$target_dir/debug/aries" "$bin/aries"
install -m 644 apps/aries-desktop/Info.plist "$plist"
plutil -replace CFBundleIdentifier -string com.ltoddy.aries-desktop.dev "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
codesign --force --sign - "$bin/aries"
codesign --force --sign - "$app"
exec "$bin/aries-desktop"
