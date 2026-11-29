#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This WebKit integration test requires macOS and Xcode command-line tools." >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-youtube-trailer.XXXXXX")"
trap 'rm -rf "$smoke_root"' EXIT
xcrun swiftc -parse-as-library -swift-version 5 -D FLUX_YOUTUBE_TRAILER_TESTING \
  -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
  -target "$(uname -m)-apple-macosx14.0" \
  "$repo_root/Sources/FluxIPTVCore/TrailerPreview.swift" \
  "$repo_root/FluxIPTVMac/YouTubeTrailerView.swift" \
  "$repo_root/Tests/Native/YouTubeTrailerSmoke.swift" \
  -o "$smoke_root/YouTubeTrailerSmoke"
"$smoke_root/YouTubeTrailerSmoke"
