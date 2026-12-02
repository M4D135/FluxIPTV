#!/bin/bash
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-guide-store.XXXXXX")"
trap 'rm -rf "$smoke_root"' EXIT
xcrun swiftc -parse-as-library -swift-version 5 \
  -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
  -target "$(uname -m)-apple-macosx14.0" \
  "$repo_root"/Sources/FluxIPTVCore/{IPTVModels,TitleFacts,TrailerPreview,ProgrammeGuide}.swift \
  "$repo_root/FluxIPTVMac/ProgrammeGuideStore.swift" \
  "$repo_root/Tests/Native/ProgrammeGuideStoreSmoke.swift" \
  -o "$smoke_root/ProgrammeGuideStoreSmoke"
"$smoke_root/ProgrammeGuideStoreSmoke"
