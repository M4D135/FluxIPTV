#!/usr/bin/env bash
# Dépose le site des téléchargements sur le VPS et applique le vhost Caddy partagé.
# Depuis la 0.9.73, le site n'est plus l'application : la page des téléchargements (site/), puis ce que les
# applications installées lisent dans web/ (manifeste de version, annonce du Mac) et deux images de la page.
set -euo pipefail
repo=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
revision=$(git -C "$repo" rev-parse HEAD)
git -C "$repo" diff --quiet HEAD -- site web deploy/web
hote=amiga
racine=/home/ddd/apps/fluxiptv-web
stage=$(ssh -o BatchMode=yes "$hote" "umask 022; mkdir -p '$racine/releases' && mktemp -d '$racine/releases/.arrivee.XXXXXXXX'")
trap 'ssh -o BatchMode=yes "$hote" "rmdir -- \"$stage\" 2>/dev/null || true" >/dev/null 2>&1 || true' EXIT
git -C "$repo" archive "$revision:site" | ssh -o BatchMode=yes "$hote" "tar -xf - -C '$stage'"
git -C "$repo" archive "$revision:web" version.json mac-appcast.xml assets/flux.png | ssh -o BatchMode=yes "$hote" "tar -xf - -C '$stage'"
git -C "$repo" show "$revision:deploy/web/flux.estrasse.fr.Caddyfile" | ssh -o BatchMode=yes "$hote" "cat > '$stage/.vhost'"
ssh -o BatchMode=yes "$hote" bash -s -- "$racine" "$revision" "$stage" <<'REMOTE'
set -euo pipefail
root=$1 rev=$2 tmp=$3
exec 9>"$root/.publication.lock"
flock 9
hostfile="$HOME/apps/caddy-shared/vhosts.d/flux.estrasse.fr.Caddyfile"
release="$root/releases/$rev"
for file in index.html introuvable.html site.css version.json mac-appcast.xml assets/flux.png assets/app-192.png; do test -s "$tmp/$file"; done
mv -- "$tmp/.vhost" "$tmp.config"
if [[ -e "$release" ]]; then
  diff -qr "$tmp" "$release" >/dev/null
  rm -r -- "$tmp"
else
  chmod 755 "$tmp"
  mv -- "$tmp" "$release"
fi
old=$(readlink "$root/current" || true)
conf_changed=0
if ! cmp -s "$tmp.config" "$hostfile"; then
  if [[ -f "$hostfile" ]]; then cp "$hostfile" "$tmp.previous"; fi
  install -m 644 "$tmp.config" "$hostfile.new"
  mv -fT "$hostfile.new" "$hostfile"
  conf_changed=1
fi
ln -s "releases/$rev" "$root/.site-$$"
mv -fT "$root/.site-$$" "$root/current"
if [[ "$conf_changed" == 1 ]] && ! systemctl --user start caddy-shared-apply; then
  if [[ -e "$tmp.previous" ]]; then mv -fT "$tmp.previous" "$hostfile"; else rm -- "$hostfile"; fi
  if [[ -n "$old" ]]; then ln -s "$old" "$root/.retour-$$"; mv -fT "$root/.retour-$$" "$root/current"; else rm -- "$root/current"; fi
  systemctl --user start caddy-shared-apply
  exit 1
fi
rm -f -- "$tmp.config" "$tmp.previous"
printf '%s\n' "$(readlink "$root/current")"
REMOTE
