# Vibe Player pour Android TV

La version 0.3.2 (28) pour Android 8 ou plus récent utilise l’identifiant distinct `fr.estrasse.flux.rust`. Les sources de l’application et de son assembleur sont en Rust. Elles dépendent du système Android, du décodeur VideoLAN et des ressources graphiques originales. Le paquet n’écrase pas l’application historique et n’a pas accès à son coffre.

Le sélecteur de documents ouvre une vidéo du stockage interne ou USB accessible au système. Le lecteur reçoit un descripteur de fichier, libéré avec la session de lecture. La sélection est temporaire. Une adresse HTTP(S) vers un fichier vidéo peut aussi être saisie dans les sources.

## Version 0.3.2

Pour les films compatibles, Vibe Lib conserve les pixels de la vidéo jusqu’à 3840 × 2160 en H.264 ou HEVC progressif 8 bits. La sortie PCM 48 kHz accepte le 5.1 et le 7.1 quand la piste indique la position des enceintes. Si la sortie large échoue au démarrage, le lecteur regroupe le son en stéréo. L’indication PCM décrit les canaux envoyés au système. La cadence et le nombre d’enceintes actives dépendent du matériel et de la liaison HDMI.

## Lecture automatique et accueil animé

Le logo orange et rose et l’onde apparaissent à l’accueil. Les animations respectent les réglages de mouvement et le mode fluide. La bibliothèque, les reprises et les sources sont conservées.

Avec **Lecteur → Automatique**, Vibe Lib essaie en premier les films et épisodes compatibles, y compris les démos, les fichiers autorisés par Android et les MP4, M4V ou MKV accessibles par plages HTTP. Les touches de lecture, la pause, les sauts, le volume, le mode muet et le décalage audio sont disponibles.

Les sources en direct, les options avancées comme le relais réseau et la sortie SPDIF, les contenus à plusieurs pistes audio ou sous-titrés et les formats incompatibles gardent le parcours VLC ou Android. Un choix explicite de lecteur a priorité.

Les tests du projet se lancent avec `cargo test --locked` dans ce dossier. Le banc couvre la démo, les extraits AVC et HEVC, les plages de lecture, l’annulation et les pistes. La vérification de l’APK signé se fait séparément avec `verify_update`.

## Bibliothèque et sauvegarde 0.3.0 (26)

Au premier lancement, **Ajouter une source** propose un fichier ou un dossier, un support USB, un partage visible dans le sélecteur Android, un lien vidéo ou M3U et un compte Xtream. **Menu** donne aussi accès aux profils, aux sources enregistrées et à la démo locale. Une fois la bibliothèque ouverte, les flèches parcourent les reprises, les affiches puis les huit destinations. **Menu → Dock et raccourcis** retrouve le dock personnalisable, avec ses listes et ses éventails.

**Dossiers** ouvre les dossiers du profil adulte. Choisissez Films, Séries ou Vidéos personnelles et l’inclusion des sous-dossiers, puis validez. Le classement modifie la bibliothèque locale. Les vidéos restent sur leur support. La lecture utilise directement le document Android choisi. La consultation d’un dossier relit le contenu disponible, jusqu’à 12 000 entrées et 24 niveaux. Si la source ne permet pas de conserver l’autorisation de lecture, la session courante reste utilisable. La commande **Dossiers → Retirer un dossier** fonctionne même si le disque a été débranché. Elle conserve ses fichiers et libère son autorisation quand aucun autre profil ne l’utilise. Pour un NAS, il faut un fournisseur de documents Android exposant le partage ou une adresse vidéo compatible. Aucun serveur réseau n’est ouvert par l’application.

**Réglages → Bibliothèque → Profils et sauvegarde** et **Ajouter une source → Restaurer depuis Google Drive** ouvrent les mêmes commandes pour un adulte. **Enregistrer dans Drive** ouvre le sélecteur de destination Android. Sélectionnez Google Drive s’il est proposé ou enregistrez le fichier localement. Android et son fournisseur gèrent la synchronisation après l’écriture. Si le sélecteur manque, la commande **Presse-papiers** conserve le format portable v1. La sauvegarde générale Android reste désactivée.

