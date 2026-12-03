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
mkdir -p "$store"

digest() { shasum -a 256 "$1" | cut -d' ' -f1; }

fetched=()
while read -r expected name; do
    case $expected in ''|'#'*) continue ;; esac
    file="$store/$name"
    if [[ ! -s $file || $(digest "$file") != "$expected" ]]; then
        if [[ -z $address ]]; then
            echo "Fichier du décodeur absent ou différent de son empreinte : $file" >&2
            exit 1
        fi
        curl --fail --silent --show-error --location --retry 2 "$address/$name" -o "$file.part"
        [[ $(digest "$file.part") == "$expected" ]] || { echo "Empreinte incorrecte : $name" >&2; exit 1; }
        mv -f "$file.part" "$file"
    fi
    fetched+=("$name")
done < "$lock"
[[ ${#fetched[@]} -ge 2 ]] || { echo "ports/android/decoder.lock ne nomme pas le décodeur" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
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
            # Only a library whose build found no GPL code in it.
            grep -qx 'audit=passed' "$receipt" || { echo "Le contrôle de licences a refusé la bibliothèque $abi" >&2; exit 1; }
            grep -qx "abi=$abi" "$receipt"
            for library in libvlc.so libvlcjni.so libc++_shared.so; do
                [[ $(sed -n "s/^${library}_sha256=//p" "$receipt") == $(digest "$work/$abi/jni/$abi/$library") ]]
            done
            # Every processor has the same sources.
            these=$(grep -E '^(libvlcjni|vlc|patched_vlc)=' "$receipt" | sort | tr '\n' ' ')
            [[ -z $sources || $sources == "$these" ]] || { echo "Les bibliothèques ne viennent pas des mêmes sources" >&2; exit 1; }
            sources=$these
            mv "$work/$abi/jni/$abi" "$work/out/jni/$abi"
            mv "$receipt" "$work/out/receipts/$abi.txt"
            mv "$work/$abi/ThirdPartyNotices.txt" "$work/out/notices/$abi.txt"
            mv "$work/$abi/gpl-audit.txt" "$work/out/audit/$abi.txt" ;;
        *) echo "Fichier inattendu dans ports/android/decoder.lock : $name" >&2; exit 1 ;;
    esac
done
[[ -f $work/out/libvlc-classes.jar && -n $sources ]]
rm -rf -- "$dest"
mkdir -p "$(dirname "$dest")"
mv "$work/out" "$dest"
echo "Décodeur Android prêt dans $dest : $(ls "$dest/jni" | tr '\n' ' ')· $sources"
