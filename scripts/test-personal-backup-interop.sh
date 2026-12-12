#!/bin/bash
# Test bidirectional import against local synthetic catalogue entries.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
node Tests/Web/backup-interop.mjs "$stage" export
swiftc -parse-as-library Sources/FluxIPTVCore/*.swift Tests/Native/PersonalBackupInterop.swift -o "$stage/interop"
"$stage/interop" "$stage"
node Tests/Web/backup-interop.mjs "$stage" import
