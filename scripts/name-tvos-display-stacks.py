#!/usr/bin/env python3
"""Name the main-thread stacks sampled by a `test-tvos-display-performance.py --stacks` pass.

For each pause of a phase (an interval beyond two refreshes), prints the processor time the
main thread spent in it, where that thread was (the leaf), and the frames present in most of
its sampled stacks. Addresses are named with atos from the dSYM kept beside the samples and
from the symbols Xcode keeps for the device (~/Library/Developer/Xcode/tvOS DeviceSupport).
XCTest turns accessibility on: frames of SwiftUI's accessibility graph in these stacks are
work a viewer without VoiceOver does not pay for.
"""
import argparse
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", type=Path, help="A sample-N folder written with --stacks")
    parser.add_argument("--dsym", type=Path, help="FluxIPTVTV.app.dSYM (default: beside the samples)")
    parser.add_argument("--symbols", type=Path, required=True,
                        help="Symbols folder of the device, e.g. '…/tvOS DeviceSupport/AppleTV5,3 26.6.1 (23L781)/Symbols'")
    parser.add_argument("--phases", nargs="*", default=["grid", "detail", "video", "return"])
    parser.add_argument("--top", type=int, default=14)
    args = parser.parse_args()
    dsym = args.dsym or args.sample.parent / "FluxIPTVTV.app.dSYM"
    images = sorted((base, name) for name, base in json.loads((args.sample / "pacing-images.json").read_text()))
    bases = [base for base, _ in images]

    def local(name):
        if name.endswith("/FluxIPTVTV.app/FluxIPTVTV"):
            return dsym / "Contents/Resources/DWARF/FluxIPTVTV"
        candidate = args.symbols / name.lstrip("/")
        return candidate if candidate.is_file() else None

    def image_of(address):
        index = bisect_right(bases, address) - 1
        return images[index] if index >= 0 else (0, "?")

    reports = {phase: json.loads((args.sample / f"pacing-{phase}.json").read_text()) for phase in args.phases}
    names = {}
    wanted = defaultdict(set)
    for report in reports.values():
        for sample in report.get("stacks", []):
            for depth, address in enumerate(sample[3:]):
                # A return address names its caller once moved back inside the call instruction.
                wanted[image_of(address if depth == 0 else address - 1)].add(address if depth == 0 else address - 1)
    for (base, name), addresses in wanted.items():
        ordered, file, short = sorted(addresses), local(name), name.rsplit("/", 1)[-1]
        lines = []
        if file is not None:
            lines = subprocess.run(["atos", "-arch", "arm64", "-o", str(file), "-l", hex(base), *map(hex, ordered)],
                                   capture_output=True, text=True).stdout.splitlines()
        for position, address in enumerate(ordered):
            line = lines[position] if position < len(lines) else ""
            names[address] = line if line and not line.startswith("0x") else f"{short}+{address - base:#x}"

    def frames(sample):
        return [re.sub(r" \+ \d+$", "", names[a if depth == 0 else a - 1]) for depth, a in enumerate(sample[3:])]

    for phase, report in reports.items():
        stacks = sorted(report.get("stacks", []), key=lambda sample: sample[0])
        times = [sample[0] for sample in stacks]
        print(f"\n=== {phase}: {len(report.get('hitches', []))} pauses, {len(stacks)} sampled stacks, counters {report.get('probes', {})}")
        for offset, duration, spent in report.get("hitches", []):
            samples = stacks[bisect_left(times, offset):bisect_right(times, offset + duration)]
            # A failed thread_get_state still yields the three timing/state fields.
            inside = [sample for sample in samples if len(sample) > 3]
            print(f"\n--- pause at {offset:8.1f} ms, {duration:7.1f} ms, main-thread processor {spent:7.1f} ms, "
                  f"{len(samples)} stacks, {len(samples) - len(inside)} without frames")
            if not inside:
                continue
            own, inclusive = Counter(), Counter()
            accessibility = 0
            for sample in inside:
                named = frames(sample)
                own[named[0]] += 1
                inclusive.update(set(named))
                accessibility += any("AccessibilityViewGraph" in f or "AccessibilityNode" in f or "_UIAXBroadcast" in f for f in named)
            print(f"  accessibility (XCTest only) in {100 * accessibility / len(inside):.0f} % of the stacks")
            print("  leaf:")
            for symbol, count in own.most_common(5):
                print(f"    {count:4d}  {symbol[:150]}")
            print(f"  in most stacks (of {len(inside)}):")
            for symbol, count in inclusive.most_common(args.top):
                print(f"    {count:4d}  {symbol[:150]}")


if __name__ == "__main__":
    main()
