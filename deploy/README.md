# Distribution de Dock IPTV Rust

Les paquets de la 0.2.12 (15) proviennent de la révision `4fcdb8f`. La page de téléchargement se trouve dans `rust/index.html`. Elle utilise la feuille de style et les deux icônes du site Dock IPTV existant. Le fichier `rust/SHA256SUMS` fixe les sept archives de cette édition.

## Préparer une publication

1. Vérifier les versions des cinq applications natives et de la page Web. L’IPA fournie au public ne doit contenir ni profil de développement ni signature d’appareil. Comparer le certificat de l’APK signé avec celui de la version Rust précédente.
2. Archiver le lecteur autonome dans `Dock-IPTV-Web.zip`, avec le seul fichier `Dock-IPTV-Web.html` à la racine. Conserver ses notices. Préparer un fichier de contrôle par paquet, puis les réunir dans l’ordre des noms pour le manifeste.
3. Vérifier depuis le dossier des sept paquets avec `shasum -a 256 -c /chemin/vers/deploy/rust/SHA256SUMS`. Les fichiers individuels portent le nom du paquet suivi de `.sha256`.
4. Transférer les sept paquets et les huit fichiers de contrôle dans une zone temporaire du serveur. Vérifier les empreintes après le transfert. Le chemin public est `/telechargements/rust-0.2.12/`. Une nouvelle série de fichiers doit avoir une nouvelle adresse.
5. Pour ajouter `/rust/`, partir du site actuellement en ligne et conserver ses annonces de mise à jour, les fichiers de la distribution stable et la route `/tv`. La page d’accueil contient un lien vers `/rust/`. Sous le verrou de publication existant, vérifier la révision de départ et basculer le lien du site en une seule opération. Conserver la cible précédente pour le retour arrière.
6. Contrôler chaque téléchargement HTTPS et comparer les octets au manifeste du dépôt. Vérifier la page sur petit écran et les routes de mise à jour existantes.

L’installation de développement sur Apple TV utilise une copie de l’IPA signée pour l’appareil avec l’identifiant `com.m4d135.FluxIPTV.RustTV`. Elle reste séparée de la version historique. Les profils et les paquets signés pour un appareil restent locaux.
