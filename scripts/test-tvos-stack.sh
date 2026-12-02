#!/usr/bin/env bash
# How deep the main thread's stack goes on the screens of the desk, in an
# optimised build of the tvOS fixture, which is how a television runs the
# application. An Apple TV gives its main thread 1 MB of stack; every other
# bench runs in a simulator, whose main thread has the Mac's 8 MB. 0.9.14
# passed them all and stopped on an Apple TV HD as its list came: its desk
# went 934 KB deep (28/11). Each screen must stay under FLUX_STACK_LIMIT_KB,
# 512 by default, half of what the television has.
#
# Usage: scripts/test-tvos-stack.sh [report-directory]
#   FLUX_STACK_SCENARIOS="home live-many" measures only these screens.
set -euo pipefail

if [[ $# -gt 1 ]]; then
  printf 'Usage: %s [report-directory]\n' "$0" >&2
  exit 64
fi
if [[ "$(uname -s)" != Darwin ]] || ! xcrun --find simctl >/dev/null 2>&1; then
  echo 'This measure needs macOS, Xcode and an installed tvOS Simulator runtime.' >&2
  exit 1
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
report_root="${1:-$repo_root/build/logs/tvos-stack}"
mkdir -p "$report_root"
report_root="$(cd "$report_root" && pwd)"
limit_kb="${FLUX_STACK_LIMIT_KB:-512}"
scenarios="${FLUX_STACK_SCENARIOS:-home live-many movies-many movie series seasons settings settings-appearance player player-settings zapping search-result dock lists}"
bundle_id='com.m4d135.FluxIPTV.TVCatalogUISmoke'
work="$(mktemp -d "${TMPDIR:-/tmp}/flux-tvos-stack.XXXXXX")"
simulator_id=""

cleanup() {
  if [[ -n "$simulator_id" ]]; then
    xcrun simctl shutdown "$simulator_id" >/dev/null 2>&1 || true
    xcrun simctl delete "$simulator_id" >/dev/null 2>&1 || true
  fi
  rm -rf "$work"
}
# The status of the script, not that of its cleanup, is what it ends with.
trap 'status=$?; cleanup; exit $status' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# The newest tvOS runtime, on a 1080p Apple TV, as the capture bench. The
# helpers are files: the bash of macOS (3.2) misreads a here-document
# inside a substitution.
cat > "$work/select.py" <<'PY'
import json, re, sys
def version(value):
    return tuple((list(map(int, re.findall(r"\d+", str(value)))) + [0, 0, 0])[:3])
data = json.load(open(sys.argv[1]))
runtimes = sorted((r for r in data.get("runtimes", []) if ".tvOS-" in r.get("identifier", "") and r.get("isAvailable")),
                  key=lambda r: version(r.get("version", "0")), reverse=True)
types = [d for d in data.get("devicetypes", []) if d.get("productFamily") == "Apple TV"]
for runtime in runtimes:
    supported = set(d.get("identifier") for d in runtime.get("supportedDeviceTypes", []) if isinstance(d, dict))
    fit = [d for d in types if not supported or d["identifier"] in supported]
    fit.sort(key=lambda d: ("1080p" in d.get("name", "").lower(), "4K" in d.get("name", ""), d.get("name", "")), reverse=True)
    if fit:
        print(runtime["identifier"])
        print(fit[0]["identifier"])
        break
else:
    sys.exit("No available tvOS Simulator runtime; nothing was measured.")
PY
cat > "$work/read.py" <<'PY'
import json, sys
report, scenario, limit = json.load(open(sys.argv[1])), sys.argv[2], int(sys.argv[3])
peak, painted = report.get("mainStackPeakKB", -1), report.get("mainStackPaintedKB", 0)
fine = report.get("status") == "ready" and 0 <= peak <= limit
seen = "" if peak < painted else " (all the paint overwritten: deeper still)"
print(f"{scenario}: {report.get('status')}, main thread stack {peak} KB{seen}{'' if fine else ' - OVER THE LIMIT OR NOT READY'}")
sys.exit(0 if fine else 1)
PY
xcrun simctl list -j > "$work/simulators.json"
python3 "$work/select.py" "$work/simulators.json" > "$work/selection.txt"
{
  IFS= read -r runtime_id
  IFS= read -r device_type
} < "$work/selection.txt"
printf 'Runtime %s, device %s, limit %s KB\n' "$runtime_id" "$device_type" "$limit_kb" | tee "$report_root/summary.txt"

repository="$work/repository"
mkdir -p "$repository"
rsync -a --exclude='.git' --exclude='build/' --exclude='.build/' --exclude='DerivedData/' "$repo_root/" "$repository/"
cat "$repo_root/Tests/Native/TVCatalogUISmoke.swift" "$repo_root/Tests/Native/TVDisplayPerformance.swift" > "$repository/FluxIPTVMac/FluxIPTVApp.swift"
simulator_id="$(xcrun simctl create "Flux TV Stack $$" "$device_type" "$runtime_id")"

# Release, as on the television; DEBUG only lets the fixture build.
if ! xcodebuild -project "$repository/FluxIPTV-AppleTV.xcodeproj" -scheme FluxIPTVTV -configuration Release \
  -destination "platform=tvOS Simulator,id=$simulator_id" -derivedDataPath "$work/DerivedData" \
  'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING' \
  "PRODUCT_BUNDLE_IDENTIFIER=$bundle_id" CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=YES build \
  > "$report_root/build.log" 2>&1; then
  tail -60 "$report_root/build.log" >&2
  echo 'The optimised tvOS fixture did not build; nothing was measured.' >&2
  exit 1
fi

xcrun simctl boot "$simulator_id" >/dev/null 2>&1 || true
xcrun simctl bootstatus "$simulator_id" -b >/dev/null 2>&1
xcrun simctl install "$simulator_id" "$work/DerivedData/Build/Products/Release-appletvsimulator/FluxIPTVTV.app"
data_container="$(xcrun simctl get_app_container "$simulator_id" "$bundle_id" data)"
ready_file="$data_container/Library/Caches/FluxTVCatalogUI-ready.json"

failed=0
for scenario in $scenarios; do
  rm -f "$ready_file"
  # The film fiche has its own SwiftUI hierarchy, separate from the catalogue
  # and the series detail. Exercise its existing local credits, portrait and
  # long-synopsis fixtures as well, without opening a trailer or a network URL.
  film_details=0
  if [[ "$scenario" == movie ]]; then film_details=1; fi
  launched="$(env SIMCTL_CHILD_FLUX_UI_MEASURE_STACK=1 "SIMCTL_CHILD_FLUX_UI_SCENARIO=$scenario" \
    "SIMCTL_CHILD_FLUX_UI_CREDITS=$film_details" "SIMCTL_CHILD_FLUX_UI_LONG_SYNOPSIS=$film_details" \
    xcrun simctl launch --terminate-running-process \
    "$simulator_id" "$bundle_id" 2>&1)" || true
  pid="${launched##*: }"
  state=waiting
  for ((second = 0; second < 90; second++)); do
    if [[ -f "$ready_file" ]]; then state=reported; break; fi
    if ! kill -0 "$pid" 2>/dev/null; then state=stopped; break; fi
    sleep 1
  done
  if [[ "$state" == reported ]]; then
    cp "$ready_file" "$report_root/$scenario.json"
    if ! line="$(python3 "$work/read.py" "$ready_file" "$scenario" "$limit_kb")"; then failed=1; fi
    printf '%s\n' "$line" | tee -a "$report_root/summary.txt"
  else
    failed=1
    printf '%s: no report (%s), the application may have stopped\n' "$scenario" "$state" | tee -a "$report_root/summary.txt"
  fi
  xcrun simctl terminate "$simulator_id" "$bundle_id" >/dev/null 2>&1 || true
done

if [[ "$failed" != 0 ]]; then
  printf 'A screen went deeper than %s KB of the main thread stack, or did not come. See %s\n' "$limit_kb" "$report_root" >&2
  exit 1
fi
printf 'Every screen stayed under %s KB of the main thread stack.\n' "$limit_kb" | tee -a "$report_root/summary.txt"
