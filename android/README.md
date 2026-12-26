# Dock IPTV pour Android TV

Cette cible de test pour Android 8 ou plus récent utilise l’identifiant distinct `fr.estrasse.flux.rust`. Les sources de l’application et de son assembleur sont en Rust. Elles dépendent du système Android, du décodeur VideoLAN et des ressources graphiques originales. Le paquet n’écrase pas l’application historique et n’a pas accès à son coffre.

## Construction

Dans le répertoire Android, préparer la plateforme Android 35, les Build Tools 35, un JDK compatible avec D8 et le NDK r27d. Le répertoire `FLUX_DECODER_CACHE` contient les trois fichiers de `decoder.lock`. Les empreintes et les reçus de compilation du décodeur sont contrôlés localement. Le fichier de verrouillage précise la provenance et la révision. Les dépendances Cargo doivent être disponibles en cache pour le paquet hors ligne.

```sh
export BUILD_TOOLS="$ANDROID_HOME/build-tools/35.0.0"
export NDK="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64"
export FLUX_DECODER_CACHE="$HOME/Library/Caches/FluxIPTV-Installer/Android"
mkdir -p ../build/cargo
export CARGO_TARGET_DIR="$(cd ../build/cargo && pwd)"
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo fetch --locked
cargo test --locked --offline --lib
rustc --edition 2021 package.rs -o "$CARGO_TARGET_DIR/pack-android"
"$CARGO_TARGET_DIR/pack-android" /chemin/de/sortie/Dock-IPTV-Rust-Android-TV-non-signe.apk
```

Sur Linux, adapter le nom du sous-dossier du NDK et le chemin du cache du décodeur. L’assembleur crée un APK non signé pour arm64-v8a, armeabi-v7a et x86_64. La signature et l’installation sont des étapes indépendantes.

## Interface et liaison Android

- Le module `scene.rs` produit le balisage local depuis l’état Rust. Les fonds, les jaquettes, les pictogrammes et la feuille de style sont partagés avec la cible Web dans le dossier voisin. Le paquet ne contient aucun script. La WebView du système affiche ces ressources avec JavaScript, l’accès réseau, les lectures de fichiers ordinaires et le stockage DOM désactivés. Les actions sont traitées par la file de touches de NativeActivity. En cas d’échec de création de WebView, un affichage textuel natif reste disponible.
- La navigation, le sélecteur de documents, le clavier, les profils, les chargements et le contrôle de lecture vivent dans Rust. Les commandes de lecture sont superposées aux surfaces natives. Les aperçus hors appareil proviennent de pages HTML de test rendues par Chrome. Ils ne mesurent ni la réactivité d’une télécommande Android ni le temps de rendu sur une box.
- Le paquet contient du DEX. D8 y assemble le JAR tiers libVLC et trois déclarations de liaison générées par `packaging/decoder.rs`. DockActivity hérite de NativeActivity, appelle exclusivement le constructeur Java parent et déclare la méthode native onActivityResult. Le sélecteur Android envoie le résultat à `src/platform/picker.rs`. Le pointeur de l’activité est effacé à sa destruction. Les deux autres classes déclarent les signatures RendererDiscoverer attendues au chargement du décodeur LGPL. Leurs fonctions natives sont définies dans `src/vlc.rs`. Aucune recherche de récepteurs n’est lancée.
- Les notices de licence du décodeur sont intégrées à `assets/licences`. Les bibliothèques VLC sont intégrées pour ARM et ARM64. Le moteur système VideoView prend en charge x86_64, la démo et le repli de lecture.

## Télécommande

- Depuis Bienvenue, OK ouvre la source. Gauche et droite changent de type entre Xtream Codes, URL M3U et fichier. Haut et bas permettent aussi de choisir le collage ou la démo. Le sélecteur système fournit une autorisation de lecture ponctuelle. Le fichier doit commencer par #EXTM3U et ne pas dépasser 16 Mio. Les écrans sans sélecteur peuvent utiliser le presse-papiers.
- Sur le clavier, les flèches et OK saisissent les caractères. La dernière rangée contient espace, majuscule, effacement et validation. Lecture valide directement. Menu colle sur demande. Retour annule la saisie.
- Dans le dock, gauche et droite changent de rubrique. Haut accède aux titres proposés et Menu aux raccourcis de l’accueil. Les touches de changement de chaîne parcourent une page. Gauche au bord de la grille ouvre le choix de catégorie. Vert ouvre les filtres. Jaune recherche. Rouge bascule un favori par défaut.
- OK ouvre la fiche du film, la série ou la chaîne. Lecture démarre directement. Menu ou un appui maintenu sur OK affiche les actions. Info ou Guide ouvre les programmes et replays disponibles. Les données proviennent du guide de la chaîne Xtream ou du guide XMLTV configuré.
- En lecture, OK alterne pause et lecture. Gauche et droite sautent de 15 secondes par défaut. Haut et bas changent de chaîne ou d’épisode. Rouge demande un recalage. Vert et jaune ouvrent les pistes audio et les sous-titres du décodeur VLC. Menu affiche les réglages. Retour quitte le niveau courant.

