import ast
import json
import re
import shlex
import unittest
from html.parser import HTMLParser
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
HOST = "https://flux.estrasse.fr"
CADDY = (ROOT / "deploy/web/flux.estrasse.fr.Caddyfile").read_text()


class Page(HTMLParser):
    def __init__(self, filename):
        super().__init__()
        self.links = []
        self.assets = []
        self.feed((ROOT / "site" / filename).read_text())

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag in ("style", "script") or any(k == "style" or k.startswith("on") for k in attrs):
            raise ValueError(f"Inline content blocked by CSP: {tag}")
        if tag == "a":
            self.links.append(attrs["href"])
        if tag in ("link", "img"):
            self.assets.append(attrs["src" if tag == "img" else "href"])


class SiteTests(unittest.TestCase):
    def test_links_and_redirects(self):
        version = json.loads((ROOT / "web/version.json").read_text())["version"]
        folder = f"/telechargements/{version}/"
        android = json.loads((ROOT / "site/android-version.json").read_text())["version"]
        apk_folder = f"/telechargements/{android}/"
        packages = ["FLUX-macOS.zip", "FLUX-tvOS-non-signe.ipa", "FLUX-Android.apk",
                    "FLUX-Windows-x64.zip", f"flux-iptv_{version}_amd64.deb"]
        publisher = (ROOT / "deploy/web/publier.sh").read_text()
        remote = re.search(r"for package in (.+); do", publisher)[1]
        published = shlex.split(remote.replace("${version}", version))
        self.assertCountEqual(published, packages)
        # Compare checksum order without loading or running the signing script.
        source = (ROOT / "deploy/web/preparer-mise-a-jour.py").read_text()
        names = next(node.value for node in ast.parse(source).body
                     if isinstance(node, ast.Assign) and getattr(node.targets[0], "id", None) == "files")
        literal = ast.get_source_segment(source, names).replace('f"', '"').replace("{version}", version)
        self.assertEqual(ast.literal_eval(literal), published)
        links = [HOST + folder + "SHA256SUMS"]
        for name in packages:
            links.extend([HOST + ("/tv" if name.endswith(".apk") else folder + name),
                          HOST + (apk_folder if name.endswith(".apk") else folder) + name + ".sha256"])
        self.assertCountEqual(Page("index.html").links, links)
        self.assertCountEqual(Page("introuvable.html").links, ["/tv", "/"])
        self.assertIn(f"redir @androidTV {apk_folder}FLUX-Android.apk 302", CADDY)
        self.assertIn("rewrite /applications.html /index.html", CADDY)
        self.assertIn("@gone path /lg /lg/ /lg.html /iphone /iphone/", CADDY)
        self.assertIn("redir @gone / 302", CADDY)
        pattern = re.search(r"path_regexp macUpdate (\S+)", CADDY)[1]
        self.assertEqual(re.fullmatch(pattern, f"/mises-a-jour/{version}/FLUX-macOS.zip")[1], version)
        self.assertIn("redir @macUpdate /telechargements/{re.macUpdate.1}/FLUX-macOS.zip 302", CADDY)

    def test_static_pages_and_update_headers(self):
        for filename in ("index.html", "introuvable.html"):
            self.assertCountEqual(Page(filename).assets, ["/site.css", "/assets/flux.png", "/assets/app-192.png"])
        for asset in ("site/site.css", "web/assets/flux.png", "site/assets/app-192.png"):
            self.assertGreater((ROOT / asset).stat().st_size, 0)
        self.assertIn("default-src 'none'; style-src 'self'; img-src 'self'", CADDY)
        self.assertIn("@releaseManifest path /version.json", CADDY)
        self.assertIn('header @releaseManifest {', CADDY)
        self.assertIn('Access-Control-Allow-Origin "*"', CADDY)
        self.assertIn('+Vary "Origin"', CADDY)
        self.assertIn('header Origin https://appassets.androidplatform.net', CADDY)
        self.assertIn('rewrite @androidRelease /android-version.json', CADDY)
        self.assertIn('Cache-Control "no-cache"', CADDY)

    def test_package_root_matches_before_site_fallback_in_literal_route(self):
        route = CADDY.split("route {", 1)[1].split("\n    }", 1)[0]
        roots = re.findall(r"^\s*root\s+(\S+)\s+(\S+)", route, re.MULTILINE)
        self.assertIn("@downloads path /telechargements/*", route)
        self.assertEqual(roots, [
            ("@downloads", "/home/ddd/apps/fluxiptv-web"),
            ("*", "/home/ddd/apps/fluxiptv-web/current"),
        ])

    def test_installed_ports_match_the_manifest_used_for_downloads(self):
        from xml.etree import ElementTree
        release = json.loads((ROOT / "web/version.json").read_text())
        android = ElementTree.parse(ROOT / "ports/android/AndroidManifest.xml").getroot()
        namespace = "{http://schemas.android.com/apk/res/android}"
        android_release = json.loads((ROOT / "site/android-version.json").read_text())
        self.assertEqual(android.get(namespace + "versionCode"), str(android_release["build"]))
        self.assertEqual(android.get(namespace + "versionName"), android_release["version"])
        for name in ("package.json", "package-lock.json"):
            desktop = json.loads((ROOT / "ports/desktop" / name).read_text())
            self.assertEqual(desktop["version"], release["version"])
            if "packages" in desktop:
                self.assertEqual(desktop["packages"][""]["version"], release["version"])

    def test_publication_checks_the_download_links_before_switching(self):
        publisher = (ROOT / "deploy/web/publier.sh").read_text()
        checks = publisher.split("site_changed=0")[0]
        self.assertIn('check_link "/telechargements/$version/SHA256SUMS"', checks)
        self.assertIn('check_link "/telechargements/$version/$package.sha256"', checks)
        self.assertIn('check_link "/telechargements/$version/$package"', checks)
        self.assertIn('check_link "/tv"', checks)
        self.assertIn('check_link "/telechargements/$android/$package.sha256"', checks)

    def test_interrupted_remote_block_is_not_complete_shell_syntax(self):
        import subprocess
        publisher = (ROOT / "deploy/web/publier.sh").read_text()
        remote = publisher.split("<<'REMOTE'\n", 1)[1].split("\nREMOTE\n", 1)[0]
        switch = 'mv -fT "$tmp.next" "$root/current"'
        end = remote.index(switch) + len(switch)
        for script, valid in ((remote, True), (remote[:end], False)):
            # Parse only. No transport or deployment command is executed.
            parsed = subprocess.run(["bash", "-n"], input=script, text=True, capture_output=True)
            self.assertEqual(parsed.returncode == 0, valid, parsed.stderr)
