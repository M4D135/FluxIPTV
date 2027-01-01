#!/usr/bin/env python3
"""Build a profiled desktop player on a POSIX host, including cross-compilation."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys

TARGETS = {
    "x86_64-pc-windows-gnu": ("rust_h264", "rust_h265"),
    "x86_64-unknown-linux-gnu": ("rust_h265",),
}


def flags(args, target, profile):
    """Leave host tools, indirect dependencies and other targets unchanged."""
    if "--crate-name" not in args or "--target" not in args or "--crate-type" not in args:
        return args
    name = args[args.index("--crate-name") + 1]
    if (name not in TARGETS[target] or args[args.index("--target") + 1] != target
            or args[args.index("--crate-type") + 1] != "lib"):
        return args
    indices = [i for i, arg in enumerate(args)
               if i and args[i - 1] == "-C" and arg.startswith("metadata=")]
    if len(indices) != 1:
        raise SystemExit("Unexpected rustc metadata for " + name)
    # Match the crate identifiers of the training binaries.
    result = args.copy()
    result[indices[0]] = "metadata=sillage-profil-" + name + "-lib"
    return result + ["-Csymbol-mangling-version=v0", "-Cprofile-use=" + profile,
                     "-Cllvm-args=-pgo-warn-missing-function"]


def build():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("profile", type=Path)
    opt = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    profile = opt.profile.resolve(strict=True)
    if root in profile.parents or not profile.is_file():
        parser.error("Keep the training profile outside the repository")
    if os.environ.get("RUSTC_WRAPPER") or os.environ.get("CARGO_ENCODED_RUSTFLAGS"):
        parser.error("Another build wrapper or encoded flag set is active")
    # Include the profile in Cargo's fingerprint to avoid reusing ordinary codecs.
    key = hashlib.sha256(profile.read_bytes() + Path(__file__).read_bytes()).hexdigest()
    cpu = "-Ctarget-cpu=x86-64-v3" if "linux" in opt.target else ""
    env = dict(os.environ, RUSTC_WRAPPER=str(Path(__file__).resolve()),
               DOCK_PROFILE_TARGET=opt.target, DOCK_PROFILE_FILE=str(profile),
               CARGO_ENCODED_RUSTFLAGS="\x1f".join(filter(None, [cpu, "--cfg=dock_pgo_" + key])))
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", opt.target,
                    "-p", "dock-iptv", "--bin", "dock-iptv"], cwd=root, env=env, check=True)


if __name__ == "__main__":
    if os.environ.get("RUSTC_WRAPPER") == str(Path(__file__).resolve()):
        rustc, *args = sys.argv[1:]
        opts = flags(args, os.environ["DOCK_PROFILE_TARGET"], os.environ["DOCK_PROFILE_FILE"])
        if opts is not args and os.environ["DOCK_PROFILE_TARGET"] == "x86_64-unknown-linux-gnu":
            print("Profil HEVC appliqué", file=sys.stderr, flush=True)
        os.execvp(rustc, [rustc, *opts])
    else:
        build()
