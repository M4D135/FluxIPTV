#!/bin/bash
set -euo pipefail

# Runs the list-load checks of CatalogCountsSmoke alone (CatalogCountsSmoke, ListLoadingSmoke),
# without the graphical bench around them: the load of a list, its kept list, its frequency
# ("launch", 1 day, 3 days, manual) and what is asked behind the list on screen. The provider is
# the in-process one of the checks: no account, no network, nothing saved.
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
"$smoke_root/ListRefreshRunner"