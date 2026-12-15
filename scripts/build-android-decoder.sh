#!/bin/bash
# Rebuild libVLC for Android from VideoLAN's pinned sources, without GPL code.
# It runs in VideoLAN's own build image: see .github/workflows/android-decoder.yml.
# With --prepare-only: the sources, the list of what is left out and the Java side
# of the library, in a few minutes. Without: the sources and the native library.
#
# The library VideoLAN publishes for Android is built with its GPL parts (disc
# navigation, Lua). Its build script also knows an LGPL configuration, which is
# the one Apple TV uses: contribs without GPL code, and here neither Lua nor the
# VLC modules that are themselves under the GPL.
set -euo pipefail

usage() {
    echo "Usage: $0 [--prepare-only] EMPTY_WORK_DIRECTORY arm|arm64" >&2
    exit 2
}

prepare_only=no
if [[ ${1:-} == --prepare-only ]]; then
    prepare_only=yes
    shift
fi
[[ $# == 2 && -n $1 && $1 != -* ]] || usage
case $2 in
    arm) abi=armeabi-v7a triple=arm-linux-androideabi ;;
    arm64) abi=arm64-v8a triple=aarch64-linux-android ;;
    *) usage ;;
esac
arch=$2

repo=$(cd "$(dirname "$0")/.." && pwd -P)
mkdir -p "$1"
work=$(cd "$1" && pwd -P)
# Upstream passes some build paths unquoted to make.
if [[ "$work" =~ [[:space:]] || -n $(ls -A "$work") ]]; then
    echo "Le répertoire de travail doit être vide et son chemin sans espaces : $work" >&2
    exit 2
