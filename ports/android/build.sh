#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
sdk_tools=${BUILD_TOOLS:-${ANDROID_HOME:?}/build-tools/35.0.0}
platform=${ANDROID_JAR:-${ANDROID_HOME:?}/platforms/android-35/android.jar}
output=${1:-"$repo/build/android"}
mkdir -p "$output"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export PATH="${JAVA_HOME:?}/bin:$PATH"
mkdir -p "$work/classes" "$work/dex" "$work/src"
cp "$here/AndroidManifest.xml" "$work/AndroidManifest.xml"
cp "$here"/src/fr/estrasse/flux/*.java "$work/src/"
if [[ "${FLUX_ANDROID_STORE:-0}" == 1 ]]; then
  # A store updates what it distributes: this edition cannot replace itself.
  sed -i.bak '/<!-- direct-update/,/<!-- \/direct-update -->/d' "$work/AndroidManifest.xml"
  sed -i.bak 's/static final boolean DIRECT = true;/static final boolean DIRECT = false;/' "$work/src/UpdateAccess.java"
  ! grep -q 'INSTALL_PACKAGES\|UpdateReceiver\|UPDATE_PACKAGES' "$work/AndroidManifest.xml"
  grep -q 'static final boolean DIRECT = false;' "$work/src/UpdateAccess.java"
  rm -f "$work/AndroidManifest.xml.bak" "$work/src/UpdateAccess.java.bak"
fi
"$sdk_tools/aapt2" compile --dir "$here/res" -o "$work/resources.zip"
"$sdk_tools/aapt2" link -o "$work/app.apk" -I "$platform" --manifest "$work/AndroidManifest.xml" -A "$repo/web" "$work/resources.zip"
javac --release 8 -classpath "$platform" -d "$work/classes" "$work"/src/*.java
jar cf "$work/classes.jar" -C "$work/classes" .
"$sdk_tools/d8" --min-api 26 --lib "$platform" --output "$work/dex" "$work/classes.jar"
(cd "$work/dex" && zip -q "$work/app.apk" classes.dex)
"$sdk_tools/zipalign" -f 4 "$work/app.apk" "$output/FLUX-Android-unsigned.apk"
