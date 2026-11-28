#!/bin/bash
# Real iPhone and iPad Simulator captures of the production screens, from
# the fixture of the Apple TV bench (Tests/Native/TVCatalogUISmoke.swift).
# Requires an already installed iOS runtime; never downloads one, alters a
# user's simulator, or edits production sources.
#
# Usage: scripts/test-ios-catalog-ui.sh [capture-directory]
# FLUX_IOS_CAPTURES="home movies-many" captures only these scenarios;
# FLUX_IOS_DEVICES="ipad-landscape iphone-portrait" only these devices.
set -euo pipefail

if [[ $# -gt 1 ]]; then
  printf 'Usage: %s [capture-directory]\n' "$0" >&2
  exit 64
fi
for executable in xcrun xcodebuild python3 rsync sips; do
  if ! command -v "$executable" >/dev/null 2>&1; then
    printf 'Required executable is missing: %s\n' "$executable" >&2
    exit 1
  fi
done

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
capture_root="${1:-$repo_root/build/logs/ios-catalog-ui}"
mkdir -p "$capture_root"
capture_root="$(cd "$capture_root" && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-ios-catalog-ui.XXXXXX")"
# The fixture checks that it runs under the bench's own identifier.
bundle_id='com.m4d135.FluxIPTV.TVCatalogUISmoke'
ipad_id=""
iphone_id=""

# macOS has no built-in `timeout`. Bound simulator operations and terminate
# only the command's own process group, never another developer's processes.
run_bounded() {
  python3 - "$@" <<'PY'
import os
import signal
import subprocess
import sys

seconds = float(sys.argv[1])
command = sys.argv[2:]
process = subprocess.Popen(command, start_new_session=True)
try:
    status = process.wait(timeout=seconds)
except (subprocess.TimeoutExpired, KeyboardInterrupt) as error:
    print("Timed out or interrupted: " + " ".join(command), file=sys.stderr)
    try:
        os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
    except ProcessLookupError:
        pass
    status = 124 if isinstance(error, subprocess.TimeoutExpired) else 130
sys.exit(status if status >= 0 else 128 - status)
PY
}

remove_simulator() {
  [[ -n "$1" ]] || return 0
  run_bounded 15 xcrun simctl terminate "$1" "$bundle_id" >/dev/null 2>&1 || true
  run_bounded 30 xcrun simctl shutdown "$1" >/dev/null 2>&1 || true
  if ! run_bounded 30 xcrun simctl delete "$1" >/dev/null 2>&1; then
    printf 'Cleanup could not delete the temporary Flux iOS UI simulator: %s\n' "$1" >&2
  fi
}
cleanup() {
  remove_simulator "$ipad_id"
  remove_simulator "$iphone_id"
  rm -rf "$smoke_root"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# The newest installed iOS runtime that the target supports, with the largest
# iPad Pro and an iPhone Pro it knows; any iPad or iPhone it supports if not.
run_bounded 30 xcrun simctl list -j > "$smoke_root/simulators.json"
python3 - "$smoke_root/simulators.json" "$repo_root/FluxIPTV.xcodeproj/project.pbxproj" > "$smoke_root/selection.txt" <<'PY'
import json
import re
import sys

def version(value):
    parts = [int(part) for part in re.findall(r"\d+", str(value))]
    return tuple((parts + [0, 0, 0])[:3])

with open(sys.argv[1]) as file:
    inventory = json.load(file)
with open(sys.argv[2]) as file:
    targets = re.findall(r'IPHONEOS_DEPLOYMENT_TARGET\s*=\s*([\d.]+)', file.read())
minimum = max((version(value) for value in targets), default=(17, 0, 0))
runtimes = [runtime for runtime in inventory.get("runtimes", [])
            if ".iOS-" in runtime.get("identifier", "")
            and runtime.get("isAvailable", False)
            and version(runtime.get("version", "0")) >= minimum]
types = inventory.get("devicetypes", [])
preferences = {
    "iPad": ["iPad Pro 13-inch (M5)", "iPad Pro 13-inch (M4)", "iPad Pro (12.9-inch) (6th generation)"],
    "iPhone": ["iPhone 17 Pro", "iPhone 16 Pro", "iPhone 15 Pro"],
}
for runtime in sorted(runtimes, key=lambda item: version(item.get("version", "0")), reverse=True):
    supported = {item.get("identifier") for item in runtime.get("supportedDeviceTypes", []) if isinstance(item, dict)}
    chosen = []
    for family, names in preferences.items():
        compatible = [device for device in types
                      if device.get("productFamily") == family
                      and (not supported or device["identifier"] in supported)]
        named = [device for name in names for device in compatible if device.get("name") == name]
        pick = (named or compatible[-1:])
        if pick:
            chosen.append(pick[0])
    if len(chosen) == 2:
        print(runtime["identifier"])
        print(runtime.get("name", runtime["identifier"]))
        for device in chosen:
            print(device["identifier"])
            print(device.get("name", device["identifier"]))
        break
else:
    print("No available iOS Simulator runtime with an iPad and an iPhone matches this target. Install one in Xcode Settings > Components, then rerun. No runtime was downloaded and this check has NOT passed.", file=sys.stderr)
    sys.exit(1)
PY
{
  IFS= read -r runtime_id
  IFS= read -r runtime_name
  IFS= read -r ipad_type
  IFS= read -r ipad_name
  IFS= read -r iphone_type
  IFS= read -r iphone_name
} < "$smoke_root/selection.txt"
printf 'Native capture runtime: %s; devices: %s, %s\n' "$runtime_name" "$ipad_name" "$iphone_name" | tee "$capture_root/simulator.log"

smoke_repo="$smoke_root/repository"
mkdir -p "$smoke_repo"
# In a git worktree .git is a file, not a directory: leave both out.
rsync -a --exclude='.git' --exclude='build/' --exclude='.build/' --exclude='DerivedData/' \
  "$repo_root/" "$smoke_repo/"
# Only this copy's normal @main file is replaced. All views, styles, project
# settings and bundled resources are the production ones under review.
cp "$repo_root/Tests/Native/TVCatalogUISmoke.swift" "$smoke_repo/FluxIPTVMac/FluxIPTVApp.swift"
# An iPad turns only an application that holds the whole screen: in this
# copy alone, the fixture asks for it, so that a scenario can stand in
# landscape as in portrait.
/usr/libexec/PlistBuddy -c 'Add :UIRequiresFullScreen bool true' "$smoke_repo/FluxIPTVMac/Info-iOS.plist" >/dev/null
ipad_id="$(run_bounded 30 xcrun simctl create "Flux iPad UI Smoke $$" "$ipad_type" "$runtime_id")"
iphone_id="$(run_bounded 30 xcrun simctl create "Flux iPhone UI Smoke $$" "$iphone_type" "$runtime_id")"
for identifier in "$ipad_id" "$iphone_id"; do
  if [[ ! "$identifier" =~ ^[0-9A-Fa-f-]{36}$ ]]; then
    echo 'simctl did not return a valid temporary simulator identifier.' >&2
    exit 1
  fi
done
printf 'Temporary simulators: %s %s\n' "$ipad_id" "$iphone_id" >> "$capture_root/simulator.log"

if run_bounded 1500 xcodebuild -project "$smoke_repo/FluxIPTV.xcodeproj" \
  -scheme FluxIPTViOS -configuration Debug -destination "platform=iOS Simulator,id=$ipad_id" \
  -derivedDataPath "$smoke_root/DerivedData" \
  'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING' \
  "PRODUCT_BUNDLE_IDENTIFIER=$bundle_id" CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=YES build \
  > "$capture_root/build.log" 2>&1; then
  echo 'Built the native iOS fixture with production ContentView and styles.'
else
  tail -80 "$capture_root/build.log" >&2
  printf 'Native iOS fixture build failed. See %s\n' "$capture_root/build.log" >&2
  exit 1
fi
fixture_app="$smoke_root/DerivedData/Build/Products/Debug-iphonesimulator/FluxIPTViOS.app"

for identifier in "$ipad_id" "$iphone_id"; do
  run_bounded 30 xcrun simctl boot "$identifier" >> "$capture_root/simulator.log" 2>&1
  run_bounded 240 xcrun simctl bootstatus "$identifier" -b >> "$capture_root/simulator.log" 2>&1
  run_bounded 120 xcrun simctl install "$identifier" "$fixture_app" >> "$capture_root/simulator.log" 2>&1
done

devices="${FLUX_IOS_DEVICES:-ipad-landscape ipad-portrait iphone-portrait iphone-landscape}"
scenarios="${FLUX_IOS_CAPTURES:-home movies movies-many movie series seasons live live-many player settings search-result dock}"
failed=0
summary=()
for device in $devices; do
  case "$device" in
    ipad-*) simulator_id="$ipad_id" ;;
    iphone-*) simulator_id="$iphone_id" ;;
    *) printf 'Unknown device: %s\n' "$device" >&2; failed=1; continue ;;
  esac
  orientation="${device#*-}"
  data_container="$(run_bounded 15 xcrun simctl get_app_container "$simulator_id" "$bundle_id" data)"
  ready_file="$data_container/Library/Caches/FluxTVCatalogUI-ready.json"
  device_root="$capture_root/$device"
  mkdir -p "$device_root"
  for scenario in $scenarios; do
    rm -f "$ready_file" "$device_root/$scenario.png" "$device_root/$scenario-ready.json" \
      "$device_root/$scenario-stdout.log" "$device_root/$scenario-stderr.log"
    printf 'Native iOS scenario: %s on %s\n' "$scenario" "$device"
    if ! run_bounded 30 env "SIMCTL_CHILD_FLUX_UI_SCENARIO=$scenario" "SIMCTL_CHILD_FLUX_UI_ORIENTATION=$orientation" \
      xcrun simctl launch --terminate-running-process \
      "--stdout=$device_root/$scenario-stdout.log" "--stderr=$device_root/$scenario-stderr.log" \
      "$simulator_id" "$bundle_id" >> "$capture_root/simulator.log" 2>&1; then
      printf 'Failed to launch the %s scenario on %s.\n' "$scenario" "$device" >&2
      failed=1
      continue
    fi
    ready=false
    for ((attempt = 0; attempt < 30; attempt++)); do
      if [[ -f "$ready_file" ]]; then
        cp "$ready_file" "$device_root/$scenario-ready.json"
        ready=true
        break
      fi
      sleep 1
    done
    if ! run_bounded 20 xcrun simctl io "$simulator_id" screenshot --type=png "$device_root/$scenario.png" \
      >> "$capture_root/simulator.log" 2>&1; then failed=1; fi
    # The screen of a turned device is read from its framebuffer, which
    # stays upright: the capture is turned back as the hand holds it.
    if [[ "$orientation" == landscape && -f "$device_root/$scenario.png" ]]; then
      size="$(sips -g pixelWidth -g pixelHeight "$device_root/$scenario.png" | awk '/pixel/ {print $2}' | tr '\n' ' ')"
      read -r width height <<< "$size"
      if (( width < height )); then sips -r 270 "$device_root/$scenario.png" >/dev/null; fi
    fi
    status="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("status","none"))' "$device_root/$scenario-ready.json" 2>/dev/null || echo none)"
    if [[ "$ready" != true || "$status" != ready ]]; then
      printf 'No readiness for %s on %s (%s); its screenshot is diagnostic only.\n' "$scenario" "$device" "$status" >&2
      failed=1
    fi
    summary+=("$device/$scenario.png $status")
  done
done

printf '%s\n' "${summary[@]}"
if [[ "$failed" != 0 ]]; then
  echo 'FAIL: some iPhone or iPad scenarios did not settle; their screenshots are retained for inspection.' >&2
  exit 1
fi
printf 'PASS: %d iPhone and iPad screens settled and were captured in %s.\n' "${#summary[@]}" "$capture_root"