**Choisir une sauvegarde** accepte le format portable v1 et le fichier Android 0.3.0 de 2 Mio maximum. Celui-ci contient le document v1 et les choix d’apparence de chaque profil, dont l’ordre du dock, les fonds, les thèmes, la langue d’interface et la reprise. Le fichier contient des données personnelles en clair (noms des profils, favoris, listes et historique). Conservez-le dans un emplacement privé. Les abonnements, adresses, permissions de dossiers, clés, mots de passe et codes parentaux restent sur l’appareil.

Avant de restaurer, ouvrez la source correspondante pour pouvoir lui rattacher les titres. Vérifiez la date, les profils et les compteurs. **Page + / −** parcourt les groupes de trois profils. Les flèches choisissent l’association à la source ou l’import sans titres. **Annuler** est présélectionné. La validation ajoute des profils distincts et conserve les profils déjà présents. Un code parental local est nécessaire pour les profils enfants. La limite reste de douze profils au total.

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
cargo test --locked --offline
rustc --edition 2021 package.rs -o "$CARGO_TARGET_DIR/pack-android"
"$CARGO_TARGET_DIR/pack-android" /chemin/de/sortie/Dock-IPTV-Rust-Android-TV-non-signe.apk
```

Sur Linux, adapter le nom du sous-dossier du NDK et le chemin du cache du décodeur. L’assembleur crée un APK non signé pour arm64-v8a, armeabi-v7a et x86_64. La signature et l’installation sont des étapes indépendantes.

## Interface et liaison Android

- Le module `scene.rs` produit le balisage local depuis l’état Rust. Les fonds, les jaquettes, les pictogrammes et la feuille de style sont partagés avec la cible Web dans le dossier voisin. Le paquet ne contient aucun script. La WebView du système affiche ces ressources avec JavaScript, l’accès réseau, les lectures de fichiers ordinaires et le stockage DOM désactivés. Les actions sont traitées par la file de touches de NativeActivity. En cas d’échec de création de WebView, un affichage textuel natif reste disponible.
- La navigation, le sélecteur de documents, le clavier, les profils, les chargements et le contrôle de lecture vivent dans Rust. Les commandes de lecture sont superposées aux surfaces natives. Les aperçus hors appareil proviennent de pages HTML de test rendues par Chrome. Ils ne mesurent ni la réactivité d’une télécommande Android ni le temps de rendu sur une box.
- Le paquet contient du DEX. D8 y assemble le JAR tiers libVLC et cinq déclarations de liaison générées par `packaging/decoder.rs`. DockActivity hérite de NativeActivity, appelle exclusivement le constructeur Java parent et déclare la méthode native onActivityResult. Le sélecteur Android envoie le résultat à `src/platform/picker.rs`. Le pointeur de l’activité est effacé à sa destruction. DockMediaFile hérite de ProxyFileDescriptorCallback et déclare les méthodes natives onGetSize, onRead et onRelease. Leur implémentation Rust dans `src/vlc/descriptor.rs` utilise une référence faible par session. DockWebViewClient déclare onRenderProcessGone. Le rappel Rust de `src/platform/web.rs` retire la vue arrêtée et reprend l’affichage textuel de l’activité avec le catalogue en mémoire. Les deux autres classes déclarent les signatures RendererDiscoverer attendues au chargement du décodeur LGPL. Leurs fonctions natives sont définies dans `src/vlc.rs`. Aucune recherche de récepteurs n’est lancée.
- Les notices de licence du décodeur sont intégrées à `assets/licences`. Les bibliothèques VLC sont intégrées pour ARM et ARM64. Le moteur système VideoView prend en charge x86_64, la démo et le repli de lecture.

## Télécommande

- Pendant une importation, **Retour** ou une nouvelle pression sur **OK** annule le chargement. Le panneau affiche TV, Films, Séries et Guide. Les nombres de l’ancienne source restent masqués pendant la réception d’un nouveau catalogue.
- Depuis Ajouter une source, OK ouvre le type choisi. Gauche et droite changent de type entre Xtream Codes, URL M3U et fichier. Haut et bas choisissent **Vérifier et ajouter**, **Annuler** ou **Options**. Les options permettent de nommer la source, de choisir HLS ou MPEG-TS avec Xtream et de désactiver la mémorisation. Le collage et la démonstration restent disponibles dans **Réglages → Sources**. Le sélecteur système fournit une autorisation de lecture ponctuelle. Le fichier doit commencer par #EXTM3U et ne pas dépasser 16 Mio. Les écrans sans sélecteur peuvent utiliser le presse-papiers.
- Sur le clavier, les flèches et OK saisissent les caractères. La dernière rangée contient espace, majuscule, effacement et validation. Lecture valide directement. Menu colle sur demande. Retour annule la saisie. Les touches imprimables d’un clavier matériel suivent la disposition choisie dans Android. Les mouvements de molette et de balayage parcourent les listes.
- Dans le dock, gauche et droite changent de rubrique. Haut accède aux titres proposés et Menu aux raccourcis de l’accueil. Les touches de changement de chaîne parcourent une page. Gauche au bord de la grille ouvre le choix de catégorie. Vert ouvre les filtres. Jaune recherche. Rouge bascule un favori par défaut.
- Depuis la première rangée, Haut active les commandes de recherche, filtre, sélection multiple, ordre hors direct, actualisation et axe de défilement. En sélection multiple, OK coche ou décoche un titre. Menu ou Retour ouvre les actions, dont l’ajout aux favoris, à une collection, le masquage et le marquage vu ou non vu. L’annulation concerne la dernière action groupée de la grille, jusqu’au changement de catalogue ou de profil. Les profils enfants ne peuvent pas lancer la sélection multiple.
- OK ouvre la fiche du film, la série ou la chaîne. Lecture démarre directement. Menu ou un appui maintenu sur OK affiche les actions. Info ou Guide ouvre les programmes et replays disponibles. Les données proviennent du guide de la chaîne Xtream ou du guide XMLTV configuré.
- Dans la fiche d’une série, gauche et droite parcourent les vignettes de la saison. Haut et bas changent de saison. OK lance ou reprend l’épisode. Maintenez OK pour ouvrir les options. La protection contre les divulgations masque aussi les images des épisodes non terminés.
- En lecture, OK alterne pause et lecture. Gauche et droite sautent de 15 secondes par défaut. Haut et bas changent de chaîne ou d’épisode. Rouge demande un recalage. Vert et jaune ouvrent les pistes audio et les sous-titres du décodeur VLC. Menu affiche les réglages. Retour quitte le niveau courant. Les chiffres composent le numéro de la chaîne du fournisseur. OK valide immédiatement, Retour annule et une pause de 1,5 s valide le numéro.

- Dans le catalogue, **D** ou une nouvelle pression vers le bord du dock ouvre la barre secondaire. La flèche vers le catalogue et Retour ferment la barre en gardant la sélection. **Z** ouvre les catégories. Les touches H, T, F, S, V, R, / et Espace appellent respectivement l’accueil, le direct, les films, les séries, les favoris, les réglages, la recherche et la lecture.
- Dans **Réglages → Télécommande**, choisissez un profil de touches puis une action avec OK. La touche suivante est associée à l’action. Refaire la même opération retire l’association. Retour, Échap et la croix directionnelle restent disponibles. Les profils nommés d’après des télécommandes s’appliquent aux événements reçus par Android.
- Un balayage court agit comme une flèche. Dans la grille du direct avec le dock masqué, toucher la vignette ouvre la chaîne. Les grilles Films et Séries du nouveau dock inférieur montrent deux rangées de six affiches avec les titres et les années. La navigation et le toucher suivent le même ordre. En lecture, un appui au centre alterne pause et lecture. Un appui sur le bord gauche ou droit recule ou avance. Un appui long affiche les actions.

## Catégories et listes sur Android TV 0.2.18 (21)

Dans **Direct**, **Films** ou **Séries**, ouvrir la colonne avec Gauche au bord de la grille ou avec **Z**, puis choisir **Organiser**. Haut et Bas sélectionnent une catégorie. **OK** ajoute ou retire son étoile. Les catégories étoilées restent en tête. **Gauche** fait monter la catégorie et **Droite** la fait descendre dans son groupe. Chaque modification est enregistrée pour ce profil, cette source et cette rubrique. **Terminé** ou Retour ferme l’éditeur.

**Rétablir l’ordre initial** retire les étoiles et restaure l’ordre du fournisseur. Les titres gardent leur tri. Les cases de langues et de pays restent cochées. Dans **Langues** ou **Pays**, **OK** coche ou décoche une valeur, **Appliquer les filtres** valide la sélection et Retour l’annule. La colonne et ses compteurs tiennent compte de ces choix et des autorisations du profil.

Dans **Favoris**, ouvrir la colonne puis sélectionner une liste ou une collection avec **OK**. **Monter** et **Descendre** déplacent la liste parmi les autres listes du même type. **Épingler au Dock** et **Retirer du Dock** modifient son raccourci. La liste ouverte et l’ordre de ses titres sont conservés.

Sur l’accueil, le fond automatique suit la rubrique sélectionnée. Un fond ou un diaporama personnalisé reste prioritaire. Les films et séries affichent les ajouts récents si le fournisseur les date. Sinon, le choix tourne chaque jour.

Avec le Dock permanent à gauche ou à droite, les affiches occupent deux rangées de cinq. Les flèches et les sauts de page suivent la même grille, y compris en défilement horizontal. Un dossier ouvert se place à côté du Dock.

## Personnaliser le dock

Dans **Réglages → Apparence → Studio**, les flèches permettent de prévisualiser les fonds et les thèmes du Dock. **OK** applique le choix à l’écran sélectionné ou à tous les écrans. Les réglages du Dock restent propres au profil. La préférence de barre expérimentale de l’édition de test précédente est ignorée et disparaît à la sauvegarde suivante. Le réglage de verre du panneau **Graphismes** existait déjà dans la version historique. Il modifie le rendu général. **Apparence** propose la langue de l’appareil, le français et l’anglais. La traduction utilise les libellés historiques et reste partielle pour les dialogues natifs.

- Maintenir OK sur une rubrique ou un titre épinglé à l’accueil ouvre **Icônes et raccourcis**. Haut et bas choisissent un élément. Gauche et droite le déplacent parmi les rubriques ou parmi les titres. OK termine. Le même écran est disponible dans les réglages. **Dock par défaut** rétablit l’ordre des rubriques et la présentation initiale en gardant les titres épinglés.
- Depuis la fiche d’une chaîne, d’un film ou d’une série, choisir **Ajouter au dock**. La même action permet de retirer le titre. Depuis **Ranger dans un dossier**, ajouter le titre à un dossier du dock ou à une collection. À l’accueil, OK sur un dossier ouvre ses titres en éventail. Haut parcourt l’éventail, **Voir dans Favoris** ouvre le dossier complet et Retour ferme le niveau courant.
- **Autres** regroupe les raccourcis qui ne tiennent plus sur la barre. Les réglages permettent de montrer la vidéo à reprendre et jusqu’à douze titres récents. Le mode privé retire ces suggestions et cesse de mémoriser les déplacements sur les étagères. Sur la barre comme sur l’étagère, une flèche maintenue s’arrête au bord et une nouvelle pression passe à l’autre extrémité.
- L’ordre et la sélection sont propres au profil. Les positions des titres sont retrouvées par identifiant après actualisation. La section historique `shortcuts` du format personnel v1 conserve les épingles de la source associée, dans leur ordre. Le style et l’ordre des six rubriques restent locaux.

### Studio d’apparence

Dans **Apparence → Fonds** ou **Thème**, OK applique la sélection. Les flèches permettent de prévisualiser le thème. Remonter au-dessus de la première ligne ouvre le choix de l’écran. **Comme tous les écrans** annule la personnalisation de cet écran. Chaque profil garde ses préférences locales, avec vingt thèmes et vingt-six fonds.

Choisir **Diaporama** puis valider les images à inclure ou retirer. Au-dessous de la dernière ligne, OK change l’intervalle, l’ordre ou la transition. Le mode Fluide affiche la première image en définition réduite. La réduction des animations coupe le fondu.

## Aperçus et films

Le direct peut proposer un aperçu muet sur ARM dans la grille des chaînes avec le dock masqué, le rendu accéléré et VLC sans sortie numérique. Le délai se règle dans **Réglages → Graphismes**. Le préréglage Fluide désactive cet aperçu. Ailleurs, le délai initial vaut une seconde et peut passer à trois, cinq ou dix secondes ou être désactivé. OK agrandit la même surface vidéo et prend le contrôle audio. Si le décodeur refuse cette transition, sa fermeture précède toute nouvelle ouverture. Une sortie du lecteur évite de relancer aussitôt la même chaîne en miniature.

La fiche utilise les détails du fournisseur, les crédits et la distribution quand ils sont disponibles. Le bouton à trois points ouvre les autres actions du titre. **Version** apparaît lorsque le catalogue contient plusieurs versions autorisées du même film. Les versions d’un même film sont regroupées après filtrage. Le choix reste local au profil et peut revenir à Automatique. La fiche, la jaquette et les adresses de lecture suivent la version choisie. La reprise utilise le dernier point enregistré parmi les versions autorisées. Les dossiers automatiques emploient la durée donnée par le fournisseur tant que le lecteur ne l’a pas mesurée. **Apparence → Fiches** permet d’activer séparément la recherche de la bande-annonce et celle des informations manquantes. La recherche se déclenche sur la fiche à la demande d’un adulte hors mode privé. Elle transmet le titre nettoyé, éventuellement le titre original, l’année et les identifiants publics à Wikidata, Wikipédia, TMDB si configuré, KinoCheck, iTunes ou Internet Archive selon les données manquantes. TVmaze reçoit les noms des acteurs ou la série pour les portraits et les informations d’épisodes. Une bande-annonce déjà fournie garde la priorité. Les services de recherche ne reçoivent ni adresse de flux ni compte IPTV. Une bande-annonce YouTube ouvre le lecteur externe. La clé TMDB facultative se règle dans **Apparence**. L’application la protège avec AndroidKeyStore et l’exclut des sauvegardes. Une entrée permet de la retirer. L’extrait a un identifiant vide et ne modifie pas la reprise du film.

## Fluidité Android TV 0.2.15 (18)

Sur ARM, l’ouverture d’une vidéo interne ou USB se fait en parallèle de l’initialisation de VLC. Le sélecteur vidéo évite une demande supplémentaire de type MIME. Les documents ambigus choisis dans le sélecteur de listes restent identifiés par le fournisseur. Au premier départ depuis le début d’un fichier de taille connue, le lecteur suggère au noyau de précharger jusqu’à 512 Kio. Le noyau peut ignorer cette demande. Le lecteur ne déplace pas la position et conserve le tampon configuré. Le cadrage automatique initial évite deux commandes inutiles à la sortie vidéo. Un cadrage personnalisé reste appliqué.

Pour comparer les temps à froid, utiliser le même fichier 1080p50 sur le même support et le même appareil. Chronométrer du retour du sélecteur à la première image visible, puis relever les pertes VLC au démarrage et après 60 secondes. Vérifier également le démarrage en pause, le retour avant la fin de l’ouverture, une nouvelle sélection et le retrait du support. Les tests hôtes couvrent le choix du fichier et les limites de préchargement. Ils ne mesurent pas la latence ni les images perdues sur le téléviseur.

Le lecteur VLC vérifie le démarrage toutes les 100 ms puis reprend son intervalle de 500 ms. Sur Android 11 et plus, en plein écran sur `SurfaceView`, il indique à Android la cadence de la piste et la vitesse de lecture via [Surface.setFrameRate](https://developer.android.com/media/optimize/performance/frame-rate). Le téléviseur choisit la fréquence compatible. La pause libère la préférence. Les aperçus sur `TextureView`, même agrandis, conservent leur décodeur et le réglage de l’interface.

En direct, des images rendues évitent une reconnexion injustifiée quand l’horloge reste fixe. Après une coupure, le mode automatique garde le décodeur qui fonctionnait pour le premier essai avec plus de tampon. La limite reste de deux reprises.

Pour vérifier sur une box ARM, activer les diagnostics et lancer à froid un direct H.264 1080p50 puis une piste HEVC compatible. Relever les compteurs dès le démarrage puis après 60 secondes, une pause, une reprise et un changement de chaîne. Les pertes vidéo, les pertes audio et les ruptures du démultiplexeur viennent de VLC. Ces compteurs ne mesurent ni les sauts du compositeur Android ni le décalage entre les lèvres et le son.

## Guide et lecture VOD par plages

Dans le direct, **Info**, **Guide** ou **G** ouvre la grille TV d’origine sur neuf chaînes et deux heures. Les flèches passent d’une chaîne ou d’une émission à la suivante. Les touches de changement de chaîne parcourent une page. Les commandes du haut changent d’heure ou de jour. **OK** lance une chaîne ou le replay disponible.

Une seconde pression sur **Info** ou **Menu** ouvre le guide détaillé de la chaîne ciblée. Haut et bas parcourent les émissions, gauche et droite changent de journée, la touche verte revient à l’émission en cours. Les horaires s’affichent dans le fuseau de la box. **OK** lance le direct ou un replay disponible. Le direct reprend la chaîne réelle pour conserver le zapping. Les programmes à venir restent identifiables.

Le guide est indépendant du chargement du catalogue. Dès la lecture du direct, la chaîne demande son programme et le suivant sans attendre l’ouverture d’une grille. Le lien XMLTV choisi dans Sources passe en premier. À défaut, un compte Xtream essaie le guide complet puis le guide court et XMLTV. Une réponse HTTP 429 impose une pause. Les programmes changent selon l’heure locale de la box, la date de replay Xtream respecte le fuseau du fournisseur. Une seule lecture du guide est lancée à la fois dans la grille.

**Lecture et image** et **Son et décalage** règlent la reprise, la lecture immédiate, le pas des sauts, le différé sur flux compatibles et la sortie audio. Le recalage vérifie la position déclarée par le décodeur après l’ouverture et les sauts, y compris au retour à zéro. Un saut non demandé ne doit pas écraser le dernier point de reprise.

**Réglages → Réseau → Relais VOD par plages** active la lecture interne des fichiers MP4, M4V, MKV, AVI, MOV, WebM, MPEG et MPG sur VLC pour ARM. Ce réglage est désactivé par défaut. Il nécessite des réponses HTTP par plages avec taille connue, ou un fichier complet de 1 Mio au maximum. Le lecteur reçoit un descripteur Android. Les lectures, les sauts et la fermeture passent par des rappels Rust sur un fil dédié. Aucun serveur local ni port d’écoute n’est créé.

Une seule fenêtre de 1 Mio est gardée par lecture, avec validation des plages, de la taille et de la version quand le fournisseur la donne. Chaque redirection passe par le contrôle de destination. L’arrêt invalide la session. Si le serveur ou Android refuse ce mode, l’utilisateur peut le désactiver dans Réseau. Les entrées HLS, le direct et les formats sans extension reconnue continuent d’utiliser leur chemin direct.

En cas d’échec à l’ouverture du relais ou de refus d’une adresse, le lecteur essaie l’adresse suivante fournie pour cette version du film. Chaque adresse passe à nouveau les contrôles réseau. Le transport et le décodage partagent une limite de deux reprises.

## Données et continuité

Le catalogue et sa source sont chiffrés par blocs AES-GCM dans le stockage privé. Chaque sauvegarde utilise une nouvelle clé protégée par AndroidKeyStore. Seul un chargement encore attendu peut publier sa copie. Une réouverture de l’activité restaure le cache une fois, sans téléchargement automatique. Retour détache le résultat tardif. Si l’activité s’interrompt avant la fin de la reprise, le lancement suivant s’arrête à l’accueil. Relancer explicitement la liste depuis **Réglages → Sources** réactive la reprise automatique après un affichage réussi. Un échec garde la liste déjà ouverte. Les liens HTTP explicites restent possibles pour les anciens fournisseurs et circulent en clair.

La version 0.2.4 lit les catalogues chiffrés des versions 0.2.2 et 0.2.3. Saisir à nouveau le même serveur et le même compte Xtream permet de renouveler son accès en conservant le guide, les favoris et les reprises, même avec huit emplacements occupés. Une source temporaire reste en mémoire et ne crée aucun fichier de catalogue. Les nouvelles écritures utilisent un flux JSON par ligne dans le contenu chiffré, avec son nombre d’entrées et des écritures groupées avant compression. L’ancienne application ne sait pas lire ce nouveau corps. Une actualisation depuis la source reste possible avec le même en-tête si un retour à l’ancienne version est nécessaire. Le test `DOCK_ANDROID_SCALE=1 cargo test --release --locked --offline --lib -j3 profile_import_and_reopen -- --nocapture` mesure les étapes sur une liste locale synthétique de 165 000 chaînes.

Les profils ont leurs propres favoris, titres masqués, listes, réglages et progressions. Les données locales des profils sont dans un fichier privé remplacé atomiquement. Le code parental est vérifié par PBKDF2 avec sel et temporisation. Les profils enfants utilisent une liste d’autorisations. Le format personnel v1 exporte les profils et les références de la source active via le presse-papiers sur confirmation. Les identifiants de connexion et le code parental en sont exclus. L’import ajoute des profils, lie seulement l’ancien alias choisi et ignore les correspondances M3U ambiguës. La limite d’export du presse-papiers est de 400 000 octets. Les dossiers automatiques importés peuvent filtrer plusieurs langues, le genre, une personne, l’année et la durée. L’app utilise les informations disponibles sur l’appareil, dont les fiches déjà consultées et les durées mesurées en lecture. Une donnée requise mais inconnue peut exclure un titre.

Le lecteur vérifie l’évolution du temps, des images rendues et perdues et des blocs audio signalés par VLC. Une image figée pendant une progression audio peut déclencher un repositionnement, puis une réouverture bornée. Une horloge incohérente après un saut ne remplace pas immédiatement la reprise sauvegardée. La sortie numérique dépend des capacités HDMI. Le filtre de netteté VLC utilise le décodage logiciel. Une source dont les images sont erronées avec des horodatages apparemment cohérents peut échapper à ces mesures.

## Contrôle local d’un remplacement

Le paquet d’essai est indépendant du canal historique. Le vérificateur Rust de l’hôte lit uniquement trois fichiers locaux. Le premier APK doit être un exemplaire de confiance déjà signé. Fournir une empreinte de provenance fiable au format sha256sum avec le nom exact du second fichier.

```sh
cargo run --locked --offline --bin verify_update -- ancien.apk nouveau.apk nouveau.apk.sha256
```

Le contrôle exige deux signatures valides et le même certificat, l’identifiant de test, les trois architectures, une version numérique et un numéro de compilation croissant. Il limite la taille à 160 Mio. Il ne lance aucune installation. La variable BUILD_TOOLS désigne les outils Android qui fournissent aapt et apksigner.

## Vérification et limites

Les tests Rust sur hôte couvrent la lecture unique du résultat, l’annulation, le cache chiffré, l’import d’un document, le clavier, les appuis courts et maintenus, les profils, les sauvegardes v1, les épisodes, le guide, la reprise, les raccourcis, la conservation de la sélection et la production des vues. Pour conserver les aperçus HTML des tests, fournir le répertoire existant DOCK_ANDROID_SCREENS. Les contrôles statiques du paquet examinent le manifeste, le DEX, l’intégrité ZIP, l’alignement et les points d’entrée de chaque bibliothèque Rust.

Aucune installation ni validation sur box ou émulateur pour cette version. Les interactions de la WebView avec le D-pad, le sélecteur Android, AndroidKeyStore, la lecture HDMI, les pistes, la qualité du décodage et la stabilité avec un abonnement réel restent à contrôler. Les écrans de saisie, certains menus, les transitions, les aperçus vidéo et les panneaux du lecteur diffèrent encore du client historique. Au repos le dock permanent conserve ses six rubriques. Son ouverture affiche aussi les raccourcis et les dossiers. Le dimensionnement du dock d’accueil est calculé pour un téléviseur 16:9. Les captures Chrome sur hôte restent à confronter à la WebView réelle. La validation des services de métadonnées, le pilotage tactile détaillé, les mises à jour intégrées et certaines règles de dossiers restent incomplets. Android vérifie le point d’entrée de la lecture. Hors relais volontaire, les redirections média, les segments HLS et les plages MP4 sont ensuite délégués au lecteur natif. La politique de contrôle par ressource du relais historique reste à reproduire. Le lecteur ne compare pas le contenu visuel à la bande son et ne garantit pas la correction d’un mauvais montage.

## Lisibilité sur Android TV 0.2.16 (19)

La colonne des réglages conserve l’ordre et la navigation de la télécommande, y compris Profils. Le cadre matérialise le focus et le chevron marque la rubrique ouverte. Le verre des deux panneaux garde un flou léger en qualité maximale. Le mode Fluide et le contraste élevé désactivent ce flou.

Le rendu local applique au texte directement posé sur la photo de l’accueil et du catalogue un masque reprenant la même image et son cadrage. Le filtre SVG convertit chaque pixel sous les lettres en luminance linéaire et choisit du blanc pur ou du noir pur au seuil 0,179. Une lettre traversée par une rupture de luminosité peut contenir les deux couleurs. Les bords conservent leur anticrénelage. Les lignes natives et le guide utilisent la couleur de leur fond. Les panneaux en verre, les transitions, les anciens moteurs WebView et le contraste élevé conservent un fond protecteur ou une ombre, sans lecture des pixels de la vidéo. Aucune capture de l’écran, aucun script et aucun accès réseau supplémentaire ne sont nécessaires.
