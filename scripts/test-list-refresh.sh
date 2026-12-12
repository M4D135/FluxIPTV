#!/bin/bash
set -euo pipefail

# Runs the list-load checks of CatalogCountsSmoke alone (CatalogCountsSmoke, ListLoadingSmoke),
# without the graphical bench around them: the load of a list, its kept list, its frequency
# ("launch", 1 day, 3 days, manual) and what is asked behind the list on screen. The provider is
# the in-process one of the checks: no account, no network, nothing saved.
# --fiches also measures title enrichment, disk/memory cache hits and decoding one JPEG from a temporary loopback server.
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "These checks require macOS and the Xcode command-line tools." >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-list-refresh.XXXXXX")"
trap 'rm -rf "$smoke_root"' EXIT
sdk_path="$(xcrun --sdk macosx --show-sdk-path)"
compat_root="$repo_root/FluxIPTVMac/Compatibility"
xcrun clang -isysroot "$sdk_path" -mmacosx-version-min=14.0 \
  -Wall -Wextra -Werror -c "$compat_root/LegacyKeychainInteraction.c" \
  -o "$smoke_root/LegacyKeychainInteraction.o"
# All real app sources, with only its ordinary @main entry point omitted, as the bench has them.
production_sources=()
for source in "$repo_root"/FluxIPTVMac/*.swift; do
  if [[ "${source##*/}" != "FluxIPTVApp.swift" ]]; then
    production_sources+=("$source")
  fi
done
xcrun swiftc -parse-as-library -swift-version 5 -D FLUX_CATALOG_UI_TESTING \
  -sdk "$sdk_path" \
  -import-objc-header "$compat_root/LegacyKeychainInteraction.h" \
  -target "$(uname -m)-apple-macosx14.0" \
  "$repo_root"/Sources/FluxIPTVCore/*.swift \
  "${production_sources[@]}" \
  "$repo_root/Tests/Native/CatalogCountsSmoke.swift" \
  "$repo_root/Tests/Native/ListRefreshRunner.swift" \
  "$smoke_root/LegacyKeychainInteraction.o" \
  -o "$smoke_root/ListRefreshRunner"
if [[ "${1:-}" == --fiches ]]; then
  /usr/bin/ruby --disable-gems -rwebrick -e '
    server = WEBrick::HTTPServer.new(BindAddress: "127.0.0.1", Port: 0, AccessLog: [], Logger: WEBrick::Log.new(File::NULL))
    server.mount("/cover.jpg", WEBrick::HTTPServlet::FileHandler, ARGV[1])
    File.write(ARGV[0], server.listeners.first.addr[1].to_s)
    trap("TERM") { server.shutdown }
    server.start
  ' "$smoke_root/port" "$repo_root/FluxIPTVMac/BackdropsTV/Backdrops/films-1.jpg" &
  cover_server=$!
  trap 'kill "$cover_server" 2>/dev/null || true
        wait "$cover_server" 2>/dev/null || true
        rm -rf "$smoke_root"' EXIT
  for _ in {1..100}; do [[ -s "$smoke_root/port" ]] && break; kill -0 "$cover_server"; sleep 0.05; done
  export FLUX_DETAIL_FIXTURE_COVER="http://127.0.0.1:$(cat "$smoke_root/port")/cover.jpg"
fi
"$smoke_root/ListRefreshRunner" "$@"