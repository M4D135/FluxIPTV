#!/bin/bash
# Real tvOS Simulator captures. Requires an already installed tvOS runtime;
# never downloads one, alters a user's simulator, or edits production sources.
set -euo pipefail

if [[ $# -gt 1 ]]; then
  printf 'Usage: %s [capture-directory]\n' "$0" >&2
  exit 64
fi
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
selected_flows="${FLUX_TVOS_FLOWS:-}"
selected_captures="${FLUX_TVOS_CAPTURES:-}"
# Validate selectors before creating a simulator or deriving any output paths.
if [[ -n "$selected_flows" && -n "$selected_captures" ]]; then
  echo 'Choose either remote flows or screen captures.' >&2
  exit 64
fi
if [[ -n "$selected_flows" ]]; then
  python3 - "$repo_root/Tests/Native/TVRemoteNavigationTests.swift" "$selected_flows" <<'PY'
from pathlib import Path
import os, re, sys
methods = set(re.findall(r"^\s*func\s+(test\w+)\s*\(", Path(sys.argv[1]).read_text(), re.MULTILINE))
requested = sys.argv[2].split()
if not requested or not set(requested) <= methods:
    sys.exit("Expected remote XCTest method names, got: " + sys.argv[2])
if len(requested) != len(set(requested)):
    sys.exit("Duplicate remote XCTest method names.")
# This debug fixture lacks FLUX_DISPLAY_PERFORMANCE. Its other optional
# checks require explicit XCTest launch settings (TVRemoteNavigationTests).
skipped = {"testRepeatedFilmDetailOpenings", "testDisplayPacingAtMaximumQuality"}
if os.getenv("TEST_RUNNER_FLUX_UI_MEASURE") != "1":
    skipped.update(name for name in methods if name.startswith("testMeasure"))
if not os.getenv("TEST_RUNNER_FLUX_UI_INSTALLED_APP"):
    skipped.add("testWalkTheInstalledApplicationAndCaptureIt")
if set(requested) <= skipped:
    sys.exit("All selected tests would be skipped. Check the fixture and TEST_RUNNER settings.")
PY
fi
if [[ -n "$selected_captures" && ( ! "$selected_captures" =~ ^[[:alnum:][:space:]_:+-]+$ || ! "$selected_captures" =~ [[:alnum:]] ) ]]; then
  echo 'Expected screen names.' >&2
  exit 64
fi
if [[ "$(uname -s)" != Darwin ]]; then
  echo 'This native tvOS UI test requires macOS, Xcode and an installed tvOS Simulator runtime.' >&2
  exit 1
fi
for executable in xcrun xcodebuild python3; do
  if ! command -v "$executable" >/dev/null 2>&1; then
    printf 'Required executable is missing: %s\n' "$executable" >&2
    exit 1
  fi
done
if ! xcrun --find simctl >/dev/null 2>&1; then
  echo 'Select a full Xcode installation with tvOS Simulator support before running this test.' >&2
  exit 1
fi

capture_root="${1:-$repo_root/build/logs/tvos-catalog-ui}"
mkdir -p "$capture_root"
capture_root="$(cd "$capture_root" && pwd)"
smoke_root="$(mktemp -d "${TMPDIR:-/tmp}/flux-tvos-catalog-ui.XXXXXX")"
simulator_id=""
bundle_id='com.m4d135.FluxIPTV.TVCatalogUISmoke'

# macOS has no built-in `timeout`. Bound simulator operations and terminate
# only the command's own process group, never another developer's processes.
run_bounded() {
  python3 "$repo_root/scripts/tvos_bounded.py" "$@"
}

cleanup() {
  if [[ -n "$simulator_id" ]]; then
    run_bounded 15 xcrun simctl terminate "$simulator_id" "$bundle_id" >/dev/null 2>&1 || true
    run_bounded 30 xcrun simctl shutdown "$simulator_id" >/dev/null 2>&1 || true
    if ! run_bounded 30 xcrun simctl delete "$simulator_id" >/dev/null 2>&1; then
      printf 'Cleanup could not delete the temporary Flux TV UI simulator: %s\n' "$simulator_id" >&2
    fi
  fi
  rm -rf "$smoke_root"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

run_bounded 30 xcrun simctl list -j > "$smoke_root/simulators.json"
python3 - "$smoke_root/simulators.json" "$repo_root/FluxIPTV-AppleTV.xcodeproj/project.pbxproj" > "$smoke_root/selection.txt" <<'PY'
import json
import re
import sys

def version(value):
    parts = [int(part) for part in re.findall(r"\d+", str(value))]
    return tuple((parts + [0, 0, 0])[:3])

with open(sys.argv[1]) as file:
    inventory = json.load(file)
with open(sys.argv[2]) as file:
    targets = re.findall(r'TVOS_DEPLOYMENT_TARGET\s*=\s*([\d.]+)', file.read())
minimum = max((version(value) for value in targets), default=(17, 0, 0))
runtimes = [runtime for runtime in inventory.get("runtimes", [])
            if ".tvOS-" in runtime.get("identifier", "")
            and runtime.get("isAvailable", False)
            and version(runtime.get("version", "0")) >= minimum]
types = [device for device in inventory.get("devicetypes", [])
         if device.get("productFamily") == "Apple TV" or "Apple-TV" in device.get("identifier", "")]
for runtime in sorted(runtimes, key=lambda item: version(item.get("version", "0")), reverse=True):
    supported = {item.get("identifier") for item in runtime.get("supportedDeviceTypes", []) if isinstance(item, dict)}
    compatible = [device for device in types
                  if (not supported or device["identifier"] in supported)
                  and version(device.get("minRuntimeVersionString", "0")) <= version(runtime["version"])
                  and version(device.get("maxRuntimeVersionString", "65535")) >= version(runtime["version"])]
    # A 1080p Apple TV keeps compositor captures portable and inexpensive.
    compatible.sort(key=lambda item: ("1080p" in item.get("name", "").lower(),
                                      "4K" in item.get("name", ""), item.get("name", "")), reverse=True)
    if compatible:
        print(runtime["identifier"])
        print(compatible[0]["identifier"])
        print(runtime.get("name", runtime["identifier"]))
        print(compatible[0].get("name", compatible[0]["identifier"]))
        break
else:
    print("No available tvOS Simulator runtime/device matches this target. Install a compatible tvOS runtime in Xcode Settings > Components, then rerun. No runtime was downloaded and this check has NOT passed.", file=sys.stderr)
    sys.exit(1)
PY
{
  IFS= read -r runtime_id
  IFS= read -r device_type
  IFS= read -r runtime_name
  IFS= read -r device_name
} < "$smoke_root/selection.txt"
printf 'Native capture runtime: %s; device: %s\n' "$runtime_name" "$device_name" | tee "$capture_root/simulator.log"

smoke_repo="$smoke_root/repository"
python3 "$repo_root/scripts/tvos_fixture.py" "$smoke_repo"
mkdir -p "$smoke_repo/Tests/Native"
cp "$repo_root/Tests/Native/TVRemoteNavigationTests.swift" "$smoke_repo/Tests/Native/"
# Only this copy's normal @main file is replaced. All views, styles, project
# settings and bundled resources are the production ones under review.
cat "$repo_root/Tests/Native/TVCatalogUISmoke.swift" "$repo_root/Tests/Native/TVDisplayPerformance.swift" > "$smoke_repo/FluxIPTVMac/FluxIPTVApp.swift"
# The trailer is a generated H.264 test pattern. Only the disposable fixture
# bundle carries it; no delivered app resource or provider stream is changed.
cp "$repo_root/Tests/Native/Fixtures/trailer.mp4" "$smoke_repo/FluxIPTVMac/BackdropsTV/Backdrops/fixture-trailer.mp4"
created="$(run_bounded 30 xcrun simctl create "Flux TV UI Smoke $$" "$device_type" "$runtime_id")"
if [[ ! "$created" =~ ^[[:xdigit:]]{8}(-[[:xdigit:]]{4}){3}-[[:xdigit:]]{12}$ ]]; then
  echo 'simctl did not return a valid temporary simulator identifier.' >&2
  exit 1
fi
simulator_id="$created"
printf 'Temporary simulator: %s\n' "$simulator_id" >> "$capture_root/simulator.log"

# Twenty-five minutes: ten were spent here on a hosted machine (6c27b8b on main).
if run_bounded 1500 xcodebuild -project "$smoke_repo/FluxIPTV-AppleTV.xcodeproj" \
  -scheme FluxIPTVTV -configuration Debug -destination "platform=tvOS Simulator,id=$simulator_id" \
  -derivedDataPath "$smoke_root/DerivedData" \
  'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING' \
  "PRODUCT_BUNDLE_IDENTIFIER=$bundle_id" CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=YES build \
  > "$capture_root/build.log" 2>&1; then
  echo 'Built the native tvOS fixture with production ContentView and styles.'
else
  tail -80 "$capture_root/build.log" >&2
  printf 'Native tvOS fixture build failed. See %s\n' "$capture_root/build.log" >&2
  exit 1
fi

run_bounded 30 xcrun simctl boot "$simulator_id" >> "$capture_root/simulator.log" 2>&1
run_bounded 180 xcrun simctl bootstatus "$simulator_id" -b >> "$capture_root/simulator.log" 2>&1
fixture_app="$smoke_root/DerivedData/Build/Products/Debug-appletvsimulator/FluxIPTVTV.app"
# A freshly migrated CI simulator can install slowly after bootstatus succeeds.
# Keep installation bounded without changing any native scenario deadline.
run_bounded 120 xcrun simctl install "$simulator_id" "$fixture_app" >> "$capture_root/simulator.log" 2>&1
data_container="$(run_bounded 15 xcrun simctl get_app_container "$simulator_id" "$bundle_id" data)"
failed=0
capture_paths=()
restoration_started=false
# FLUX_TVOS_FLOWS="testA testB" plays only these remote flows, without the
# captures: a correction is tried again in minutes. A delivery plays everything.
# testDockPositionsGiveTheCatalogueItsFullHeight captures each dock placement.
# testFilmPreservesTheCatalogueUnderItsFicheAndAfterPlayback exercises a local film.
# FLUX_TVOS_CAPTURES="settings-graphics-light theme-neon:live folds-column-live:live-many" captures only
# these screens, without the remote flows: a drawing is looked at again in
# minutes. A delivery captures everything.
# FLUX_UI_PROFILE=appleCinema draws the captures with an appearance concept
# of the fixture (its default stays the one of the application).
ui_profile="${FLUX_UI_PROFILE:-}"
capture_cases='home movie movies movies-many movies-many-lean lists dock dock-home dock-folder dock-lists series seasons live live-many live-many-light player player-film player-tracks player-settings player-banner player-banner-opening zapping settings settings-list settings-appearance settings-graphics settings-graphics-light settings-remote welcome add-source search-empty search-result live-fr live-es country-picker live-restored:1 live-restored:2 live-restored:3 theme-neon:live theme-artDeco:movie folds-column-live:live-many folds-column-movie:movies-many nodock:movies-many horizontal:movies-many series-many nodock:series-many'
if [[ -n "$selected_flows" ]]; then
  capture_cases=''
  printf 'Selected remote flows only, no captures: %s\n' "$selected_flows"
elif [[ -n "$selected_captures" ]]; then
  if [[ "$selected_captures" != all ]]; then capture_cases="$selected_captures"; fi
  printf 'Selected captures only, no remote flows: %s\n' "$selected_captures"
fi
for capture_case in $capture_cases; do
  scenario="${capture_case%%:*}"
  capture_label="$scenario"
  scenario_root="$capture_root"
  if [[ "$scenario" == live-restored ]]; then
    # Clear the canonical pair once, only when we repeat this check.
    if [[ "$restoration_started" == false ]]; then
      rm -f "$capture_root/live-restored-ready.json" "$capture_root/live-restored.png" \
        "$capture_root/live-restored-stdout.log" "$capture_root/live-restored-stderr.log"
      restoration_started=true
    fi
    capture_label="live-restored-attempt-${capture_case#*:}"
    scenario_root="$capture_root/repeats/$capture_label"
  fi
  # "theme-neon:live": the screen of a scenario again, its dock and its
  # windows drawn in a theme of the app; the remote must find the same
  # places in it. Its files go apart, beside the canonical ones.
  theme=''
  if [[ "$scenario" == theme-* ]]; then
    theme="${scenario#theme-}"
    scenario="${capture_case#*:}"
    capture_label="$scenario-$theme"
    scenario_root="$capture_root/themes/$theme"
  fi
  # "folds-column-live:live-many": the screen of a scenario with panels
  # folded away to their strips (0.9.12), "+" between two of them. The
  # remote must find the same title in the table that takes their width.
  folds=''
  if [[ "$scenario" == folds-* ]]; then
    folds="${scenario#folds-}"
    scenario="${capture_case#*:}"
    capture_label="$scenario-folds-$folds"
    scenario_root="$capture_root/folds/$folds"
  fi
  # "nodock:movies-many": the screen of a scenario as the app shows it by
  # default since the 0.9.17, without the dock; "horizontal:movies-many" the same
  # with its catalogue scrolling horizontally. Their files go apart too.
  dock_hidden=''
  catalog_axis='vertical'
  if [[ "$scenario" == nodock || "$scenario" == horizontal ]]; then
    dock_hidden=1
    if [[ "$scenario" == horizontal ]]; then catalog_axis=horizontal; fi
    variant="$scenario"
    scenario="${capture_case#*:}"
    capture_label="$scenario-$variant"
    scenario_root="$capture_root/$variant"
  fi
  mkdir -p "$scenario_root"
  scenario_failed=0
  printf 'Native tvOS scenario: %s\n' "$capture_label"
  case "$scenario" in
    movie) filename='movie-detail.png' ;;
    movies) filename='movie-catalog.png' ;;
    movies-many) filename='movie-catalog-large.png' ;;
    movies-many-lean) filename='movie-catalog-lean.png' ;;
    series-many) filename='series-catalog-large.png' ;;
    lists) filename='favorite-lists.png' ;;
    dock) filename='dock-shortcuts.png' ;;
    dock-home) filename='home-dock.png' ;;
    dock-folder) filename='dock-folder.png' ;;
    dock-lists) filename='lists-dock.png' ;;
    series) filename='series-s12-e15-detail.png' ;;
    seasons) filename='series-seasons.png' ;;
    live) filename='live-catalog.png' ;;
    live-many) filename='live-catalog-large.png' ;;
    live-many-light) filename='live-catalog-light.png' ;;
    home) filename='home.png' ;;
    player) filename='player-live.png' ;;
    player-film) filename='player-film.png' ;;
    player-tracks) filename='player-languages.png' ;;
    player-settings) filename='player-settings.png' ;;
    player-banner) filename='player-banner.png' ;;
    live-guide) filename='live-guide-banner.png' ;;
    player-banner-opening) filename='player-banner-opening.png' ;;
    zapping) filename='player-zapping.png' ;;
    settings) filename='settings-sources.png' ;;
    settings-list) filename='settings-sources-list.png' ;;
    settings-appearance) filename='settings-appearance.png' ;;
    settings-graphics) filename='settings-graphics.png' ;;
    settings-graphics-light) filename='settings-graphics-light.png' ;;
    settings-remote) filename='settings-remote.png' ;;
    welcome) filename='welcome.png' ;;
    add-source) filename='add-source.png' ;;
    search-empty) filename='search-empty.png' ;;
    search-result) filename='search-result.png' ;;
    live-fr) filename='live-france.png' ;;
    live-es) filename='live-spain.png' ;;
    country-picker) filename='live-country-picker.png' ;;
    live-restored) filename='live-restored.png' ;;
    *) printf 'Unknown capture: %s\n' "$capture_case" >&2; exit 64 ;;
  esac
  capture_id="$(uuidgen)"
  ready_file="$data_container/Library/Caches/FluxTVCatalogUI-$capture_id-ready.json"
  rm -f "$scenario_root/$scenario-ready.json" "$scenario_root/$filename" \
    "$scenario_root/$scenario-stdout.log" "$scenario_root/$scenario-stderr.log"
  # Terminate any surviving fixture process before each launch, including repeats.
  if ! run_bounded 30 env "SIMCTL_CHILD_FLUX_UI_CAPTURE_ID=$capture_id" "SIMCTL_CHILD_FLUX_UI_SCENARIO=$scenario" "SIMCTL_CHILD_FLUX_UI_THEME=$theme" \
    "SIMCTL_CHILD_FLUX_UI_FOLDS=${folds//+/,}" "SIMCTL_CHILD_FLUX_UI_PROFILE=$ui_profile" \
    "SIMCTL_CHILD_FLUX_UI_DOCK_HIDDEN=$dock_hidden" "SIMCTL_CHILD_FLUX_UI_CATALOG_AXIS=$catalog_axis" \
    xcrun simctl launch --terminate-running-process \
    "--stdout=$scenario_root/$scenario-stdout.log" "--stderr=$scenario_root/$scenario-stderr.log" \
    "$simulator_id" "$bundle_id" >> "$capture_root/simulator.log" 2>&1; then
    printf 'Failed to launch the %s scenario.\n' "$capture_label" >&2
    scenario_failed=1
  fi
  # Indexing 58,093 fixture films and mounting SwiftUI precede the focus probe.
  # Give each phase its own bound. Never accept its start marker as a result.
  started=$SECONDS
  observation_started=false
  for ((attempt = 0; attempt < 30; attempt++)); do
    if [[ -f "$ready_file" ]] || grep -Fxq "FLUX_UI_OBSERVING $scenario" "$scenario_root/$scenario-stderr.log" 2>/dev/null; then
      observation_started=true
      break
    fi
    sleep 1
  done
  observing=$SECONDS
  if [[ "$observation_started" == true ]]; then
    for ((attempt = 0; attempt < 30; attempt++)); do
      [[ -f "$ready_file" ]] && break
      sleep 1
    done
  fi
  ready=false
  if [[ -f "$ready_file" ]]; then
    cp "$ready_file" "$scenario_root/$scenario-ready.json"
    ready=true
  fi
  printf '%s: preparation %d s, observation started=%s, waiting for result %d s.\n' "$capture_label" "$((observing-started))" "$observation_started" "$((SECONDS-observing))"
  # A fresh tvOS simulator may show its first-use Control Center tip over the
  # first screenshot. Let that system overlay expire after readiness is proven.
  if [[ "$scenario" == home && "$ready" == true ]]; then sleep 10; fi
  # Retain compositor evidence even when readiness/focus assertions failed.
  if ! run_bounded 20 xcrun simctl io "$simulator_id" screenshot --type=png "$scenario_root/$filename" \
    >> "$capture_root/simulator.log" 2>&1; then scenario_failed=1; fi
  capture_paths+=("$scenario_root/$filename")
  if [[ "$ready" != true ]]; then
    printf 'No readiness report for %s within the fixture preparation and focus deadlines; its screenshot is diagnostic only.\n' "$capture_label" >&2
    scenario_failed=1
  elif ! python3 - "$scenario_root/$scenario-ready.json" "$scenario" <<'PY'
