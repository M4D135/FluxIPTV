#!/bin/bash
# Put the Android decoder where ports/android/build.sh expects it: libVLC as the
# "Rebuild Android decoder" workflow built it, without GPL code. Its three files
# (the Java side and one archive per processor) are named, with their SHA-256, in
# ports/android/decoder.lock; they are taken from a local directory or, when that
# file gives an address, fetched from it.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd -P)
lock="$repo/ports/android/decoder.lock"
dest=${FLUX_ANDROID_DECODER:-"$repo/build/AndroidDecoder"}
store=${1:-"$HOME/Library/Caches/FluxIPTV-Installer/Android"}
address=$(sed -n 's/^# *source: *//p' "$lock" | head -1)
parent=$(dirname "$dest")
base=$(basename "$dest")
case $base in ''|.|..|/) echo "Destination du décodeur invalide" >&2; exit 1 ;; esac
mkdir -p "$store" "$parent"
dest="$parent/$base"
work=$(mktemp -d "$parent/.flux-decoder.XXXXXXXX")
download=
locked=0
cleanup() {
    local status=$?
    trap - EXIT
    trap '' HUP INT TERM
    if [[ -n $download ]]; then rm -f -- "$download"; fi
    if [[ -d $work/previous && -d $work/out ]]; then
        if [[ -e $dest ]] || ! mv "$work/previous" "$dest"; then
            echo "Ancien décodeur conservé dans $work/previous" >&2
            work=
        fi
    fi
    if (( locked )); then rmdir "$dest.lock"; fi
    if [[ -n $work ]]; then rm -rf -- "$work"; fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

digest() { shasum -a 256 "$1" | cut -d' ' -f1; }
field() { awk -F= -v key="$1" '$1 == key {print $2}' "$receipt"; }
regular() { [[ -f $1 && -s $1 && ! -L $1 ]]; }

fetched=()
while read -r expected name || [[ -n $expected ]]; do
    case $expected in ''|'#'*) continue ;; esac
    [[ $expected =~ ^[0-9a-f]{64}$ && $name != */* ]] || exit 1
    case $name in
        libvlc-classes*.jar|android-decoder-arm64-v8a.tar.gz|android-decoder-armeabi-v7a.tar.gz) ;;
        *) echo "Fichier inattendu dans ports/android/decoder.lock : $name" >&2; exit 1 ;;
    esac
    file="$store/$name"
    if [[ ! -s $file || $(digest "$file") != "$expected" ]]; then
        if [[ -z $address ]]; then
            echo "Fichier du décodeur absent ou différent de son empreinte : $file" >&2
            exit 1
        fi
        download=$(mktemp "$store/.decoder.XXXXXXXX")
        curl --fail --silent --show-error --location --retry 2 "$address/$name" -o "$download"
        [[ $(digest "$download") == "$expected" ]] || { echo "Empreinte incorrecte : $name" >&2; exit 1; }
        mv -f "$download" "$file"
        download=
    fi
    fetched+=("$name")
done < "$lock"
[[ ${#fetched[@]} -eq 3 ]] || { echo "ports/android/decoder.lock incomplet ou ambigu" >&2; exit 1; }

mkdir -p "$work/out/jni" "$work/out/receipts" "$work/out/notices" "$work/out/audit"
sources=
for name in "${fetched[@]}"; do
    case $name in
        libvlc-classes*.jar)
            cp "$store/$name" "$work/out/libvlc-classes.jar" ;;
        android-decoder-*.tar.gz)
            abi=${name#android-decoder-}; abi=${abi%.tar.gz}
            mkdir "$work/$abi"
            tar -xzf "$store/$name" -C "$work/$abi"
            receipt="$work/$abi/source-receipt.txt"
            # Links to other archive entries would break when the files move apart.
            for proof in "$receipt" "$work/$abi/ThirdPartyNotices.txt" "$work/$abi/gpl-audit.txt"; do
                regular "$proof" || { echo "Justificatif absent ou invalide : $abi/${proof##*/}" >&2; exit 1; }
            done
            [[ ! -L $work/$abi/jni && ! -L $work/$abi/jni/$abi ]]
            # Only a library whose build found no GPL code in it.
            [[ $(field audit) == passed ]] || { echo "Le contrôle de licences a refusé la bibliothèque $abi" >&2; exit 1; }
            [[ $(field abi) == "$abi" ]]
            for library in libvlc.so libvlcjni.so libc++_shared.so; do
                file="$work/$abi/jni/$abi/$library"
                expected=$(field "${library}_sha256")
                regular "$file" && [[ $expected =~ ^[0-9a-f]{64}$ && $(digest "$file") == "$expected" ]] ||
                    { echo "Bibliothèque absente ou incorrecte : $abi/$library" >&2; exit 1; }
            done
            # Every processor has the same sources.
            for source in libvlcjni vlc patched_vlc; do
                [[ $(field "$source") =~ ^[0-9a-f]{40}$ ]]
            done
            these=$(grep -E '^(libvlcjni|vlc|patched_vlc)=' "$receipt" | sort | tr '\n' ' ')
            [[ -z $sources || $sources == "$these" ]] || { echo "Les bibliothèques ne viennent pas des mêmes sources" >&2; exit 1; }
            sources=$these
            mv "$work/$abi/jni/$abi" "$work/out/jni/$abi"
            mv "$receipt" "$work/out/receipts/$abi.txt"
            mv "$work/$abi/ThirdPartyNotices.txt" "$work/out/notices/$abi.txt"
            mv "$work/$abi/gpl-audit.txt" "$work/out/audit/$abi.txt" ;;
    esac
done
[[ -s $work/out/libvlc-classes.jar && -d $work/out/jni/arm64-v8a && -d $work/out/jni/armeabi-v7a ]]
# Only replace an empty directory or a previous decoder on the same volume.
mkdir "$dest.lock"
locked=1
[[ ! -L $dest ]]
if [[ -e $dest ]]; then
    [[ -d $dest ]]
    shopt -s dotglob nullglob
    for entry in "$dest"/*; do
        case ${entry##*/} in
            libvlc-classes.jar|jni|receipts|notices|audit)
                [[ -f $dest/libvlc-classes.jar && -d $dest/jni ]] || exit 1 ;;
            *) echo "Dossier de destination non réservé au décodeur : $dest" >&2; exit 1 ;;
        esac
    done
    mv "$dest" "$work/previous"
fi
mv "$work/out" "$dest"
echo "Décodeur Android prêt dans $dest : $(ls "$dest/jni" | tr '\n' ' ')· $sources"
