#!/bin/bash
# Run with a graphical macOS session and Xcode. --engine selects the scope
# (all by default). Two optional arguments reuse a local byte-range server.
# FLUX_RESUME_OUTAGE=1 runs only the native HLS outage test with its private server.
set -euo pipefail
engine=all
if [[ "${1:-}" == --engine ]]; then
    [[ $# -ge 2 ]] || { echo "Expected --engine all, native or vlc." >&2; exit 2; }
    engine="$2"
    shift 2
fi
case "$engine" in all|native|vlc) ;; *) echo "Expected --engine all, native or vlc." >&2; exit 2;; esac
[[ $# == 0 || $# == 2 ]] || { echo "Usage: $0 [--engine all|native|vlc] [served-directory loopback-base-url]" >&2; exit 2; }
if [[ "${FLUX_RESUME_OUTAGE:-0}" == 1 && ( $# != 0 || "$engine" == vlc ) ]]; then
    echo "Use the native engine and private loopback server for the HLS outage check." >&2
    exit 2
fi
[[ "$(uname -s)" == Darwin ]] || { echo "Requires macOS and Xcode." >&2; exit 1; }
repo="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/flux-resume-smoke.XXXXXX")"
served=""
server=""
cleanup() {
    if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; fi
    if [[ -n "$served" ]]; then rm -rf -- "$served"; fi
    rm -rf -- "$work"
}
trap cleanup EXIT
app="$work/PlaybackResumeSmoke.app/Contents"
mkdir -p "$app/MacOS"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>PlaybackResumeSmoke</string>
<key>CFBundleIdentifier</key><string>com.m4d135.FluxIPTV.PlaybackResumeSmoke</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
</dict></plist>
PLIST
frameworks="$app/Frameworks"
for path in "$repo"/build/{macOS,DerivedData}/Build/Products/{Release,Debug}/FluxIPTV.app/Contents/Frameworks; do
    if [[ -f "$path/VLCKit.framework/VLCKit" ]]; then frameworks="$path"; break; fi
done
if [[ ! -f "$frameworks/VLCKit.framework/VLCKit" ]]; then
    TARGET_BUILD_DIR="$app" FRAMEWORKS_FOLDER_PATH=Frameworks bash "$repo/scripts/prepare-mac-decoder.sh"
fi
sdk="$(xcrun --sdk macosx --show-sdk-path)"
xcrun swiftc -parse-as-library -whole-module-optimization -Onone -swift-version 5 \
    -D FLUX_MAC_VLC -D FLUX_PLAYBACK_RESUME_SMOKE -sdk "$sdk" -target "$(uname -m)-apple-macosx14.0" \
    -F "$frameworks" -framework VLCKit -Xlinker -rpath -Xlinker "$frameworks" \
    "$repo"/Sources/FluxIPTVCore/*.swift "$repo"/FluxIPTVMac/{PlaybackController,PlayerSurface,LiveTransportBuffer}.swift \
    "$repo/Tests/Native/PlaybackResumeSmoke.swift" -o "$app/MacOS/PlaybackResumeSmoke"
if [[ $# == 2 ]]; then
    case "$2" in http://127.0.0.1:*|http://localhost:*) ;; *) echo "Expected a loopback URL." >&2; exit 2;; esac
    served="$(mktemp -d "${1%/}/qa-flux-resume.XXXXXX")"
    base="${2%/}/${served##*/}"
else
    served="$(mktemp -d "$work/media.XXXXXX")"
    if [[ "${FLUX_RESUME_OUTAGE:-0}" == 1 ]]; then
        mkdir "$served/hls"
        /usr/bin/unzip -q "$repo/Tests/Native/Fixtures/transient-hls.zip" -d "$served/hls"
    fi
    # WEBrick ships with macOS system Ruby and supports the byte-range requests
    # made by both decoders. Only this temporary fixture directory is served.
    echo "Serving the temporary test media on loopback for the duration of the smoke."
    /usr/bin/ruby --disable-gems -rwebrick -e '
        server=WEBrick::HTTPServer.new(BindAddress:"127.0.0.1", Port:0, DocumentRoot:ARGV[0],
            AccessLog:[], Logger:WEBrick::Log.new(File::NULL))
        if ENV["FLUX_RESUME_OUTAGE"] == "1"
          load ARGV[2]
          mount_transient_hls(server, ARGV[0])
        end
        File.write(ARGV[1], server.listeners.first.addr[1].to_s)
        trap("TERM"){server.shutdown}
        server.start
    ' "$served" "$work/port" "$repo/Tests/Native/Fixtures/transient-hls.rb" &
    server=$!
    for _ in {1..100}; do [[ -s "$work/port" ]] && break; kill -0 "$server"; sleep 0.05; done
    base="http://127.0.0.1:$(cat "$work/port")"
fi
cat "$repo"/web/assets/direct-{0,1,2}.ts > "$work/sample.ts"
"$app/MacOS/PlaybackResumeSmoke" "$repo/Tests/Native/Fixtures/trailer.mp4" "$served/sample.mov" "$base/sample.mov" "$work/sample.ts" --engine "$engine"
