#!/bin/bash
# Run with a graphical macOS session and Xcode. Proves the VLCKit preview
# fallback with the checked-in local MPEG-TS fixture and a fake 127.0.0.1
# provider that serves the stream to VLCKit and refuses the native reader;
# the provider is stopped after the run. No provider account is used.
set -euo pipefail
[[ "$(uname -s)" == Darwin ]] || { echo "Requires macOS and Xcode." >&2; exit 1; }
repo="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/flux-preview-vlc.XXXXXX")"
server=""
cleanup() {
    if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; fi
    rm -rf -- "$work"
}
trap cleanup EXIT
app="$work/LiveTVPreviewVLCSmoke.app/Contents"
mkdir -p "$app/MacOS" "$work/served"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>LiveTVPreviewVLCSmoke</string>
<key>CFBundleIdentifier</key><string>com.m4d135.FluxIPTV.LiveTVPreviewVLCSmoke</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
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
xcrun swiftc -parse-as-library -swift-version 5 \
    -D FLUX_LIVE_PREVIEW_VLC_TESTING -D FLUX_MAC_VLC \
    -sdk "$sdk" -target "$(uname -m)-apple-macosx14.0" \
    -F "$frameworks" -framework VLCKit -Xlinker -rpath -Xlinker "$frameworks" \
    "$repo"/Sources/FluxIPTVCore/*.swift \
    "$repo/FluxIPTVMac/LiveTVPreviewController.swift" \
    "$repo/Tests/Native/LiveTVPreviewVLCSmoke.swift" \
    -o "$app/MacOS/LiveTVPreviewVLCSmoke"
cat "$repo"/web/assets/direct-{0,1,2}.ts > "$work/sample.ts"
cp "$work/sample.ts" "$work/served/channel.dat"
# WEBrick ships with macOS system Ruby. Only this temporary fixture directory
# is served, and only the guarded path: the fake provider reads the transport
# stream like an Xtream channel whose bare stream the native reader cannot
# be served — VLCKit gets it, anything else a refusal.
/usr/bin/ruby --disable-gems -rwebrick -e '
    require "fileutils"
    server=WEBrick::HTTPServer.new(BindAddress:"127.0.0.1", Port:0, DocumentRoot:ARGV[0],
        AccessLog:[], Logger:WEBrick::Log.new(File::NULL))
    # « guarded » refuses the native reader, as a server does while it still
    # counts the channel before; « missing » does not have what it asks for.
    {"/guarded"=>403, "/missing"=>404}.each do |path, refusal|
        server.mount_proc path do |req, res|
            if req["User-Agent"].to_s.include?("VLC")
                res["Content-Type"]="video/mpeg"
                res.body=File.binread(File.join(ARGV[0],"channel.dat"))
            else
                res.status=refusal
                res.body=""
            end
        end
    end
    File.write(ARGV[1], server.listeners.first.addr[1].to_s)
    trap("TERM"){server.shutdown}
    server.start
' "$work/served" "$work/port" &
server=$!
for _ in {1..100}; do [[ -s "$work/port" ]] && break; kill -0 "$server"; sleep 0.05; done
[[ -s "$work/port" ]] || { echo "The fake local provider did not start." >&2; exit 1; }
"$app/MacOS/LiveTVPreviewVLCSmoke" "$work/sample.ts" "http://127.0.0.1:$(cat "$work/port")/guarded"