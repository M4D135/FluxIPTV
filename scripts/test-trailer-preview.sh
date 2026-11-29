#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This integration test requires macOS and the Xcode command-line tools." >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-trailer-smoke.XXXXXX")"
trap 'rm -rf "$smoke_root"' EXIT
fixture="$repo_root/Tests/Native/Fixtures/trailer.mp4"
test -s "$fixture"
xcrun swiftc -parse-as-library -swift-version 5 -D FLUX_TRAILER_PREVIEW_TESTING \
  -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
  -target "$(uname -m)-apple-macosx14.0" \
  "$repo_root/Sources/FluxIPTVCore/TrailerPreview.swift" \
  "$repo_root/FluxIPTVMac/YouTubeTrailerView.swift" \
  "$repo_root/FluxIPTVMac/TrailerPreviewController.swift" \
  "$repo_root/Tests/Native/TrailerPreviewSmoke.swift" \
  -o "$smoke_root/TrailerPreviewSmoke"
"$smoke_root/TrailerPreviewSmoke" "$fixture"
