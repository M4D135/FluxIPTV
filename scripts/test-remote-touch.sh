#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
  echo 'This Game Controller and Combine integration test requires macOS and Xcode.' >&2
  exit 1
fi
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-remote-touch.XXXXXX")"
trap 'rm -rf "$smoke_root"' EXIT
xcrun swiftc -parse-as-library -swift-version 5 -D FLUX_REMOTE_TOUCH_TESTING \
  -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
  -target "$(uname -m)-apple-macosx14.0" \
  "$repo_root/Sources/FluxIPTVCore/FocusLean.swift" \
  "$repo_root/FluxIPTVMac/RemoteTouch.swift" \
  "$repo_root/Tests/Native/RemoteTouchSmoke.swift" \
  -o "$smoke_root/RemoteTouchSmoke"
"$smoke_root/RemoteTouchSmoke"
