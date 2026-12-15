#!/usr/bin/env python3
"""Sign the Mac archive and feed, and create checksums for every download."""
import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import subprocess
import zipfile
import xml.etree.ElementTree as ET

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
# Five packages since the 0.9.73: no LG television any more (David, 15/12/2026).
files = ["FLUX-macOS.zip", "FLUX-Windows-x64.zip", f"flux-iptv_{version}_amd64.deb",
         "FLUX-Android.apk", "FLUX-tvOS-non-signe.ipa"]
paths = [args.packages / name for name in files]
if any(not path.is_file() for path in (paths[:1] if args.appcast_only else paths)):
    parser.error("Un fichier de distribution manque.")
mac = paths[0]
with zipfile.ZipFile(mac) as package:
    metadata = plistlib.loads(package.read("FluxIPTV.app/Contents/Info.plist"))
if (metadata["CFBundleShortVersionString"], metadata["CFBundleVersion"]) != (version, str(release["build"])):
    parser.error("La version du Mac et celle du manifeste diffèrent.")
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
feed = web / "mac-appcast.xml"
ET.indent(rss)
ET.ElementTree(rss).write(feed, encoding="utf-8", xml_declaration=True)
subprocess.run(signer + [str(feed)], check=True)
subprocess.run(signer + ["--verify", str(feed)], check=True)
if args.appcast_only:
    raise SystemExit(0)
sums = []
for path in paths:
    digest = hashlib.sha256()
    with path.open("rb") as blob:
        for chunk in iter(lambda: blob.read(1024 * 1024), b""):
            digest.update(chunk)
    entry = f"{digest.hexdigest()}  {path.name}\n"
    path.with_name(path.name + ".sha256").write_text(entry)
    sums.append(entry)
(args.packages / "SHA256SUMS").write_text("".join(sums))
