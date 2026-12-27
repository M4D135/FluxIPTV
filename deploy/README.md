# Distribution de Dock IPTV Rust

Le site diffuse exclusivement les sept paquets Rust 0.2.13 (16). Les clients Web et bureau contrôlent le champ `channel` du manifeste. Il doit valoir `rust` et le manifeste doit correspondre aux versions intégrées aux applications.

## Publier une révision

1. Vérifier les versions des cinq applications natives et de la page Web. L’IPA fournie au public ne doit contenir ni profil de développement ni signature d’appareil. Comparer le certificat de l’APK signé avec celui de la version Rust précédente.
2. Archiver le lecteur autonome dans `Dock-IPTV-Web.zip`, avec le seul fichier `Dock-IPTV-Web.html` à la racine. Conserver ses notices. Préparer un fichier de contrôle par paquet, puis les réunir dans l’ordre des noms pour le manifeste.
3. Vérifier depuis le dossier des sept paquets avec `shasum -a 256 -c /chemin/vers/deploy/rust/SHA256SUMS`. Les fichiers individuels portent le nom du paquet suivi de `.sha256`.
4. Préparer un site distinct dans une nouvelle révision du serveur. La racine et `/rust/` servent la même page `rust/index.html`. Installer `site.css` et `introuvable.html` à la racine, `app-192.png` et `web/assets/flux.png` dans `assets/`. Les deux manifestes `version.json` et `android-version.json` contiennent les mêmes valeurs, issues de `rust/version.json`.
5. Installer les sept paquets et les huit fichiers de contrôle dans `telechargements/rust-0.2.13/`. Conserver les dépendances de compilation épinglées par `android/decoder.lock`. Pour une autre révision, changer ensemble le chemin des téléchargements sur la page, dans le fichier du serveur et dans le contrôle GitHub Actions. Ne jamais remplacer en place un paquet déjà publié.
6. Valider le fichier Caddy dans la configuration partagée. Sous le verrou de publication existant, vérifier la révision de départ et basculer le lien du site. Conserver la cible précédente et la configuration pour le retour arrière, en dehors du répertoire servi.
7. Vérifier les empreintes des téléchargements HTTPS, la page sur petit écran et la redirection de `/tv` vers l’APK Rust signé. Les anciennes archives d’applications et leurs annonces signées doivent rester inaccessibles. Le contrôle GitHub Actions de Windows et Linux utilise les paquets téléchargés et les empreintes du dépôt.

Sur Apple TV, signer une copie de l’IPA pour l’appareil avec l’identifiant `com.m4d135.FluxIPTV.RustTV`. Les profils et les paquets signés pour un appareil restent locaux.
