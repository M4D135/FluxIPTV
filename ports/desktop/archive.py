"""Archive a packaged x64 Windows app or build a Debian package from the Linux app."""
import io
import json
import shutil
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

here = Path(__file__).resolve().parent
version = json.loads((here / "package.json").read_text())["version"]
bundle, destination = (Path(arg).resolve() for arg in sys.argv[1:])
destination.mkdir(parents=True, exist_ok=True)
if (bundle / "Dock IPTV.exe").is_file():
    with zipfile.ZipFile(destination / "FLUX-Windows-x64.zip", "w", zipfile.ZIP_DEFLATED) as archive:
        for file in sorted(bundle.rglob("*")):
            if file.is_file():
                archive.write(file, Path("Dock IPTV") / file.relative_to(bundle))
    sys.exit()

assert (bundle / "chrome-sandbox").is_file() and (bundle / "Dock IPTV").is_file()
control = f"""Package: flux-iptv
Version: {version}
Architecture: amd64
Maintainer: M4D135
Section: video
Priority: optional
Depends: libasound2t64 | libasound2, libatk-bridge2.0-0, libatk1.0-0, libatspi2.0-0, libc6, libcairo2, libcups2, libdbus-1-3, libdrm2, libexpat1, libgbm1, libglib2.0-0, libgtk-3-0, libnspr4, libnss3, libpango-1.0-0, libx11-6, libxcb1, libxcomposite1, libxdamage1, libxext6, libxfixes3, libxkbcommon0, libxrandr2
Description: Télévision, films et séries des catalogues IPTV de l’utilisateur.
"""
desktop = """[Desktop Entry]
Type=Application
Name=Dock IPTV
Exec="/opt/flux-iptv/Dock IPTV" %U
Icon=flux-iptv
Categories=AudioVideo;Video;
Terminal=false
"""
def add_text(archive, name, value):
    data = value.encode()
    info = tarfile.TarInfo(name)
    info.size = len(data)
    info.mode = 0o644
    archive.addfile(info, io.BytesIO(data))

def owned(info):
    info.uid = info.gid = 0
    info.uname = info.gname = "root"
    if info.isdir():
        info.mode = 0o755
    if info.name == "./opt/flux-iptv/chrome-sandbox":
        info.mode = 0o4755
    return info

with tempfile.TemporaryDirectory() as temp:
    staging = Path(temp)
    (staging / "debian-binary").write_bytes(b"2.0\n")
    with tarfile.open(staging / "control.tar.gz", "w:gz") as archive:
        add_text(archive, "./control", control)
    with tarfile.open(staging / "data.tar.gz", "w:gz", compresslevel=6, format=tarfile.GNU_FORMAT) as archive:
        archive.add(bundle, "./opt/flux-iptv", filter=owned)
        archive.add(here / "../../web/assets/flux.png", "./usr/share/icons/hicolor/128x128/apps/flux-iptv.png", filter=owned)
        add_text(archive, "./usr/share/applications/flux-iptv.desktop", desktop)
    with (destination / f"flux-iptv_{version}_amd64.deb").open("wb") as package:
        package.write(b"!<arch>\n")
        for name in ("debian-binary", "control.tar.gz", "data.tar.gz"):
            file = staging / name
            size = file.stat().st_size
            package.write(f"{name:<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{size:<10}`\n".encode())
            with file.open("rb") as data:
                shutil.copyfileobj(data, package)
            if size % 2:
                package.write(b"\n")
