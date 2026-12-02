#!/usr/bin/env python3
"""Check the local contents of a macOS or tvOS FLUX App Store archive."""
import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = {
    "macosx": ("com.m4d135.FluxIPTV", {"arm64", "x86_64"}),
    "appletvos": ("com.m4d135.FluxIPTV.tv", {"arm64"}),
}


def read_plist(path):
    return plistlib.loads(path.read_bytes())


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify(archive):
    properties = read_plist(archive / "Info.plist")["ApplicationProperties"]
    app = archive / "Products" / properties["ApplicationPath"]
    mac = (app / "Contents").is_dir()
    contents = app / "Contents" if mac else app
    resources = contents / "Resources" if mac else app
    info = read_plist(contents / "Info.plist")
    platform = info["DTPlatformName"]
    require(platform in PLATFORMS, f"Destination inattendue : {platform}")
    identifier, architectures = PLATFORMS[platform]
    require(info["CFBundleIdentifier"] == identifier, "Identifiant de distribution incorrect")
    version = json.loads((ROOT / "web/version.json").read_text())
    for key, expected in (("CFBundleShortVersionString", version["version"]), ("CFBundleVersion", str(version["build"]))):
        require(info[key] == properties[key] == expected, f"Version incohérente : {key}")
    require(int(info["DTPlatformVersion"].split(".")[0]) >= 26, "SDK antérieur au minimum contrôlé")
    icon = info.get("CFBundleIconName") if mac else info.get("CFBundleIcons", {}).get("CFBundlePrimaryIcon")
    require(icon and (resources / "Assets.car").is_file(), "Catalogue d’icônes incomplet")
    if not mac:
        require(info.get("TVTopShelfImage", {}).get("TVTopShelfPrimaryImage"), "Image Top Shelf absente")
    require(info.get("NSLocalNetworkUsageDescription"), "Motif d’accès au réseau local absent")
    require(not any(key.startswith("SU") for key in info), "Configuration Sparkle présente dans le Store")
    require(not list(contents.rglob("Sparkle.framework")), "Sparkle présent dans le Store")
    require(not list(contents.rglob("*.debug.dylib")), "Bibliothèque de debug présente")
    for source in ("docs/CONFIDENTIALITE.md", "docs/VLCKit-LGPL-2.1.txt", "FluxIPTVMac/PrivacyInfo.xcprivacy"):
        require((resources / Path(source).name).read_bytes() == (ROOT / source).read_bytes(), f"Ressource différente : {source}")
    binary = (contents / "MacOS" if mac else contents) / info["CFBundleExecutable"]
    framework = contents / "Frameworks/VLCKit.framework"
    for executable in (binary, framework / "VLCKit"):
        actual = subprocess.check_output(["lipo", "-archs", executable], text=True).split()
        require(set(actual) == architectures, f"Architectures inattendues pour {executable.name} : {actual}")
    linked = subprocess.check_output(["otool", "-L", binary], text=True)
    require("@rpath/VLCKit.framework/" in linked, "Décodeur dynamique absent des dépendances")
    image = binary.read_bytes()
    for address in (b"flux.estrasse.fr/version.json", b"flux.estrasse.fr/applications.html", b"mac-appcast.xml"):
        require(address not in image, "Adresse de mise à jour directe embarquée dans le programme")
    identity = properties.get("SigningIdentity")
    if mac and identity:
        entitlements = plistlib.loads(subprocess.check_output(["codesign", "-d", "--entitlements", ":-", app], stderr=subprocess.DEVNULL))
        require(entitlements.get("com.apple.security.app-sandbox") is True, "Sandbox absente de la signature")
        require("com.apple.security.temporary-exception.mach-lookup.global-name" not in entitlements, "Exception de l’installateur présente")
    print(f"{identifier} {version['version']} ({version['build']}) · SDK {info['DTSDKName']} · {' '.join(sorted(architectures))}")
    print(f"  Exécutable SHA-256 {hashlib.sha256(image).hexdigest()} · signature d’archive {'présente' if identity else 'absente'}")
    if not mac:
        # Both call sites in this exact vendor slice query mount flags. A copied
        # privacy file alone cannot turn that into a free-space check.
        uuid = subprocess.check_output(["dwarfdump", "--uuid", framework / "VLCKit"], text=True)
        if "6401751E-DF73-3E2E-9713-8F7E26D09CF2" in uuid.upper():
            raise ValueError("VLCKit tvOS épinglé appelle fstatfs pour le type de volume. Voir docs/APP-STORE.md.")
        manifest = framework / "PrivacyInfo.xcprivacy"
        require(manifest.is_file(), "Manifeste du framework VLCKit manquant")
        require(read_plist(manifest).get("NSPrivacyAccessedAPITypes"), "Motifs d’API de VLCKit manquants")



if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", type=Path, nargs="+")
    failed = False
    for path in parser.parse_args().archives:
        try:
            verify(path)
        except (OSError, KeyError, ValueError, plistlib.InvalidFileException, subprocess.CalledProcessError) as error:
            print(f"{path.name} : {error}", file=sys.stderr)
            failed = True
    sys.exit(1 if failed else 0)
