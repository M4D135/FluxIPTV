"""Install the complete macOS decoder without merging framework versions."""
import ctypes
import os
from pathlib import Path
import sys


def empty_output(target):
    # Xcode creates the parents of the declared Versions/A/VLCKit output.
    # Accept only that empty scaffold, never a link or an unrelated entry.
    for name in ("Versions", "A"):
        children = list(target.iterdir())
        if not children:
            return True
        target = target / name
        if children != [target] or target.is_symlink() or not target.is_dir():
            return False
    return not any(target.iterdir())


def install(source, target):
    for path in (source, target):
        if path.is_symlink() or (path.exists() and not path.is_dir()):
            raise ValueError(f"Unexpected framework destination: {path}")
    for name in ("Versions/A/VLCKit", "Resources/COPYING.txt"):
        item = source / name
        if not item.is_file() or not item.stat().st_size:
            raise ValueError(f"Missing framework file: {item}")
    if target.exists() and not (target / "Versions/A/VLCKit").is_file() and not empty_output(target):
        raise ValueError(f"Unrecognized previous framework: {target}")
    # Darwin sys/stdio.h. The previous framework moves into the staging area.
    swap, exclusive = 0x02, 0x04
    rename = ctypes.CDLL(None, use_errno=True).renamex_np
    rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
    if rename(os.fsencode(source), os.fsencode(target), swap if target.exists() else exclusive):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), target)


if __name__ == "__main__":
    install(Path(sys.argv[1]), Path(sys.argv[2]))
