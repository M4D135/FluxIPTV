#!/bin/bash
# Embed the stable universal macOS framework from VideoLAN. Mobile uses its own package.
set -euo pipefail
archive=VLCKit-3.7.3-319ed2c0-79128878.tar.xz
digest=019afdae4e2e2d0f3ac325fac8f7ba0af25dca70b9d157df7d60db88e0be8e5d
cache="${HOME}/Library/Caches/FluxIPTV-Installer/VideoLAN"
mkdir -p "$cache" "$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH"
tmp=$(mktemp -d "$cache/.extract.XXXXXXXX")
stage=
trap 'rm -rf -- "$tmp"; if [[ -n $stage ]]; then rm -rf -- "$stage"; fi' EXIT
valid() { [[ -s "$1" ]] && [[ $(shasum -a 256 "$1" | cut -d' ' -f1) == "$digest" ]]; }
if ! valid "$cache/$archive"; then
    curl --fail --silent --show-error --location --retry 2 "https://download.videolan.org/pub/cocoapods/prod/$archive" -o "$tmp/download"
    valid "$tmp/download" || { echo "Empreinte du décodeur macOS incorrecte" >&2; exit 1; }
    mv -f "$tmp/download" "$cache/$archive"
fi
pkg="VLCKit - binary package"
framework="$pkg/VLCKit.xcframework/macos-arm64_x86_64/VLCKit.framework"
tar -xf "$cache/$archive" -C "$tmp" "$framework" "$pkg/COPYING.txt"
stage=$(mktemp -d "$TARGET_BUILD_DIR/.flux-decoder.XXXXXXXX")
dest="$stage/VLCKit.framework"
ditto "$tmp/$framework" "$dest"
cp "$tmp/$pkg/COPYING.txt" "$dest/Resources/COPYING.txt"
# Xcode's debug dylib and the release executable both use the framework runpath.
install_name_tool -id '@rpath/VLCKit.framework/Versions/A/VLCKit' "$dest/Versions/A/VLCKit"
codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" --timestamp=none "$dest"
python3 "$(dirname "$0")/replace_mac_framework.py" "$dest" "$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH/VLCKit.framework"
