"""Copy the production inputs of the tvOS fixture into a new directory."""
from pathlib import Path
import shutil
import sys


PROJECT = "FluxIPTV-AppleTV.xcodeproj"
RESOURCES = ("web/Localizable.xcstrings", "docs/CONFIDENTIALITE.md", "docs/VLCKit-LGPL-2.1.txt")


def check_private_outputs(root, paths):
    # A disposable checkout can still share inodes or directories with the original.
    for path in paths:
        if (root not in path.parents or path.resolve() != path
                or (path.exists() and (not path.is_file() or path.stat().st_nlink != 1))):
            raise ValueError(f"Expected a private file in the disposable copy: {path}")


def copy_inputs(source, destination):
    destination.mkdir()
    ignore = shutil.ignore_patterns(".git", ".build", "build", "DerivedData", ".DS_Store", "xcuserdata",
                                    ".env*", "node_modules")
    for folder in ("FluxIPTVMac", "Sources", PROJECT):
        shutil.copytree(source / folder, destination / folder, ignore=ignore)
    project = (source / PROJECT / "project.pbxproj").read_text()
    # Older revisions compared by the performance bench do not all use the same inputs.
    if "vendor/YouTubeKit" in project:
        package = "vendor/YouTubeKit"
        shutil.copytree(source / package, destination / package, ignore=ignore)
    for path in RESOURCES:
        if path in project:
            target = destination / path
            target.parent.mkdir(exist_ok=True)
            shutil.copyfile(source / path, target)


if __name__ == "__main__":
    copy_inputs(Path(__file__).resolve().parents[1], Path(sys.argv[1]))