## Personnaliser le dock

Dans **Réglages → Dock**, le style Original reste sélectionné par défaut. Choisir **Style du dock** pour passer à Liquid Glass. Une barre gris froid accueille alors les icônes noires à pictogrammes colorés. Une bulle claire indique le nom de la sélection, avec un point noir sous son icône. La loupe agrandit la sélection et ses voisines. Le mode fluide et la réduction des animations neutralisent cet agrandissement. Le réglage Verre et le contraste permettent de réduire les effets de transparence.

- Maintenir OK sur une rubrique ou un titre épinglé à l’accueil ouvre **Icônes et raccourcis**. Haut et bas choisissent un élément. Gauche et droite le déplacent parmi les rubriques ou parmi les titres. OK termine. Le même écran est disponible dans les réglages. **Dock par défaut** rétablit l’ordre des rubriques et la présentation initiale en gardant les titres épinglés.
- Depuis la fiche d’une chaîne, d’un film ou d’une série, choisir **Ajouter au dock**. La même action permet de retirer le titre. Depuis **Ranger dans un dossier**, ajouter le titre à un dossier du dock ou à une collection. À l’accueil, OK sur un dossier ouvre ses titres en éventail. Haut parcourt l’éventail, **Voir dans Favoris** ouvre le dossier complet et Retour ferme le niveau courant.
- **Autres** regroupe les raccourcis qui ne tiennent plus sur la barre. Les réglages permettent de montrer la vidéo à reprendre et jusqu’à douze titres récents. Le mode privé retire ces suggestions et cesse de mémoriser les déplacements sur les étagères. Sur la barre comme sur l’étagère, une flèche maintenue s’arrête au bord et une nouvelle pression passe à l’autre extrémité.
- L’ordre et la sélection sont propres au profil. Les positions des titres sont retrouvées par identifiant après actualisation. La section historique `shortcuts` du format personnel v1 conserve les épingles de la source associée, dans leur ordre. Le style et l’ordre des six rubriques restent locaux.

## Données et continuité

Le catalogue et sa source sont chiffrés par blocs AES-GCM dans le stockage privé. Chaque sauvegarde utilise une nouvelle clé protégée par AndroidKeyStore. Seul un chargement encore attendu peut publier sa copie. Une réouverture de l’activité restaure le cache une fois, sans téléchargement automatique. Retour détache le résultat tardif. Un échec garde la liste déjà ouverte. Les liens HTTP explicites restent possibles pour les anciens fournisseurs et circulent en clair.

Les profils ont leurs propres favoris, titres masqués, listes, réglages et progressions. Les données locales des profils sont dans un fichier privé remplacé atomiquement. Le code parental est vérifié par PBKDF2 avec sel et temporisation. Les profils enfants utilisent une liste d’autorisations. Le format personnel v1 exporte les profils et les références de la source active via le presse-papiers sur confirmation. Les identifiants de connexion et le code parental en sont exclus. L’import ajoute des profils, lie seulement l’ancien alias choisi et ignore les correspondances M3U ambiguës. La limite d’export du presse-papiers est de 400 000 octets.

Le lecteur vérifie l’évolution du temps, des images rendues et perdues et des blocs audio signalés par VLC. Une image figée pendant une progression audio peut déclencher un repositionnement, puis une réouverture bornée. Une horloge incohérente après un saut ne remplace pas immédiatement la reprise sauvegardée. La sortie numérique dépend des capacités HDMI. Le filtre de netteté VLC utilise le décodage logiciel. Une source dont les images sont erronées avec des horodatages apparemment cohérents peut échapper à ces mesures.

## Vérification et limites

Les tests Rust sur hôte couvrent la lecture unique du résultat, l’annulation, le cache chiffré, l’import d’un document, le clavier, les appuis courts et maintenus, les profils, les sauvegardes v1, les épisodes, le guide, la reprise, les raccourcis, la conservation de la sélection et la production des vues. Pour conserver les aperçus HTML des tests, fournir le répertoire existant DOCK_ANDROID_SCREENS. Les contrôles statiques du paquet examinent le manifeste, le DEX, l’intégrité ZIP, l’alignement et les points d’entrée de chaque bibliothèque Rust.

Aucune installation ni validation sur box ou émulateur pour cette version. Les interactions de la WebView avec le D-pad, le sélecteur Android, AndroidKeyStore, la lecture HDMI, les pistes, la qualité du décodage et la stabilité avec un abonnement réel restent à contrôler. Les écrans de saisie, certains menus, les transitions, les aperçus vidéo et les panneaux du lecteur diffèrent encore du client historique. Le dock secondaire hors accueil affiche les six rubriques. Le dimensionnement du dock d’accueil est calculé pour un téléviseur 16:9. Les captures Chrome sur hôte restent à confronter à la WebView réelle. Les sources externes de métadonnées, les commandes tactiles, les mises à jour intégrées et certaines règles avancées de dossiers et de personnalisation restent incomplètes. Le lecteur ne compare pas le contenu visuel à la bande son et ne garantit pas la correction d’un mauvais montage.
