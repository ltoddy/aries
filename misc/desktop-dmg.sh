#!/bin/bash
set -euo pipefail

INSTALL=false
if [[ "${1:-}" == --install ]]; then
    INSTALL=true
    shift
fi

TARGET=${1:-$(rustc -vV | awk '$1 == "host:" { print $2 }')}
METADATA=$(cargo metadata --no-deps --format-version 1 --locked)
TARGET_DIR=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<< "$METADATA")
VERSION=$(python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "aries-desktop"))' <<< "$METADATA")

cargo build --release --locked --target "$TARGET" -p aries-cli -p aries-desktop

BINARY_DIR="$TARGET_DIR/$TARGET/release"
BUNDLE_DIR="$TARGET_DIR/bundle"
APP_BUNDLE="$BUNDLE_DIR/Aries Desktop.app"
INFO_PLIST="$APP_BUNDLE/Contents/Info.plist"
DMG_PATH="${2:-$BUNDLE_DIR/Aries-Desktop-$VERSION.dmg}"

rm -rf "$APP_BUNDLE"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources"
install -m 755 "$BINARY_DIR/aries-desktop" "$APP_BUNDLE/Contents/MacOS/aries-desktop"
install -m 755 "$BINARY_DIR/aries" "$APP_BUNDLE/Contents/MacOS/aries"
install -m 644 "apps/aries-desktop/assets/aries.icns" "$APP_BUNDLE/Contents/Resources/aries.icns"

install -m 644 "apps/aries-desktop/Info.plist" "$INFO_PLIST"
plutil -insert CFBundleIconFile -string "aries.icns" "$INFO_PLIST"
plutil -insert CFBundlePackageType -string APPL "$INFO_PLIST"
plutil -insert CFBundleInfoDictionaryVersion -string "6.0" "$INFO_PLIST"
plutil -insert CFBundleShortVersionString -string "$VERSION" "$INFO_PLIST"
plutil -insert CFBundleVersion -string "$VERSION" "$INFO_PLIST"

MINOS=$(
    for binary in aries-desktop aries; do
        xcrun vtool -show-build "$BINARY_DIR/$binary"
    done | awk '$1 == "cmd" { legacy = ($2 == "LC_VERSION_MIN_MACOSX") }
                $1 == "minos" || (legacy && $1 == "version") { print $2 }' | sort -V | tail -n 1
)
if [[ -z "$MINOS" ]]; then
    printf 'Could not determine minimum macOS version for %s\n' "$TARGET" >&2
    exit 1
fi
plutil -insert LSMinimumSystemVersion -string "$MINOS" "$INFO_PLIST"
plutil -insert LSApplicationCategoryType -string public.app-category.developer-tools "$INFO_PLIST"
plutil -insert NSHighResolutionCapable -bool true "$INFO_PLIST"
plutil -insert NSSupportsAutomaticGraphicsSwitching -bool true "$INFO_PLIST"

printf 'APPL????' > "$APP_BUNDLE/Contents/PkgInfo"
plutil -lint "$INFO_PLIST"

codesign --force --sign - "$APP_BUNDLE/Contents/MacOS/aries"
codesign --force --sign - "$APP_BUNDLE"
codesign --verify --deep --strict --verbose=2 "$APP_BUNDLE"

if [[ "$INSTALL" == true ]]; then
    INSTALL_DIR="$HOME/Applications"
    INSTALL_APP="$INSTALL_DIR/Aries Desktop.app"
    if [[ -L "$INSTALL_APP" || ( -e "$INSTALL_APP" && ! -d "$INSTALL_APP" ) ]]; then
        printf 'Refusing to replace non-directory or symbolic link: %s\n' "$INSTALL_APP" >&2
        exit 1
    fi
    mkdir -p "$INSTALL_DIR"
    stage=$(mktemp -d "$INSTALL_DIR/.aries-install.XXXXXX")
    trap 'rm -rf "$stage"' EXIT
    ditto "$APP_BUNDLE" "$stage/Aries Desktop.app"
    codesign --verify --deep --strict "$stage/Aries Desktop.app"
    if [[ -d "$INSTALL_APP" ]]; then
        mv "$INSTALL_APP" "$stage/previous.app"
    fi
    if ! mv "$stage/Aries Desktop.app" "$INSTALL_APP"; then
        if [[ -d "$stage/previous.app" ]] && ! mv "$stage/previous.app" "$INSTALL_APP"; then
            trap - EXIT
            printf 'Previous installation saved at: %s\n' "$stage/previous.app" >&2
        fi
        exit 1
    fi
    printf 'Installed: %s\n' "$INSTALL_APP"
    exit 0
fi

mkdir -p "$(dirname "$DMG_PATH")"
stage=$(mktemp -d "$BUNDLE_DIR/.dmg.XXXXXX")
trap 'rm -rf "$stage"' EXIT

ditto "$APP_BUNDLE" "$stage/Aries Desktop.app"
ln -s /Applications "$stage/Applications"

hdiutil create -volname "Aries Desktop" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$DMG_PATH"
hdiutil verify "$DMG_PATH"

printf 'DMG: %s\n' "$DMG_PATH"