#!/usr/bin/env python3
"""Sign the Mac and portable Windows releases and checksum every download."""
import argparse
from contextlib import ExitStack
import hashlib
import json
from pathlib import Path
import re
from stat import S_ISREG
import subprocess
from tempfile import TemporaryDirectory
import zipfile
import xml.etree.ElementTree as ET

from update_files import install, mac_metadata

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("packages", type=Path)
parser.add_argument("--sign-update", type=Path, required=True)
parser.add_argument("--appcast-only", action="store_true",
                    help="Prepare the signed Mac feed before the other installers embed it.")
parser.add_argument("--protected-download", action="store_true",
                    help="Use the download URL that prompts installed Mac clients for credentials.")
args = parser.parse_args()
web = Path(__file__).resolve().parents[2] / "web"
release = json.loads((web / "version.json").read_text())
version = release["version"]
if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version) or type(release["build"]) is not int or release["build"] <= 0:
    parser.error("Manifeste de version invalide.")
# Five packages since the 0.9.73: no LG television any more (David, 15/12/2026).
files = ["FLUX-macOS.zip", "FLUX-Windows-x64.zip", f"flux-iptv_{version}_amd64.deb",
         "FLUX-Android.apk", "FLUX-tvOS-non-signe.ipa"]
paths = [args.packages / name for name in (files[:1] if args.appcast_only else files)]


def snapshot(path):
    try:
        stat = path.stat()
    except OSError as error:
        parser.error(str(error))
    if not S_ISREG(stat.st_mode) or stat.st_size == 0:
        parser.error(f"Fichier de distribution absent ou vide : {path.name}")
    return stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns


original = {path: snapshot(path) for path in paths}
mac = paths[0]
try:
    metadata = mac_metadata(mac)
except (OSError, ValueError, zipfile.BadZipFile) as error:
    parser.error(str(error))
if (metadata["CFBundleShortVersionString"], metadata["CFBundleVersion"]) != (version, str(release["build"])):
    parser.error("La version du Mac et celle du manifeste diffèrent.")
if metadata["CFBundleIdentifier"] != "com.m4d135.FluxIPTV":
    parser.error("Identifiant de l’application Mac incorrect.")
signer = [str(args.sign_update), "--account", metadata["CFBundleIdentifier"]]
signature = subprocess.check_output(signer + ["-p", str(mac)], text=True).strip()
subprocess.run(signer + ["--verify", str(mac), signature], check=True)
namespace = "http://www.andymatuschak.org/xml-namespaces/sparkle"
ET.register_namespace("sparkle", namespace)
rss = ET.Element("rss", version="2.0")
channel = ET.SubElement(rss, "channel")
ET.SubElement(channel, "title").text = "Dock IPTV"
item = ET.SubElement(channel, "item")
ET.SubElement(item, "title").text = "Dock IPTV " + version
ET.SubElement(item, f"{{{namespace}}}version").text = str(release["build"])
ET.SubElement(item, f"{{{namespace}}}shortVersionString").text = version
ET.SubElement(item, f"{{{namespace}}}minimumSystemVersion").text = "14.0"
ET.SubElement(item, "enclosure", attrib={
    "url": f"https://flux.estrasse.fr/{'telechargements' if args.protected_download else 'mises-a-jour'}/{version}/{mac.name}",
    "type": "application/octet-stream", "length": str(mac.stat().st_size),
    f"{{{namespace}}}edSignature": signature})
# Stage on each destination volume. Keep the last verified feed until every check succeeds.
with ExitStack() as stack:
    feed = Path(stack.enter_context(TemporaryDirectory(dir=web))) / "mac-appcast.xml"
    ET.indent(rss)
    ET.ElementTree(rss).write(feed, encoding="utf-8", xml_declaration=True)
    subprocess.run(signer + [str(feed)], check=True)
    subprocess.run(signer + ["--verify", str(feed)], check=True)
    outputs = []
    windows = []
    if not args.appcast_only:
        stage = Path(stack.enter_context(TemporaryDirectory(dir=args.packages)))
        sums = []
        for path in paths:
            digest = hashlib.sha256()
            with path.open("rb") as blob:
                for chunk in iter(lambda: blob.read(1024 * 1024), b""):
                    digest.update(chunk)
            entry = f"{digest.hexdigest()}  {path.name}\n"
            if path.name == "FLUX-Windows-x64.zip":
                with zipfile.ZipFile(path) as archive:
                    for member in ("Dock IPTV.exe", "resources/app.asar", "resources/DockUpdate.exe"):
                        if not archive.getinfo("Dock IPTV/" + member).file_size:
                            parser.error("Paquet Windows incomplet.")
                    expanded = sum(member.file_size for member in archive.infolist())
                site = web.parent / "site"
                work = Path(stack.enter_context(TemporaryDirectory(dir=site)))
                manifest = dict(release, size=path.stat().st_size, expanded=expanded, sha256=digest.hexdigest())
                message = work / "windows.txt"
                message.write_bytes(("Dock IPTV Windows x64\n{version}\n{build}\n{size}\n"
                                     "{expanded}\n{sha256}\n").format(**manifest).encode("ascii"))
                manifest["signature"] = subprocess.check_output(signer + ["-p", str(message)], text=True).strip()
                subprocess.run(signer + ["--verify", str(message), manifest["signature"]], check=True)
                announcement = work / "windows-update.json"
                announcement.write_text(json.dumps(manifest, separators=(",", ":")) + "\n", encoding="ascii")
                windows.append((announcement, site / announcement.name))
            proof = stage / (path.name + ".sha256")
            proof.write_text(entry, encoding="ascii")
            outputs.append(proof)
            sums.append(entry)
        summary = stage / "SHA256SUMS"
        summary.write_text("".join(sums), encoding="ascii")
        outputs.append(summary)
    if json.loads((web / "version.json").read_text()) != release:
        parser.error("Le manifeste a changé pendant la préparation.")
    if any(snapshot(path) != original[path] for path in paths):
        parser.error("Un fichier de distribution a changé pendant la préparation.")
    destinations = [(output, args.packages / output.name) for output in outputs]
    install([*destinations, *windows, (feed, web / feed.name)])
