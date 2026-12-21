#!/usr/bin/env bash
# Dépose le site des téléchargements sur le VPS et applique le vhost Caddy partagé.
# Depuis la 0.9.73, le site n'est plus l'application : la page des téléchargements (site/), puis ce que les
# applications installées lisent dans web/ (manifeste de version, annonce du Mac) et deux images de la page.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
revision=$(git -C "$repo" rev-parse HEAD)
git -C "$repo" diff --quiet "$revision" -- site web deploy/web
untracked=$(git -C "$repo" ls-files --others --exclude-standard -- site web deploy/web)
[[ -z "$untracked" ]] || { echo "Fichiers non suivis dans site, web ou deploy/web." >&2; exit 1; }
version=$(git -C "$repo" show "$revision:web/version.json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["version"])')
android=$(git -C "$repo" show "$revision:site/android-version.json" | python3 -c 'import json,sys; print(json.load(sys.stdin)["version"])')
[[ "$android" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
hote=amiga
racine=/home/ddd/apps/fluxiptv-web
stage=$(ssh -o BatchMode=yes "$hote" "umask 022; mkdir -p '$racine/releases' && mktemp -d '$racine/releases/.arrivee.XXXXXXXX'")
[[ ${stage##*.} =~ ^[[:alnum:]]{8}$ && "$stage" == "$racine/releases/.arrivee.${stage##*.}" ]] || exit 1
trap 'ssh -n -o BatchMode=yes "$hote" "rm -rf -- \"$stage\"" || true' EXIT
git -C "$repo" archive "$revision:site" | ssh -o BatchMode=yes "$hote" "tar -xf - -C '$stage'"
git -C "$repo" archive "$revision:web" version.json mac-appcast.xml assets/flux.png | ssh -o BatchMode=yes "$hote" "tar -xf - -C '$stage'"
git -C "$repo" show "$revision:deploy/web/flux.estrasse.fr.Caddyfile" | ssh -o BatchMode=yes "$hote" "cat > '$stage/.vhost'"
ssh -o BatchMode=yes "$hote" bash -s -- "$racine" "$revision" "$stage" "$version" "$android" <<'REMOTE'
set -euo pipefail
# Parse the whole transaction before switching anything, even on a truncated SSH stream.
{
root=$1 rev=$2 tmp=$3 version=$4 android=$5
exec 9>"$root/.publication.lock"
flock 9
hostfile="$HOME/apps/caddy-shared/vhosts.d/flux.estrasse.fr.Caddyfile"
candidate="$hostfile.new-${tmp##*.}"
release="$root/releases/$rev"
for file in .vhost index.html introuvable.html site.css version.json android-version.json windows-update.json mac-appcast.xml assets/flux.png assets/app-192.png; do
  [[ -f "$tmp/$file" && -s "$tmp/$file" && ! -L "$tmp/$file" ]] || { echo "Fichier absent ou invalide : $file" >&2; exit 1; }
done
# The packages arrive separately. Check the exact bytes clients will receive before switching.
grep -Fq "redir @androidTV /telechargements/$android/FLUX-Android.apk 302" "$tmp/.vhost"
(
  cd "$root/telechargements/$android"
  [[ -f FLUX-Android.apk && -s FLUX-Android.apk && -f FLUX-Android.apk.sha256 ]]
  sha256sum -- FLUX-Android.apk | cmp - FLUX-Android.apk.sha256
)
if ! grep -Fq "<sparkle:shortVersionString>$version</sparkle:shortVersionString>" "$tmp/mac-appcast.xml"; then
  echo "Attention, l’annonce Sparkle ne propose pas la version $version." >&2
fi
(
  cd "$root/telechargements/$version"
  check_link() {
    grep -Fq "href=\"https://flux.estrasse.fr$1\"" "$tmp/index.html" ||
      { echo "Lien absent ou incorrect : $1" >&2; exit 1; }
  }
  check_link "/telechargements/$version/SHA256SUMS"
  [[ -f SHA256SUMS && -s SHA256SUMS ]]
  sums=()
  for package in FLUX-macOS.zip FLUX-Windows-x64.zip "flux-iptv_${version}_amd64.deb" FLUX-Android.apk FLUX-tvOS-non-signe.ipa; do
    [[ -f "$package" && -s "$package" ]]
    if [[ $package == FLUX-Android.apk ]]; then
      check_link "/tv"
      check_link "/telechargements/$android/$package.sha256"
    else
      check_link "/telechargements/$version/$package"
      check_link "/telechargements/$version/$package.sha256"
    fi
    [[ -f "$package.sha256" && -s "$package.sha256" ]]
    sha256sum -- "$package" | cmp - "$package.sha256"
    sums+=("$package.sha256")
  done
  cat "${sums[@]}" | cmp - SHA256SUMS
  python3 - "$tmp" <<'WINDOWS'
import json, sys
from pathlib import Path
stage = Path(sys.argv[1])
release = json.loads((stage / "version.json").read_text())
win = json.loads((stage / "windows-update.json").read_text())
zipfile = Path("FLUX-Windows-x64.zip")
if (any(win.get(k) != release[k] for k in ("version", "build")) or not win.get("signature")
        or win["size"] != zipfile.stat().st_size or win["sha256"] != Path(str(zipfile)+".sha256").read_text().split()[0]):
    raise SystemExit("Annonce Windows incompatible avec le paquet")
WINDOWS
)
conf_changed=0
site_changed=0
cleanup() {
  local status=$?
  trap - EXIT
  trap '' HUP INT TERM
  set +e
  if (( status != 0 )); then
    if (( site_changed )); then
      if [[ -L "$tmp.old" ]]; then mv -fT "$tmp.old" "$root/current"; else rm -f -- "$root/current"; fi
    fi
    if (( conf_changed )); then
      if [[ -f "$tmp.previous" ]]; then mv -fT "$tmp.previous" "$hostfile"; else rm -f -- "$hostfile"; fi
      systemctl --user start caddy-shared-apply
    fi
  fi
  # Keep a backup if restoring it also failed.
  if (( status == 0 || !site_changed )); then rm -f -- "$tmp.old"; fi
  if (( status == 0 || !conf_changed )); then rm -f -- "$tmp.previous"; fi
  rm -f -- "$tmp.config" "$tmp.next" "$candidate"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
mv -- "$tmp/.vhost" "$tmp.config"
if [[ -e "$release" ]]; then
  diff -qr "$tmp" "$release" >/dev/null
  rm -r -- "$tmp"
else
  chmod 755 "$tmp"
  mv -- "$tmp" "$release"
fi
if [[ -L "$root/current" ]]; then
  cp -P "$root/current" "$tmp.old"
elif [[ -e "$root/current" ]]; then
  echo "Le site courant n’est pas un lien." >&2
  exit 1
fi
ln -s "releases/$rev" "$tmp.next"
if ! cmp -s "$tmp.config" "$hostfile"; then
  if [[ -f "$hostfile" ]]; then cp -p "$hostfile" "$tmp.previous"; fi
  install -m 644 "$tmp.config" "$candidate"
  conf_changed=1
  mv -fT "$candidate" "$hostfile"
fi
site_changed=1
mv -fT "$tmp.next" "$root/current"
if (( conf_changed )); then systemctl --user start caddy-shared-apply; fi
readlink "$root/current"
}
REMOTE
trap - EXIT
