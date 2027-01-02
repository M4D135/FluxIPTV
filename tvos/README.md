# Vibe Player pour Apple TV

Version 0.3.13, build 66, pour tvOS 17 ou supérieur.

Le code applicatif et l’outil d’assemblage sont en Rust. UIKit, SceneKit, AVKit, AVFoundation, Security et le décodeur tiers VLCKit sont appelés avec leur ABI native arm64. La version d’essai utilise son propre identifiant `com.m4d135.FluxIPTV.RustTV`. Elle ne lit pas le trousseau de la version historique.

## Accélération de Vibe Lib en cours de validation

La branche de travail utilise [Vibe Lib 03710e2](https://github.com/M4D135/vibe-lib/commit/03710e234c9a88d3078eb113df77c3b5a3c43090) pour les films compatibles. VideoToolbox doit accepter le codec, le profil et les dimensions. Core Image reçoit directement la surface décodée si elle peut en conserver la référence. Cela évite de produire puis de recopier 33 177 600 octets RGBA par image UHD dans l’application. Si la surface est refusée, le lecteur convertit la même image en RGBA. Si le décodeur matériel refuse le flux, Vibe Lib utilise son décodeur logiciel.

Les essais sur appareils ont confirmé la remise des surfaces 3 840 × 2 160 en H.264 sur Apple TV HD et Apple TV 4K, et en HEVC sur Apple TV 4K. Sur l’Apple TV HD A8 de Chambre, le HEVC 4K passe par le logiciel. La [sélection des vecteurs de mouvement](https://github.com/M4D135/vibe-lib/commit/03710e234c9a88d3078eb113df77c3b5a3c43090) donne 7,28 images/s sans profil sur deux passages. En compilation expérimentale guidée par profil, les quatre passages donnent 7,44 images/s et une moyenne de 207,1 Mio au pic. Ce profil est réservé au banc. Les 200 images de chaque passage incluent la sortie RGBA. Le débit reste inférieur aux 25 images/s requises. Ces mesures hors écran ne valident ni la présentation au premier plan ni la sortie HDMI.

## Changements de la 0.3.13

Pour les films compatibles, Vibe Lib conserve les pixels de la vidéo jusqu’à 3840 × 2160 en H.264 ou HEVC progressif 8 bits. La sortie PCM 48 kHz accepte le 5.1 et le 7.1 quand la piste indique la position des enceintes. Si la sortie large échoue au démarrage, le lecteur regroupe le son en stéréo. L’indication PCM décrit les canaux envoyés au système. La cadence et le nombre d’enceintes actives dépendent du matériel et de la liaison HDMI.

## Changements de la 0.3.12

L’accueil affiche le triangle orange et rose, accompagné d’une onde animée. Le réglage **Réduire les animations** immobilise les deux. Les icônes et les illustrations du menu Apple TV reprennent cette identité.

En mode automatique, Vibe Lib lit en priorité les films compatibles, y compris la démo et les MP4, M4V ou MKV servis par plages HTTP. Utilisez OK ou Lecture pour mettre en pause, les flèches gauche et droite pour sauter dix secondes, la flèche bas pour changer de lecteur et Menu pour quitter.

Le direct, les séries, les bandes-annonces, les éditions complexes, les autres formats et les pistes qui nécessitent les commandes avancées restent confiés au parcours AVPlayer ou VLCKit. Un choix explicite de lecteur a priorité.

Le simulateur isolé accepte `--test-vibe --test-vibe-avc` et `--test-vibe --test-vibe-hevc` pour contrôler les images, les blocs sonores à volume nul, la pause et la reprise après saut. Avec `--test-vibe --test-vibe-relay`, vérifier la continuité de la position lors du changement de lecteur. Ces extraits de test sont exclus de l’IPA.

## Changements de la 0.3.11

- **Depuis une jaquette**, maintenez Bas pendant 0,6 seconde pour rejoindre le Dock en bas, même au milieu d’une longue liste. Haut retrouve la jaquette sur laquelle le maintien a commencé. Si le Dock est placé sur un autre bord, maintenez la flèche vers ce bord et revenez avec la flèche opposée.
- **Dock masqué.** Depuis le champ de recherche, Haut fait apparaître le Dock. Depuis la dernière rangée de jaquettes ou la dernière ligne de la colonne, Bas l’affiche aussi. Haut retrouve le contrôle quitté. Bas depuis le Dock rejoint le champ de recherche. Le Dock se masque dès que vous le quittez et le réglage reste inchangé.
- **Colonne gauche.** Depuis la première jaquette d’une rangée, Gauche rejoint la catégorie active. Depuis le champ, appuyez deux fois sur Gauche. Haut et Bas parcourent les catégories. Droite retrouve le titre mémorisé ou rejoint le champ si la liste est vide.
- Une nouvelle pression sur une flèche peut enchaîner les déplacements sans pause imposée. Les répétitions automatiques d’un maintien vers le Dock s’arrêtent sur l’icône de la rubrique. En maintenant Gauche ou Droite, la sélection s’arrête à la dernière icône dans ce sens. Un nouvel appui passe à l’autre bout du Dock. Lecture/Pause et le bouton Changer de zone restent disponibles.

## Changements de la 0.3.10

- Les flèches permettent de parcourir les quatre zones sans Lecture/Pause. Avec le Dock en bas, Haut depuis le champ de recherche rejoint l’icône de la rubrique ouverte. Bas depuis le Dock rejoint le champ de recherche.
- Bas depuis la dernière rangée de jaquettes ou la dernière catégorie rejoint la rubrique ouverte, quelle que soit la position de la jaquette. Haut depuis le Dock retrouve le contrôle quitté, même après avoir parcouru d’autres icônes.
- Après une pause de 0,4 seconde, une flèche au-delà de la première ou de la dernière icône rejoint l’autre extrémité du Dock. Cette pause vaut aussi pour les passages directs entre le champ de recherche et le Dock. Elle évite de changer de zone en maintenant la flèche.
- Dans le catalogue, seuls les deux éléments qui changent de sélection sont remis en forme. En revenant sur le même titre, son résumé et ses informations enrichies sont conservés.

## Changements de la 0.3.9

- Depuis la première jaquette d’une rangée, la flèche Gauche rejoint la catégorie ou la liste active. Sans filtre, elle rejoint « Tous les films », « Toutes les séries » ou « Toutes les chaînes ». Droite ramène au titre quitté, même après avoir parcouru d’autres catégories sans les valider.
- Au-dessus de la première rangée, Haut rejoint « Sens du défilement ». Bas revient au même titre. En fin de grille, Bas rejoint le Dock placé en bas. Lecture/Pause reste disponible comme raccourci.
- Quand la grille défile, seules les jaquettes qui entrent à l’écran sont recréées. Une action en attente est abandonnée si la sélection ou l’écran a changé entre-temps.

## Changements de la 0.3.8

- Sur un direct HEVC 50 i/s avec remises à zéro d’horloge confirmées, le lecteur peut accumuler davantage de vidéo avant le démarrage. Avec un cache de 3 s, il vise 15 s de réserve, dans la limite de 12 s d’attente et de la place disponible. Le délai de sécurité de la préparation passe de 8 à 20 s uniquement dans ce cas. Cela peut augmenter le délai du direct. Une coupure qui épuise la réserve reste visible.
- Si le premier échantillon audio est incomplet, le lecteur vérifie jusqu’au double de données déjà reçues pour reconnaître le HE-AAC. Il conserve les contrôles de validité sur les paquets et leur cadence.
- Après une coupure de 100 à 300 ms, le lecteur peut recaler l’affichage HEVC à 50 Hz quand l’image précédente est en retard d’au moins 80 ms et que la suivante est encore affichable. Les compteurs de pertes restent actifs dès le démarrage.

## Changements de la 0.3.7

- Certains directs HEVC 50 i/s démarrent un nouveau segment au milieu du dernier paquet MPEG-TS. Le lecteur vérifie le marqueur de début, les deux tables du programme et les horodatages de la première image avant de reprendre sur ce segment. Si ces vérifications réussissent, seul le fragment incomplet est écarté de la copie destinée à VLC. La réserve de direct reste intacte.
- En mode diagnostic, `realigned` compte ces raccords par ouverture. Il ne mesure ni les pertes d’images ni les interruptions de réception. Le lecteur ne peut pas restituer les données manquantes.

## Changements de la 0.3.6

- À l’ouverture d’un direct HEVC segmenté sur Apple TV 4K, si la première arrivée de données était trop courte, le lecteur vérifie à nouveau les horodatages avant la première image. Il utilise uniquement le début déjà en mémoire ou sur le disque temporaire. Cette vérification ne retarde pas le démarrage pour attendre des données supplémentaires.
- La correction ne s’active que si le lecteur reconnaît les tables, les marqueurs de réinitialisation et la cadence du flux. Elle s’applique à la copie transmise à VLC. La réserve de retour en arrière reste intacte. Une interruption de réception peut toujours épuiser cette réserve.

## Changements de la 0.3.5

- Le mode **Cartes larges** utilise les panoramas des films et des séries quand la source les fournit. La jaquette et le résumé restent visibles en attendant une image adaptée. Les cartes et les listes affichent les renseignements disponibles dans l’ordre du Mac, avec l’année, la durée, la note et les deux premiers genres.
- Le bandeau, la fiche et les épisodes peuvent utiliser les décors du fournisseur. Sans image large, les couleurs de la jaquette forment un fond diffus. L’option de masquage des illustrations reste prioritaire.
- Les anciens catalogues restent lisibles. Une actualisation de la source récupère les nouveaux champs. Les images du catalogue partagent trois téléchargements simultanés et un cache limité à 64 images et 16 mégapixels. Les réponses tardives ne remplacent plus l’illustration du titre sélectionné entre-temps.
- Sur simulateur isolé, `--test-panoramas` présente des cartes avec des décors locaux et `--test-artwork-lifetime` vérifie les changements rapides, le format des images, les erreurs, le masquage et la libération des vues.
- Sur Apple TV, `--trace-live` relève le premier signal vidéo et les changements du compteur des pertes VLC. Ces relevés du lecteur ne mesurent pas la sortie HDMI.

## Changements de la 0.3.4

- Le catalogue 1080p avec volet et Dock en bas affiche **deux rangées de sept jaquettes** en mode compact. Les grandes jaquettes restent sur une rangée de quatre. Le bouton du bandeau permet de déplier le synopsis. Avec les noms sous les jaquettes, les titres peuvent occuper deux lignes.
- Si une source ne fournit aucune affiche, le lecteur utilise le titre, l’année disponible et les mêmes huit couleurs que sur ordinateur.
- Haut et Bas font défiler les catégories et les listes sans quitter le volet. Les flèches du mode pointeur restent accessibles. Le mode **Organiser** suit la ligne déplacée au-delà du bord.
- Dans le Dock, maintenez le centre du pavé, glissez et relâchez pour déposer. L’icône suit le geste entre les emplacements et les icônes voisines s’écartent. Avec **Réduire les animations**, un contour indique la sélection sans tremblement. Retour annule le déplacement. Vous pouvez aussi passer par **Réglages → Dock → Déplacer les icônes du Dock**.

### Comparaison locale avec le Mac

Sur simulateur isolé, `--test-gallery --swift-fixture` reprend les affiches de `CatalogUISmoke.swift`. Ajoutez `--many-films` pour retrouver les 58 093 films. Les scènes 105 à 108 montrent le glissement sur les quatre bords. Les contrôles `--test-column-scroll`, `--test-dock-order` et `--test-grille` vérifient les déplacements, les annulations et le rétablissement du focus. Ils ne sollicitent aucun abonnement.

## Changements de la 0.3.3

- **Catalogue.** Les flèches font défiler les titres sans bouton de page dans Films, Séries, TV, Favoris et Recherche. La double flèche du bandeau bascule entre défilement vertical et horizontal en conservant le titre sélectionné.
- **Jaquettes.** Dans **Réglages → Apparence**, choisissez **Jaquettes** ou **Grandes jaquettes**, puis **Compact** pour un écart horizontal de deux points. Les réglages existants restent en place.
- **Zones.** Avec le réglage par défaut, Lecture/Pause passe de la grille au Dock, au bandeau, au volet et revient sur le titre. La miniature en haut à droite indique la zone active et ouvre le Dock. Si le Dock est masqué, il apparaît temporairement.
- **Ordre du Dock.** Maintenez le centre de la télécommande sur une icône de rubrique jusqu’au tremblement. Glissez en maintenant le bouton, puis relâchez pour enregistrer. Vous pouvez aussi relâcher sans glisser, déplacer avec les flèches et valider avec OK. Retour annule. Le déplacement suit le bord du Dock. **Réglages → Dock → Ordre initial** rétablit l’ordre par défaut.

## Changements de la 0.3.2

- **Direct sur Apple TV 4K**. La préparation du flux MPEG-TS avec décodage matériel fonctionne aussi après le chargement du catalogue et pour les aperçus. Le lecteur analyse l’horloge et l’audio dans la réserve du direct avant de démarrer VLC. L’attente supplémentaire de remplissage HEVC se termine dès que la réserve atteint sa cible et dure au plus trois secondes.
- **Ruptures HEVC 50 images/s**. Sur un programme HEVC et AAC compatible, le lecteur peut raccorder un saut commun de 3,2 ou 6,4 secondes en vérifiant la cadence, l’horloge et les deux pistes. Le son ou l’image peuvent arriver en premier. La correction porte sur la copie fournie au décodeur. Elle conserve le décalage entre les pistes et laisse intacte la réserve du différé. Elle ne reconstitue aucune image absente de la source.
- **Sortie à 50 Hz**. Au démarrage, le lecteur vérifie pendant au plus 180 ms supplémentaires si les premiers paquets H.264 contiennent une image décodable indépendamment. Les images H.264 rapprochées au démarrage passent par une file de présentation pour éviter de les envoyer simultanément à tvOS. Si le signal HEVC s’interrompt, le lecteur peut mesurer à nouveau le rythme de l’écran avant la reprise.
- **Interruption du direct**. Quand le son et l’image cessent de progresser, un message signale l’attente dans le lecteur. Si la reconnexion est activée, après cinq secondes de blocage en lecture active, une chaîne HEVC qui avait démarré peut bénéficier d’un nouvel essai avec préparation avant les autres solutions de repli. La reconnexion remplace la réserve du différé. Si la réception reste instable, le lecteur suggère une autre version de la chaîne. Vous gardez le choix du flux.
- **Diagnostic**. Avec `--trace-live`, les compteurs d’entrée, de décodage et d’affichage distinguent les interruptions de réception, les pertes VLC et les sauts tvOS. Pour comparer le conteneur HLS de la même chaîne, `--probe-hls` s’utilise avec `--probe-live` sans modifier les préférences enregistrées. Les compteurs ne mesurent pas la synchronisation à la sortie HDMI.

## Changements de la 0.3.1

- **Accueil**. Depuis le Dock, Haut rejoint la vignette la plus proche, y compris avec deux favoris. Bas revient à la rubrique. La télévision présente jusqu’à douze chaînes en deux rangées. Le bouton Profils se trouve dans Bibliothèque. L’horloge indique seulement l’heure et la date.
- **Sources**. Ouvrez la source active en haut à gauche pour gérer les sources. Bibliothèque permet aussi d’ajouter un dossier WebDAV, un fichier par lien ou un abonnement. Le raccourci Dossiers du Dock et le bouton Démonstration ont été retirés. Les listes et dossiers des favoris sont conservés.
- **Catalogue**. La miniature indique la zone active. Avec le réglage de télécommande par défaut, Lecture/Pause passe du contenu au Dock, puis aux commandes du haut, à la colonne et au contenu. Le bouton Zones rejoint le Dock quand il est visible.
- **Lecture**. Dans le bandeau, utilisez les flèches ou glissez pour passer d’une commande à sa voisine. Pendant la recherche dans le guide, le clavier garde la main.
- **Jaquette 3D**. Droite rejoint les commandes. OK sur le boîtier active la rotation. Un autre OK ou Retour arrête la rotation. Retour ferme ensuite la vue. Le glissement est six fois moins sensible et limité à un demi-tour par geste.
- **Direct**. En mode automatique, une chaîne Xtream marquée RAW ou HEVC utilise en priorité le flux MPEG-TS avec VLC si son adresse le permet. L’aperçu et le plein écran suivent le même choix. Seul un aperçu vidéo prêt peut être agrandi. Si le son progresse pendant trois secondes sans image exploitable, le lecteur peut rouvrir le même flux MPEG-TS avec l’entrée réseau de VLC. Si le son et les compteurs vidéo restent tous figés pendant cinq secondes de lecture active, VLC peut aussi reprendre le direct sans attendre les trente secondes d’historique nécessaires au différé. Cette reconnexion consomme la réserve du différé et ne se produit qu’une fois par tentative de lecture du flux. Les compteurs de rendu décrivent la sortie vidéo et ne mesurent pas la synchronisation physique du téléviseur.
- **Essais**. Avec le simulateur isolé, `--test-focus --zones` vérifie les favoris, le retour de fiche et le changement de zone. `--test-focus --case-focus` vérifie aussi l’entrée et la sortie de rotation. `--test-live --test-hud` contrôle les commandes du direct. `--test-live --test-player-guide --test-guide-search` vérifie le clavier du guide.

## Changements de la 0.3.0

- Accueil Bibliothèque, reprises, ajouts récents et affiches de démonstration.
- Ajout des dossiers réseau WebDAV sans authentification et classement par type de média. Les liens directs, listes et comptes restent disponibles.
- Sauvegarde volontaire des profils vers iCloud réservée aux signatures avec le droit de stockage clé-valeur partagé. Le profil de test actuel ne possède pas ce droit.

## Changements de la 0.2.36

- La sélection d’une saison ou d’un épisode attend la fin du déplacement de la sélection par tvOS avant de renouveler les vignettes. Cela évite un retour brutal à l’accueil de l’Apple TV.
- Maintenez OK pendant 0,7 seconde sur un titre pour ouvrir « Favoris, listes et dock » au-dessus du catalogue. Les cases prennent effet immédiatement. Créez une liste ou un dossier du dock depuis ce panneau. Retour ou la croix le ferme.
- Le test `--test-focus` fait déplacer la sélection par UIKit dans les réglages, les saisons et les épisodes. Sur le simulateur isolé, `--test-assignment` vérifie le panneau, le retour au titre et l’accès à la centième liste.

## Changements de la 0.2.35

L’accueil pouvait se fermer au démarrage ou lors du passage de Télévision à Films et Séries. Quand la sélection change, les images en cours de chargement restent disponibles pour le Dock et la nouvelle rangée. Les vignettes retirées ne reçoivent plus de réponse tardive.

## Changements de la 0.2.34

Les dossiers des Docks latéraux s’ouvrent horizontalement vers le centre de l’écran. Le bouton Retour ramène à la vignette du dossier.

## Changements de la 0.2.33

En cours de lecture, ouvrez **Épisodes**. Utilisez haut et bas pour changer de saison, gauche et droite pour parcourir les cinq vignettes visibles. Le bouton central lit l’épisode choisi. La vidéo continue pendant la navigation. Les vignettes utilisent l’image de l’épisode ou, à défaut, l’affiche de la série. La désactivation des illustrations est respectée.

L’accueil reprend la sélection quotidienne des films et des séries. Le nombre de jaquettes visibles dépend du format choisi, du volet, de la taille du résumé et de la position du Dock. Les choix de télécommande sont accessibles directement dans les réglages. Sur la vidéo, les grands volets translucides laissent l’image nette et suivent **Réduire la transparence**.

## Changements de la 0.2.32

Les thèmes habillent aussi les fenêtres du catalogue, les réglages et le chargement. Pendant l’ouverture d’une liste, la barre indique que la requête est en cours. Les totaux proviennent du catalogue reçu. Le guide reste disponible à la demande. Le bouton central annule la demande.

Dans **Réglages** puis **Dock**, sélectionnez directement le bord souhaité, la loupe et le mode de sélection. Dans **Graphismes**, choisissez les aperçus, l’espacement, le sens de défilement et la visibilité du volet. Le Studio présente dix thèmes par page. La distribution étendue laisse libre le bas du boîtier.

## Changements de la 0.2.31

L’accueil affiche les chaînes sur deux rangées, avec l’émission en cours si elle est connue, son avancement et l’étoile des favoris. Les affiches de films et séries ont le format 2:3. Le Dock d’accueil présente jusqu’à six raccourcis supplémentaires avec leur illustration. Les commandes de langues se placent au bas de la vidéo. Dans le Studio, survolez un thème pour voir son rendu avec les six icônes du Dock.

## Changements de la 0.2.30

Dans **Télévision**, **Films** et **Séries**, choisissez **Organiser** dans la colonne de gauche. Appuyez sur la ligne pour ajouter ou retirer son étoile. Les catégories étoilées passent en tête. Les flèches montent ou descendent une catégorie parmi celles du même groupe. Pour ne travailler que sur certains noms, ouvrez **Filtrer les catégories**, saisissez le texte et choisissez **Organiser**.

**Terminé** ou **Retour** ferme le mode d’organisation. Les changements sont enregistrés à chaque action, par profil, source et rubrique. **Rétablir l’ordre initial** retire les étoiles et restaure le classement alphabétique de la rubrique. Les titres gardent leur tri. Les catégories masquées et les titres interdits au profil enfant restent exclus.

Dans **Favoris**, créez une liste via **Mes listes**. Dès la première liste, sa rubrique apparaît dans la colonne. Choisissez **Organiser** pour déplacer les listes d’un même dossier ou appuyez sur une ligne pour l’épingler au Dock. Le Dock affiche les premières listes épinglées selon la place disponible. Toutes restent accessibles dans **Autres → Dossiers du dock**, y compris avec le Dock vertical. Le déplacement conserve le contenu, les sous-dossiers et la liste ouverte.

Le sélecteur de pays et de langues s’ouvre par-dessus la colonne. La grille reste visible. Saisissez un nom ou un code, puis validez au clavier ou avec la loupe. Les flèches changent de page. Les coches restent en place pendant la recherche. Choisissez **Appliquer** pour enregistrer ou **Retour** pour annuler. **Tous les pays** ou **Toutes les langues** efface le filtre de cette rubrique.

Sur un profil neuf, le Dock présente **Favoris** avant **Réglages** comme sur Mac. Les profils existants gardent leur ordre. Le déplacement se fait directement sur le Dock.

## Changements de la 0.2.29

Sur l’accueil, les fiches et les menus, les libellés neutres choisissent le noir pur ou le blanc pur pour chaque caractère composé. Core Text mesure l’emplacement des lettres en gardant la police et l’alignement. Le choix dépend de cinq points du fond, avec un poids double au centre. Les accents et leur lettre restent de la même couleur.

Le calcul réutilise une image réduite des décors et des panneaux de l’application. Les indicateurs colorés conservent leur teinte. Le lecteur et les aperçus vidéo ne sont jamais échantillonnés.

## Changements de la 0.2.28

Sur une sortie déjà à 50 Hz, le lecteur vérifie les pistes MP4 avant de demander une nouvelle cadence. Avec une seule piste vidéo H.264 1920 × 1080 à exactement 50 images/s, une piste audio et aucun sous-titre, il peut conserver le mode HDMI existant. Une reprise, un décalage audio personnalisé, un changement HDMI en cours ou une cadence incertaine conservent le démarrage habituel.

Pour un fichier MP4 local éligible, le lecteur prépare la session audio pendant l’analyse des pistes. Une instance VLC dédiée conserve les images arrivées en retard pendant la prise de relais de l’horloge audio. La file de présentation reste bornée. Le lecteur transmet immédiatement la première image, regroupe les rafraîchissements du même tampon et réserve deux intervalles de rafraîchissement pour absorber les premières images en retard. Lorsque l’horloge audio se recale, l’Apple TV HD conserve un intervalle pour les retards de décodage en cours de lecture. La 4K restitue les deux intervalles. Les compteurs de retard VLC, de pertes VLC et de sauts tvOS restent indépendants.

Les flux HTTP et le direct conservent leurs options de cache et de décodage. La lecture depuis un NAS passe par son URL. Aucune passerelle supplémentaire n’est requise.

## Changements de la 0.2.27

Lors d’une ouverture à froid, le lecteur vérifie la disponibilité de la surface et du son toutes les 85 ms avec le rappel de reprise existant. Il revient au rythme normal de l’interface après le démarrage. La vérification de la fenêtre, la pause et la négociation du mode d’affichage restent actives.

Au début du direct, VLC peut publier une date absolue avant de passer au temps de lecture. Pendant les cinq premières secondes, le lecteur ignore les dates qui dépassent de plus de cinq secondes le temps écoulé. La première date valide sert de référence au différé. Tant que le nombre d’images rendues progresse, une position figée ne suffit plus à provoquer une reconnexion.

Sur le direct MPEG-TS H.264 25 images/s, un indicateur d’accès aléatoire peut précéder une image qui dépend de références absentes. Le lecteur examine au plus les trois premiers Mio reçus. Si la première image dépend de ces références, il recherche le premier accès autonome avec les en-têtes SPS et PPS suivis d’une image IDR. Il vérifie les tables, les compteurs de continuité et la chronologie. Cette optimisation vise les attentes de 1,2 à 2,5 s. Quand cet accès est déjà en réserve à l’ouverture, le son et l’image démarrent ensemble à cet endroit. La partie initiale sans image indépendante reste dans le différé. Les dates et les octets du flux sont conservés. En cas de doute, la lecture commence au premier octet. La détection vérifie la structure des en-têtes et laisse leur décodage à VLC.

Sur Apple TV HD à 50 Hz, les remises H.264 cadencées passent par la même file série bornée que le HEVC sur 4K. La première image part immédiatement. La file peut attendre au plus un rafraîchissement pour les images suivantes déjà en avance. Si VLC soumet plusieurs fois le même tampon avant sa présentation, le lecteur regroupe les rappels dont la date avance de 2 ms au maximum. Il conserve chaque image distincte, le décalage audio choisi et les compteurs de VLC et de tvOS.

Au passage d’une image fixe à une suite d’images AVC sur Apple TV HD, le lecteur mesure le rafraîchissement si la première date arrive à moins de 3 ms de sa limite. Il décale alors le début de la séquence vers le milieu d’un intervalle et restitue cette marge progressivement.

Sur Apple TV HD à 50 Hz, le calage sur le rafraîchissement s’applique aussi aux films MP4 H.264 1080p50 ouverts au début, avec une seule piste audio, sans piste de texte ni fichier annexe. Il utilise les informations de la négociation du mode d’affichage. Il faut que le décodage matériel soit actif, sans filtre ni décalage audio personnalisé. En l’absence de ces informations ou si les critères ne sont pas remplis, le lecteur conserve la sortie habituelle de VLC.

Sur Apple TV 4K à 50 Hz, le direct AVC démarre avec une marge de présentation de 76 ms. Après 1,2 s, le lecteur restitue 1 ms par image de 40 ms jusqu’à revenir à zéro. Une reconnexion avec un nouveau décodeur matériel bénéficie de la même protection sans rejouer l’attente du démarrage à froid.

En HEVC, le lecteur peut attendre jusqu’à 640 ms les données d’un début de segment identifié. Il termine l’analyse dès que les en-têtes sont exploitables. Lors d’une rupture des dates vidéo précédée de deux paquets audio PES, il examine au plus 64 paquets TS. Pour recaler les deux pistes ensemble, il exige des compteurs continus, la séquence AAC attendue et deux mesures concordantes du saut. Sinon le flux garde ses dates. Cette correction ne peut récupérer aucune donnée absente.

À la reprise du HEVC 50p après un écart de présentation d’au moins 300 ms, une nouvelle image peut réactiver la mesure du rafraîchissement pendant deux secondes. La correction suit la cadence par pas d’au plus 1 ms, sans déplacer l’horloge audio. Les compteurs du décodeur et de la couche vidéo restent indépendants. Une absence de pertes dans VLC peut coïncider avec des sauts à l’affichage ou une attente de données.

## Changements de la 0.2.26

Sur Apple TV 4K à 50 Hz, le premier direct MPEG-TS avec accélération matérielle peut préparer le son avant que VLC ouvre le média. Le lecteur examine les données déjà reçues dans la réserve. Pour le profil vidéo HEVC reconnu, il demande 48 kHz à avcodec seulement si le noyau AAC à 24 kHz, les dates de paquets et au moins six indices SBR concordent. Les indices peuvent couvrir plusieurs paquets PES consécutifs. En cas de doute ou de réponse tardive, VLC conserve ses réglages habituels. Le but est de préserver la date du premier bloc audio lors du changement de fréquence.

Pour la vidéo HEVC cadencée, un seul fil transmet les copies horodatées dans l’ordre à AVFoundation. La file contient au plus deux images en attente en plus de celle en cours. Si l’image arrive avec 29 à 65 ms d’avance, le fil vise une remise 29 ms avant la date de présentation avec une échéance sur l’horloge monotone de tvOS. Hors de cette fenêtre, il la transmet immédiatement. La file se vide avant une purge ou un retour au chemin direct. La reprise de l’horloge audio peut recaler la marge sur une nouvelle présentation du même tampon. Ce chemin n’applique plus de correction ponctuelle au délai audio.

Sur Apple TV HD à 50 Hz, la marge vidéo du direct H.264 passe de 76 à 56 ms pendant les 800 premières millisecondes, puis descend à 20 ms après le démarrage. Le lecteur reconnaît aussi le renvoi immédiat du premier tampon lorsque la première remise a pris presque un rafraîchissement. Les images distinctes restent transmises. La marge décale la présentation vidéo. Seule une mesure externe permet de vérifier précisément le décalage entre le son entendu et l’image vue.

Le différé indexe les rafales MPEG-TS directement dans les octets reçus et conserve le fragment de paquet entre deux arrivées. Le délai réseau d’inactivité gagne 30 secondes, dans la limite de 90 secondes, pour éviter de fermer une connexion encore utile pendant la lecture d’une rafale. Les délais de surveillance du démarrage et d’une image figée restent indépendants. Cette réserve ne peut pas restituer les données manquantes chez le fournisseur.

## Changements de la 0.2.25

Sur les directs MPEG-TS en 1080 avec décodage matériel à 50 Hz, le lecteur réserve du temps à la couche vidéo pour présenter les images. Il remplace la date de présentation dans une copie légère qui partage les pixels avec VLC. Les références audio et les dates du tampon original sont préservées. Un réglage audio manuel présent à l’ouverture, une autre base de temps, des métadonnées de présentation particulières ou un échec de copie laissent passer le tampon d’origine.

- Sur Apple TV 4K avec le profil HEVC 50p reconnu, le lecteur relève le rafraîchissement matériel au démarrage. Il vise le milieu de l’intervalle entre deux rafraîchissements et choisit une marge initiale de 22 à 42 ms. Pendant les cinq premières secondes du lecteur, la marge suit la transition vers l’horloge audio par corrections de 1 ms au plus par image, entre 16 et 48 ms. Le lecteur garde ensuite la dernière valeur obtenue. En attendant une mesure exploitable, il utilise 36 ms. Il ne cumule pas cette marge avec le décalage de la base de temps. La correction ponctuelle du réveil de VLC via le délai audio reste disponible si les compteurs confirment des pertes répétées.
- Sur Apple TV HD en H.264, la vue peut identifier le codec même pendant une écriture dans la réserve. La marge de 56 ms couvre les 1,2 premières secondes, puis revient à zéro en 2,24 s. Elle évolue selon les dates des images pour préserver leur espacement lors des arrivées groupées.

Les marges retardent la présentation vidéo par rapport aux dates fournies par VLC. Les compteurs de pertes et la position de lecture ne mesurent pas la synchronisation physique entre l’écran et les haut-parleurs.

Lors d’un manque de données HEVC, le lecteur regroupe les renvois du même tampon déjà arrivé à échéance et les répétitions d’une même date future. Il laisse passer chaque nouveau tampon. Pour un début de flux compatible mais incomplet, la fenêtre de détection passe de 80 à 240 ms dès que 64 Kio ont été reçus. Le délai se mesure depuis le premier octet, sans redémarrage du chronomètre.

Pour les directs HEVC segmentés reconnus, une réponse HTTP 200 terminée proprement après au moins 8 192 paquets entiers peut être suivie d’une seule requête sur la même session. La réponse suivante doit aussi être un succès HTTP 200, commencer par un redémarrage valide et présenter les mêmes tables de programme et un début de média différent. Le préfixe reste en attente pendant les vérifications, avant toute écriture dans le différé ou remise à VLC. Cette reprise ne reconstitue pas les données absentes du flux. Une erreur réseau ou HTTP ne déclenche pas ce mécanisme.

## Changements de la 0.2.24

Sur Apple TV HD à 50 Hz, le premier direct MPEG-TS avec décodage matériel peut remplir sa réserve pendant que l’interface se prépare. VLC démarre une fois la vue attachée et 1,2 s écoulée depuis le lancement de l’application. Un changement de chaîne après ce délai n’attend pas davantage.

En direct H.264 sur écran 50 Hz, le lecteur repère le codec dans la table des programmes du transport. Pendant les quatre premières secondes, VLC peut renvoyer une image déjà en attente, notamment lors du passage à l’horloge audio. Le lecteur garde le dernier tampon transmis et compare son identité et sa date de présentation avant de regrouper un renvoi. Deux dates futures peuvent différer de moins de 0,1 ms dans les deux sens. Pendant les 1,2 premières secondes, le lecteur regroupe aussi les renvois du même tampon à moins d’un rafraîchissement d’intervalle et les répétitions dont les deux dates correspondent à l’heure de leur envoi à 10 ms près. Chaque nouveau tampon est transmis. Le lecteur conserve l’horloge de présentation d’origine sur ce profil.

Certains directs HEVC 50p arrivent en segments autonomes. Le lecteur vérifie les indicateurs de redémarrage, les tables du programme, la vidéo progressive, la cadence et les dates de décodage. Pour ce profil uniquement, il reporte les dates audio, vidéo et PCR sur un axe commun dans la copie fournie à VLC. Il préserve le décalage entre présentation et décodage, les images réordonnées et la phase audio du segment. Les compteurs de continuité du transport sont raccordés aux frontières confirmées. Les compteurs de pertes du lecteur et de tvOS restent bruts.

Un redémarrage marqué doit revenir à zéro sur une image à accès aléatoire, après les mêmes tables. Un saut non marqué d’au moins une seconde doit aussi être confirmé par les trois horloges vidéo. Les paquets audio encore rattachés au segment précédent gardent leurs dates décalées avec celui-ci. Si les PCR négatives manquent pendant les 700 premières millisecondes du segment, le lecteur insère des repères espacés de 100 ms à partir des dates de décodage continues, sans charge audio ou vidéo. En cas de paquet invalide, de perte de continuité inexpliquée ou de changement de programme, la correction s’arrête. Le flux stocké pour le différé reste intact. Le recalage ne récupère pas les images absentes de la source et ne remplit pas une interruption réseau.

## Changements de la 0.2.23

Sur le direct HEVC progressif 50p reconnu au démarrage à froid, le lecteur examine jusqu’à 8 192 paquets déjà disponibles et avance les PCR de 50 ms. La comparaison entre l’horloge de VLC et le rafraîchissement tient compte des 50 ms, soit deux cycles et demi à 50 Hz. La vitesse, les PTS audio et vidéo et le différé restent inchangés.

L’analyse démarre avec les premiers octets disponibles. Si les données semblent compatibles mais sont incomplètes, le lecteur peut attendre jusqu’à 80 ms supplémentaires sur le fil de lecture. Il renonce dès qu’un paquet invalide le profil. Le recalage ponctuel demande toujours deux mesures cohérentes et un nouveau saut. L’intervalle visé entre les mesures passe à 120 ms au démarrage et la plage de phase surveillée s’étend désormais de 6 à 17 ms.

Sur Apple TV 4K à 50 Hz, VLC peut renvoyer plusieurs fois la même première image avant le rafraîchissement suivant. Le lecteur transmet immédiatement la première image. Il regroupe uniquement les répétitions du même tampon de 1 920 pixels de large et 1 080 ou 1 088 lignes sans attributs de présentation particuliers, quand le temps écoulé et l’écart de présentation sont tous deux inférieurs à 20 ms. Dès qu’une condition cesse d’être remplie, tous les envois suivants passent normalement. Les compteurs de pertes restent bruts.

Sur Apple TV HD à 50 Hz, le transport du direct et les PCR restent inchangés. Pour un démarrage à froid en décodage matériel, la couche peut recevoir plusieurs envois du même tampon avant sa date de présentation. Pendant au plus 1,2 s, le lecteur regroupe ceux qui portent la même date à moins de 0,1 ms près, uniquement si les deux dates sont encore futures sur l’horloge de l’appareil, avec une avance comprise entre 1 et 600 ms. Une nouvelle image passe immédiatement. Une horloge personnalisée ou la fin de la file en avance désactive ce traitement.

Ce traitement dépend de l’ordre de création et de la sérialisation des appels vidéo dans la version de VLCKit embarquée. Le lecteur utilise une sous-classe Objective-C sans champ supplémentaire, appliquée uniquement à la nouvelle instance de la couche vidéo. Il conserve le chemin standard si l’enregistrement échoue ou si la classe d’origine ou sa taille diffèrent. À chaque mise à jour de VLCKit ou de tvOS, contrôler à nouveau l’attachement, les changements de chaîne, le lancement à froid et les compteurs sur appareil. La correction ne garantit pas une restitution sans perte.

## Changements de la 0.2.22

Au lancement à froid sur Apple TV 4K avec le décodage matériel activé, le lecteur profite de la mise en place de la vidéo pour analyser les paquets MPEG-TS déjà en mémoire. Le flux doit contenir un seul programme HEVC progressif à 50 images/s et une piste AAC, avec une avance vidéo de 740 ms à 8 ms près sur l’horloge du transport. Le lecteur avance alors de 40 ms les références d’horloge PCR sur la copie envoyée à VLC. Il conserve les horodatages audio et vidéo, les données enregistrées en mémoire pour le différé et la vitesse de lecture.

Le lecteur laisse passer le flux tel quel si le début est trop court ou ambigu. En cas de rupture de continuité vidéo, de changement de table ou de paquet invalide détecté, il abandonne la correction pour ce lecteur. Le différé, le zapping à chaud, les vidéos à la demande et l’Apple TV HD gardent leur fonctionnement précédent.

Sur les flux ainsi reconnus, si le décodeur confirme du 1080p50 sur un écran à 50 Hz, le lecteur compare brièvement l’horloge de VLC aux rafraîchissements de l’écran. Un saut supplémentaire et deux mesures cohérentes peuvent déclencher un unique recalage de 5 à 13 ms dans les cinq premières secondes. Il remplace la correction fixe de la 0.2.21 pour ces flux. Le réglage audio revient à zéro au premier contrôle après 500 ms, ou plus tôt en cas de pause. Un réglage manuel est prioritaire. Les compteurs de VLC et de tvOS restent indépendants et incluent les premières images.

## Changements de la 0.2.21

Sur Apple TV 4K avec le décodage matériel activé, le lecteur recherche la couche de rendu dès le démarrage du direct. Quand VLC identifie un flux HEVC 1920 × 1080 à 50 images/s et que l’écran annonce 50 Hz, le lecteur réserve 8 ms pour la présentation vidéo. Cette marge peut passer à 12 ms après au moins deux nouveaux sauts sur une période d’au moins vingt images. La vitesse de lecture et les horodatages du flux restent inchangés.

Si les sauts persistent après les 75 premières images, le lecteur peut recaler une fois la présentation par rapport à l’horloge audio de VLC. Il faut au moins trois sauts représentant au moins 5 % des images sur une période de 45 à 120 images. Le lecteur applique alors un décalage audio de +8 ms et revient à zéro au premier contrôle après 500 ms, ou plus tôt en cas de pause. Un réglage audio manuel reste prioritaire et ce recalage ne modifie aucune préférence enregistrée.

Le lecteur vérifie à nouveau le format et la fréquence pendant la lecture. Il libère son horloge en pause ou si un décalage audio est demandé. À la reprise, le premier relevé valide sert de référence pour le réglage de la marge. Le bilan conserve les compteurs cumulés. La marge ne peut pas récupérer une image déjà écartée par VLC, ni compenser une coupure du direct.

## Changements de la 0.2.20

- « Ouvrir une source » accepte aussi un lien HTTP(S) direct vers une vidéo du réseau local. La vidéo apparaît dans Films.
- Le fond du dock utilise le verre clair natif lorsque disponible sur Apple TV 4K. La réduction de transparence, le mode sans fond et le rendu allégé de l’Apple TV HD restent disponibles.
- En direct HEVC 1080p50 sur une Apple TV 4K à 50 Hz, le lecteur peut retarder la présentation vidéo de 4 ms par palier, jusqu’à 12 ms, après au moins deux sauts en vingt images ou plus. La correction respecte une horloge déjà installée, le réglage audio manuel et les pauses. Le lecteur conserve les horodatages du flux et la cadence de lecture.
- Sur Apple TV HD sans accélération HEVC, une surcharge persistante déclenche un conseil de sélection H.264. La chaîne et la définition ne changent pas automatiquement.

## Changements de la 0.2.19

En direct Xtream, le lecteur automatique associe HLS à AVPlayer et MPEG-TS à VLC dès le premier nouvel essai disponible, dans l’ordre du format choisi. Les deux adresses doivent désigner la même chaîne. Si le temps de lecture avance pendant trois secondes sans première image avec AVPlayer, le lecteur peut passer à l’essai suivant. Cette détection exclut les pauses, l’attente de données et la lecture externe.

Sur Apple TV HD et 4K, la surveillance de VLC vérifie aussi la progression des images du direct lorsque l’horodatage de la source saute ou recule. Après douze secondes sans nouvelle image, le lecteur peut rouvrir le direct dans la limite des essais configurés. Une cadence faible avec des images qui continuent à défiler ne déclenche pas ce mécanisme. Le flux reste à sa définition d’origine, y compris si le décodage logiciel du HEVC est trop lent.

Au lancement à froid sur Apple TV 4K, si le décodage matériel est activé et qu’un direct MPEG-TS démarre en plein écran avec VLC, le téléchargement commence immédiatement. VLC attend que la surface soit attachée et que 1,2 seconde se soit écoulée depuis le lancement de l’application. La première image peut arriver plus tard. Ce délai ne se répète pas à chaque changement de chaîne. Les aperçus et les reprises dans la réserve restent immédiats.

La réserve du direct écrit ses blocs de 1 Mio directement depuis la mémoire circulaire vers le fichier temporaire, sans recopier chaque bloc dans une allocation intermédiaire. Les octets MPEG-TS, l’index de reprise et la taille de l’historique sont conservés.

## Changements de la 0.2.18

Sur Apple TV HD, un écran annoncé à 50 Hz peut encore changer de mode à l’ouverture d’une vidéo 50p. Dans les mêmes conditions de lecture à la demande que la 0.2.17, le lecteur prépare maintenant ce mode avant le démarrage de VLC. Cette attente peut retarder la première image. Le raccourci pour le 25p sur écran 50 Hz reste actif. La préparation ne s’applique ni au direct ni à l’Apple TV 4K.

Le bilan de lecture distingue les images perdues par VLC des sauts relevés par le moteur de rendu de tvOS. Le second chiffre, disponible sur tvOS 17.4 ou ultérieur selon la sortie utilisée, est le dernier échantillon reçu pendant la lecture. Il peut manquer en fin de lecture très courte. Les compteurs peuvent concerner les mêmes images. Ils ne s’additionnent pas. Si tvOS saute durablement des images pendant une amélioration facultative, le lecteur suspend le filtre pour cette lecture sans changer la préférence enregistrée.

Sur Apple TV HD, le bilan peut signaler une surcharge du direct HEVC 1080p50 si VideoToolbox ne propose pas de décodage matériel HEVC. Il faut deux périodes consécutives d’au moins deux secondes avec au moins 40 images décodées par période, au moins 20 % de pertes rapportées au nombre d’images décodées et du son qui avance. Ce diagnostic ne modifie ni la chaîne ni la définition. Une variante H.264 peut être choisie manuellement dans la liste si le fournisseur la propose.

## Changements de la 0.2.17

**Démarrage vidéo sur Apple TV HD.** Pour un fichier MKV, MP4, M4V ou MOV ouvert depuis le début avec le décodage matériel VLC, le lecteur peut préparer la fréquence de l’écran avant de démarrer le son et l’image. Ce chemin nécessite « Adapter au contenu » dans l’application et l’adaptation activée dans tvOS. Le lecteur conserve les fréquences fractionnaires et laisse tvOS choisir le mode de sortie compatible. Pour un écran qui fonctionne déjà à 50 Hz, il évite une demande supplémentaire pour les vidéos à 25 ou 50 images/s.

VLC lit les métadonnées du même média avant la lecture. Cette étape peut ajouter un accès au fournisseur. Le lecteur vérifie l’analyse à chaque passage du minuteur et l’annule si elle est encore en cours après 2,5 s. Il attend au maximum 4 s au rythme de ce minuteur pour la bascule de l’écran. En cas d’échec ou de fréquence inconnue, VLC garde son fonctionnement habituel. Aucun changement de délai audio, de compteur ou de politique de suppression des images en retard. Le direct, la reprise, les aperçus, AVPlayer et l’Apple TV 4K conservent leur chemin habituel.

## Changements de la 0.2.16

**Position de lecture sur Apple TV HD.** Pour une vidéo à la demande décodée par VLC avec l’accélération matérielle, le lecteur vérifie les changements de position en tenant compte du temps écoulé et de la progression des compteurs audio et vidéo. Un recul bref ou une avance soudaine sans progression du décodage ne doivent plus déplacer le bandeau ou le point de reprise. Si le changement persiste une seconde, le lecteur suit la nouvelle position. Les pauses et les déplacements demandés réinitialisent ce contrôle. La recherche du point de reprise utilise directement le temps du décodeur.

**Recalage.** Le contrôle de la vidéo conserve les mesures brutes de VLC. Le lecteur évite un repositionnement automatique pendant les deux premières secondes du média ou pendant la vérification d’une position suspecte. Le recalage manuel reste disponible. La cadence des notifications de position VLC passe à 100 ms pour les ouvertures depuis le début sur ce modèle. Le direct, AVPlayer, le décodage logiciel et l’Apple TV 4K conservent leurs réglages.

## Changements de la 0.2.15

**Ouverture des films et séries sur Apple TV HD.** Pour une lecture depuis le début avec VLC et le décodage matériel, Dock IPTV prépare la session audio de tvOS en mode cinéma avant de créer le lecteur. Si tvOS refuse cette préparation, VLC effectue son initialisation habituelle. Si la vidéo est fermée avant le premier démarrage, l’application libère la session qu’elle a activée.

Le lecteur conserve l’horloge audio de VLC, le contrôle de la surface vidéo et les réglages de synchronisation. Les reprises, le direct, les aperçus, le décodage logiciel et l’Apple TV 4K conservent leur chemin de lecture précédent.

## Changements de la 0.2.14

**Films et séries sur Apple TV HD.** VLC retrouve son ordre de décodage natif avec l’accélération matérielle activée, y compris pour une reprise. Comme dans la version Swift, le lecteur connecte VLC à une nouvelle surface vidéo une fois que tvOS a rattaché la vue à une fenêtre et que ses dimensions atteignent au moins 32 points de chaque côté. Le lecteur laisse aussi les 1,2 premières secondes du lancement de l’application à tvOS. Ce délai ne se répète pas à chaque ouverture de film. Fermer le lecteur ou changer de vidéo annule ce démarrage. Sur un flux entrelacé, VLC peut utiliser le désentrelacement « bob » de la version Swift. Le direct, les aperçus, le décodage logiciel et l’Apple TV 4K n’attendent pas.

**Horloge.** Le lecteur règle la précision de l’horloge avant la lecture, y compris pour les reprises. Une valeur négative, trop grande pour une commande de déplacement ou incohérente avec la durée connue ne peut plus déclencher un recalage vers une autre scène.

## Changements de la 0.2.13

**Direct.** Le bandeau du lecteur indique la chaîne, l’émission, son horaire, son avancement et la suite du programme selon les informations du guide. Son contenu est accessible à VoiceOver. Ouvrir puis refermer le zapping permet de retrouver la lecture en cours.

**Recalage.** Pour resynchroniser la vidéo, le lecteur retient le temps réellement lu par AVPlayer ou VLC. Une commande d’avance rapide encore en attente ne peut plus servir de point de recalage.

**Dock.** Verre et Couleurs gardent leur plaque translucide. Le dock utilise la matière du système quand elle est disponible et le flou UIKit sur les anciens modèles, y compris l’Apple TV HD. Réduire la transparence conserve son effet. Sans fond masque la plaque.

**Présentation.** Les badges des fiches s’adaptent à leur texte. Les bandeaux reprennent la teinte de l’affiche entière. Le catalogue, le dock, les réglages, l’ajout de source et les commandes de lecture ont été ajustés par comparaison avec la version Swift.

## Changements de la 0.2.12

**Audio et sous-titres.** Le sélecteur s’ouvre sur la piste en cours. Un choix manuel est mémorisé par titre, par série ou par chaîne, ainsi que dans les préférences générales du profil. Les sous-titres suivent la langue audio et le choix Désactivés est conservé. En cas de changement de lecteur ou d’ordre des pistes, l’application recherche leur nom, leur langue et les indications comme « audio description ». Effacer la mémoire des pistes supprime aussi les anciennes préférences.

**Catalogue et commandes.** Les genres fournis par les listes complètent les fiches et les bandeaux des films et des séries quand la fiche détaillée est incomplète. Les commandes de lecture, l’accueil, les fiches, le zapping et les panneaux de réglages reprennent les positions et les dégradés mesurés dans les vues d’origine.

## Changements de la 0.2.11

**Films et séries.** Dans Réglages, puis Apparence, faire défiler jusqu’à Fiches et jaquettes. Le profil conserve le choix entre Jaquettes, Grandes jaquettes, Cartes larges et Liste. Noms sous les jaquettes ajoute un titre aux deux formats verticaux. Cartes larges et Liste intègrent le titre et les informations du catalogue. Apparence par défaut revient aux jaquettes sans légende. La télévision en direct conserve sa grille dédiée.

**Accueil et lecture.** L’assombrissement de l’accueil, les barres de recherche, les cadres de sélection et les panneaux des réglages reprennent la disposition des écrans d’origine. La barre du direct et la liste de zapping affichent le numéro fourni par la chaîne quand il existe. La télécommande conserve les commandes de lecture et les raccourcis.

## Changements de la 0.2.10

**Guide TV.** Dans le catalogue et pendant la lecture, le focus sur une émission courte présente le titre dans la zone sous la grille. La largeur du créneau n’impose aucune limite à cette zone. Elle peut utiliser deux lignes et adapter la taille du texte. Le libellé d’accessibilité garde le titre fourni, y compris si le texte dépasse les deux lignes ou s’il ressemble à une commande traduite.

**Films et séries.** Les fiches utilisent la date de sortie puis l’année du catalogue pour choisir les proportions VHS ou DVD. La jaquette reste entière entre la tranche et le bord du boîtier. La pochette ouvre toujours la vue 3D, y compris quand les affiches sont masquées.

**Apparence.** Dans Réglages, puis Apparence, faire défiler la colonne des réglages. Essayer en plein écran ouvre directement l’onglet du Studio correspondant au thème ou aux fonds. Le profil conserve le périmètre du thème, le niveau d’assombrissement de l’image dans le catalogue, la visibilité des jaquettes, le sens de défilement et l’espacement. Apparence par défaut remet ces choix, les couleurs de sélection, thèmes, fonds et diaporamas du profil à zéro. L’ordre et la position du dock, les réglages de lecture et les sources sont conservés. Une Apple TV HD assombrit le fond des réglages. Les appareils plus rapides utilisent un flou de 26 points quand la transparence est autorisée.

## Changements de la 0.2.9

**Guide TV.** Si une chaîne Xtream n’a aucun programme, le catalogue et le lecteur peuvent consulter jusqu’à deux variantes de cette chaîne autorisées pour le profil. Le client prépare cette recherche en arrière-plan. Le direct et le replay gardent les identifiants de la chaîne choisie. Un guide XMLTV personnalisé reste prioritaire.

**Lecture.** Lors d’une reprise de film ou d’épisode avec VLC sur Apple TV 4K, le lecteur laisse avcodec choisir le décodage matériel si ce réglage est activé. Les vidéos démarrées depuis le début et le direct conservent leur priorité de décodage. La minuterie active et les compteurs restent actualisés pendant la lecture. Les panneaux fixes des réglages et des épisodes se redessinent à la commande.

**Films et séries.** Les flèches de la distribution donnent accès à dix noms par page. À la dernière page, le focus rejoint la flèche précédente. Les titres, les noms et le synopsis gardent la langue du catalogue. Les commandes de lecture et les 26 fonds du Studio suivent la langue de l’interface. Le moteur vidéo et l’enchaînement automatique des épisodes restent accessibles dans Réglages, puis Vidéo, ainsi que pendant la lecture.

**Ajouter une source.** Le bouton en forme d’œil affiche ou masque le mot de passe Xtream. Quitter cette commande et le champ associé, changer de type de source ou passer l’application en arrière-plan réactive le masquage.

## Changements de la 0.2.8

**Guide TV pendant la lecture.** Ouvrir les commandes du direct avec OK, choisir Guide TV, puis déplacer le focus entre les chaînes avec Haut et Bas, ou entre les programmes avec Gauche et Droite. La grille de sept chaînes sur deux heures reprend celle du catalogue. Lecture/pause passe de la grille aux commandes de date, de recherche et de rechargement. Le guide conserve le programme choisi à mesure que les autres chaînes se chargent. Au début d’une ligne, Gauche rejoint le nom de la chaîne. OK sur ce nom lance le direct. Sur une émission, OK affiche la fiche, puis les actions disponibles. Le rattrapage reste conditionné aux archives du fournisseur. Retour referme la fiche puis la grille. La touche Lecture/pause conserve sa fonction de lecture en dehors du guide.

La recherche utilise le clavier du système et les programmes déjà chargés autour du créneau choisi. Naviguer et consulter les détails laisse le décodeur actif jusqu’à la confirmation du changement de chaîne ou du replay. Les chaînes visibles autorisées sont chargées une par une, avec priorité à la sélection. Les refus 429 suspendent les demandes automatiques. Le repli court Xtream demande 24 programmes. Les fichiers XMLTV multilingues utilisent la langue de l’interface à leur chargement.

**Studio.** Dans Réglages, Apparence, choisir Essayer en plein écran. Les deux onglets donnent accès aux 26 fonds et aux 20 thèmes. Choisir Tous les écrans ou une destination. Le focus montre un fond, puis OK l’ajoute à la sélection ou le retire. Dans Ordre du diaporama, sélectionner une image, puis sa nouvelle place. Les cinq intervalles vont de 15 secondes à 15 minutes. Le choix au hasard reprend le mélange déterministe de la version Swift. La coupe reste active sur Apple TV HD ou avec Réduire les animations. Le mode Automatique reste disponible. Les anciens profils gardent leur réglage de fond avant la première personnalisation. Le bouton Réglages donne accès aux commandes complémentaires du dock.

Les panneaux du catalogue, des réglages et du dock utilisent le verre natif quand le système le propose à partir de la deuxième Apple TV 4K. Sur les autres modèles ou quand la transparence est réduite, les matériaux de repli restent disponibles.

## Changements de la 0.2.7

Le **Guide TV** du catalogue affiche sept chaînes sur deux heures avec les boutons du jour, les créneaux de deux heures, le retour à l’heure actuelle et l’accès au direct par le logo de chaîne. Les horaires suivent le fuseau local. Les programmes du direct affichent une progression et le focus montre trois lignes d’aperçu. Sélectionner une émission pour ouvrir sa fiche. Le bouton Replay dépend de la fenêtre annoncée par le fournisseur. Les programmes déjà chargés peuvent être cherchés par mots du titre, du nom de la chaîne, de la catégorie ou du résumé, sans accents. La recherche suit la plage horaire du guide et tient compte d’au plus 80 chaînes autour de la page, avec au plus 128 programmes par chaîne.

Avec un guide personnalisé, l’application lit le XMLTV. Avec Xtream, elle demande la grille de la chaîne puis, si nécessaire, le guide court et le XMLTV. Un refus HTTP 429 suspend les requêtes. Le guide de la chaîne en cours, les chaînes visibles et les changements de chaîne partagent des délais de 20, 40, 80 puis 160 secondes. Après quatre attentes, la grille interrompt les nouvelles tentatives automatiques sur les chaînes de la page. Les grilles déjà reçues restent consultables. Le cache en mémoire, borné à 500 chaînes Xtream, est renouvelé au changement de catalogue.

Le direct reprend le numéro du fournisseur, le logo, la durée de replay, le favori et les légendes. Les délais d’aperçu sont de une, trois, cinq ou dix secondes. Les titres se trient par ordre du fournisseur, nom, ajout, année et note selon les données disponibles. Les fiches récupèrent l’année et la note du catalogue quand ces champs manquent dans les détails. Les profils et réglages existants sont conservés.

Le réglage **Améliorer l’image** peut traiter la vidéo à la demande dans AVPlayer comme dans VLC. La composition AVPlayer attend la première image et la fin d’une reprise. Elle applique un agrandissement Lanczos et une légère netteté de luminance aux vidéos H.264 SDR progressives éligibles en MOV, MP4 ou M4V, sans rotation et à 30,1 images par seconde au maximum. Le facteur reste limité à deux, avec un plafond de 720p sur HD et de 1080p ailleurs. Les images déjà à la taille cible sont conservées. En cas de surchauffe, de pertes d’images ou de recalage, le traitement peut être suspendu pour préserver la lecture. Il n’y a ni génération d’images ni modèle d’apprentissage.

## Changements de la 0.2.6

La reprise associe le point de lecture à la version réellement ouverte. Une édition avec son propre historique retrouve son signet. Une édition sans historique peut reprendre une autre édition si les durées diffèrent au plus de 0,1 % de la durée de référence, avec une tolérance comprise entre deux et dix secondes. Si la durée connue dévie davantage, la lecture démarre au début.

Lors d’une reprise, le son reste coupé et l’image reste masquée jusqu’au contrôle de la position. Pour une sortie locale AVPlayer, le lecteur vérifie également l’horodatage d’une image décodée. Avec VLC, il attend une progression du nombre d’images présentées et tient compte du renouvellement unique en pause. L’horloge et ce compteur ne donnent pas l’horodatage précis du pixel à l’écran. Le banc de scènes ci-dessous vérifie séparément le contenu visible après les sauts.

Le catalogue calcule la couleur de chaque lettre du bandeau sur son fond à partir des contrastes sRGB du modèle Swift. Les compteurs de la barre latérale suivent les filtres de langue, de profil et de visibilité. La durée, les genres et le pays viennent des informations disponibles pour le film. La fiche de la démonstration utilise des données locales.

## Construire

Depuis `tvos/` sur macOS Apple Silicon, avec Xcode et les SDK tvOS installés, utiliser le même VLCKit 4 que le projet d’origine. La version testée correspond à [VLCKit 4.0 du 9 novembre 2026](https://download.videolan.org/cocoapods/unstable/VLCKit-4.0-20261109-1916.zip), SHA-256 de l’archive `1fec7232f88e706f44d9a015133e08d742166eb2666cb44915c9f570bf339463`. Réutiliser le XCFramework local si disponible. Les structures et sélecteurs de ce lecteur ne sont pas compatibles avec VLCKit 3.

```sh
rustup target add aarch64-apple-tvos aarch64-apple-tvos-sim
export VLCKIT_XCFRAMEWORK="/chemin/vers/VLCKit.xcframework"
mkdir -p ../build/tvos ../build/cargo
export CARGO_TARGET_DIR="$(cd ../build/cargo && pwd)"
cargo test --locked
rustc --edition 2021 package.rs -o ../build/tvos/package
../build/tvos/package sim
../build/tvos/package device
```

Quand une autre cible monopolise le profil Cargo partagé, la commande `../build/tvos/package device --dist` utilise le profil `tvosdist`, qui hérite de `release` dans le même dossier de construction. Choisir une seule des deux commandes pour le matériel.

Le simulateur reçoit une app signée ad hoc. L’archive pour matériel réel est `../build/tvos/appletvos/Dock-IPTV-Rust-tvOS.ipa`, pour tvOS 17 ou plus récent. La signature et le profil de provisionnement de développement restent nécessaires avant installation. L’outil ne publie et n’installe rien.

## Vérification hors ligne

Choisir un simulateur tvOS de test et définir `SIM_TV` avec son UDID. Utiliser un simulateur sans installation existante de ce prototype. La mire et les données de démonstration sont locales.

```sh
../build/tvos/package sim --isolated
app=com.m4d135.FluxIPTV.RustTV.SuiteTest
xcrun simctl boot "$SIM_TV"
xcrun simctl bootstatus "$SIM_TV" -b
xcrun simctl install "$SIM_TV" ../build/tvos/appletvsimulator/Payload/DockTV.app
xcrun simctl launch "$SIM_TV" "$app" --demo
xcrun simctl launch --terminate-running-process "$SIM_TV" "$app" --test-guide
xcrun simctl launch --terminate-running-process "$SIM_TV" "$app" --test-settings
xcrun simctl launch --terminate-running-process --console "$SIM_TV" "$app" --test-video --simulate-hd
```

Le contrôle de lecture écrit `PASS lecture` à partir de cinq secondes, puis revient au bureau. Arrêter la commande de console après le retour. Reprendre la dernière commande en ajoutant `--vlc` pour le second moteur. Ajouter aussi `--test-controls` pour exercer le recalage manuel et le filtre d’image pendant douze secondes. Terminer avec `xcrun simctl uninstall "$SIM_TV" "$app"` puis `xcrun simctl shutdown "$SIM_TV"`.

Les autres scénarios utilisent les mêmes vues et les mêmes lecteurs que le client. Les options de test injectent un catalogue fictif, choisissent une position de départ ou exercent des actions.

| Argument | Vérification |
|---|---|
| `--test-epg --test-theatre` | Décode le XMLTV local avec décalage +0100, affiche la grille et vérifie la navigation par jour, le changement de focus et la recherche par nom de chaîne et titre. Ajouter `--search` pour rester dans les résultats. |
| `--test-epg --test-theatre --xtream` | Décode la grille Xtream, vérifie le repli sur le guide court et l’arrêt après HTTP 429. Contrôle le refus d’un programme futur puis la durée du replay passé. Ajouter `--play-replay` pour exercer la lecture locale depuis le bouton de la fiche. |
| `--test-video --test-controls --simulate-hd` | Vérifie qu’au moins une image de la mire passe par Lanczos et le filtre de netteté. La trace contient `PASS image Apple traitée`. |
| `--test-versions` | Deux éditions de film, sélection 4K depuis la fiche, oubli puis nouveau choix |
| `--test-countries` | Deux pays cochés, douze chaînes sur dix-huit après relecture du profil |
| `--test-languages` | Deux langues cochées, huit films sur douze après relecture du profil |
| `--test-organize` | Étoile, flèches, limites de groupe, ordre initial et ordre retrouvé après relecture |
| `--test-shelf` | Accueil, recherche ou rubrique ciblée avec `--movies`, `--series` ou `--pins` |
| `--test-artwork-lifetime` | Sur simulateur isolé, réception tardive d’un logo partagé entre le Dock et la rangée après plusieurs changements de sélection. Vérifie aussi une vue libérée et une nouvelle demande après éviction du cache. |
| `--test-video --test-hud --tracks` | Accès au sélecteur des pistes par les touches de direction |
| `--test-list-order` | Liste ouverte déplacée et épinglée, sélection et contenu conservés |
| `--test-trailer` | Lecture dans la fiche avec le lecteur d’aperçu AVPlayer. Ajouter `--automatic --return-cover` pour l’ouverture après cinq secondes et le retour à l’affiche |
| `--test-english` | Choix de la langue dans Apparence. Ajouter `--back-fr` pour le retour en français |
| `--test-path` | Favoris, épinglage, navigation par saison, guide et apparence |
| `--test-focus` | Contrôle du véritable élément focalisé par UIKit, de l’accueil à la fiche, aux réglages, aux saisons et aux épisodes |
| `--test-preview` avec ou sans `--vlc` | L’aperçu traverse le focus du dock et passe au plein écran avec le même décodeur |
| `--test-focus --case-focus` | Vérification du focus du film au boîtier 3D, rotation et retour à l’affiche |
| `--test-case`, avec `--verso`, `--vhs --collector` ou `--case-path` | DVD, verso animé, cassette collector ou parcours avec changements de titre |
| `--test-cache` | Réouverture locale, panne et choix d’actualisation |
| `--test-cache-session` en quatre lancements isolés | Ajouter successivement `--seed`, aucun argument supplémentaire, `--outage`, puis `--forget`. Écriture chiffrée, relance à froid, panne, oubli du catalogue |
| `--test-backups` en deux lancements isolés | Premier lancement avec `--seed`, second sans cet argument. Vérification des deux copies et de leurs positions de lecture |
| `--test-video --vlc --simulate-hd --test-long` | Mesure prolongée des pertes et du repli éventuel du décodeur |
| `--test-video --vlc --simulate-hd --test-software` | Lecture logicielle forcée. Ajouter `--test-controls` pour les réglages et le filtre |
| `--test-zap` | Ouverture de la liste, choix de catégorie, changement de chaîne et retour |
| `--test-zapping-list` | Affichage de la liste superposée à la lecture de la mire locale |
| `--test-video --test-engine --simulate-hd` | Passage d’AVPlayer à VLC puis retour à AVPlayer, avec mesure du temps repris |
| `--test-video --test-scenes --simulate-hd`, avec ou sans `--vlc` | Double saut de 120 s, pause, changement de moteur en pause, reprise puis recul de 120 s. Préparer la mire de six minutes ci-dessous |
| `--test-video --test-film --test-long --simulate-hd --vlc` | Mesure VLC de seize secondes sur la même mire de six minutes |
| `--test-studio-art` ou `--test-studio-dock` | Ajout et déplacement d’images, diaporama, plein écran, réglage par écran et retour au thème global |
| `--test-live --test-player-guide --test-theatre --test-guide-zap` | Changement de jour et de créneau, retour à maintenant, conservation du lecteur puis changement de chaîne confirmé |
| `--test-live --test-player-guide --test-theatre --test-guide-search` | Recherche d’un programme dans la grille du lecteur et retour à la chaîne initiale |
| `--test-live --test-player-guide`, avec ou sans `--detail` | Parcours du guide TV et de la fiche du programme au-dessus du direct |
| `--test-episode-player` | Sélection d’un autre épisode de la saison suivante sans couper le titre. Ajouter `--test-choose` pour ouvrir ce titre, `--test-next` pour le bouton Suivant ou `--test-hud` pour le bandeau |
| `--test-video --test-hud` et `--test-live --test-hud` | Commandes sur la mire en cours de lecture |
| `--test-video --test-options` | Parcours des sept rubriques du lecteur et modification du saut en cours de lecture |
| `--test-video --test-timer` et `--test-video --test-stop` | Sélection de trente minutes. Le second scénario ramène ensuite l’échéance à deux secondes et vérifie l’arrêt pendant la pause |
| `--test-window` | Composition AVPlayer silencieuse, recul, pause, stabilité et retour au direct après les trente premières secondes |
| `--test-transport --simulate-hd` | Réouverture VLC au point d’accès vidéo puis reprise du direct sur les segments locaux préparés ci-dessous |
| `--test-video --test-sync --simulate-hd` | Mise en correspondance des images décodées par AVPlayer muet et des impulsions PCM sources, procédure ci-dessous |
| `--test-channels`, `--test-films`, `--test-series`, `--test-title`, `--test-search` | Choix d’un écran de catalogue |
| `--test-appearance`, `--test-connect`, `--test-settings` | Choix d’un écran de réglage |
| `--test-nodock` | Masquage du dock dans les catalogues |
| `--test-classic` et `--test-classic --dock-settings` | Ouverture d’un ancien profil, vérification du dock historique et de ses réglages |

Le profil HD et la règle de suspension du filtre se testent sans simulateur, avec des compteurs synthétiques.

```sh
mkdir -p ../build/tvos
rustc --edition 2021 --test src/quality.rs -o ../build/tvos/quality
../build/tvos/quality
```

## Utiliser l’application

- Entrer l’URL M3U ou le serveur Xtream avec les identifiants. Préférer HTTPS. L’accès HTTP reste autorisé pour les fournisseurs qui l’imposent. Le trousseau local accepte seize sources et leurs guides. Le compte Xtream garde le même identifiant stable quand le mot de passe change. Les anciennes références locales sont migrées au chargement du catalogue puis des épisodes.
- Dans **Réglages → Sources → Mise à jour de la liste**, choisir chaque démarrage, chaque jour, tous les trois jours ou sur demande. Le réglage initial est quotidien. Le bouton d’actualisation force une demande. Avec une source mémorisée, la liste est compressée puis chiffrée par AES-256-GCM. La clé aléatoire reste dans le trousseau avec la source. Une panne peut laisser la précédente liste disponible pour la navigation. Les flux restent tributaires du réseau. Les listes sont conservées dans le dossier Caches que tvOS peut purger. Oublier la source retire le fichier et sa clé. Un changement des identifiants invalide la copie précédente. Une liste de plus de 192 Mio en JSON ou de plus de 32 Mio après compression et chiffrement reste consultable en mémoire sans nouvelle copie disque.
- L’accueil présente les titres de la destination sélectionnée. Maintenir OK sur une destination pour la déplacer. Dans le catalogue, Lecture/Pause fait le tour des zones. Maintenir Lecture/Pause active le pointeur. Le studio permet de choisir le thème, le décor et l’emplacement du dock.
- **Réglages → Apparence → Langue** propose la langue de l’appareil, l’anglais ou le français. Ce choix se mémorise sur l’Apple TV, indépendamment des profils et des langues des pistes. Le catalogue anglais intégré reprend les intitulés Apple et leurs compléments. Les messages dynamiques restent partiellement en français.
- Le réglage **Sélection** du dock choisit Contour, Halo ou Soulevé. Le halo, réglage par défaut du projet historique, reprend les trois paliers et la taille de l’effet d’origine.
- Les anciennes préférences et sauvegardes sont lues en ignorant le réglage de barre ajouté dans les versions Rust précédentes. Le dock d’origine conserve son thème, sa loupe et son emplacement.
- Les profils séparent favoris, listes, réglages, historique et positions. Le profil enfant ne peut ouvrir que les titres autorisés par un adulte et la sortie requiert le code parental du trousseau.
- Dans Profils, « Sauvegarder » conserve une copie locale complète des préférences. « Sauvegarde portable v1 » conserve une deuxième copie validée selon le format commun, sans adresse de flux. Ces deux copies restent dans les préférences de cette Apple TV. Le client ne propose pas encore de transfert de fichier entre appareils. Une restauration v1 est refusée lorsque des titres ne correspondent pas à la source ouverte.
- Les instantanés sont compressés. Les anciennes copies en texte simple restent lisibles. Quand une série Xtream est lue ou épinglée, les nouvelles sauvegardes v1 gardent les références d’épisodes correspondantes, y compris le prochain épisode non commencé. Dans les deux formats, la restauration vérifie les contraintes locales avant de remplacer les profils.
- Dans la fiche d’un film, d’une série ou d’un épisode, sélectionner la jaquette puis OK pour examiner les faces du boîtier. Le pavé tactile et les flèches permettent de pivoter. Deux pressions dans le même sens changent de film dans la sélection. Le format VHS est utilisé avant 2000, sinon DVD. Le verso peut lire une bande-annonce directe compatible AVPlayer en sourdine. La vidéo est suspendue de face et avant le lancement du film. Le choix de l’étui collector est temporaire.
- Dans **Favoris, listes et dock → Version à lire**, sélectionner une édition du film lorsque plusieurs versions sont reconnues. Le choix du profil précède le filtre de langue et les autres variantes de lecture. Les restrictions du profil restent appliquées. Seuls des identifiants locaux sont enregistrés pour ce choix. Le filtre accepte plusieurs langues ou pays et se conserve par source.
- La fiche vidéo peut lancer un extrait compatible après cinq secondes sans interaction. Une action dans la fiche annule le décompte. Pendant l’aperçu, Lecture/Pause agit sur l’extrait et Retour retrouve le boîtier. L’aperçu ne crée pas de progression du film. Si le fournisseur ne livre pas d’extrait lisible, une recherche publique peut compléter la fiche. Elle reste inactive en démonstration, pendant les essais, en profil enfant et si l’historique est désactivé.
- Les recherches publiques utilisent les titres nettoyés pour les extraits de films de [l’iTunes Store](https://itunes.apple.com/) et les noms du générique pour les portraits de [TVmaze](https://www.tvmaze.com/api#licensing), données sous licence [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Si l’extrait reste introuvable, la commande **Recherche en ligne** interroge à la demande la recherche commune du projet avec le titre et l’année. Elle privilégie les métadonnées existantes et ne retient que les liens vidéo directement lisibles. Le cache des correspondances de portraits conserve les résultats positifs soixante jours et les absences quatorze jours. Les réponses ambiguës ne remplacent pas les initiales. L’accès aux annuaires réels reste à vérifier.
- Filtrer le catalogue par type, groupe ou mots. Sur la fiche d’une série, ouvrir les saisons. Le déplacement dans une rangée affiche la saison et le résumé de l’épisode visé. OK ouvre la fiche, Lecture/Pause lance la vidéo. Le bouton d’enchaînement commande la lecture automatique du prochain épisode. Un guide XMLTV personnalisé est prioritaire. Le replay dépend des droits et des dates annoncées par la source.
- Le mode automatique privilégie VLC pour plusieurs conteneurs dont MKV et TS. Le délai de démarrage et le nombre de tentatives de reprise se règlent dans Réseau. Le lecteur essaie aussi les formats alternatifs proposés pour ce titre. Les coupures rapprochées augmentent temporairement la mémoire tampon.
- AVPlayer conserve ses commandes système pour la vidéo à la demande. Maintenir Lecture/Pause ouvre le bandeau commun aux deux moteurs. Sous VLC et en direct, OK ouvre aussi ce bandeau. Réglages permet de changer de moteur en cours de lecture en conservant la position, même lorsque l’historique est désactivé.
- En VOD sur Apple TV HD, VLC choisit le décodeur matériel disponible. Une reprise en VOD sur Apple TV 4K conserve la priorité donnée à avcodec. Le choix manuel du logiciel reste prioritaire. Deux appuis rapides sur Avancer s’additionnent même si le premier saut n’a pas encore actualisé l’horloge. Une pause est conservée pendant le changement de moteur. Le lecteur garde le son coupé et l’image masquée jusqu’à la reprise, avec une seconde demande de position si nécessaire. VLC doit présenter une nouvelle image. Une source qui ne permet pas de retrouver la position peut provoquer un essai du moteur suivant ou une interruption.
- Sur une série, **Épisodes** ouvre une rangée au-dessus de la vidéo. Gauche et Droite changent d’épisode, Haut et Bas de saison. OK lance le titre choisi et Retour restitue le focus au bandeau. Précédent et Suivant changent directement d’épisode. Pendant le direct, **Guide TV** ouvre la grille de la chaîne. Haut et Bas choisissent l’émission, Gauche et Droite le jour. OK ouvre la fiche. Les flèches horizontales y parcourent le résumé, et OK lance le replay si la chaîne le propose. Le retour depuis un replay ouvert de cette manière retrouve le direct.
- Dans le bandeau, choisir **Réglages** puis **Vidéo → Minuterie**. Les flèches sélectionnent une durée de 5 à 180 minutes ou, pendant une série, une limite de 1 à 20 épisodes. Valider avec OK. La durée continue pendant la pause. La limite d’épisodes compte les fins naturelles. Fermer le lecteur annule la minuterie. Les sept rubriques permettent aussi de modifier des préférences du profil, le saut de lecture, les pistes, le décalage et le moteur pendant la séance.
- Pour revenir dans un direct, ouvrir le bandeau puis appuyer sur Haut depuis Pause ou choisir **Différé** dans les réglages de lecture. Une plage continue d’au moins trente secondes est requise. Le bandeau ajoute alors les touches de recul et de retour au direct. Utiliser Gauche et Droite pour viser une commande puis OK pour reculer, avancer ou remettre en lecture. Haut sur ce panneau rejoint le direct. La durée initiale de quinze minutes se change dans **Réglages → Réseau → Différé du direct**.
- AVPlayer borne le retour à l’intersection des plages encore navigables et du temps écoulé sur la chaîne. Pour un direct VLC dont l’adresse se termine par `.ts`, la lecture et les reprises utilisent la même requête pendant la session. Le tampon conserve les derniers 8 Mio en mémoire, par blocs de 1 Mio, et jusqu’à 1 Gio sur un fichier temporaire retiré du répertoire avant écriture. Le budget tient compte des 512 Mio de marge à l’ouverture. L’index est borné à 6 Mio. Les sauts repartent sur les points d’accès vidéo signalés avec les tables PAT/PMT. Ils peuvent donc précéder légèrement l’instant demandé. Sans tables, horloge PCR et points d’accès utilisables, aucun différé local n’est proposé. Le mode « Selon disponibilité » reste borné par les capacités du tampon et du fournisseur. Quitter la chaîne ferme le tampon.
- Sous VLC, Lecture/Pause suspend la lecture et les flèches horizontales déplacent de la durée choisie. Hors du direct, Haut change de piste audio et Bas de sous-titres. En direct, Haut et Bas zappent, Gauche ouvre la liste. Dans cette liste, Haut et Bas sélectionnent une chaîne, Gauche et Droite changent de catégorie. OK lance la chaîne et conserve le volet. Menu ferme le volet ou revient à l’écran précédent. Les réglages VLC proposent un décalage sonore de ±3 secondes par pas de 50 ms et une légère hausse du contraste et de la saturation, désactivée par défaut.
- Si le filtre est actif, VLC le suspend pour la lecture en cours après deux périodes consécutives de deux secondes avec au moins six images perdues et 20 % de pertes chacune. Le contrôle laisse trois secondes de stabilisation après le démarrage, une pause, un déplacement ou une remise à zéro des compteurs. La préférence reste disponible pour la vidéo suivante. Seul le réglage de l’utilisateur définit un éventuel décalage audio.
- En VOD VLC avec reconnexion activée, deux fenêtres consécutives de 900 ms avec au moins trois images perdues et 20 % de pertes peuvent déclencher un unique nouvel essai logiciel. Il faut une vidéo navigable, plus de cinq secondes restantes et aucun filtre actif. Le plafond est de 720p sur HD et de 1080p sur les autres modèles. Le décodage matériel désactivé manuellement impose également le décodeur logiciel. Le changement de moteur masque l’ouverture et rétablit le son à la reprise.
- La surveillance supplémentaire de la vidéo à la demande cible l’Apple TV HD. AVPlayer compare les horodatages des images au temps du lecteur. VLC mesure les images présentées et perdues et l’activité audio. Ce dernier contrôle détecte surtout les gels. Une image erronée dotée d’un horodatage plausible peut lui échapper. L’Apple TV 4K conserve sa politique normale de contrôle des horloges. Le drapeau de simulation ne change pas la puissance du matériel.
- Sur HD, le contrôle d’images exige trois horodatages AVPlayer successifs à plus de 1,5 s de l’horloge du lecteur ou au moins deux secondes de mauvaise progression de l’image VLC avec audio actif. Il autorise au plus deux corrections automatiques espacées d’une minute par instance du lecteur. **Réglages → Vidéo → Recaler l’image et le son** demande une reprise à la position courante avec suspension du filtre optionnel pour la séance. La préférence et le décalage audio choisi sont conservés.

La mire silencieuse vérifie le rendu vidéo et la navigation. Elle ne permet pas de mesurer la synchro son/image, le décodage 4K ni les performances du boîtier Chambre. Les sources réelles, les pistes multilingues et les commandes de la télécommande physique restent à tester. Les noms et les numéros de chaîne dépendent des données du catalogue. En l’absence d’un numéro du fournisseur, le direct indique le rang dans la sélection active. Les rangées de saisons suivent l’ordre des épisodes transmis par le fournisseur. Les captures originales et Rust présentent des écarts. La série dispose de commandes supplémentaires et de rangées paginées. Le lecteur AVKit conserve ses commandes système et le lecteur VLC utilise un bandeau commun. La grille du guide est paginée. Les profils, les listes et les dialogues de réglage secondaires utilisent une présentation simplifiée. La traduction anglaise est partielle. Les réponses en ligne restent à vérifier auprès des services réels. La lecture des pages YouTube n’est pas intégrée. L’ancrage des éléments, les effets de focus et les gestes tactiles diffèrent selon les vues. Les parcours du banc Swift ne sont pas tous transposés. Ce prototype ne garantit pas la parité avec l’ancienne interface et ses intégrations.

## Vérifier les pertes sur Apple TV

Pour les traces numériques du banc physique, exécuter depuis `tvos` les commandes suivantes. Le contrôle fonctionne hors ligne. Il ne lance aucune lecture et n’accède à aucun compte.

```sh
mkdir -p ../build/tvos
rustc --edition 2021 --test checks/zero_loss.rs -o ../build/tvos/test-zero-loss
../build/tvos/test-zero-loss
rustc --edition 2021 checks/zero_loss.rs -o ../build/tvos/zero-loss
../build/tvos/zero-loss /chemin/essai-1.log /chemin/essai-2.log
```

Utiliser un fichier par démarrage, au format `AB event=…` du banc, avec `mode=vlc`. La mire sonore dure 22 s et la VOD 35 s. Les tests intégrés au fichier Rust illustrent les champs attendus. Un simple `PASS lecture` du simulateur ne suffit pas.

Le contrôle compare les compteurs cumulés de VLC à ceux de tvOS, sans les additionner. Il affiche le premier relevé autour de 1 s de position média et les derniers relevés disponibles. Le banc interroge la couche vidéo près de la fin de la lecture. Il ne mesure pas directement la sortie HDMI.

| Code de sortie | Interprétation |
|---|---|
| 0 | Aucune perte signalée sur tous les passages fournis. |
| 1 | Au moins un passage comporte des images perdues, sautées ou endommagées, ou des blocs audio perdus. |
| 2 | Au moins un passage est inexploitable, par exemple un essai court, un compteur remis à zéro ou une mesure de rendu absente. |

## Vérifier la cadence et les pistes

Les enregistrements de la mire locale peuvent être comparés au fichier de référence avec AVFoundation sur Mac. Les séquences enregistrées doivent montrer le compteur incrusté de la mire. La reconnaissance par luminance perd en fiabilité avec un filtre accentué, des contrôles superposés ou un recadrage.

```sh
rustc --edition 2021 -O checks/cadence.rs -o ../build/tvos/cadence
../build/tvos/cadence mire.mp4 /chemin/lecture.mov
../build/tvos/cadence --tracks /chemin/lecture.mov
../build/tvos/cadence --pulse /chemin/nouvelle-mire-sonore.mov
```

La commande `--pulse` crée un fichier distinct de neuf secondes et vérifie ses huit marqueurs visuels et sonores sans ouvrir de périphérique audio. Choisir un nom qui n’existe pas. Cette vérification porte sur le fichier source. Les enregistrements de `simctl io recordVideo` lors des essais ne contenaient aucune piste audio. La synchronisation réelle reste à vérifier avec un appareil et une chaîne de capture adaptés.

### Banc de lecture isolé sur simulateur

Définir `REFERENCE` vers la racine du projet historique et `SIM_TV` vers un simulateur de test déjà démarré. Les essais de cette version emploient `.SuiteTest`. Pour un autre banc isolé, remplacer cet identifiant par `.SuiteMedia` et ajouter `--media` à l’assemblage du simulateur. L’extracteur MPEG-TS accepte uniquement les pistes connues de cette mire. Il retire les paquets AAC. Le fichier MOV contient huit impulsions de test. L’application le lit avec AVPlayer muet et un volume local nul. Le lecteur PCM travaille sur le fichier, sans microphone ni enregistrement du système.

```sh
rustc --edition 2021 checks/mute_transport.rs -o ../build/tvos/mute
unzip -p "$REFERENCE/Tests/Native/Fixtures/transient-hls.zip" '*.ts' >../build/tvos/test.ts
TV_TS_FILE="$PWD/../build/tvos/test.ts" cargo test --locked -j2
../build/tvos/package sim --isolated
bundle=../build/tvos/appletvsimulator/Payload/DockTV.app
app=com.m4d135.FluxIPTV.RustTV.SuiteTest
../build/tvos/mute ../build/tvos/test.ts "$bundle/test.ts"
../build/tvos/cadence --pulse "$bundle/test-sync.mov"
codesign --force --sign - --timestamp=none "$bundle"
xcrun simctl install "$SIM_TV" "$bundle"
xcrun simctl launch --console "$SIM_TV" "$app" --test-video --test-sync --simulate-hd
```

Arrêter le processus de test avant chaque lancement suivant. Remplacer les trois derniers arguments par `--test-window` puis `--test-transport --simulate-hd`. Attendre environ 45 secondes par essai et vérifier successivement le recul, la stabilité de la pause, le retour au bord du tampon et l’avancement après le retour. Les deux fichiers supplémentaires sont réservés au simulateur. La mire AVPlayer vérifie les horodatages de huit images décodées face aux premiers échantillons non nuls de la source. Le délai des enceintes, de la sortie HDMI ou du téléviseur reste inconnu.

### Comparer le bandeau au décor du banc historique

Depuis le dossier tvos, après préparation du banc isolé, créer le clip H.264 sans piste audio à partir de Backdrops/films-1.jpg. Ce clip fixe dure trente secondes. Les temps affichés correspondent à sa lecture réelle. L’application utilise le rendu habituel du lecteur et des commandes.

```sh
../build/tvos/cadence --theatre "$bundle/test-theatre.mov"
codesign --force --sign - --timestamp=none "$bundle"
xcrun simctl install "$SIM_TV" "$bundle"
xcrun simctl launch "$SIM_TV" "$app" --test-video --test-hud --test-theatre
sleep 3
xcrun simctl io "$SIM_TV" screenshot player-film.png
xcrun simctl terminate "$SIM_TV" "$app"
```

Recommencer avec les arguments --test-live --test-hud, --test-video --test-options ou --test-zapping-list, en gardant --test-theatre. Changer le nom de la capture. La lecture en mode test s’arrête automatiquement pour les films. Ce fichier reste exclusivement dans le paquet temporaire du simulateur.

### Vérifier la scène affichée après un saut

Le générateur Rust inscrit les minutes, les secondes et le numéro d’image sur une vidéo H.264 silencieuse. Les deux rangées de carrés codent quatorze bits complémentaires. Le contrôleur lit leur luminance sur les captures du simulateur, indépendamment de l’horloge du lecteur. Les commandes suivantes réutilisent le paquet et le simulateur isolés du banc précédent.

```sh
rustc --edition 2021 -O checks/screens.rs -o ../build/tvos/screens
../build/tvos/cadence --scenes-hd ../build/tvos/hd.mov
cp ../build/tvos/hd.mov "$bundle/test-scenes.mov"
codesign --force --sign - --timestamp=none "$bundle"
xcrun simctl install "$SIM_TV" "$bundle"
xcrun simctl launch --console "$SIM_TV" "$app" --test-video --test-scenes --simulate-hd
```

Le parcours maintient chacune des trois pauses au moins cinq secondes. Pendant chaque pause signalée par `SCENE`, prendre une capture avec `xcrun simctl io "$SIM_TV" screenshot image.png`, en changeant de nom à chaque fois. Lire le numéro de l’image et sa position en secondes avec `../build/tvos/screens --frame-hd image.png`. Comparer à `position` dans le journal. Relancer avec `--vlc` pour inverser l’ordre des lecteurs. La variante `--scenes` produit 640 × 360 à 12 i/s et se lit avec `--frame`. La variante HD utilise 1 280 × 720 à 24 i/s. Les images restent simples à décoder. Aucun de ces parcours ne mesure la sortie sonore du téléviseur.

Pour garantir que la capture a été faite pendant la pause, ajouter `--wait-capture` sur le simulateur isolé. Dans un second terminal, utiliser les mêmes variables et exécuter ce bloc au début du parcours. Le banc n’avance qu’après confirmation de la capture. Il signale un échec au bout de 90 secondes sans confirmation.

```sh
set -e
marker="$(xcrun simctl get_app_container "$SIM_TV" "$app" data)/tmp/docktv-test-paused"
for n in 1 2 3
do
  until test -s "$marker" && test "$(cat "$marker")" = "$n"
  do
    sleep 0.2
  done
  sleep 0.5
  xcrun simctl io "$SIM_TV" screenshot "pause-$n.png"
  ../build/tvos/screens --frame-hd "pause-$n.png"
  rm "$marker"
done
```

## Comparer les captures sur macOS

```sh
rustc --edition 2021 -O checks/screens.rs -o ../build/tvos/screens
../build/tvos/screens "/chemin/original" "/chemin/candidat" home.png live.png movies.png
```

Le contrôle exige deux images de mêmes dimensions. Il mesure l’écart absolu moyen des canaux rouge, vert et bleu, l’écart quadratique moyen et la proportion de pixels dont au moins un canal diffère. L’horloge, l’image vidéo, les textes et la sélection comptent dans la mesure. Une faible erreur moyenne ne prouve ni l’identité graphique ni la parité fonctionnelle.

Les icônes, les décors, les packs du dock et la déclaration de confidentialité proviennent du projet historique. La mire reprend `Tests/Native/Fixtures/trailer.mp4`. La licence du lecteur VideoLAN est fournie dans `VLCKit-LGPL.txt`. La bibliothèque est liée dynamiquement.
