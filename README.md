# Vibe Player

Lecteur multimédia en Rust pour vos vidéos, bibliothèques et listes personnelles. Vibe Player utilise [Vibe Lib](https://github.com/M4D135/vibe-lib) ou VLC selon le support à lire. Aucun abonnement n’est fourni.

[Toutes les versions](https://github.com/M4D135/vibe-player/releases) · [Premiers pas](#ouvrir-ses-vidéos) · [Choix du moteur](#choisir-le-moteur-vidéo) · [Profils](#récupérer-ses-profils)

[Vibe Player Lite et bibliothèque Rust](https://flux.estrasse.fr/vibe-lib/)

## Télécharger Vibe Player

| Système | Version | Téléchargement | Prérequis |
| --- | --- | --- | --- |
| Windows x64 | 0.3.3 (29) | [ZIP Windows](https://github.com/M4D135/vibe-player/releases/latest/download/vibe-player-Windows-x64.zip) | [VLC 3 en 64 bits](https://www.videolan.org/vlc/download-windows.html) et le redistribuable Microsoft Visual C++ x64 |
| macOS sur puce Apple | 0.3.3 (29) | [ZIP macOS](https://github.com/M4D135/vibe-player/releases/latest/download/vibe-player-macOS-arm64.zip) | VLCKit inclus, signature locale sans notarisation |
| Linux x64 | 0.3.3 (29) | [Paquet Debian](https://github.com/M4D135/vibe-player/releases/latest/download/vibe-player-Linux-amd64.deb) · [ZIP Linux](https://github.com/M4D135/vibe-player/releases/latest/download/vibe-player-Linux-x64.zip) | Ubuntu 24.04, libVLC 3 et ses modules |
| Android TV | 0.3.2 (28) | [APK signé](https://github.com/M4D135/vibe-player/releases/download/tv-0.3.2-0.3.13/Vibe-Player-Android-TV-0.3.2.apk) · [Lien court](https://flux.estrasse.fr/tv) | Android 8 ou plus récent, ARM, ARM64 et x86-64 |
| Apple TV | 0.3.13 (66) | [IPA non signée](https://github.com/M4D135/vibe-player/releases/download/tv-0.3.2-0.3.13/Vibe-Player-tvOS-0.3.13-non-signe.ipa) | tvOS 17 ou plus récent, signature avec un profil compatible |

Vérifiez les [empreintes SHA-256 des paquets de bureau](https://github.com/M4D135/vibe-player/releases/latest/download/SHA256SUMS.txt) avant de les ouvrir. Les téléchargements GitHub sont indépendants du service de mise à jour signé. Les profils et les identifiants des applications Rust restent les mêmes.

Les [empreintes TV](https://github.com/M4D135/vibe-player/releases/download/tv-0.3.2-0.3.13/SHA256SUMS) couvrent les deux paquets. Le [site de téléchargement](https://flux.estrasse.fr/) conserve les mêmes liens courts.

## Ouvrir ses vidéos

- **Mac, Windows et Linux** — déposez une vidéo ou un dossier, ou ajoutez un dossier de films, séries ou vidéos personnelles depuis les sources. Les supports USB et les partages réseau montés fonctionnent comme un dossier local. Activez le parcours des sous-dossiers pour les inclure.
- **Apple TV et ordinateurs** — ajoutez le lien direct d’une vidéo ou un dossier WebDAV accessible sans authentification. Utilisez un serveur de confiance, de préférence en HTTPS. Le lecteur ne recherche pas de serveurs sur le réseau. Sur Apple TV, les vidéos USB doivent être partagées par un autre appareil.
- **Android TV** — choisissez une vidéo ou un dossier dans le sélecteur système. Les supports USB et les partages disponibles dépendent des fournisseurs installés sur la box.

Les listes M3U et les comptes Xtream restent accessibles dans les sources.

## Choisir le moteur vidéo

Sur ordinateur, Réglages › Vidéo propose trois choix. Le changement s’applique à la prochaine ouverture.

- **Automatique** — essaie Vibe Lib en premier sur tous les ordinateurs, y compris sous Linux x64. Une préférence VLC déjà enregistrée reste valable.
- **Vibe Lib** — utilise le [lecteur écrit en Rust](https://github.com/M4D135/vibe-lib) sur tous les systèmes.
- **VLC** — utilise libVLC seul, comme avant.

Vibe Lib lit le H.264 et le HEVC en 8 bits, en fichier local ou en direct MPEG-TS. VLC prend le relais du son AC-3, E-AC-3 et MP2, des images entrelacées ou en 10 bits, des sous-titres et des films lus en HTTP, quel que soit le choix.

Pour comparer Vibe Lib et VLC sur sa machine, lancer `dock-iptv --verify-engines film.mp4` en mode automatique ou `dock-iptv --verify-engines-cpu film.mp4` pour désactiver l’accélération vidéo des deux côtés. Chaque commande vérifie l’image et les pistes, puis mesure 175 images par passage dans l’ordre Vibe, VLC, VLC, Vibe. Une perte d’image invalide le résultat. Un écart négatif indique que Vibe Lib a utilisé moins de temps processeur.

La commande `dock-iptv --verify-engines-mixed film.mp4` mesure séparément le coût du repli logiciel de Vibe Lib face à VLC en mode automatique. Les réglages diffèrent. Ce diagnostic reste hors du score des duels. Pour un enregistrement de chaîne `.ts`, utiliser `--verify-engines` afin de mesurer le délai de la première image.

Pour vérifier les images, pistes et passages entre moteurs, lancer `dock-iptv --verify-engines` sans fichier. Sur un banc sans périphérique sonore, `dock-iptv --verify-engines-silent` utilise l’horloge système de Vibe Lib et les seules mires intégrées. Ce contrôle ne mesure ni les performances ni la sortie sonore. Le mode silencieux est exclu des comparaisons de films et de la lecture dans l’interface.

### Vibe Lib sur TV

Sur [Apple TV](tvos/README.md) et [Android TV](android/README.md), le mode automatique essaie Vibe Lib sur les films compatibles avant de passer au lecteur de secours. Vibe Lib conserve les images jusqu’à 3840 × 2160 en H.264 et HEVC 8 bits et envoie du PCM 5.1 ou 7.1 sur les pistes compatibles. Si la sortie audio refuse le multicanal à l’ouverture, Vibe Lib mixe la piste en stéréo. La cadence UHD et la restitution sur les enceintes dépendent du matériel. Les liens MP4, M4V et MKV doivent accepter la lecture par plages HTTP. Android TV accepte aussi les épisodes et les documents vidéo auxquels vous donnez accès.

Le direct, les sous-titres et les pistes audio multiples conservent les commandes du lecteur habituel. Sur Apple TV, la flèche bas permet aussi de passer au lecteur de secours pendant un film. Un choix de moteur enregistré reste prioritaire.

### Mesures par machine

Les [résultats de Vibe Lib dans Vibe Player](https://github.com/M4D135/vibe-lib#vibe-lib-dans-vibe-player) détaillent le temps CPU et les pertes d’images en H.264 et HEVC, en 1080p et en 4K. Les mesures de Linux x64 proviennent d’une machine virtuelle.

### Optimisations du lecteur de bureau

Sur Windows x64 et Linux x64, Vibe Player active la réserve de Vibe Lib. L’allocateur Rust du programme peut conserver jusqu’à 256 Mio de blocs réutilisables pendant la lecture. La dernière session libère la réserve. Sous Linux x64, les fichiers HEVC 3 840 × 2 160 utilisent jusqu’à trois fils et une file de onze images, sans modifier le direct.

La compilation habituelle (`cargo build --release --locked -p dock-iptv --bin dock-iptv`) est autonome vis-à-vis des profils de mesure. Pour une compilation expérimentale depuis macOS ou Linux avec un profil LLVM local adapté à la cible, voir [le guide de compilation](desktop/tools/README.md).

## Récupérer ses profils

Les sauvegardes sont volontaires. Sur Android, sélectionnez Google Drive dans le sélecteur système lorsque le fournisseur est disponible. La restauration passe par le même sélecteur. Sur Mac et Apple TV, la sauvegarde iCloud nécessite une signature autorisant le même conteneur de stockage clé-valeur sur les deux appareils. Les paquets de test actuels ne disposent pas de ce droit. La sauvegarde locale reste disponible.

## Référence du port

La branche `port/dock-iptv-parite` reprend le port initial `7c922f0` et les tests de comportement acceptés par Nanolize. La version historique reste accessible dans [l’historique Git](https://github.com/M4D135/vibe-player/tree/da5a58024f442baa9f5942780ad6d7d7ccfe3261). Les paquets Rust ont leurs propres identifiants. Les profils et comptes de la version historique restent séparés.

Les identifiants des applications Apple et Android en Rust restent distincts de ceux de la version historique. Sur ordinateur, Vibe Player prépare la bibliothèque vidéo pendant la consultation du catalogue local. Il attend votre choix pour ouvrir la vidéo et activer le son.

## Essayer sur ordinateur

Ouvrir « Découvrir Vibe Player » pour naviguer dans le catalogue local du banc de tests Swift. Il contient 24 chaînes, 12 films et une série. Horizon 1 et La dernière séance proposent une séance silencieuse de deux minutes sur le décor de cinéma du projet. Les trois pistes audio sont muettes et les trois sous-titres contiennent une description courte. Les autres lectures proposent une mire de mouvement. L’option `--demo` isole les profils pendant l’essai. L’option `--verify-playback` contrôle la sortie du décodeur et le déplacement vers la 64e seconde.

- Déposer une liste M3U sur la fenêtre ou ouvrir Réglages › Sources. Xtream accepte une URL de liste ou un serveur avec ses identifiants. Préférer HTTPS. Une actualisation manquée conserve le dernier catalogue valide.
- La mémorisation est facultative. Le trousseau macOS, Credential Manager sous Windows ou le service de secrets Linux via `/usr/bin/secret-tool` conservent la source et la clé du catalogue local. Le catalogue est compressé puis chiffré avec AES-GCM. Un coffre indisponible empêche la mémorisation.
- Le clic droit sur une vignette donne accès aux listes, aux favoris et à la fiche. Les informations, le guide et le rattrapage dépendent de la source. Sur Mac, le lecteur YouTube intégré ouvre la vidéo à la demande dans la fenêtre de la fiche.
- Le menu du profil se trouve dans Réglages. Réglages › Bibliothèque donne accès aux profils enfants, aux listes, à l’historique et à la sauvegarde v1. Créer le code parental avant l’import d’un enfant. Associer explicitement l’alias de source. L’import crée de nouveaux profils. Les références absentes ou ambiguës sont ignorées.
- Les profils et la progression sont enregistrés dans `Dock IPTV Rust/household.json` sous le dossier des données utilisateur. Ils ne sont pas chiffrés. Une erreur de lecture suspend les écritures. Les anciens profils du premier port Rust sont lus à la première ouverture.
- Tab et Maj+Tab parcourent les zones du catalogue. Les flèches déplacent la sélection, Entrée ouvre et Échap revient en arrière. Maintenir Échap ramène à l’accueil. Les icônes du dock peuvent être déplacées.
- Espace suspend le lecteur. F bascule le plein écran, M coupe le son, R recale une vidéo navigable. Les flèches gauche et droite déplacent la lecture de quinze secondes. En direct, haut et bas changent de chaîne, gauche ouvre la liste.

## Dock d’origine

L’accueil affiche les six destinations avec leurs noms et les raccourcis du profil. La loupe suit le pointeur sur les icônes et les dossiers. Dans les rubriques, **Réglages → Dock** permet de choisir le bord de l’écran, le grossissement et l’ordre des destinations. Les anciens paramètres de la barre ajoutée pendant le portage sont ignorés au chargement du profil.

En direct, l’aperçu apparaît dans la vignette après une seconde sur un profil neuf. Réglages → Vidéo permet de l’arrêter ou de choisir un autre délai. L’ouverture du même flux reprend la session VLC de la vignette. Le test `--verify-playback` vérifie le changement de position et le passage de la vignette au lecteur sur une mire locale.

Sur la fiche d’un film, cliquer sur le boîtier ou appuyer sur R le retourne. Le glisser horizontalement le fait pivoter et le glisser verticalement l’incline. Les titres antérieurs à 2000 utilisent un boîtier VHS quand une année est connue. Le verso reprend le titre et le résumé. Le bouton « Aperçu au verso » lit une bande-annonce directe sur le boîtier. La retourner suspend la vidéo. « Voir la bande-annonce » agrandit la même session, sans enregistrer le clip dans la progression du film. Pour les profils adultes, la recherche facultative transmet le titre nettoyé à l’iTunes Store et vérifie les résultats avec l’année disponible. Les étuis de collection restent à compléter.

## Dock IPTV 0.2.13

- **Fond du Dock**. Dans le Studio, choisissez **Verre** ou **Couleurs** pour voir le décor à travers la barre. **Sans fond** laisse les icônes flotter. Sur ordinateur, le rendu utilise le processeur graphique pour flouter le décor et réfracter les contours de la plaque. Un fond translucide prend le relais si le pilote ne gère pas cet effet. Sur Apple TV HD, le fond utilise le flou système. Sur Android TV, activez les effets et le profil Qualité ou Équilibré.
- **Accueil sur Mac**. Les textes de l’accueil utilisent la police système et les graisses de l’original. Les noms de source longs sont tronqués avant l’horloge.
- **Guide et lecture**. Sur Apple TV, le bandeau du direct affiche le programme en cours et le suivant. Le recalage consulte la position du décodeur. Sur Android TV, la recherche de chaînes pour le guide se fait en arrière-plan. Sur le Web, après une interruption HLS, la réserve de lecture est adaptée à la chaîne concernée.
- **Distribution**. Le bureau et le client Web reconnaissent le canal Rust. L’installation des nouvelles versions reste manuelle.

## Dock IPTV 0.2.12

- Dans **Films** et **Séries**, ouvrir le menu d’affichage pour regrouper les titres par catégorie, première lettre, année de sortie, genre, note ou mois d’ajout. Le tri des titres reste indépendant. Le mode compact et l’ordre des catégories sont aussi accessibles dans **Réglages → Graphismes**. Les données inconnues sont regroupées en fin de liste. Actualiser une ancienne liste pour récupérer les genres fournis par M3U ou Xtream.
- Le lecteur de bureau retient la langue du son et les préférences de sous-titres du profil, y compris les sous-titres désactivés. Il recherche la bonne piste au changement d’épisode même si son numéro a changé. **Réglages → Audio et sous-titres** permet d’oublier ces préférences. La commande locale `--verify-tracks` teste aussi la réouverture d’un programme.
- Dans le Studio, les chevrons font défiler les destinations. La sélection d’un autre écran change celui dont on règle le thème ou le fond. Le texte d’aide indique ce qui est déjà choisi.
- Sur Android TV, les déplacements rapides au sein du guide gardent la chaîne visée jusqu’à validation. Le lecteur Web accepte le numéro d’une chaîne et propose une autre copie après une interruption si elle existe. Sur Apple TV, le rappel de la langue est testé avec AVPlayer et VLC.

## Dock IPTV 0.2.11

- Dans Films et Séries sur ordinateur, ouvrir **Affichage** pour choisir Jaquettes, Grandes jaquettes, Cartes larges ou Liste. Les espacements Serré, Normal et Large et l’affichage des titres sont conservés. Les flèches suivent le sens du défilement. Les films et séries sans date détaillée reprennent l’année du catalogue quand elle est connue.
- Le visuel des boîtiers tient en entier sur la face DVD ou VHS. Une vidéo au verso conserve son propre cadrage. L’option de masquage des images s’applique aussi aux épisodes.
- Sur Apple TV, les quatre présentations du catalogue et les légendes sont réglables à la télécommande. Sur Android TV, l’aperçu en direct et son délai sont réglables séparément. Les fonds du Studio utilisent les images d’origine.
- Sur le Web, les raccourcis des favoris et des pistes, l’aide des fiches et les indications du différé ont été rétablis.

## Organiser la colonne du catalogue

Dans **Télévision**, **Films** ou **Séries**, ouvrez **Organiser**. L’étoile garde une catégorie en tête et les flèches la déplacent parmi les autres catégories du même groupe. **Terminé** ferme l’éditeur. **Rétablir l’ordre initial** retire les épingles et les déplacements de cette rubrique. Les films, les chaînes et les épisodes gardent leur propre ordre.

| Appareil | Catégories et filtres | Listes personnelles dans Favoris |
| --- | --- | --- |
| Mac, Windows et Linux | Cliquez sur les étoiles et les flèches. Les pays et les langues cochés s’appliquent immédiatement. | Ouvrez **•••** près du nom de la liste pour la déplacer ou l’épingler au Dock. Sur le Web, utilisez un profil adulte pour organiser la colonne. |
| Apple TV | Sélectionnez une ligne pour changer son étoile. Utilisez les flèches à droite du nom pour la déplacer. Validez les pays et les langues avec **Appliquer**. | Choisissez **Organiser** puis la liste pour l’épingler. Les flèches déplacent les listes dans leur dossier. Le Dock affiche les premières épingles et **Autres → Dossiers du dock** les regroupe toutes. |
| Android TV | Au bord gauche de la grille, appuyez sur Gauche. Dans **Organiser**, utilisez **OK** pour l’étoile, Gauche pour monter et Droite pour descendre. Confirmez les coches avec **Appliquer les filtres**. | Sélectionnez la liste pour la déplacer ou changer son épingle. |

Chaque appareil conserve ses préférences par profil, source et rubrique. Les modifications de classement ne réinitialisent pas les langues ni les pays.

## Android TV 0.2.17

Dans **Filtres**, ouvrir **Langues** ou **Pays**. Cocher ou décocher plusieurs choix avec **OK**, puis sélectionner **Appliquer les filtres**. Chaque profil retrouve ses choix par source et rubrique au redémarrage. **Retour** annule les changements en cours.

## Bureau 0.2.17

- Dans la colonne de gauche, ouvrir le sélecteur et cocher un ou plusieurs pays pour la télévision ou plusieurs langues pour les films et séries. La recherche accepte le nom ou le code. Chaque profil retrouve ses choix par source et rubrique au redémarrage. Le Guide TV reprend les pays de Télévision. **Tous les pays** et **Toutes les langues** effacent le filtre de la rubrique.
- À côté de **Catégories**, choisir **Organiser**. L’étoile épingle une catégorie en haut de la colonne. Les flèches changent son ordre dans son groupe. **Rétablir l’ordre initial** retire les épingles et les déplacements en conservant les filtres. Dans **Favoris**, le bouton **•••** déplace une liste personnelle ou l’épingle au Dock.

## Bureau 0.2.16

- Au lancement, Vibe Player affiche son icône puis indique l’ouverture du profil et de la liste de démarrage. Le bouton Annuler interrompt l’attente du catalogue. On peut alors ouvrir une autre source.
- Dans Films et Séries, la grille réserve au Dock permanent sa place et conserve au moins deux rangées sur les formats courants en affichage standard. Utiliser la molette, le pavé tactile ou les touches Page précédente et Page suivante. Le mode horizontal accepte aussi la molette verticale.
- La distribution a sa propre rangée sous la fiche du film. Parcourir les autres acteurs avec les flèches. Le bouton de bande-annonce reste sur la fiche des séries après le chargement des saisons. Les liens directs passent par le lecteur. Un profil adulte peut aussi rechercher le titre sur YouTube si la recherche de bandes-annonces est autorisée.
- **Réglages → Diagnostic → Versions** permet de désactiver la recherche automatique. Sur Windows x64, Vibe Player télécharge la mise à jour en arrière-plan, vérifie la signature et attend **Installer et redémarrer**. Le dossier du programme doit être accessible en écriture. Sur Mac et Linux, le lecteur signale une nouvelle version et propose la page de téléchargement. Les installations Rust antérieures à la 0.2.16 nécessitent encore un [téléchargement manuel](https://flux.estrasse.fr/rust/).

## Bureau 0.2.15

- Les [instructions de migration Windows](deploy/README.md) décrivent la sauvegarde et le passage de la version 0.9.x à Vibe Player. Installer VLC 3 en 64 bits. [Télécharger le ZIP Windows](https://flux.estrasse.fr/windows).
- Dans **Réglages → Sources**, la fiche de la liste active donne les compteurs du catalogue. On peut modifier la fréquence, actualiser la liste, la choisir au démarrage ou annuler une suppression. Le cache reste disponible quand une mise à jour automatique échoue. La saisie du serveur, de la liste et du nom d’utilisateur reste visible. Seul le mot de passe dispose d’un bouton de masquage.
- Pendant la lecture d’une série, utiliser le bouton de liste, E ou la flèche vers le haut pour choisir une saison et un épisode. Échap ferme le bandeau. Sur Windows et Linux, une bande-annonce YouTube demandée par un adulte s’ouvre dans le navigateur par défaut.
- Le verre et le contraste des lettres sont calculés sur la carte graphique. Pour vérifier le contraste sur seize gris et trois rendus typographiques, lancer `dock-iptv --preview contraste.png 0 contrast`. La variante `dock-iptv --preview couleurs.png 0 spectrum` ajoute 288 fonds colorés. Chaque lettre choisit du noir ou du blanc à partir de cinq échantillons. Ce test utilise la sortie réelle du moteur et exige un rapport minimal de 4,5 sur la partie pleine des lettres. La comparaison aux captures Swift se fait séparément, sans masquer les pixels différents.

## Bureau 0.2.10

- **Réglages → Dock** propose les trois effets de sélection de la version d’origine. Contour entoure l’icône, Halo reprend sa couleur et Soulevé décale l’icône vers l’intérieur de l’écran. Ces effets suivent le clavier et la télécommande. Le pointeur conserve sa loupe indépendante.
- Dans **Télévision → Guide TV**, cliquer sur une émission ou appuyer sur Entrée affiche sa fiche. Les flèches permettent de choisir le direct, le replay quand il est disponible ou le retour à la grille. Espace ouvre le direct. Ces commandes fonctionnent aussi dans le guide du lecteur.
- La loupe, ⌘F sur Mac ou Ctrl+F sur PC recherchent plusieurs mots dans les chaînes, titres, descriptions et catégories du guide chargé. La recherche parcourt jusqu’à 80 chaînes autour de la sélection et 128 programmes par chaîne. Au-delà de 100 résultats, préciser la requête. Maj+clic sur la loupe filtre la grille directement.
- Après une interruption persistante, utiliser les flèches et Entrée pour réessayer ou choisir une autre version du même film. Le marque-page de cette version est prioritaire. Avant de transférer une position, le lecteur compare les durées des montages. Sur Mac, un adulte peut aussi demander l’ouverture du flux HTTP(S) dans VLC installé séparément. Si plusieurs adresses sont disponibles, le menu indique leur numéro et leur format. Cette action transmet uniquement l’adresse choisie à VLC. Le bouton de retour au direct depuis un replay retrouve la chaîne d’origine.
- Le Studio s’ouvre sur l’onglet demandé. En parcourant les fonds, l’image change après 220 ms sur une vignette. Le diaporama permet de déplacer une image en conservant l’ordre des autres. L’aperçu en plein écran reprend la disposition du Studio et son aide temporaire. Les changements de thème restent propres au profil.

## Bureau 0.2.9

- Dans **Télévision → Guide TV**, TF1 et France 4 peuvent emprunter les horaires d’une autre diffusion française de la même chaîne lorsque les deux grilles Xtream de la diffusion choisie sont vides. Le lecteur garde le flux, le numéro et les droits de rattrapage de la sélection. La recherche respecte les chaînes masquées et les restrictions du profil. Elle exclut les chaînes décalées, les autres comptes et les identifiants contradictoires. Si le même identifiant est utilisé pour les deux chaînes, il ne permet pas de les distinguer. Les horaires XMLTV explicites restent prioritaires.
- Le guide propose les journées passées couvertes par les programmes et la durée d’archive de la chaîne. Le bouton Aujourd’hui revient à l’émission en cours. Les programmes courts affichent leur titre et leurs horaires au survol. Pour lancer un replay, l’application vérifie à nouveau sa disponibilité sur la chaîne sélectionnée.
- Le Studio reprend les icônes et les sélections propres aux thèmes graphiques et rétro. La langue du profil est appliquée aux descriptions, aux consignes et aux miniatures. La recherche publique des fiches de séries utilise aussi l’année indiquée dans le catalogue pour distinguer des titres homonymes.
- Sur le Mac, `--verify-original-epg guide.png --variants` consulte les variantes reconnues de TF1 et France 4 séparément, sans compléter les réponses vides. La limite est de 24 flux distincts par chaîne. Les étiquettes décrivent le titre et la catégorie du catalogue, sans mesurer la définition de la vidéo. Les numéros de guide ne valent que pour ce test et le zéro indique un champ absent. `--verify-original-epg guide.png` vérifie les sept chaînes avec le repli activé. Les deux commandes peuvent demander l’autorisation du Trousseau et ne démarrent aucune vidéo.
- La commande facultative `--verify-public-metadata` demande les fiches publiques de deux séries homonymes à partir de titres de test, sans recourir à un compte IPTV ou à une clé TMDB.

## Bureau 0.2.8

- Sur le Mac, un adulte peut choisir **Ouvrir le compte de l’ancienne app Mac pour cette session** depuis la première connexion ou dans **Réglages → Sources**. Cette commande nécessite une seule source Xtream dans le Trousseau de l’application d’origine. macOS peut demander une autorisation. Les identifiants restent en mémoire pour la session. Le catalogue et le mot de passe ne sont pas copiés dans les sources mémorisées du port.
- Dans **Télévision → Guide TV**, sélectionner une catégorie et naviguer avec les flèches. Droite entre dans la grille, gauche revient à la chaîne depuis la première émission. Haut et bas gardent le créneau. Entrée ouvre le direct ou l’enregistrement disponible. Les changements d’heure tiennent compte du fuseau fourni même pour une chaîne sans replay. Une réponse complète vide déclenche une demande de guide court sur 24 émissions, sauf si le fournisseur demande de patienter.
- Depuis la sauvegarde du profil adulte, **Prévisualiser un historique PC** indique combien de lectures et de choix de pistes peuvent être ajoutés. Les correspondances exigent la source et le titre identifiés. Le lecteur privilégie les choix locaux, puis les indications importées pour l’épisode, puis la série. La sélection dépend des pistes disponibles.
- Le diagnostic Mac `--verify-original-epg` consulte les programmes de sept chaînes françaises au maximum avec le compte enregistré. Aucune vidéo n’est lancée. Il indique les horaires locaux et si une émission suit, sans afficher les adresses. Un chemin PNG facultatif en second argument enregistre une capture avec les titres des émissions. Les tests de démonstration `--preview` utilisent un jeu de données séparé.

## Bureau 0.2.6

- Les icônes du bureau sont dessinées à partir des ressources du client Web lorsque les symboles système manquent. La disposition du Studio reprend les intervalles des cellules du dock d’origine.
- Sur une fiche de film, la touche vidéo permet de chercher une bande-annonce ou de lancer celle du fournisseur. Les extraits directs peuvent se lire au dos du boîtier. Leur agrandissement réutilise le lecteur en cours. Les contrôles de recherche sont également accessibles dans Ma bibliothèque et les options de saison.
- Sur un profil adulte, « Compléter la fiche » recherche les renseignements absents. Seuls les noms publics, les identifiants du titre et sa date sont utilisés pour les recherches. Les sources possibles incluent Wikidata, Wikipédia, TVmaze, KinoCheck, iTunes Store et Internet Archive. Une clé facultative de The Movie Database se configure dans Réglages → Apparence → Fiches et jaquettes. Le coffre système la conserve hors des sauvegardes. Une réponse arrivée après fermeture de la fiche est ignorée.
- Si le catalogue Xtream est vide après une ou plusieurs erreurs, les diagnostics conservent les différents statuts HTTP. Le client natif ne transmet pas automatiquement les paramètres de connexion à un autre hôte.

## Bureau 0.2.5

- Dans **Réglages → Apparence**, choisir la couleur de sélection et les écrans concernés. « Essayer en plein écran » ouvre le Studio. Survoler une carte donne un aperçu, cliquer ou appuyer sur Entrée enregistre le choix. Les flèches changent d’onglet immédiatement. À la souris, cliquer sur l’onglet.
- Dans **Fonds**, sélectionner plusieurs illustrations pour faire apparaître la rangée « Ordre du diaporama ». Entrée prend une image, les flèches la déplacent et Entrée la pose. La rangée « Diaporama » règle la durée, le mélange et la transition. Le mouvement réduit arrête le défilement.
- Les cinq thèmes illustrés utilisent les plaques du dock d’origine, y compris à gauche et à droite. Les fonds utilisent la résolution physique de la fenêtre au chargement, dans la limite de 3 840 pixels. Le cache des textures de visuels est limité à 128 Mio.
- Dans **Réglages → Apparence → Télécommande à l’écran**, activer la télécommande et choisir entre « Noire tactile » et « Aluminium ».

## Bureau 0.2.4

- **Accueil par profil**. Dans les préférences de lecture, déplier Écran d’accueil. Cocher les rubriques souhaitées et les déplacer avec les flèches. La sélection du jour parcourt les films et séries de la source, privilégie les jaquettes et évite les doublons. Une durée disponible supérieure à zéro retient les films de durée connue et les reprises qui tiennent dans ce temps. La durée repose sur les lectures enregistrées ou la démo.
- **Listes intelligentes**. Dans Bibliothèque, donner un nom et un terme à la liste pour la créer. Déplier Filtres et ordre pour régler type, source, langue ou région, statut, durée et années. Les critères de genre et de personne utilisent le groupe et le texte du catalogue. La désactivation conserve la règle.
- **Transfert entre catalogues**. Dans Bibliothèque → Sauvegarde et transfert, indiquer un nouveau fichier JSON. Les catalogues supplémentaires doivent être enregistrés dans le coffre et lisibles hors ligne. À l’import, associer chaque référence à une seule source locale ou choisir Ignorer. Les références manquantes sont écartées. La sauvegarde en clair contient des données de visionnage, sans identifiants de connexion ni code parental.
- **Boîtiers 3D**. Le format reprend l’année de sortie, avec la VHS avant 2000 et le DVD pour les autres films. Glisser sur le boîtier pour le tourner, cliquer ou appuyer sur R pour le retourner.

## Lecteur de bureau 0.2.2

- **Regarder en différé.** Dans Réglages → Réseau → Différé du direct, choisir « 15 minutes », « Réserve étendue » ou « Désactivé ». Le réglage prend effet au prochain flux. Sur une chaîne HTTP ou HTTPS dont le chemin finit par `.ts`, le lecteur garde en mémoire au plus 15 minutes et 188 Mio de paquets, ou 376 Mio en mode étendu. La durée accessible dépend du débit et des images clés reçues. Le changement de chaîne libère la réserve. Le lecteur habituel reste disponible pour les formats sans réserve.
- **Reculer, avancer, revenir.** J ou Maj+Gauche retire quinze secondes, L ou Droite ajoute quinze secondes, Fin rejoint la dernière image clé disponible. Le lecteur rejoint le point de décodage précédent. En cas de retour du réseau, il faut retrouver exactement les seize derniers paquets dont au moins quatre transportent des données hors signalisation et bourrage pour raccorder le flux. À défaut le lecteur rouvre la chaîne. Le changement de chaîne et une réouverture complète effacent le différé.
- **Changer de chaîne.** Gauche ou le bord gauche ouvre la liste. Filtrer par titre puis utiliser Haut et Bas pour choisir une ligne. Entrée valide le choix. Hors de la saisie, Gauche et Droite changent de catégorie. Échap ferme le panneau.
- **Regarder dans une petite fenêtre.** P réduit la fenêtre du lecteur et la garde au premier plan. P restaure sa taille et son état plein écran. Cette commande dépend du gestionnaire de fenêtres.
- **Pistes et image.** Le panneau des langues présente le son et les sous-titres côte à côte. Dans les options du film, la netteté douce et le contraste sont indépendants. La netteté est désactivée par défaut. Elle agit sur la luminance à une définition inférieure à 720 lignes et une largeur maximale de 1 280 pixels. Elle se suspend si le traitement dépasse six millisecondes par image, après des pertes répétées, un recalage ou une reconnexion.
- **Essais locaux.** Avec VLC 3, `--verify-tracks` teste le changement des pistes et la désactivation des sous-titres. `--verify-timeshift` vérifie le décodage de cinq positions dans la réserve. Les trois extraits MPEG-TS silencieux proviennent des données de test de la version Web historique. Ces commandes ne demandent ni compte ni abonnement.

## Nouveautés du bureau 0.2.1

- **Séries**. Les flèches verticales passent des saisons aux épisodes. Les flèches horizontales déplacent la sélection. S cherche dans toutes les saisons, V change le statut vu, F modifie les favoris et Entrée lance l’épisode. Les options permettent de suivre la série, masquer les révélations, enchaîner les épisodes et placer une saison ou un épisode dans le dock.
- **Raccourcis**. O ouvre les listes du titre sélectionné ou les options du lecteur. « Autres » contient les raccourcis en excès. Dans Réglages → Bibliothèque, un dossier peut être renommé, associé à un pictogramme ou rangé dans un autre dossier jusqu’à quatre niveaux. Les 26 symboles sont fournis par macOS. Les autres systèmes utilisent les initiales correspondantes.
- **Studio**. Ouvrir Réglages → Apparence → Essayer en plein écran. Le pointeur ou les flèches permettent d’essayer un fond ou un thème. Espace ouvre l’aperçu plein écran, Entrée ou un clic garde le choix pour l’écran indiqué. L’option de mouvement réduit arrête leur défilement.
- **Fond du catalogue**. Réglages → Graphismes → Assombrissement. Les quatre niveaux d’origine tiennent compte de la luminosité du haut et de la gauche du fond. Les jaquettes verticales sont réduites à leurs couleurs. Le traitement se fait sur une copie de l’image, sans seconde requête.
- **Versions**. Réglages → Diagnostic compare la version et le numéro de compilation installés avec le dernier manifeste Rust du site. Le lien de téléchargement apparaît si une version plus récente est disponible.
- **Télécommande à l’écran**. Activer le panneau flottant dans Apparence. Ses boutons utilisent le même parcours que le clavier physique. Le panneau se déplace avec son en-tête.
- **Lecture**. Après un incident, le lecteur peut réessayer les autres adresses déclarées pour le même identifiant de film. Les autres encodages d’un titre daté sont présentés au choix. Le rapprochement heuristique ne constitue pas une confirmation de l’identité d’un film.
- **Historique**. Une chaîne rejoint l’historique après affichage d’une image et enregistrement de la session. La rubrique de reprise regroupe les épisodes par série et garde une position distincte pour chaque épisode.

## Compiler et contrôler

Utiliser la version stable de Rust, Cargo et un dossier commun pour les compilations. Les tests ne demandent aucun abonnement.

```sh
export CARGO_TARGET_DIR="$PWD/build/cargo"
cargo test --locked --release --workspace
cargo test --locked --release -p dock-core --no-default-features
cargo clippy --locked --release --workspace --all-targets -- -D warnings
cargo build --locked --release -p dock-iptv
```

Le workspace comprend le moteur, le SDK, le moniteur de lecture et le client de bureau. Les 18 fichiers de contrôle Nanolize sont sous `tests/nanolize_contracts`. Les empreintes de 28 sorties de scénarios proviennent de la référence Rust `c4f134a`. Le pilote `tests/contract.rs` les compare sans imprimer d’URL. Les clients pour téléviseurs et navigateur possèdent leurs propres manifestes et instructions.

- [Android TV](android/README.md)
- [Apple TV](tvos/README.md)

Sur macOS Apple Silicon, fournir VLCKit 3 via `VLCKIT_FRAMEWORK` ou l’application FluxIPTV déjà installée. Le ZIP contient le framework, sa licence LGPL et les notices de Vibe Lib. Sa signature ad hoc est destinée aux essais locaux. Il n’est pas notarié.

```sh
rustc --edition 2021 desktop/package.rs -o build/package-mac
build/package-mac build/Dock-IPTV-Rust.zip
```

Windows x64 cherche libVLC 3 dans le répertoire de l’application ou dans Program Files/VideoLAN/VLC. Linux x64 cherche libvlc.so.5 sur le système ou dans ../lib. Pour une installation minimale, le DEB installe aussi les bibliothèques du clavier X11, dont libxkbcommon-x11-0. Avec l’archive portable, prévoir ces bibliothèques et les pilotes OpenGL. Installer les modules VLC correspondants. Les exécutables compilés sur un autre système nécessitent des essais sur le système cible. Le DEB amd64 utilise le dossier séparé `/opt/dock-iptv-rust` et déclare les dépendances vidéo et de coffre. Les ZIP ne contiennent pas le décodeur.

Pour assembler les ZIP et le DEB sur Mac, placer les exécutables x64 liés sous les noms `Dock-IPTV-Windows-x64.exe` et `Dock-IPTV-Linux-x64` dans le même dossier de sortie. Utiliser les outils système tar et zip.

```sh
rustc --edition 2021 desktop/distribute.rs -o build/dist
build/dist chemin-du-dossier-de-sortie
```

## Comparer les interfaces

Les captures Mac sont rendues par l’application Rust sur les données du banc de test historique. Les identifiants des écrans vont de 0 à 6 dans l’ordre du dock. Ajouter `detail`, `collector`, `vhs`, `back`, `live` ou `play` pour ouvrir la fiche, le dos du boîtier, l’aperçu direct ou la mire. `home-films` place la loupe du dock sur la deuxième icône. Les scénarios de démonstration complémentaires utilisent `0 dock`, `0 home-resume`, `0 fan`, `0 remote`, `3 detail`, `6 studio`, `6 fonds` et `2 trailer`. Ce dernier projette la mire locale au verso du boîtier. La commande de comparaison exige les mêmes dimensions et conserve tous les pixels, y compris les horloges. Elle calcule l’écart moyen absolu et quadratique RVB.

```sh
build/cargo/release/dock-iptv --preview build/accueil.png 0
build/cargo/release/dock-iptv --preview build/film.png 2 detail
build/cargo/release/dock-iptv --preview build/dock.png 0 home-films
build/cargo/release/dock-iptv --preview build/survol.png 0 home-films
build/cargo/release/dock-iptv --preview build/series.png 0 home-series
build/cargo/release/dock-iptv --preview build/catalogue.png 2 pages
build/cargo/release/dock-iptv --preview build/pistes.png 2 languages
build/cargo/release/dock-iptv --preview build/chaines.png 1 zap
build/cargo/release/dock-iptv --preview build/differe.png 1 delayed
build/cargo/release/dock-iptv --preview build/guide-fiche.png 7 guide-detail
build/cargo/release/dock-iptv --preview build/guide-recherche.png 7 guide-search
build/cargo/release/dock-iptv --preview build/studio-plein-ecran.png 6 studio-full
build/cargo/release/dock-iptv --preview build/fonds-plein-ecran.png 6 fonds-full
cargo run --release --locked -p dock-iptv --example compare -- original.png build/accueil.png
```

Le rendu change selon les polices système, la définition, les couleurs, la mise à l’échelle et le survol. Seul macOS emploie les symboles système AppKit. Les éléments de démonstration de `desktop/assets/demo` proviennent des fonctions de dessin de `Tests/Native/CatalogUISmoke.swift` dans le dépôt d’origine. Ce sont des logos et affiches individuels. Chaque écran est dessiné par le programme.

## Limites du candidat

La migration reste partielle. Les écarts incluent les jaquettes et boîtiers 3D, des animations, la navigation et la saisie sur téléviseur, la localisation, le mode souris, des sources de métadonnées et de bandes-annonces, certains paramètres des moteurs de lecture, la compatibilité des sauvegardes avancées et les mises à jour intégrées. Les parcours de publication et tous les anciens tests n’ont pas été portés. Une mire silencieuse ne permet pas de mesurer la synchro image-son du film de l’utilisateur.

Le code applicatif du candidat est en Rust. Les frameworks et décodeurs externes, les ressources, les gabarits HTML et CSS, le démarrage et les liaisons WebAssembly, les dépendances vidéo du navigateur et les ponts Android ont leurs propres formats ou langages. La présence de dépendances non Rust est nécessaire à ces paquets.
