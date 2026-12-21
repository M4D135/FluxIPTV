#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
sdk_tools=${BUILD_TOOLS:-${ANDROID_HOME:?}/build-tools/35.0.0}
platform=${ANDROID_JAR:-${ANDROID_HOME:?}/platforms/android-35/android.jar}
output=${1:-"$repo/build/android"}
# libVLC, rebuilt without GPL code: scripts/prepare-android-decoder.sh puts it there.
decoder=${FLUX_ANDROID_DECODER:-"$repo/build/AndroidDecoder"}
if [[ ! -f $decoder/libvlc-classes.jar || -z $(ls "$decoder"/jni/*/libvlc.so 2>/dev/null) ]]; then
  echo "Décodeur Android absent de $decoder : voir scripts/prepare-android-decoder.sh" >&2
  exit 1
fi
mkdir -p "$output"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export PATH="${JAVA_HOME:?}/bin:$PATH"
mkdir -p "$work/classes" "$work/dex" "$work/src" "$work/assets/licences" "$work/native/lib"
for libraries in "$decoder"/jni/*/; do
  abi=$(basename "$libraries")
  # A published package only carries a library whose build said it holds no GPL code.
  if [[ ${FLUX_ANDROID_DECODER_TRIAL:-0} != 1 ]]; then
    grep -qx 'audit=passed' "$decoder/receipts/$abi.txt"
    cp "$decoder/notices/$abi.txt" "$work/assets/licences/libvlc-$abi.txt"
  fi
  mkdir "$work/native/lib/$abi"
  cp "$libraries"libvlc.so "$libraries"libvlcjni.so "$libraries"libc++_shared.so "$work/native/lib/$abi/"
done
cp "$here/AndroidManifest.xml" "$work/AndroidManifest.xml"
cp "$here"/src/fr/estrasse/flux/*.java "$here"/libvlc/org/videolan/libvlc/*.java "$work/src/"
if [[ "${FLUX_ANDROID_STORE:-0}" == 1 ]]; then
  # A store updates what it distributes: this edition cannot replace itself.
  sed -i.bak '/<!-- direct-update/,/<!-- \/direct-update -->/d' "$work/AndroidManifest.xml"
  sed -i.bak 's/static final boolean DIRECT = true;/static final boolean DIRECT = false;/' "$work/src/UpdateAccess.java"
  ! grep -q 'INSTALL_PACKAGES\|UpdateReceiver\|UPDATE_PACKAGES' "$work/AndroidManifest.xml"
  grep -q 'static final boolean DIRECT = false;' "$work/src/UpdateAccess.java"
  rm -f "$work/AndroidManifest.xml.bak" "$work/src/UpdateAccess.java.bak"
fi
# The application carries what it runs: the files of the site stay out (ports/hors-paquet.txt), and
# a television takes the 1920 version of the large pictures (« c lourd comme app , on doit
# l'alleger », David, 10/12).
cp -R "$repo/web" "$work/web"
# An Android-only release must advertise the installed APK build, not the desktop build.
python3 - "$work/AndroidManifest.xml" "$work/web/version.json" <<'ANDROID_RELEASE'
import json, sys
from pathlib import Path
from xml.etree import ElementTree
manifest = ElementTree.parse(sys.argv[1]).getroot()
ns = "{http://schemas.android.com/apk/res/android}"
release = dict(version=manifest.attrib[ns + "versionName"], build=int(manifest.attrib[ns + "versionCode"]))
Path(sys.argv[2]).write_text(json.dumps(release, separators=(",", ":")) + "\n", encoding="ascii")
ANDROID_RELEASE
while IFS= read -r unused; do
  [[ -z $unused || $unused == \#* || $unused == *..* ]] || rm -rf -- "${work:?}/web/$unused"
done < "$here/../hors-paquet.txt"
# What only the desk of Windows loads (web/boot.js): its style sheet, its signs and its font.
rm -f -- "$work"/web/windows.css "$work"/web/windows-symbols.mjs "$work"/web/windows-look.mjs "$work"/web/windows-dock.mjs "$work"/web/windows-studio.mjs "$work"/web/windows-loupe.mjs "$work"/web/windows-pixels.mjs "$work"/web/vendor/inter-*
for picture in "$work"/web/assets/walls-tv/*.jpg; do rm -f -- "$work/web/assets/walls/${picture##*/}"; done
"$sdk_tools/aapt2" compile --dir "$here/res" -o "$work/resources.zip"
"$sdk_tools/aapt2" link -o "$work/app.apk" -I "$platform" --manifest "$work/AndroidManifest.xml" -A "$work/web" -A "$work/assets" "$work/resources.zip"
javac --release 8 -classpath "$platform:$decoder/libvlc-classes.jar" -d "$work/classes" "$work"/src/*.java
jar cf "$work/classes.jar" -C "$work/classes" .
"$sdk_tools/d8" --min-api 26 --lib "$platform" --output "$work/dex" "$work/classes.jar" "$decoder/libvlc-classes.jar"
(cd "$work/dex" && zip -q "$work/app.apk" classes.dex)
(cd "$work/native" && zip -q -r "$work/app.apk" lib)
"$sdk_tools/zipalign" -f 4 "$work/app.apk" "$output/FLUX-Android-unsigned.apk"
