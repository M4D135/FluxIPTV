#!/usr/bin/env bash
# Collect a native generic x64 profile on the CI runner. No benchmark inputs.
set -euo pipefail
target=x86_64-unknown-linux-gnu
test "$(rustc -vV | sed -n 's/^host: //p')" = "$target"
tools="$(cd "$(dirname "$0")" && pwd)"
profdata="$(rustc --print sysroot)/lib/rustlib/$target/bin/llvm-profdata"
test -x "$profdata"
src=$(cargo metadata --offline --locked --format-version 1 --filter-platform "$target" |
    python3 -c 'import json,sys; p, = [p for p in json.load(sys.stdin)["packages"] if p["name"]=="rust_h265"]; print(next(t["src_path"] for t in p["targets"] if "lib" in t["kind"]))')
work=$(mktemp -d "$RUNNER_TEMP/hevc.XXXXXXXX")
cd "$work"
mkdir counters
flags=(--edition 2024 --target "$target" -Copt-level=3 -Ccodegen-units=1
       -Cembed-bitcode=no -Csymbol-mangling-version=v0 "-Cprofile-generate=$work/counters")
rustc "${flags[@]}" --crate-type lib --crate-name rust_h265 \
    -Cmetadata=sillage-profil-rust_h265-lib "$src"
rustc "${flags[@]}" --extern rust_h265=librust_h265.rlib "$tools/train-hevc.rs" -o train
generate() {
    ffmpeg -nostdin -v error -f lavfi -i "testsrc2=size=$1x$2:rate=25" \
        -frames:v "$3" -vf "noise=alls=6:allf=t+u" -pix_fmt yuv420p -c:v libx265 \
        -preset veryfast -crf 23 -x265-params 'keyint=25:pools=2:log-level=error' "$2.hevc"
}
generate 1920 1080 100
generate 3840 2160 75
./train
"$profdata" merge -o hevc.profdata counters/*.profraw
"$profdata" show hevc.profdata
{
    echo "CARGO_BUILD_TARGET=$target"
    echo "DOCK_RELEASE=target/$target/release"
    echo "RUSTC_WRAPPER=$tools/sillage-pgo.py"
    echo "DOCK_PROFILE_TARGET=$target"
    echo "DOCK_PROFILE_FILE=$work/hevc.profdata"
    echo "CARGO_ENCODED_RUSTFLAGS=--cfg=dock_pgo_$(sha256sum hevc.profdata | cut -d' ' -f1)"
} >> "$GITHUB_ENV"
