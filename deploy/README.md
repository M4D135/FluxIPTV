# Distribution Rust de Vibe Player

La racine et `/rust/` servent la même page. Les numéros de version sont propres à chaque plateforme. Les manifestes conservent le champ `channel` à `rust`.

| Plateforme | Version (build) | Répertoire sous `/telechargements/` | Empreintes dans le dépôt |
| --- | --- | --- | --- |
| macOS, Windows, Linux · téléchargements | 0.3.3 (29) | [GitHub](https://github.com/M4D135/vibe-player/releases/tag/v0.3.3) | [SHA256SUMS.txt](https://github.com/M4D135/vibe-player/releases/download/v0.3.3/SHA256SUMS.txt) |
| macOS, Windows, Linux · canal historique | 0.3.0 (26) | `rust-0.3.0/` | [SHA256SUMS-desktop](rust/SHA256SUMS-desktop) |
| Android TV | 0.3.2 (28) | `rust-tv-0.3.2-0.3.13/` | [SHA256SUMS-tv](rust/SHA256SUMS-tv) |
| Apple TV | 0.3.13 (66) | `rust-tv-0.3.2-0.3.13/` | [SHA256SUMS-tv](rust/SHA256SUMS-tv) |

Les applications de bureau consultent `/version.json`. Sur Android TV, `/android-version.json` identifie l’APK signé et `/tv` mène directement à ce fichier.

La page présente six paquets natifs pour cinq plateformes. Les anciennes archives sont conservées pour le retour arrière. Les téléchargements du lecteur Web et son manifeste renvoient HTTP 410. Les anciens clients Windows continuent de recevoir la transition signée.

## Passer de Dock IPTV 0.9.x à Dock Player sous Windows

Arrêter la lecture. Dans « Profils », choisir « Exporter la sauvegarde » depuis un profil adulte, puis garder le fichier JSON à part. Depuis l’accueil, ouvrir « Réglages » puis « Diagnostic » et choisir « Rechercher une mise à jour… ». Le bouton est masqué pendant la lecture. Le programme portable doit se trouver dans un dossier accessible en écriture. Si cette version ne dispose pas du bouton, [télécharger le ZIP Windows](https://flux.estrasse.fr/windows) et le décompresser dans un nouveau dossier.

La transition 0.10.8 (208) installe le lecteur Rust 0.3.0 (26). Prévoir VLC 3 en 64 bits. Le profil de Dock IPTV reste sur disque. Le lecteur Rust utilise un espace de données distinct. Reconnecter chaque source depuis un profil adulte. Dans « Sauvegarde et transfert », indiquer le chemin du fichier JSON puis choisir « Prévisualiser ». Associer les sources et importer dans de nouveaux profils. Les identifiants restent à saisir séparément.

### Compatibilité avec le programme de mise à jour installé

La 0.9.92 (136) refuse un numéro de version ou de build inférieur. Caddy reconnaît le client Windows sur `/version.json` avant la règle du Web. La réponse varie selon Origin, User-Agent et Sec-Fetch-Mode. Ces en-têtes servent au routage. La preuve d’authenticité est la signature Ed25519 du manifeste `/windows-update.json`, vérifiée par le client avec sa clé intégrée. Les clients Rust ne changent pas de canal.

La transition actuelle utilise `/telechargements/0.10.8/FLUX-Windows-x64.zip`. Les clients ayant déjà reçu un manifeste signé peuvent toujours télécharger les versions précédentes à leurs adresses d’origine `/telechargements/0.10.0/FLUX-Windows-x64.zip` et `/telechargements/0.10.1/FLUX-Windows-x64.zip`. Conserver les trois archives immuables. Chaque archive contient les trois fichiers exigés par DockUpdate, sans entrée de répertoire.

- `Dock IPTV/Dock IPTV.exe` correspond octet pour octet au lecteur du ZIP Rust Windows x64 correspondant à cette publication. Son ancien nom préserve les raccourcis.
- `Dock IPTV/resources/DockUpdate.exe` est l’aide native compilée depuis `desktop/windows_migration.rs` pour x86_64 Windows. Son option `--verify` vérifie les ressources sans ouvrir de fenêtre. En utilisation interactive, elle ouvre la page officielle sur demande.
- `Dock IPTV/resources/app.asar` contient le guide et le manifeste de transition. Le même fichier source compilé sur le Mac produit cette archive sur sa sortie standard. Aucun moteur Electron n’est livré.

Pour une nouvelle transition, choisir un numéro supérieur, construire et contrôler l’archive, puis signer le message ASCII historique avec le signataire Sparkle du projet. Les six lignes terminées par LF sont `Dock IPTV Windows x64`, version, build, taille du ZIP, somme des tailles décompressées et SHA-256 hexadécimal du ZIP. Avant publication, valider la signature avec le client historique, les chemins, les tailles et l’identité du lecteur avec le paquet Rust. Vérifier également que les anciennes URL hors Rust restent retirées.

## Publier une révision

1. Vérifier les versions des paquets et leur provenance. Comparer le certificat de l’APK signé avec celui de la version Rust précédente. Contrôler que l’IPA publique ne contient ni profil de développement ni signature d’appareil. Les profils et les paquets signés pour une Apple TV restent locaux. L’identifiant tvOS est `com.m4d135.FluxIPTV.RustTV`.
2. Utiliser un nouveau répertoire de téléchargement pour chaque lot publié. Conserver les dépendances épinglées par `android/decoder.lock`.
3. Préparer un fichier de contrôle par paquet, nommé comme le paquet suivi de `.sha256`. Les réunir dans l’ordre des noms dans le fichier d’empreintes du lot. Publier ce fichier sous le nom `SHA256SUMS` dans le même répertoire que les paquets. Vérifier avec `shasum -a 256 -c SHA256SUMS`.
4. Préparer une nouvelle révision en dehors du site servi. Installer `rust/index.html` à la racine et sous `/rust/`. À la racine, installer aussi `site.css`, `introuvable.html`, `version.json`, `android-version.json`, `windows-version.json` et `windows-update.json` depuis `rust/`. Les icônes `rust/app-192.png` et `web/assets/flux.png` vont dans `assets/`. Adapter les liens, le manifeste de chaque plateforme concernée et le fichier Caddy. Le contrôle GitHub Actions de Windows et Linux doit cibler le lot de bureau.
5. Valider le fichier Caddy dans la configuration partagée. Sous le verrou de publication existant, vérifier la révision de départ et basculer le lien du site. Conserver la cible précédente et la configuration pour le retour arrière, en dehors du répertoire servi.
6. Vérifier en HTTPS les empreintes, les manifestes, la page sur petit écran et la redirection de `/tv` vers l’APK Rust signé. Les anciennes archives hors Rust et leurs annonces signées doivent rester inaccessibles.

## Mises à jour internes de Dock Player sous Windows

À partir de la 0.2.16, le bureau vérifie le canal Rust cinq secondes après avoir atteint une interface disponible, puis au bout de 24 heures si le lecteur reste ouvert. Le réglage est commun aux profils adultes. Les aperçus, le mode de démonstration et les profils enfants ne lancent aucune vérification automatique. Le téléchargement Windows est annulable. L’installation exige une confirmation hors lecture. Elle remplace le seul exécutable actuellement ouvert. Les fichiers annexes déjà présents restent sur disque.

Sur le poste de publication, signer les octets UTF-8 de la chaîne suivante avec la clé de distribution existante. Chaque ligne se termine par un unique LF, dernière ligne incluse. Les tailles en octets sont des entiers décimaux. Les empreintes SHA-256 sont en hexadécimal minuscule.

```text
Dock Player Rust Windows x64
{version}
{build}
{size}
{sha256}
{exe_size}
{exe_sha256}
```

Placer la signature Ed25519 en base64 et les quatre valeurs du paquet dans l’objet `windows` du manifeste Rust `version.json`. Le bureau vérifie le canal, la version, le build et la signature avant de télécharger le ZIP depuis le répertoire versionné. Seul le fichier `Dock-IPTV-Windows-x64.exe` est extrait, vérifié puis préparé dans le dossier du programme. La publication sur Windows se contrôle avec `--verify-update` dans une installation équipée de VLC. Le test utilise une copie jetable du lecteur, vérifie la mise à jour du fichier en cours d’exécution, lance les sondes vidéo et remet la copie précédente en place.

## Espace Vibe Lib

La page principale et sa copie sous /rust/ proposent Vibe Player 0.3.3 depuis GitHub. Les archives de bureau signées de transition et le canal Rust existant gardent leurs versions et leurs chemins. Le dossier `vibe-lib/tv-0.17.0-r2/` contient la révision Rust utilisée par les deux applications TV. Les téléchargements TV de GitHub ont une étiquette séparée pour conserver les liens de bureau.


Conserver le dossier `vibe-lib/` lors de chaque publication de Vibe Player. Copier les trois fichiers de `deploy/rust/vibe-lib/` dans le dossier `vibe-lib/` servi à la racine. Le lien figure à la fois sur la page principale et sous `/rust/`.

La version 0.17.0 ajoute sous `/vibe-lib/0.17.0/` les quatre ZIP vibe-player-lite et le ZIP vibe-lib-Rust de la [publication officielle](https://github.com/M4D135/vibe-lib/releases/tag/v0.17.0). Chaque ZIP est accompagné du fichier de même nom suivi de `.sha256`. Le fichier `SHA256SUMS.txt` réunit les cinq lignes extraites des empreintes de cette publication et se vérifie avec `sha256sum -c SHA256SUMS.txt`. Conserver les anciens dossiers versionnés. Les manifestes de mise à jour de Dock restent indépendants.
