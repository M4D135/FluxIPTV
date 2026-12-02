#!/bin/bash
# Rebuild the device-only VLCKit used by a FLUX tvOS Store archive.
set -euo pipefail

usage() {
    echo "Usage: $0 [--prepare-only] EMPTY_WORK_DIRECTORY" >&2
    exit 2
}

prepare_only=no
if [[ ${1:-} == --prepare-only ]]; then
    prepare_only=yes
    shift
fi
[[ $# == 1 && -n $1 && $1 != -* ]] || usage

repo=$(cd "$(dirname "$0")/.." && pwd -P)
vendor="$repo/vendor/vlckit-tvos"
mkdir -p "$1"
work=$(cd "$1" && pwd -P)
# Upstream passes some build paths unquoted to make and xcodebuild.
if [[ "$work" =~ [[:space:]] || -n $(ls -A "$work") ]]; then
    echo "Le répertoire de travail doit être vide et son chemin sans espaces : $work" >&2
    exit 2
fi
wrapper="$work/VLCKit"
vlc="$wrapper/libvlc/vlc"
artifacts="$work/artifacts"
manifest="$vendor/PrivacyInfo.xcprivacy"
resource_patch="$repo/scripts/patches/vlckit-privacy-resource.patch"
wrapper_commit=7f98c70f9f0c11fbdf828220890bd6280361ae99
vlc_commit=f7caf7922478f6cb7f1654b813d0c462d3e86f4a
make_sha256=dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3

fetch_source() {
    local name=$1 dest=$2 revision=$3
    git init --quiet "$dest"
    git -C "$dest" remote add origin "https://github.com/videolan/$name.git"
    GIT_TERMINAL_PROMPT=0 git -C "$dest" fetch --no-tags --depth=1 origin "$revision"
    git -C "$dest" checkout --quiet --detach FETCH_HEAD
    [[ $(git -C "$dest" rev-parse HEAD) == "$revision" ]]
}

build_host_make() {
    # Xcode's GNU make 3.81 and nested Ninja recipes share an anonymous pipe.
    # GNU make 4.4's named FIFO also works across Meson/CMake child processes.
    local archive="$work/make-4.4.1.tar.gz"
    curl --fail --location --retry 3 https://ftp.gnu.org/gnu/make/make-4.4.1.tar.gz -o "$archive"
    printf '%s  %s\n' "$make_sha256" "$archive" | shasum -a 256 --check
    tar -xzf "$archive" -C "$work"
    (
        cd "$work/make-4.4.1"
        ./configure --prefix="$work/host-tools" --disable-nls --without-guile --disable-dependency-tracking
        /usr/bin/make -j1 install
    )
}

install_pkg_config_macros() {
    # A runner may provide the pkg-config executable while our isolated aclocal
    # cannot find its macros. Use the same source and SHA-512 lock as VLC.
    local archive=pkg-config-0.28-1.tar.gz
    curl --fail --location --retry 3 "https://downloads.videolan.org/pub/contrib/pkgconfiglite/$archive" \
        -o "$work/$archive"
    (
        cd "$work"
        awk -v name="$archive" '$2 == name' "$vlc/extras/tools/SHA512SUMS" | shasum -a 512 --check
    )
    mkdir -p "$work/host-tools/share/aclocal"
    tar -xOzf "$work/$archive" pkg-config-lite-0.28-1/pkg.m4 > "$work/host-tools/share/aclocal/pkg.m4"
}

build() {
    mkdir "$artifacts"
    local receipt="$artifacts/source-receipt.txt"
    plutil -lint "$manifest"
    xcodebuild -version | tee "$receipt"
    printf 'sdk=appletvos%s\narch=arm64\nvlckit=%s\nvlc=%s\n' \
        "$(xcrun --sdk appletvos --show-sdk-version)" "$wrapper_commit" "$vlc_commit" >> "$receipt"
    fetch_source vlckit "$wrapper" "$wrapper_commit"
    fetch_source vlc "$vlc" "$vlc_commit"

    local patch
    for patch in "$wrapper"/libvlc/patches/*.patch \
            "$vendor/libvlc-tvos-filesystem.patch" "$vendor/libvlc-tvos-contribs.patch" \
            "$vendor/libvlc-tvos-xml.patch"; do
        git -C "$vlc" apply --index --whitespace=nowarn "$patch"
        printf 'patch[%s]=%s\n' "$(basename "$patch")" "$(shasum -a 256 "$patch" | cut -d' ' -f1)" >> "$receipt"
    done
    # Link neither the unused OpenCV analysis plugins nor their timing code.
    # Use the Apple build's own configuration, which includes the VLCKit patches.
    cat >> "$vlc/extras/package/apple/build.conf" <<'OPTIONS'

VLC_CONFIG_OPTIONS_TVOS+=( --disable-opencv )
VLC_CONTRIB_OPTIONS_TVOS+=( --disable-opencv4 )
OPTIONS
    git -C "$vlc" add extras/package/apple/build.conf
    # Set a stable libvlc changeset for src/revision.c and audit the complete tree.
    local source_date
    source_date=$(git -C "$vlc" show -s --format=%cI HEAD)
    GIT_AUTHOR_DATE="$source_date" GIT_COMMITTER_DATE="$source_date" \
        git -C "$vlc" -c user.name="FLUX IPTV" -c user.email="build@flux.invalid" \
        -c commit.gpgsign=false commit --quiet -m "Apply VLCKit and FLUX tvOS Store source patches"
    printf 'patched_vlc=%s\n' "$(git -C "$vlc" rev-parse HEAD)" >> "$receipt"

    git -C "$wrapper" apply --index "$resource_patch"
    cp "$manifest" "$wrapper/Resources/PrivacyInfo.xcprivacy"
    plutil -lint "$wrapper/VLCKit.xcodeproj/project.pbxproj"
    printf 'resource_patch_sha256=%s\nmanifest_sha256=%s\n' \
        "$(shasum -a 256 "$resource_patch" | cut -d' ' -f1)" \
        "$(shasum -a 256 "$manifest" | cut -d' ' -f1)" >> "$receipt"
    if [[ $prepare_only == yes ]]; then
        cat "$receipt"
        return
    fi

    build_host_make
    install_pkg_config_macros
    export MAKE="$work/host-tools/bin/make"
    export GNUMAKEFLAGS="--jobserver-style=fifo"
    export VLC_PATH="$work/host-tools/bin:${VLC_PATH:-$PATH}"
    export ACLOCAL_PATH="$work/host-tools/share/aclocal${ACLOCAL_PATH:+:$ACLOCAL_PATH}"
    printf 'gnu_make=4.4.1\ngnu_make_source_sha256=%s\n' "$make_sha256" >> "$receipt"
    printf 'pkg_m4_sha256=%s\n' "$(shasum -a 256 "$work/host-tools/share/aclocal/pkg.m4" | cut -d' ' -f1)" >> "$receipt"
    cd "$wrapper"
    export FLUX_TV_NOTICES_TOOL="$repo/scripts/collect-tv-decoder-notices.py"
    # The consuming app signs its embedded copy when exporting the Store archive.
    echo 'CODE_SIGNING_ALLOWED = NO' > "$work/FrameworkBuild.xcconfig"
    export XCODE_XCCONFIG_FILE="$work/FrameworkBuild.xcconfig"
    # -n keeps our patched checkout. The upstream tools and contrib build still
    # downloads its versioned sources and checks them against the pinned tree.
    bash ./compileAndBuildVLCKit.sh -n -t -r -v -a aarch64
    local xcframework="$wrapper/build/tvOS/VLCKit.xcframework"
    local framework="$xcframework/tvos-arm64/VLCKit.framework"
    local decoder="$framework/VLCKit"
    xcrun nm -arch arm64 -u -j "$decoder" > "$artifacts/undefined-symbols.txt"
    xcrun dwarfdump --uuid "$decoder" | tee -a "$receipt"
    python3 "$repo/scripts/check-store-tv-decoder-calls.py" "$xcframework/tvos-arm64" \
        | tee "$artifacts/required-reason-callers.txt"
    python3 - "$xcframework" "$repo/scripts/check-app-store-archive.py" "$manifest" <<'PY'
from pathlib import Path
import plistlib
import runpy
import sys

xcframework, audit, manifest = map(Path, sys.argv[1:])
with (xcframework / "Info.plist").open("rb") as stream:
    libraries = plistlib.load(stream)["AvailableLibraries"]
if len(libraries) != 1:
    raise SystemExit("Une unique slice tvOS appareil est attendue")
library = libraries[0]
expected = dict(LibraryIdentifier="tvos-arm64", LibraryPath="VLCKit.framework",
                SupportedArchitectures=["arm64"], SupportedPlatform="tvos")
if "SupportedPlatformVariant" in library or any(library.get(k) != v for k, v in expected.items()):
    raise SystemExit(f"Slice de distribution inattendue : {library}")
framework = xcframework / library["LibraryIdentifier"] / library["LibraryPath"]
runpy.run_path(str(audit))["verify_tvos_decoder"](framework, manifest)
PY
    printf 'decoder_sha256=%s\n' "$(shasum -a 256 "$decoder" | cut -d' ' -f1)" >> "$receipt"
    cmp "$wrapper/Resources/ThirdPartyNotices.txt" "$framework/ThirdPartyNotices.txt"
    cp "$framework/ThirdPartyNotices.txt" "$artifacts/"
    mv "$xcframework" "$artifacts/VLCKit.xcframework"
    cat "$receipt"
}

build 2>&1 | tee "$work/build.log"