import json
import sys

with open(sys.argv[1]) as file:
    report = json.load(file)
print(json.dumps(report, ensure_ascii=False, indent=2))
if (report.get("status") != "ready" or report.get("scenario") != sys.argv[2]
        or report.get("boundedNativeFocus") is not True
        or report.get("largeEnoughNativeControl") is not True
        or report.get("expectedControlFrameObserved") is not True
        or report.get("expectedControlProbeCount") != 1
        or report.get("nativeFocusMatchesExpectedControl") is not True
        or report.get("sceneKitViewMounted") is not False):
    print("Native focus/detail readiness failed; screenshot retained for inspection.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] in ("player-banner", "player-banner-opening", "live-guide"):
    if (any(report.get(key) is not True for key in ("channelBannerTested", "channelBannerInsideSafeArea", "channelBannerPlaced",
                                                    "channelBannerPlaybackStateMatches"))
            or report.get("channelBannerProbeCount") != 1
            or report.get("channelBannerCommandsOnScreen") != []):
        print("The banner of the channel is not alone at the foot of the picture, inside the safe area.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] == "live-guide" and report.get("bundledMoviePlaying") is not True:
    print("The guide did not capture the bundled moving video.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] == "series" and report.get("requestedEpisodeID") != "fixture-series-s12-e15":
    print("The episode 15 restoration fixture was not selected.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] == "seasons":
    if (report.get("expectedInitialControlIdentifier") != "media-detail-play"
            or report.get("fullyVisibleNativeFocus") is not True):
        print("The first-season fiche must open on its fully visible Play action.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] in ("movie", "series", "seasons"):
    trailer_ids = report.get("detailTrailerControlIDs") or []
    trailer_disabled = report.get("detailTrailerControlDisabled")
    trailer_expected = 1 if sys.argv[2] == "movie" else 0
    if (any(report.get(key) is not True for key in ("detailBoxTested", "detailBoxLargeEnough", "detailBoxFullyVisible"))
            or report.get("detailBoxProbeCount") != 1
            or report.get("detailTrailerKeyExpected") is not (sys.argv[2] == "movie")
            or len(trailer_ids) != trailer_expected
            or (trailer_expected and trailer_disabled is not True)
            or (report.get("detailMuteControlIDs") or []) != []
            or report.get("detailPlayerLayerCount") != 0
            or report.get("detailWebViewCount") != 0):
        print("The film/series detail must show one large visible box, the film's trailer key dimmed and disabled where the film has none, and no mounted player.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] == "movie":
    if (report.get("detailFullScreenProbeCount") != 1
            or report.get("detailFullScreenLargeEnough") is not True
            or report.get("detailFullScreenFullyVisible") is not True):
        print("The film detail is not a fully visible full-screen page.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] == "live" and report.get("selectedItemID") != "fixture-live-0":
    print("The live fixture did not select its first channel.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] == "movies" and report.get("selectedItemID") != "fixture-movie-1":
    print("The movie catalogue fixture did not select its second poster.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] in ("movies", "search-result") and report.get("fullyVisibleNativeFocus") is not True:
    print("The focused movie card extends outside its visible safe viewport.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] == "welcome" and report.get("selectedItemID") != "":
    print("The welcome fixture unexpectedly selected catalogue content.", file=sys.stderr)
    sys.exit(1)
if sys.argv[2] == "add-source":
    if (report.get("sourceFormTested") is not True
            or report.get("sourceFormSubmitProbeCount") != 1
            or report.get("sourceFormSubmitVisible") is not True
            or report.get("sourceFormScrolls") is not False
            or report.get("fullyVisibleNativeFocus") is not True):
        print("The source form must fill the screen: its submit button inside the safe area, nothing to scroll.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2].startswith("search-"):
    required = ("searchSubmissionTested", "searchDeferredDuringFiltering", "searchSettledOnExpectedTarget",
                "searchResultsMatch", "searchRejectedStaleActivation")
    if any(report.get(key) is not True for key in required):
        print("The production search submit/filter/activation assertions did not pass.", file=sys.stderr)
        sys.exit(1)
    expected_control, expected_focus, expected_results = (
        ("search-kind-movie", "search-kind-movie", []) if sys.argv[2] == "search-empty"
        else ("catalog-card-fixture-movie-0", "fixture-movie-0", ["fixture-movie-0"]))
    if (report.get("expectedInitialControlIdentifier") != expected_control
            or report.get("searchExpectedFocusID") != expected_focus
            or report.get("searchResultIDs") != expected_results):
        print("The search scenario did not target its expected column row/result.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] in ("live-fr", "live-es", "country-picker", "live-restored"):
    required = ("countryFilterTested", "countrySelectionMatches", "countryFilteringSettled",
                "countryResultsMatch", "countryAvailableCountsMatch", "countryUnclassifiedRetained",
                "fullyVisibleNativeFocus")
    if any(report.get(key) is not True for key in required):
        print("The production country filter, inventory or visible focus assertions did not pass.", file=sys.stderr)
        sys.exit(1)
    if sys.argv[2] == "live-es":
        expected_code, expected_ids = "ES", ["fixture-country-es-0", "fixture-country-es-1"]
    else:
        expected_code, expected_ids = "FR", ["fixture-country-fr-0", "fixture-country-fr-1", "fixture-country-fr-2"]
    # The restored channel stands in its group, a part of the country.
    expected_first = "fixture-country-fr-1" if sys.argv[2] == "live-restored" else expected_ids[0]
    expected_control = "live-country-option-FR" if sys.argv[2] == "country-picker" else "live-channel-" + expected_first
    if (report.get("countryCode") != expected_code
            or report.get("countryResultIDs") != expected_ids
            or report.get("selectedItemID") != expected_first
            or report.get("expectedInitialControlIdentifier") != expected_control
            or report.get("countryAvailableCounts") != {"FR": 3, "ES": 2, "GB": 2, "unclassified": 2}
            or report.get("countryPickerRequested") is not (sys.argv[2] == "country-picker")):
        print("The country scenario did not preserve the intended mixed catalogue and selected control.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] == "live-restored":
    if (report.get("browsingUIRestorationTested") is not True
            or report.get("browsingUIRestorationMatches") is not True
            or report.get("browsingUISelectionSeeded") is not False
            or report.get("browsingRestoredGroup") != "[FR] Cinéma"
            or report.get("browsingRestoredSearch") != ""
            or report.get("browsingRestoredGroupSearch") != "Cin"
            or report.get("browsingRestoredItemID") != "fixture-country-fr-1"):
        print("The actual UI did not restore persisted filters and native focus without a seeded selection, or showed the query an older version saved.", file=sys.stderr)
        sys.exit(1)
if sys.argv[2] == "country-picker":
    required = ("browsingPersistenceTested", "browsingSectionRoundTripPassed", "browsingStoredDataObserved",
                "browsingRecreationPassed", "browsingRefreshPassed", "browsingMediaContextsIndependent",
                "browsingSearchScreenPassed")
    if any(report.get(key) is not True for key in required):
        print("Browsing filters did not survive the search, section changes, preferences recreation and catalogue refresh.", file=sys.stderr)
        sys.exit(1)
PY
  then scenario_failed=1; fi
  run_bounded 15 xcrun simctl terminate "$simulator_id" "$bundle_id" >> "$capture_root/simulator.log" 2>&1 || true
  if [[ "$scenario_failed" -ne 0 ]]; then
    failed=1
  elif [[ "$scenario_root" == "$capture_root/repeats/"* ]]; then
    cp "$scenario_root/$filename" "$capture_root/$filename"
    cp "$scenario_root/$scenario-ready.json" "$capture_root/$scenario-ready.json"
    for stream in stdout stderr; do
      if [[ -f "$scenario_root/$scenario-$stream.log" ]]; then
        cp "$scenario_root/$scenario-$stream.log" "$capture_root/$scenario-$stream.log"
      else
        rm -f "$capture_root/$scenario-$stream.log"
      fi
    done
  fi
done

# Validate actual simctl PNGs with Apple's decoder. No third-party Python image
# packages are required, and the images remain available even on assertion failure.
cat > "$smoke_root/ValidateCaptures.swift" <<'SWIFT'
import CoreGraphics
import Foundation
import ImageIO

var failed = false
for path in CommandLine.arguments.dropFirst() {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
          let context = CGContext(data: nil, width: 96, height: 54, bitsPerComponent: 8, bytesPerRow: 96 * 4,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
          let bytes = context.data?.assumingMemoryBound(to: UInt8.self) else {
        fputs("FAIL: Missing or unreadable simulator PNG: \(path)\n", stderr)
        failed = true
        continue
    }
    context.draw(image, in: CGRect(x: 0, y: 0, width: 96, height: 54))
    var low = 255, high = 0, visible = 0, bright = 0
    for pixel in 0..<(96 * 54) where bytes[pixel * 4 + 3] > 20 {
        visible += 1
        let luminance = (3 * Int(bytes[pixel * 4]) + 6 * Int(bytes[pixel * 4 + 1]) + Int(bytes[pixel * 4 + 2])) / 10
        low = min(low, luminance); high = max(high, luminance)
        if luminance > 190 { bright += 1 }
    }
    let nonempty = image.width >= 1920 && image.height >= 1080 && visible > 4000 && high - low > 35
    print("\(URL(fileURLWithPath: path).lastPathComponent): \(image.width)×\(image.height), luminance range=\(high - low), bright fraction=\(Double(bright) / Double(max(1, visible))), nonempty=\(nonempty)")
    if !nonempty { failed = true }
}
exit(failed ? 1 : 0)
SWIFT
if [[ -z "$selected_flows" ]]; then
  if ! run_bounded 120 xcrun swift -module-cache-path "$smoke_root/ModuleCache" "$smoke_root/ValidateCaptures.swift" \
    "${capture_paths[@]}" \
    > "$capture_root/capture-validation.log" 2>&1; then failed=1; fi
  cat "$capture_root/capture-validation.log"
fi
if [[ -n "$selected_captures" ]]; then
  if [[ "$failed" -ne 0 ]]; then
    printf 'FAIL: the selected captures. Review PNGs and logs in %s\n' "$capture_root" >&2
    exit 1
  fi
  printf 'PASS: the selected captures only, without the remote flows: %s\n' "$selected_captures"
  exit 0
fi

# Add the UI-test runner only after the unchanged capture checks. The delivered
# projects stay untouched, and XCTest attachments live inside this xcresult,
# keeping the thirty-five canonical gallery PNG paths unchanged.
rm -rf "$capture_root/remote-navigation.xcresult" "$capture_root/remote-navigation-attachments"
rm -f "$capture_root/remote-navigation.log" "$capture_root/remote-attachments-export.log"
if python3 "$repo_root/scripts/add-tvos-remote-test-target.py" \
  --smoke-repository "$smoke_repo" --app-bundle-id "$bundle_id" \
  > "$capture_root/remote-target.log" 2>&1 \
  && run_bounded 30 plutil -lint "$smoke_repo/FluxIPTV-AppleTV.xcodeproj/project.pbxproj" \
  >> "$capture_root/remote-target.log" 2>&1; then
  # Thirty-three flows: twenty minutes on a recent Mac. Hosted Intel runners
  # took forty-nine and sixty-seven, compilation included (6c27b8b, on the
  # branch and on main), then ninety less ten seconds (8d17f5c on main): the
  # bound of ninety minutes stopped xcodebuild while it wrote the results of
  # flows that had all passed. A hundred and ten leave room for a slower one.
  # TEST_RUNNER_FLUX_UI_PATIENCE, when the caller sets it, reaches the flows
  # as FLUX_UI_PATIENCE: how many times longer the screen keeps what leaves
  # by itself, for a machine that answers slowly.
  printf 'Remote flows: patience %s\n' "${TEST_RUNNER_FLUX_UI_PATIENCE:-1}"
  # A hosted machine answers slowly enough that a flow which passes here
  # misses the focus now and then, even three times more patient (aabaf54 on
  # main: the fiche of a film and a message, two flows of thirty-seven).
  # Where the caller asks for patience, a flow that fails is played once
  # more, and the run fails only if it fails again; here every flow plays once.
  retry=()
  if (( ${TEST_RUNNER_FLUX_UI_PATIENCE:-1} > 1 )); then
    retry=(-retry-tests-on-failure -test-iterations 2)
    printf 'Remote flows: a flow that fails is played once more\n'
  fi
  only_testing=()
  for flow in $selected_flows; do
    only_testing+=("-only-testing:FluxIPTVTVRemoteNavigationTests/TVRemoteNavigationTests/$flow")
  done
  if run_bounded 6600 xcodebuild -project "$smoke_repo/FluxIPTV-AppleTV.xcodeproj" \
    -scheme FluxIPTVTVRemoteNavigation -configuration Debug \
    -destination "platform=tvOS Simulator,id=$simulator_id" \
    -derivedDataPath "$smoke_root/DerivedData" -parallel-testing-enabled NO \
    -resultBundlePath "$capture_root/remote-navigation.xcresult" \
    'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING' \
    CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=YES ${only_testing[@]+"${only_testing[@]}"} ${retry[@]+"${retry[@]}"} test \
    2>&1 | tee "$capture_root/remote-navigation.log" | python3 -u -c '
import sys
for line in sys.stdin:
    if (line.startswith("Test Case ") or "error: -[" in line
            or "TV_REMOTE rendered synopsis" in line or "TV_REMOTE native frame" in line
            or "TV_REMOTE grid " in line or line.startswith("TV_DOCK ") or ("TV_REMOTE " in line and " OCR" in line)):
        print(line.rstrip()[:1400], flush=True)
'; then
    if [[ -n "$selected_flows" ]]; then
      printf 'PASS: the selected remote flows: %s\n' "$selected_flows"
    else
      echo 'PASS: XCUIRemote country selection in the column, every zone by the arrows alone, Menu from a list giving the remote to Back in the bar before retracing the screens down to the home screen, film fiche with its lists and description, series fiche by columns, player panels during a stream, zapping by the list and by the commands back to the watched channel, a message taking the remote and returning it, continuous catalogues crossing their former page boundaries in both axes, the channels as a table whose column folds away and comes back, the axis control retaining focus and the original selected title, a held direction visiting the dock and returning to the same title, what a move of the remote rebuilds in catalogues of real size, the dock with its shortcuts to a film, a channel, a series, a season and an episode and its folder opened as a fan, Back held straight to the home screen, restored-channel reentry and failed-source reconnect highlight, Lecture/Pause going round the zones of a long page of films as the hands of a clock: the bar, the column, the search and the title that was left, the two rows of the home screen, and a folder of the dock opening the folder it holds, the bar drawn magnified where the remote is, no press toward an edge leading nowhere after a pause and Right past the right edge coming round to the left at the same height, Lecture/Pause held switching between the classic remote and the mouse, the pointer giving the focus to the channels and the icons it crosses and opening the channel under it, the pointer riding the list of the channels as a scroll pointer and leaving it by its side, the pointer pushing the settings down to choose a shape and pressing « Classique » back to the classic remote, and the search as a screen of its own: its field and its column, Menu back to the films, no section keeping a query.'
    fi
  else
    failed=1
    tail -100 "$capture_root/remote-navigation.log" >&2
    # The tail rarely says which flows failed: list them, with their first error.
    echo 'Failed remote flows:' >&2
    grep -E "Test Case '.*' failed|error: -\\[" "$capture_root/remote-navigation.log" | cut -c1-400 >&2 || true
    # Reproduce a live-guide startup loss under the debugger on this same
    # simulator. XCTest may retain only the AX disconnect, without the crash
    # stack, while the simulator itself is removed at the end of the run.
    if [[ -n "${GITHUB_ACTIONS:-}" ]] && grep -q 'Lost connection to the application' "$capture_root/remote-navigation.log" \
      && grep -Eq 'test(GuideGridKeepsTheTimeSlotAcrossChannels|LiveProgrammeBannerKeepsChannelPlayingWhileBrowsing).*failed' "$capture_root/remote-navigation.log"; then
      run_bounded 15 xcrun simctl terminate "$simulator_id" "$bundle_id" >/dev/null 2>&1 || true
      launch="$(run_bounded 25 env SIMCTL_CHILD_FLUX_UI_REMOTE_TESTING=1 SIMCTL_CHILD_FLUX_UI_SCENARIO=live-guide \
        xcrun simctl launch --wait-for-debugger "$simulator_id" "$bundle_id")" || true
      app_pid="${launch##*: }"
      if [[ "$app_pid" =~ ^[0-9]+$ ]]; then
        run_bounded 75 xcrun lldb --batch -o "process attach --pid $app_pid" -o continue \
          -o 'thread backtrace all -c 30' -k 'thread backtrace all -c 30' \
          > "$capture_root/live-guide-startup-debugger.log" 2>&1 || true
        run_bounded 15 xcrun simctl terminate "$simulator_id" "$bundle_id" >/dev/null 2>&1 || true
      fi
    fi
  fi
else
  failed=1
  cat "$capture_root/remote-target.log" >&2
fi

# Export original attachments and Xcode's manifest even after test failures so
# the actual remote-action screenshots can be reviewed without a Mac/Xcode.
# Two minutes, then five: after the flows of 6c27b8b on a hosted machine, the
# first call to xcresulttool did not answer within thirty seconds, and the
# Apple TV entry failed although every screen and every flow had passed.
if [[ -d "$capture_root/remote-navigation.xcresult" ]]; then
  if run_bounded 120 xcrun xcresulttool help export attachments \
    > "$capture_root/remote-attachments-export.log" 2>&1 \
    && run_bounded 300 xcrun xcresulttool export attachments \
    --path "$capture_root/remote-navigation.xcresult" \
    --output-path "$capture_root/remote-navigation-attachments" \
    >> "$capture_root/remote-attachments-export.log" 2>&1; then
    printf 'Exported original XCTest attachments and manifest to %s\n' "$capture_root/remote-navigation-attachments"
  else
    failed=1
    echo 'FAIL: Could not export the XCTest remote-navigation attachments.' >&2
    tail -60 "$capture_root/remote-attachments-export.log" >&2
  fi
else
  failed=1
  echo 'FAIL: No remote-navigation xcresult was produced; no remote-action evidence is available.' >&2
fi

if [[ "$failed" -ne 0 ]]; then
  printf 'FAIL: Native tvOS UI capture or remote-navigation checks failed. Review PNGs, xcresult and logs in %s\n' "$capture_root" >&2
  exit 1
fi
if [[ -n "$selected_flows" ]]; then
  printf 'PASS: selected remote flows only; the captures were not run.\n'
  exit 0
fi
printf 'PASS: Forty-two native tvOS screens (thirty-five scenarios, two of them again in a theme of the app, three with panels folded, two without the dock, one of them scrolling horizontally with a compact preview) have native focus matching the measured intended control, bounded everywhere but on the bare picture of a channel, whose banner stands alone inside the safe area, and nonempty compositor captures; both production search submissions reject stale activation; France, Spain and the country picker preserve the mixed catalogue; browsing filters survive section changes, preferences recreation and catalogue refresh; the actual UI restores saved filters and native focus without a seeded selection on all three cold launches.\n'
printf 'Review the PNGs in %s for actual glass, readable menus, channel size, clipping, episode restoration and country selection.\n' "$capture_root"
printf 'XCUIRemote also checks native simulator navigation with retained XCTest screenshots; physical Apple TV hardware rendering and provider playback still need their own verification.
'
