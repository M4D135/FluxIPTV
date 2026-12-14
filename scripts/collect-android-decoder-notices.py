#!/usr/bin/env python3
"""Collect upstream notices from a completed Android source build of libVLC."""
import argparse
import os
from pathlib import Path
import re
import runpy
import sys

# The same reading of a contrib's notices as for the Apple TV decoder.
tv = runpy.run_path(str(Path(__file__).with_name("collect-tv-decoder-notices.py")))
notice_files, upstream_text, BUILD_ONLY = tv["notice_files"], tv["upstream_text"], tv["BUILD_ONLY"]


def collect(wrapper, triple):
    vlc = wrapper / "vlc"
    contrib = vlc / "contrib"
    build = contrib / f"contrib-android-{triple}"
    if not build.is_dir():
        raise ValueError(f"Arbre contrib de compilation introuvable : {build.name}")
    parts = [f"libVLC pour Android — {triple}"]
    missing = []

    def add(component, name, text):
        parts.extend(["", "=" * 72, f"{component} — {name}", "", text.rstrip()])

    for component, source, name in [("libvlcjni", wrapper, "libvlc/COPYING.LIB"), ("libVLC", vlc, "COPYING.LIB"),
                                    ("libVLC", vlc, "AUTHORS")]:
        add(component, name, (source / name).read_text(errors="replace"))
    packages = []
    for checksum in sorted(build.glob(".sum-*")):
        package = checksum.name[len(".sum-"):]
        # .sum-PKG can exist after fetch alone. .PKG is touched after installation.
        if package in BUILD_ONLY or not (build / f".{package}").is_file():
            continue
        packages.append(package)
        rules = (contrib / "src" / package / "rules.mak").read_text(errors="replace")
        source_rule = re.search(rf"^\.{re.escape(package)}:[ \t]+([\w+-]+)(?=[ \t]|$)", rules, re.M)
        # The directory its rule names, or one that carries the name of the package.
        places = ([build / source_rule[1]] if source_rule else []) + sorted(build.glob(f"{package}*")) + \
            sorted(build.glob(f"lib{package}*"))
        places = [place for place in places if place.is_dir()]
        source = next((place for place in places if notice_files(place)), places[0] if places else None)
        if not source:
            missing.append(f"{package}(sources absentes)")
            continue
        notices = [(p.relative_to(source).as_posix(), upstream_text(p)) for p in notice_files(source)]
        for name in {"sqlite": ["sqlite3.h"], "jpeg": ["src/turbojpeg.c", "turbojpeg.c"]}.get(package, []):
            if (source / name).is_file():
                header = (source / name).read_text(errors="replace").partition("*/")[0]
                if "copyright" in header.lower() or "public domain" in header.lower():
                    notices.append((f"{name} (preamble)", header + "*/"))
        if not any(text for _, text in notices):
            # Some libraries state their terms in their README only (the Independent JPEG Group's).
            for name in ("README", "README.md", "README.txt"):
                text = upstream_text(source / name) if (source / name).is_file() else ""
                if re.search(r"copyright|licen[cs]e|legal issues", text, re.I):
                    notices.append((name, text))
                    break
        if not any(text for _, text in notices):
            missing.append(f"{package}(aucune notice dans {source.name})")
        for name in ("AUTHORS", "CREDITS"):
            if (source / name).is_file():
                notices.append((name, upstream_text(source / name)))
        for name, text in notices:
            if text:
                add(package, name, text)
    if not packages:
        raise ValueError("Aucun marqueur de contrib compilée pour Android")
    # The C++ runtime of the NDK is shipped beside the library.
    ndk = Path(os.environ.get("ANDROID_NDK", "/nonexistent"))
    runtime = [path for path in (ndk / "sources/cxx-stl/llvm-libc++/NOTICE",
                                 ndk / "toolchains/llvm/prebuilt/linux-x86_64/NOTICE") if path.is_file()]
    if runtime:
        add("NDK (libc++)", runtime[0].relative_to(ndk).as_posix(), upstream_text(runtime[0]))
    else:
        missing.append("ndk-libc++")
    parts[1:1] = ["", "Composants contrib installés depuis les sources : " + ", ".join(packages)]
    return "\n".join(parts) + "\n", packages, missing


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("libvlcjni", type=Path, help="libvlcjni source checkout used for the build")
    parser.add_argument("triple", help="target triple of the build, as in contrib-android-TRIPLE")
    parser.add_argument("output", type=Path, help="ThirdPartyNotices.txt")
    args = parser.parse_args()
    try:
        text, packages, missing = collect(args.libvlcjni.resolve(), args.triple)
        args.output.write_text(text, encoding="utf-8")
    except (OSError, ValueError) as error:
        sys.exit(f"Notices libVLC Android : {error}")
    print("contribs=" + " ".join(packages))
    print("notices_missing=" + " ".join(missing))
    # A library whose notices are not all there is not one to publish: its audit fails with it.
    sys.exit(1 if missing else 0)
