#!/bin/bash
# Older SDKs can build a fixture without the Liquid Glass branches.
set -euo pipefail

[[ $# -gt 0 ]] || { echo 'Expected at least one Apple SDK name.' >&2; exit 64; }
for sdk in "$@"; do
  version=$(xcrun --sdk "$sdk" --show-sdk-version)
  if [[ ! $version =~ ^[0-9]+(\.[0-9]+)*$ ]] || (( 10#${version%%.*} < 26 )); then
    printf 'SDK %s must be 26 or later (found %s).\n' "$sdk" "$version" >&2
    exit 1
  fi
  printf 'SDK %s %s\n' "$sdk" "$version"
done
