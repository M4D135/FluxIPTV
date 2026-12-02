#!/usr/bin/env python3
"""List direct arm64 calls to reviewed privacy APIs using the decoder's matching dSYM."""
import argparse
from pathlib import Path
import re
import subprocess
import sys


SYMBOLS = {"_fstat", "_fstatat", "_stat", "_lstat", "_fstatfs", "_statfs", "_mach_absolute_time"}
FONT_READERS = ("FT_Stream_Open", "hb_blob_create_from_file_or_fail", "_hb_blob_try_mmap",
                "_open_resource_fork")
CALL = re.compile(r"^\s*([0-9a-fA-F]+)\s+(?:b|bl)\s+.*; symbol stub for: (\S+)")


def uuid(binary):
    line = subprocess.check_output(["xcrun", "dwarfdump", "--uuid", binary], text=True)
    match = re.search(r"^UUID: (\S+) \(arm64\)", line, re.MULTILINE)
    if not match:
        raise ValueError(f"UUID arm64 introuvable dans {binary}")
    return match.group(1)


def check(slice_dir):
    binary = slice_dir / "VLCKit.framework/VLCKit"
    symbols = slice_dir / "dSYMs/VLCKit.framework.dSYM/Contents/Resources/DWARF/VLCKit"
    if uuid(binary) != uuid(symbols):
        raise ValueError("Le dSYM ne correspond pas au binaire")
    calls = []
    with subprocess.Popen(["xcrun", "otool", "-arch", "arm64", "-tvV", binary],
                          stdout=subprocess.PIPE, text=True) as disassembly:
        for line in disassembly.stdout:
            if "; symbol stub for:" in line:
                match = CALL.match(line)
                if match and match[2].partition("$")[0] in SYMBOLS:
                    calls.append((match[1], match[2].partition("$")[0]))
        if disassembly.wait():
            raise ValueError("Le désassemblage arm64 a échoué")
    if not any(symbol == "_fstat" for _, symbol in calls):
        raise ValueError("Aucun appel identifié à fstat pour les médias, contrôler le désassemblage")
    locations = subprocess.check_output(
        ["xcrun", "atos", "-arch", "arm64", "-o", symbols, *["0x" + addr for addr, _ in calls]],
        text=True).splitlines()
    if len(calls) != len(locations):
        raise ValueError("Symbolication incomplète")
    errors = []
    for (address, symbol), location in zip(calls, locations):
        print(f"{address} {symbol} {location}")
        if "(in VLCKit)" not in location or location.startswith("0x"):
            errors.append(f"{address} : appelant inconnu")
        if symbol in {"_fstatfs", "_statfs", "_mach_absolute_time"}:
            errors.append(f"{symbol} dans {location}")
        elif any(reader in location for reader in FONT_READERS):
            errors.append(f"{symbol} pour la lecture de fontes dans {location}")
    if errors:
        raise ValueError("\n".join(errors))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("slice", type=Path, help="répertoire tvos-arm64 du XCFramework")
    try:
        check(parser.parse_args().slice)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