fi
wrapper="$work/libvlcjni"
vlc="$wrapper/vlc"
artifacts="$work/artifacts"
licences="$repo/scripts/android-decoder-licences.py"
notices="$repo/scripts/collect-android-decoder-notices.py"
wrapper_commit=0c32e70aff29b01a67f5c734f9f7fd72070bbe7b
vlc_commit=84177b2273abc5c4300234e6e18b55a4d2dd5a03
wrapper_git=${FLUX_LIBVLCJNI_GIT:-https://code.videolan.org/videolan/libvlcjni.git}
vlc_git=${FLUX_VLC_GIT:-https://code.videolan.org/videolan/vlc.git}
# What VLC's contribs name GPL: none of them may be installed.
gpl_contribs="a52 aribb24 asdcplib dca dvdnav dvdread faad2 libmpeg2 mad postproc samplerate sidplay2 vncclient x262 x264 x265"

fetch_source() {
    local url=$1 dest=$2 revision=$3
    git init --quiet "$dest"
    git -C "$dest" remote add origin "$url"
    GIT_TERMINAL_PROMPT=0 git -C "$dest" fetch --no-tags --depth=1 origin "$revision"
    git -C "$dest" checkout --quiet --detach FETCH_HEAD
    [[ $(git -C "$dest" rev-parse HEAD) == "$revision" ]]
}

sha256() {
    sha256sum "$1" 2>/dev/null | cut -d' ' -f1 || shasum -a 256 "$1" | cut -d' ' -f1
}

prepare() {
    mkdir "$artifacts"
    receipt="$artifacts/source-receipt.txt"
    local ndk=absent
    [[ -n ${ANDROID_NDK:-} && -f $ANDROID_NDK/source.properties ]] &&
        ndk=$(sed -n 's/^Pkg.Revision *= *//p' "$ANDROID_NDK/source.properties")
    printf 'abi=%s\nlibvlcjni=%s\nvlc=%s\nndk=%s\nimage=%s\ncontribs=LGPL version 3 with advertisement clauses (--license l)\n' \
        "$abi" "$wrapper_commit" "$vlc_commit" "$ndk" "${FLUX_BUILD_IMAGE:-absent}" | tee "$receipt"
    fetch_source "$wrapper_git" "$wrapper" "$wrapper_commit"
    # The VLC commit VideoLAN tested this wrapper with.
    grep -qx "VLC_TESTED_HASH=$vlc_commit" "$wrapper/buildsystem/get-vlc.sh"
    fetch_source "$vlc_git" "$vlc" "$vlc_commit"

    # VideoLAN's Android patches, applied as its get-vlc.sh applies them.
    local patch
    for patch in "$wrapper"/libvlc/patches/*.patch; do
        printf 'patch[%s]=%s\n' "$(basename "$patch")" "$(sha256 "$patch")" >> "$receipt"
    done
    git -C "$vlc" -c user.name="FLUX IPTV" -c user.email="build@flux.invalid" -c commit.gpgsign=false \
        am --quiet --message-id --committer-date-is-author-date "$wrapper"/libvlc/patches/*.patch
    printf 'patched_vlc=%s\n' "$(git -C "$vlc" rev-parse HEAD)" >> "$receipt"

    # The modules of this VLC tree that are under the GPL are kept out of the library.
    python3 "$licences" modules "$vlc" > "$artifacts/gpl-modules.txt"
    python3 - "$wrapper/buildsystem/compile-libvlc.sh" "$artifacts/gpl-modules.txt" <<'PY'
import sys
from pathlib import Path

script, listing = Path(sys.argv[1]), Path(sys.argv[2])
names = [line.split()[0] for line in listing.read_text().splitlines() if line.strip()]
text = script.read_text()
# VLC's Lua module and the scripts it runs are under the GPL.
lua = "    --enable-lua \\\n"
if text.count(lua) != 2:
    raise SystemExit("compile-libvlc.sh : les deux options Lua attendues ne sont plus là")
text = text.replace(lua, "    --disable-lua \\\n")
blacklist = 'VLC_MODULE_BLACKLIST="\n'
if text.count(blacklist) != 1:
    raise SystemExit("compile-libvlc.sh : la liste des modules écartés n'est plus là")
text = text.replace(blacklist, blacklist + "".join(f"    {name}\n" for name in names))
script.write_text(text)
PY
    git -C "$wrapper" diff > "$artifacts/libvlcjni-build.diff"
    printf 'gpl_modules_excluded=%s\nbuild_diff_sha256=%s\n' \
        "$(wc -l < "$artifacts/gpl-modules.txt" | tr -d ' ')" "$(sha256 "$artifacts/libvlcjni-build.diff")" >> "$receipt"
}

build_java() {
    # The Java side of the library: VideoLAN's own Gradle build, as in its CI.
    if ! command -v gradle >/dev/null; then
        echo "gradle absent : classes Java non construites" | tee -a "$receipt"
        return 1
    fi
    # The repositories Gradle reads sometimes turn a build machine away for a minute.
    local attempt
    for attempt in 1 2 3 4; do
        if (cd "$wrapper" && GRADLE_USER_HOME="$work/gradle-home" ANDROID_USER_HOME="$work/android-home" GRADLE_ABI="$abi" \
                gradle --no-daemon :libvlc:assembleRelease); then
            break
        fi
        if [[ $attempt == 4 ]]; then
            echo "Gradle n'a pas construit la bibliothèque Java" >&2
            exit 1
        fi
        sleep $((attempt * 90))
    done
    local aar
    aar=$(find "$wrapper/libvlc/build/outputs/aar" -name '*.aar' | sort | head -1)
    [[ -n $aar ]]
    # A class whose source carries a GPL header leaves the archive: FLUX provides its own.
    python3 "$licences" java "$wrapper/libvlc/src" > "$artifacts/gpl-java.txt"
    python3 - "$aar" "$artifacts/gpl-java.txt" "$artifacts/libvlc-classes.jar" <<'PY'
import io
import sys
import zipfile
from pathlib import Path

aar, listing, output = map(Path, sys.argv[1:])
# Only package paths appear in the JAR, without Gradle's source set prefix.
removed = {line.removeprefix("main/java/")[:-len(".java")]
           for line in listing.read_text().splitlines() if line.endswith(".java")}
# The application provides this class itself, even if an upstream header changes.
removed.add("org/videolan/libvlc/RendererDiscoverer")
with zipfile.ZipFile(aar) as archive:
    classes = archive.read("classes.jar")
kept = 0
with zipfile.ZipFile(io.BytesIO(classes)) as source, zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as target:
    for entry in source.infolist():
        if any(entry.filename == f"{name}.class" or entry.filename.startswith(f"{name}$") for name in removed):
            print("classe retirée :", entry.filename)
            continue
        target.writestr(entry, source.read(entry))
        kept += entry.filename.endswith(".class")
if kept < 50:
    raise SystemExit(f"Seulement {kept} classes dans la bibliothèque Java")
print(kept, "classes Java gardées")
PY
    printf 'java_gpl_sources_removed=%s\nlibvlc_classes_sha256=%s\n' \
        "$(tr '\n' ' ' < "$artifacts/gpl-java.txt")" "$(sha256 "$artifacts/libvlc-classes.jar")" >> "$receipt"
}

build_native() {
    (cd "$wrapper" && ./buildsystem/compile-libvlc.sh -a "$arch" --license l --release)
    local build_dir="$vlc/build-android-$triple" contrib="$vlc/contrib/contrib-android-$triple"
    local libraries="$wrapper/libvlc/jni/libs/$abi" library package ffmpeg audit=passed

    mkdir -p "$artifacts/jni/$abi"
    for library in libvlc.so libvlcjni.so libc++_shared.so; do
        cp "$libraries/$library" "$artifacts/jni/$abi/"
        printf '%s_sha256=%s\n' "$library" "$(sha256 "$artifacts/jni/$abi/$library")" >> "$receipt"
    done
    ls -l "$artifacts/jni/$abi"

    # The contribs were configured without GPL code, and none of the GPL ones was installed.
    if [[ ! -f $contrib/config.mak || ! -s $contrib/config.mak ]]; then
        echo "Configuration des contribs absente ou vide" | tee -a "$receipt"
        audit=failed
    elif grep -Eq '^[[:space:]]*GPL[[:space:]]*:?=' "$contrib/config.mak"; then
        echo "Les contribs ont été configurées avec du code GPL" | tee -a "$receipt"
        audit=failed
    elif [[ $? != 1 ]]; then
        echo "Lecture de la configuration des contribs impossible" | tee -a "$receipt"
        audit=failed
    fi
    for package in $gpl_contribs; do
        if [[ -e $contrib/.$package ]]; then
            echo "Contrib sous GPL installée : $package" | tee -a "$receipt"
            audit=failed
        fi
    done
    if ! ffmpeg=$(grep -rhE --include=config.h 'define[[:space:]]+FFMPEG_LICENSE' "$contrib" | sort -u); then
        audit=failed
    fi
    printf 'ffmpeg=%s\n' "$ffmpeg" >> "$receipt"
    if [[ -z $ffmpeg || $ffmpeg == *nonfree* ]] ||
        grep -Evq '^[[:space:]]*#define[[:space:]]+FFMPEG_LICENSE[[:space:]]+"LGPL( version [^"]+)?"[[:space:]]*$' <<< "$ffmpeg"; then
        echo "Licence de FFmpeg inattendue" | tee -a "$receipt"
        audit=failed
    fi
    python3 "$licences" verify "$vlc" "$build_dir" "$artifacts/gpl-audit-files.json" > "$artifacts/gpl-audit.txt" || audit=failed
    cat "$artifacts/gpl-audit.txt"
    ls "$contrib" > "$artifacts/contrib-tree.txt"
    python3 "$notices" "$wrapper" "$triple" "$artifacts/ThirdPartyNotices.txt" >> "$receipt" || audit=failed
    # FLUX only takes a library whose receipt says this.
    printf 'audit=%s\n' "$audit" >> "$receipt"
    [[ $audit == passed ]]
}

build() {
    # The receipt is shown however it ends. Each step is called on its own: behind « || », bash no
    # longer stops at the first command that fails, and the receipt could say « passed » all the same.
    trap 'cat "$receipt" || true' EXIT
    prepare
    if [[ $prepare_only == yes ]]; then
        build_java
    else
        build_native
    fi
}

build 2>&1 | tee "$work/build.log"
