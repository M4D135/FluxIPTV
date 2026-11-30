#!/usr/bin/env bash
set -euo pipefail
case "${1:-}" in
    init) [[ $# == 1 ]] ;;
    sign) [[ $# == 3 ]] && [[ -f "$2" ]] && [[ ! -e "$3" ]] ;;
    *) false ;;
esac || { echo "Usage: $0 init | sign input.apk new-output.apk" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
build_tools=${BUILD_TOOLS:-${ANDROID_HOME:?}/build-tools/35.0.0}
apksig="$build_tools/lib/apksigner.jar"
compile=$(mktemp -d)
trap 'rm -rf -- "$compile"' EXIT
exports=(--add-exports java.base/sun.security.tools.keytool=ALL-UNNAMED --add-exports java.base/sun.security.x509=ALL-UNNAMED)
xcrun clang -dynamiclib -framework Security -framework CoreFoundation \
    -I"${JAVA_HOME:?}/include" -I"$JAVA_HOME/include/darwin" "$here/signing/Keychain.c" -o "$compile/libfluxkeychain.dylib"
"$JAVA_HOME/bin/javac" "${exports[@]}" -cp "$apksig" -d "$compile" "$here/signing/FluxSigner.java"
"$JAVA_HOME/bin/java" "${exports[@]}" -Djava.library.path="$compile" -cp "$compile:$apksig" \
    FluxSigner "$1" "$here/release-cert.sha256" "${@:2}"
if [[ "$1" == sign ]]; then chmod 0644 "$3"; fi
