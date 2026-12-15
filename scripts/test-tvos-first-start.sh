#!/bin/bash
# The first start of the Apple TV app, as on a device. tvOS refuses an app its
# Application Support folder, which a simulator accepts, and the UI fixtures
# keep the personal library in a temporary folder: neither saw 0.9.66 stop on
# the Apple TVs (« la bibliothèque personnelle ne peut pas être ouverte »,
# David, 13/12/2026). Here the production app starts in a temporary simulator
# with that folder locked. It must stay up, keep its personal library in its
# preferences, and write nothing in the locked folder.
#
# Usage: test-tvos-first-start.sh [output-directory] [--app path/to/FluxIPTVTV.app]
#   --app checks an app already built for the tvOS Simulator instead of
#   building this tree (Debug).
#   FLUX_PACKAGES_DIR=<dir> builds against packages already cloned there,
#   without resolving them on the network.
# Never downloads a runtime, never touches an existing simulator.
set -euo pipefail

output=""
app=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --app) app="${2:?--app needs a path}"; shift 2 ;;
    -*) printf 'Usage: %s [output-directory] [--app path/to/FluxIPTVTV.app]\n' "$0" >&2; exit 64 ;;
    *) output="$1"; shift ;;
  esac
done
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
output="${output:-$repo_root/build/logs/tvos-first-start}"
mkdir -p "$output"
output="$(cd "$output" && pwd)"
work="$(mktemp -d "${TMPDIR:-/tmp}/flux-tvos-first-start.XXXXXX")"
simulator=""

# macOS has no `timeout`: bound each simulator step, and only its own process.
bounded() {
  python3 "$repo_root/scripts/tvos_bounded.py" "$@"
}

cleanup() {
  if [[ -n "$simulator" ]]; then
    bounded 30 xcrun simctl shutdown "$simulator" >/dev/null 2>&1 || true
    bounded 60 xcrun simctl delete "$simulator" >/dev/null 2>&1 \
      || printf 'Could not delete the temporary simulator %s\n' "$simulator" >&2
  fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

# The newest installed tvOS runtime and an Apple TV it supports.
bounded 60 xcrun simctl list -j > "$work/simulators.json"
python3 - "$work/simulators.json" > "$work/selection.txt" <<'PY'
import json, re, sys
def version(value):
    return tuple((list(map(int, re.findall(r"\d+", str(value)))) + [0, 0, 0])[:3])
inventory = json.load(open(sys.argv[1]))
runtimes = [r for r in inventory.get("runtimes", []) if ".tvOS-" in r.get("identifier", "") and r.get("isAvailable")]
types = [d["identifier"] for d in inventory.get("devicetypes", []) if d.get("productFamily") == "Apple TV"]
for runtime in sorted(runtimes, key=lambda r: version(r.get("version", "0")), reverse=True):
    supported = [d.get("identifier") for d in runtime.get("supportedDeviceTypes", []) if isinstance(d, dict)]
    tvs = sorted((d for d in supported or types if d and "Apple-TV" in d), key=lambda d: ("1080p" in d, "4K" in d), reverse=True)
    if tvs:
        print(runtime["identifier"]); print(tvs[0]); break
else:
    sys.exit("No installed tvOS Simulator runtime: install one in Xcode Settings > Components. Nothing was checked.")
PY
{ IFS= read -r runtime; IFS= read -r device_type; } < "$work/selection.txt"
created="$(bounded 60 xcrun simctl create "Dock IPTV first start $$" "$device_type" "$runtime")"
[[ "$created" =~ ^[[:xdigit:]]{8}(-[[:xdigit:]]{4}){3}-[[:xdigit:]]{12}$ ]] || { echo 'simctl returned no simulator identifier.' >&2; exit 1; }
simulator="$created"
printf 'Runtime %s, %s, temporary simulator %s\n' "$runtime" "$device_type" "$simulator" | tee "$output/simulator.log"

if [[ -z "$app" ]]; then
  packages=()
  if [[ -n "${FLUX_PACKAGES_DIR:-}" ]]; then
    packages=(-clonedSourcePackagesDirPath "$FLUX_PACKAGES_DIR" -disableAutomaticPackageResolution)
  fi
  if ! bounded 1800 xcodebuild -project "$repo_root/FluxIPTV-AppleTV.xcodeproj" -scheme FluxIPTVTV \
      -configuration Debug -destination "platform=tvOS Simulator,id=$simulator" \
      -derivedDataPath "$work/DerivedData" ${packages[@]+"${packages[@]}"} \
      CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=NO build > "$output/build.log" 2>&1; then
    grep -E 'error:' "$output/build.log" | sort -u | head -20 >&2 || tail -40 "$output/build.log" >&2
    printf 'The tvOS app did not build. See %s\n' "$output/build.log" >&2
    exit 1
  fi
  app="$work/DerivedData/Build/Products/Debug-appletvsimulator/FluxIPTVTV.app"
fi
[[ -d "$app" ]] || { printf 'No app at %s\n' "$app" >&2; exit 1; }
bundle="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Info.plist")"
version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Info.plist")"

bounded 60 xcrun simctl boot "$simulator" >> "$output/simulator.log" 2>&1
bounded 300 xcrun simctl bootstatus "$simulator" -b >> "$output/simulator.log" 2>&1
bounded 300 xcrun simctl install "$simulator" "$app"
data="$(bounded 30 xcrun simctl get_app_container "$simulator" "$bundle" data)"
[[ "$data" == /* && "$data" != / && -d "$data/Library" ]] || { echo 'No app container.' >&2; exit 1; }
locked="$data/Library/Application Support"
mkdir -p "$locked"
chmod 555 "$locked"

launched="$(bounded 120 xcrun simctl launch "$simulator" "$bundle")"
pid="${launched##*: }"
[[ "$pid" =~ ^[1-9][0-9]*$ ]] || { echo 'No app process identifier.' >&2; exit 1; }
library="$data/Library/Preferences/$bundle.personal-library.plist"
has_profiles() {
  python3 - "$library" <<'PY'
import plistlib, sys
try:
    with open(sys.argv[1], "rb") as file:
        profiles = plistlib.load(file).get("dockiptv.library/profiles.json")
except (OSError, ValueError, plistlib.InvalidFileException):
    sys.exit(1)
sys.exit(0 if isinstance(profiles, bytes) and profiles else 1)
PY
}
for _ in $(seq 1 90); do
  kill -0 "$pid" 2>/dev/null || break
  if [[ -s "$library" ]] && has_profiles; then break; fi
  sleep 1
done
sleep 3
bounded 60 xcrun simctl io "$simulator" screenshot "$output/first-start.png" >/dev/null 2>&1 || true

failures=()
kill -0 "$pid" 2>/dev/null || failures+=("the app stopped")
has_profiles || failures+=("no personal library in the preferences ($bundle.personal-library)")
written="$(ls -A "$locked")"
[[ -z "$written" ]] || failures+=("it wrote in Application Support: $written")
chmod 755 "$locked"
if (( ${#failures[@]} )); then
  printf 'FIRST START FAILED (%s %s): %s\n' "$bundle" "$version" "$(IFS=';'; echo "${failures[*]}")" | tee -a "$output/simulator.log" >&2
  printf 'Screen: %s\n' "$output/first-start.png" >&2
  exit 1
fi
printf 'FIRST START OK (%s %s): personal library in the preferences, nothing in Application Support. Screen: %s\n' \
  "$bundle" "$version" "$output/first-start.png" | tee -a "$output/simulator.log"
