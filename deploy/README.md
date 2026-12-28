# Distribution Rust de Dock Player

La racine et `/rust/` servent la même page. Les numéros de version sont propres à chaque plateforme. Les manifestes conservent le champ `channel` à `rust`.

| Plateforme | Version (build) | Répertoire sous `/telechargements/` | Empreintes dans le dépôt |
| --- | --- | --- | --- |
| macOS, Windows, Linux | 0.2.14 (17) | `rust-0.2.14/` | [SHA256SUMS-desktop](rust/SHA256SUMS-desktop) |
| Android TV | 0.2.15 (18) | `rust-tv-0.2.15-0.2.28/` | [SHA256SUMS-tv](rust/SHA256SUMS-tv) |
| Apple TV | 0.2.28 (31) | `rust-tv-0.2.15-0.2.28/` | [SHA256SUMS-tv](rust/SHA256SUMS-tv) |
| Web | 0.2.13 (16) | `rust-0.2.13/` | [SHA256SUMS](rust/SHA256SUMS) |

Les applications de bureau consultent `/version.json`. Le lecteur Web 0.2.13 utilise encore la même URL. Pour cette seule adresse, Caddy sert `/web-version.json` aux requêtes munies de l’en-tête `Origin` ou de `Sec-Fetch-Mode: cors`. L’en-tête `Vary` indique cette distinction aux caches. Le client Web reste à la version de son archive. Sur Android TV, `/android-version.json` identifie l’APK signé et `/tv` mène directement à ce fichier.

Les sept paquets du lot Rust 0.2.13 restent intacts pour préserver leurs liens et leurs empreintes. La page présente six nouveaux paquets et l’archive Web du lot initial. Les anciennes applications hors Rust restent retirées.

## Publier une révision

1. Vérifier les versions des paquets et leur provenance. Comparer le certificat de l’APK signé avec celui de la version Rust précédente. Contrôler que l’IPA publique ne contient ni profil de développement ni signature d’appareil. Les profils et les paquets signés pour une Apple TV restent locaux. L’identifiant tvOS est `com.m4d135.FluxIPTV.RustTV`.
2. Utiliser un nouveau répertoire de téléchargement pour chaque lot publié. Conserver les dépendances épinglées par `android/decoder.lock`. Pour le Web, conserver les notices et placer le seul fichier `Dock-IPTV-Web.html` à la racine de `Dock-IPTV-Web.zip`.
3. Préparer un fichier de contrôle par paquet, nommé comme le paquet suivi de `.sha256`. Les réunir dans l’ordre des noms dans le fichier d’empreintes du lot. Publier ce fichier sous le nom `SHA256SUMS` dans le même répertoire que les paquets. Vérifier avec `shasum -a 256 -c SHA256SUMS`.
4. Préparer une nouvelle révision en dehors du site servi. Installer `rust/index.html` à la racine et sous `/rust/`. À la racine, installer aussi `site.css`, `introuvable.html`, `version.json`, `web-version.json` et `android-version.json` depuis `rust/`. Les icônes `rust/app-192.png` et `web/assets/flux.png` vont dans `assets/`. Adapter les liens, le manifeste de chaque plateforme concernée et le fichier Caddy. Le contrôle GitHub Actions de Windows et Linux doit cibler le lot de bureau.
5. Valider le fichier Caddy dans la configuration partagée. Sous le verrou de publication existant, vérifier la révision de départ et basculer le lien du site. Conserver la cible précédente et la configuration pour le retour arrière, en dehors du répertoire servi.
6. Vérifier en HTTPS les empreintes, les manifestes, la page sur petit écran et la redirection de `/tv` vers l’APK Rust signé. Les anciennes archives hors Rust et leurs annonces signées doivent rester inaccessibles.
