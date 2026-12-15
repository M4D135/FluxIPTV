#!/usr/bin/env python3
"""Check the local contents of a macOS or tvOS FLUX App Store archive."""
import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = {
    "macosx": ("com.m4d135.FluxIPTV", {"arm64", "x86_64"}),
    "appletvos": ("com.m4d135.FluxIPTV.tv", {"arm64"}),
}
# Direct Mach-O imports in the decoder. Objective-C selectors and the actual
# reasons for using an API are reviewed separately in the vendor manifest.
PRIVACY_IMPORTS = {
    "SystemBootTime": {"_mach_absolute_time"},
    "FileTimestamp": {
        "_stat", "_fstat", "_lstat", "_fstatat", "_getattrlist", "_fgetattrlist",
        "_getattrlistat", "_getattrlistbulk", "_NSFileCreationDate",
        "_NSFileModificationDate", "_NSURLCreationDateKey", "_NSURLContentModificationDateKey",
    },
    "UserDefaults": {"_OBJC_CLASS_$_NSUserDefaults", "_OBJC_METACLASS_$_NSUserDefaults"},
    "DiskSpace": {
        "_statvfs", "_fstatvfs", "_NSFileSystemFreeSize", "_NSFileSystemSize",
        "_NSURLVolumeAvailableCapacityKey", "_NSURLVolumeAvailableCapacityForImportantUsageKey",
        "_NSURLVolumeAvailableCapacityForOpportunisticUsageKey", "_NSURLVolumeTotalCapacityKey",
    },
}


def read_plist(path):
    return plistlib.loads(path.read_bytes())


def require(condition, message):
    if not condition:
        raise ValueError(message)


def verify_tvos_decoder(framework, audited_manifest):
    decoder = framework / "VLCKit"
    output = subprocess.check_output(["nm", "-arch", "arm64", "-u", "-j", decoder], text=True)
    require(output.strip(), "Liste des imports VLCKit vide")
    imports = set(output.splitlines())
    # Keep Objective-C class names intact and also recognise Darwin's versioned
    # C imports, for example _stat$INODE64.
    imports.update(name.partition("$")[0] for name in output.splitlines())
    forbidden = imports & {"_fstatfs", "_statfs"}
    require(not forbidden, f"VLCKit tvOS importe encore {', '.join(sorted(forbidden))}. Voir docs/APP-STORE.md.")
    uuid = subprocess.check_output(["dwarfdump", "--uuid", decoder], text=True)
    require(re.search(r"^UUID: [a-fA-F0-9]{8}(?:-[a-fA-F0-9]{4}){3}-[a-fA-F0-9]{12} \(arm64\)", uuid, re.M),
            "UUID arm64 de VLCKit introuvable")
    require("6401751E-DF73-3E2E-9713-8F7E26D09CF2" not in uuid.upper(),
            "VLCKit tvOS officiel non corrigé. Voir docs/APP-STORE.md.")

    notices = framework / "ThirdPartyNotices.txt"
    require(notices.is_file() and notices.stat().st_size, "Notices du framework VLCKit manquantes")
    manifest = framework / "PrivacyInfo.xcprivacy"
    require(manifest.is_file(), "Manifeste du framework VLCKit manquant")
    privacy = read_plist(manifest)
    require(isinstance(privacy, dict), "Manifeste du framework VLCKit invalide")
    entries = privacy.get("NSPrivacyAccessedAPITypes")
    require(isinstance(entries, list) and entries, "Catégories d’API de VLCKit manquantes")
    declared = set()
    for entry in entries:
        require(isinstance(entry, dict), "Déclaration d’API de VLCKit invalide")
        category = entry.get("NSPrivacyAccessedAPIType")
        require(isinstance(category, str) and category.strip(), "Catégorie d’API de VLCKit invalide")
        reasons = entry.get("NSPrivacyAccessedAPITypeReasons")
        require(isinstance(reasons, list) and reasons and
                all(isinstance(reason, str) and reason.strip() for reason in reasons),
                f"Motifs de VLCKit manquants ou invalides pour {category}")
        declared.add(category)
    for category, symbols in PRIVACY_IMPORTS.items():
        found = symbols & imports
        if found:
            require(f"NSPrivacyAccessedAPICategory{category}" in declared,
                    f"Catégorie {category} absente du manifeste VLCKit pour {', '.join(sorted(found))}")
    require(audited_manifest.is_file(), "Manifeste de référence de la reconstruction tvOS manquant")
    require(privacy == read_plist(audited_manifest), "Manifeste de VLCKit différent du manifeste audité")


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
    if not mac:
        verify_tvos_decoder(framework, ROOT / "vendor/vlckit-tvos/PrivacyInfo.xcprivacy")
    print(f"{identifier} {version['version']} ({version['build']}) · SDK {info['DTSDKName']} · {' '.join(sorted(architectures))}")
    print(f"  Exécutable SHA-256 {hashlib.sha256(image).hexdigest()} · signature d’archive {'présente' if identity else 'absente'}")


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
