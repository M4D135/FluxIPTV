# Dock IPTV · intégration Mac

Branche de travail `work/dock-evolution-mac-20261212`, issue de `f922f81`. Branche d’intégration vérifiée sur GitHub à `43fe492` (0.9.65, build 108). Les quatre commits de la passation sont déjà dans l’ascendance.

## Suivi des parcours

Les 24 entrées ci-dessous sont raccordées au produit. La dernière colonne précise ce qui a été exercé pour chacune. Les vérifications sur les deux boîtiers physiques restent ouvertes.

Les variantes et la recherche s’appuient sur les identités du catalogue. Les dossiers, les collections, les corrections et les droits parentaux s’appuient sur le profil et ses règles de persistance. Le lecteur consomme ces mêmes identités pour la reprise, les variantes et le replay. Le lot Apple a intégré les vues et la bibliothèque Swift. Le lot web a intégré le navigateur et les ports. Le lot lecture a qualifié les moteurs et la performance des fiches. L’intégration a vérifié la migration, l’échange de sauvegardes et les éditions de distribution.

| Point | Parcours dans l’application | Fichiers ou modules | Preuve et portée |
|---|---|---|---|
| F01 · Versions | Fiche → Ma bibliothèque / Versions → version ou Automatique | CatalogVersions, CatalogIndex, profile-catalog, catalog-versions | Tests Swift/JS des éditions, années, sources et variantes disparues. Chrome lit la variante explicitement choisie, identifiée comme 4K dans la fixture. Sur tvOS 27.2 et sur iPhone 17 Pro simulé (iOS 26.5), la fiche ouvre le choix de version, affiche sa coche et rend la navigation à la fermeture. Banc Mac sur les favoris, la reprise et la relance. |
| F02 · Dossiers intelligents | Recherche et dossiers → enregistrer la règle → Dock | SmartShelf, PersonalSearchPanel, personal-panels | Requête composée, état vu et contenu inconnu exercés dans le cœur. Sur tvOS 27.2, la télécommande crée « Non vus » avec le clavier. La règle contient un titre après relance et zéro après marquage. Chrome et le bundle TV vérifient également la fin réelle du film et l’ajout au prochain relevé fournisseur. |
| F03 · Recherche | Recherche → filtres combinés ; guide → recherche dans les horaires chargés | CatalogQuery, PersonalSearchPanel, ProgrammeGuideView, catalog-discovery | Tests de filtre, de normalisation et des durées absentes. Le guide indique sa couverture. ES/IT et le clavier ont un contrôle tvOS distinct en F23. |
| F04 · Replay | Guide → émission passée → Revoir → direct | CatchupPlayback, ProgrammeGuideView, playback-experience, playlist-guide | Chrome lit le replay XMLTV de la fixture puis le direct. Le banc Apple vérifie l’archive calculée et le retour. Les horloges et modèles non documentés des fournisseurs réels restent propres à la source. |
| F05 · Accueil | Ma bibliothèque → accueil, ordre et temps disponible | PersonalLibraryPanel, HomeShelfView, personal-panels, app | Raccordé au profil et aux durées connues. Cas métier des durées manquantes vérifiés. Parcours de toutes les rangées sur chaque appareil à qualifier. |
| F06 · Suivis | Fiche série → suivre → séries suivies | PersonalLibrary, IPTVLibrary, catalog-observations | Référence initiale, inventaire suivant, échec et acquittement couverts par tests métier. La vérification avec une série fournisseur évoluant entre deux dates reste ouverte. |
| F07 · Spoilers | Préférence du profil, listes et offre d’épisode suivant | IPTVLibrary, EpisodeCard, profile-catalog, app | Chrome vérifie titres, résumés, images, révélation volontaire, passage vu/non vu, liste du lecteur et offre du suivant. Parcours tvOS du bandeau en lecture. |
| F08 · Collections | Bibliothèque → collections, ordre et prochain titre | PersonalCollection dans PersonalLibrary, PersonalLibraryPanel, personal-panels | Ordre et sauvegarde testés dans les modèles. Import d’une collection Apple ↔ web rejoué. |
| F09 · Corrections locales | Fiche → Ma bibliothèque → corriger ou rétablir | PersonalMetadataOverride, PersonalLibraryPanel, personal-panels | Validation métier des titres et images, restauration de la source. L’export Apple écarte les chemins d’images non reconnus comme publics. |
| F10 · Masquage et actions groupées | Recherche → sélectionner → masquer ou ajouter → annuler | PersonalSearchPanel, profile-catalog, personal-panels | Filtrage appliqué avant regroupement. Protection enfant testée par commande directe et au navigateur. |
| F11 · Changements | Après une actualisation réussie → bilan → ajouts / acquitter | PersonalProfileStorage, IPTVLibrary, catalog-observations | Premier état de référence, catalogue vide et relance couverts dans les tests des deux cœurs. |
| F12 · Reconnexion | Lecteur → interruption d’un film ou d’une série | PlaybackController, PlaybackExperience, player | Sur Mac, la source HLS locale refuse les segments avec HTTP 503 puis les sert de nouveau. AVPlayer conserve 11 s et reprend au-delà de 13 s après une reconnexion. Tests JS sur budget, pause, fin et changement de session. |
| F13 · Secours | Erreur du lecteur → Autre version → choix explicite | PlaybackController, CatalogVersions, playback-experience | Banc Mac sur le changement effectif de média et la position. Chrome a lu deux montages synthétiques de 120 et 240 secondes. Leurs reprises sont restées respectivement à 48 et 73 secondes. |
| F14 · Pistes | Réglages de lecture → langues ; lecteur → pistes | PlaybackLanguagePolicy, TrackMemory, playback-experience | Tests des priorités, de l’ordre changé et des pistes forcées. La capacité audio et les pistes exposées dépendent du moteur et du média. |
| F15 · Diagnostic | Lecteur / Réglages → diagnostic → exporter | PlaybackExperience, PlaybackSettingsView, playback-panels | Chrome a exporté le diagnostic d’une vidéo réellement décodée. Le JSON autorise uniquement les mesures prévues. |
| F16 · Vignettes de position | Lecteur → déplacement sur la barre | PlayerChrome, PlaybackController, playback-experience | Banc AVPlayer sur image du décodeur actif, instant différent et vignette absente. La lecture native externe et les surfaces vidéo non accessibles n’exposent pas nécessairement d’image. |
| F17 · Minuterie | Lecteur → minuterie en minutes ou après N épisodes | PlaybackController, PlaybackSettingsView, playback-experience | Horloge contrôlée et fin répétée. Banc AVPlayer avec arrêt avant l’épisode suivant. Panneau exercé au navigateur. |
| F18 · Profils | Réglages → profils, autorisations, code parental | PersonalProfileStorage, IPTVLibrary, profile-session, personal-library | Sur le Mac, la copie éphémère des préférences publiées retrouve ses 2 clés et ses 3 listes vides après relance. La fixture historique couvre les favoris, le Dock et l’historique non vides. Chrome a contrôlé la sortie verrouillée et refusé l’ouverture directe d’un contenu interdit. |
| F19 · Sauvegarde | Profil adulte → sauvegarde → aperçu, association et ajout | PersonalBackupTransfer, PersonalBackupView, personal-backup | Test réciproque réel sur deux sérialiseurs. Références absentes, ambiguïtés, relecture déjà vue, reprise manuelle et plus de 1 000 entrées testées. La copie locale tvOS utilise le cache. |
| F20 · Confort et focus | Réglages du profil ; guide, fenêtres et lecteur | GlassStyle, ThemeWindows, EpisodeCard, PersonalLibraryPanel, style.css | Captures tvOS et test de pixels du cadre sur deux épisodes. Le focus change indépendamment de l’épisode en lecture. Chrome en Qualité/Verre confirme le même flou et la même couleur de fond pour le guide et la barre. La fenêtre de reprise utilise le verre partagé. Sur tvOS, Menu remet le focus sur « Voir le film » et le choix de recommencer atteint le lecteur. Dans Chrome et le bundle TV, les lignes de l’éventail, le message de favori et les commandes du studio partagent ce rendu. Les préférences de contraste et de transparence réduite rendent les surfaces opaques. Sur iPhone, Navigation → Sources → retour au menu et Annuler passent au corps standard et en taille d’accessibilité Large. Les cinq cibles de la fenêtre mesurent respectivement 46 et 56 points de haut sur ces deux parcours. Le recours à VoiceOver sur TV physique reste à qualifier. |
| F21 · Fiches | Ouvertures à froid, à chaud et alternées | ContentView, IPTVLibrary, TVDisplayPerformance, test-tvos-display-performance.py | Banc tvOS Release sur 120 000 films synthétiques. Résultats de comparaison consignés dans les mesures ci-dessous. |
| F22 · Tri naturel | Catalogue → ordre alphabétique | CatalogIndex, catalog-versions, catalog-discovery | Trois passages sur 60 000 et 165 000 entrées. Mesures ci-dessous. |
| F23 · Filtres et clavier | Pays/langues → recherche, Menu, sélection multiple et réouverture | LiveCountryPicker, TVRemoteNavigationTests | Simulateur tvOS 27.2. Clavier, ES, ES+IT, IT, retour au menu et favoris sous filtre réussis. Les sélections ES/IT et la restitution du focus passent aussi dans Chrome et dans tv-compat.js avec le mode Android TV. L’incident signalé n’a pas été reproduit sur la base de départ. |
| F24 · Appareils | Chambre / Séjour, moteurs et sorties vidéo | scripts, ports, archives de qualification | Inspection de l’état installé sur tvOS 26.6.1. Tests de télécommande, zapping, HDR, audio, cadence et mémoire sur ces deux Apple TV physiques encore ouverts. |

## Appareils et canaux

| Environnement | Build / outil | Essais effectués | Limite de la preuve |
|---|---|---|---|
| Chambre · Apple TV HD (AppleTV5,3), tvOS 26.6.1 | Version publiée 0.9.65 (108) | Lecture de l’état installé, écran allumé | Le candidat n’a pas été installé. Mesurer à froid/chaud sur le boîtier, contrôler toutes les directions, reprise, décodage, tampon après coupures et transitions entre épisodes. |
| Séjour · Apple TV 4K première génération (AppleTV6,2), tvOS 26.6.1 | Version publiée 0.9.65 (108) | Lecture de l’état installé, processus Dock IPTV présent et écran éteint | Qualification physique de l’interface et de la sortie HDMI restante, dont 4K/HDR, pistes audio et continuité entre épisodes. |
| Apple TV simulée · tvOS 27.2 | XCUIRemote, version de travail | Direct, barre, guide, listes, cadre des épisodes, langues, fiche, clavier et filtre de langue | Neuf parcours intégrés et contrôles séparés du dossier intelligent et de la confirmation de reprise depuis la fiche et depuis l’accueil. Tests d’interface et de pixels, sans conclusion sur le décodage ou la fluidité des deux boîtiers. |
| iPhone 17 Pro simulé · iOS 26.5 | XCUITest, fixture sur ContentView | Fiche → Ma bibliothèque → choix coché → retour au catalogue, et Navigation → Sources → retour et Annuler. Tests au niveau standard et en taille d’accessibilité Large | Contrôle tactile simulé. |
| Mac arm64 · macOS 27.2.1 | Xcode 27.2 / Swift 6.4.2 | Cœur, jalons de lecture, double moteur AVPlayer/VLC, HLS temporairement indisponible, guide, stockage, sauvegarde réciproque | Les médias de test sont synthétiques. |
| Navigateur Mac, bundle TV et Android | Chromium, mode Android TV et tests Java | Navigation, verre, replay, minuterie, profils et contrôle des ressources effectivement incluses dans l’APK | Le décodeur matériel Android et le compositeur vidéo webOS demandent un appareil. |
| Ubuntu 24.04 x64 et Windows Server 2025 x64 | Paquets Electron du commit `92f6ad4` | 230 tests web sur chaque hôte. Le paquet Debian installé et le ZIP Windows extrait ouvrent chacun le Dock, conservent la saisie de recherche et lisent les images du direct HLS et d’une bande-annonce synthétique distincte | [Résultats des deux exécutables](https://github.com/M4D135/FluxIPTV/actions/runs/48964767910). |

## Mesures du grand catalogue

Trois passages en mode optimisé sur le Mac arm64. La série native mesure la création de l’index fournisseur puis un tri sur le même jeu mélangé. La série JS mesure la projection, puis le tri à froid et à chaud. Les valeurs sont les médianes sauf la pause JS indiquée comme maximum.

| Catalogue | Swift, index avant → après | Swift, tri avant → après | Pic RSS Swift avant → après | JS, tri avant → après à froid | Projection JS | Tri JS à chaud |
|---|---:|---:|---:|---:|---:|---:|
| 60 000 | 156,8 → 230,5 ms | 26,5 → 18,1 ms | 51,0 → 53,2 Mio | 634 → 408 ms | 141 ms | < 0,01 ms |
| 165 000 | 320,1 → 522,3 ms | 69,1 → 47,1 ms | 114,7 → 120,5 Mio | 2 249 → 1 410 ms | 435 ms | < 0,01 ms |

L’index des variantes augmente le coût d’entrée et la mémoire. En JS, la projection avec cache du tri retient environ 10 et 30,1 Mio sur les deux volumes, contre 0,84 et 2,44 Mio pour le tri historique seul. Le plus long intervalle entre deux restitutions du contrôle à la boucle d’événements JS a atteint 65 et 122 ms. Ces mesures sur le Mac ne caractérisent pas la fluidité d’une télécommande sur Apple TV HD. Depuis le checkout à mesurer, compilez le même banc Swift avec `swiftc -O -whole-module-optimization -parse-as-library Sources/FluxIPTVCore/*.swift /chemin/vers/CatalogSortBenchmark.swift -o /tmp/DockCatalogSort`, puis exécutez `/usr/bin/time -l /tmp/DockCatalogSort 60000` et `/usr/bin/time -l /tmp/DockCatalogSort 165000`. La source commune se trouve dans `Tests/Native/CatalogSortBenchmark.swift`. Le banc web se lance avec `node --expose-gc Tests/Web/catalog-performance.mjs`.

## Fiches sur le simulateur Apple TV

Simulateur tvOS 27.2, application Release et politique machine de l’Apple TV HD forcée, sur le même Mac. Le réglage Qualité maximale active le verre, le mouvement, les reflets des panneaux, le fond Orbite et les aperçus du direct. Un contrôle supplémentaire en mode Fluide ouvre la fiche, visite les favoris et rend le focus à la pochette d’origine. Le catalogue synthétique contient 120 000 films. Les deux binaires alternent en ordre A/B/B/A/A/B pendant un créneau réservé. Chaque lancement ouvre cinq fiches. Le banc vérifie aussi le titre, le focus et le retour. Les temps médians sont en millisecondes.

| Parcours | Affichage du titre, socle → branche | Bouton Lecture, socle → branche |
|---|---:|---:|
| Première ouverture | 297 → 294 | 377 → 373 |
| Même fiche à chaud | 305 → 292 | 379 → 366 |
| Fiches alternées | 303 → 293 | 384 → 370 |

Sur ces trente ouvertures, les temps de la branche sont proches du socle. Le coût mémoire au repos après cinq fiches passe de 175,5 à 187,9 Mio. Les allocations signalées par l’outil de recherche de fuites représentent 160 octets sur la base et 208 sur la branche après cinq ouvertures. Cette série courte ne permet pas de conclure à l’absence de fuite à long terme. Sous compilations concurrentes, les temps ont fortement varié, jusqu’à plusieurs secondes. Une comparaison directe sur l’Apple TV HD physique reste à faire.

Le banc complémentaire `bash scripts/test-list-refresh.sh --fiches` utilise une image JPEG et un serveur local. Il vérifie l’annulation de la requête précédente, le cache disque et l’absence d’une nouvelle requête de métadonnées à chaud. Il chronomètre séparément le décodage de l’image, avant sa présentation à l’écran. Sur trois essais au calme, la médiane de disponibilité des métadonnées du fournisseur local passe de 0,323 à 0,306 ms, celle du cache disque de 0,095 à 0,101 ms. Le décodage des pixels du JPEG 1920 × 1080 passe de 14,231 à 14,099 ms. La réutilisation en mémoire prend moins de 0,01 ms de chaque côté.

## Fiches dans Chrome

Chromium headless sur Mac, catalogue Xtream synthétique, métadonnées rendues après 20 ms, préréglage Équilibré, deux contextes propres par version en ordre A/B/B/A, 40 ouvertures par contexte. Les mesures d’apparition de la fiche illustrée sont en millisecondes. L’instant de remplissage d’un autre champ comme le synopsis peut être ultérieur.

| Films | Première ouverture, socle → branche | Même film, chaud | Films alternés | Tas JS après GC, avant / 20 / 40 ouvertures, socle → branche |
|---|---:|---:|---:|---|
| 60 000 | 8,5 → 14,8 | 16,1 → 14,6 | 32,8 → 33,0 | 16,51 / 16,96 / 16,98 → 19,87 / 20,36 / 20,37 Mio |
| 165 000 | 20,2 → 23,8 | 24,6 → 23,6 | 33,0 → 33,0 | 40,88 / 41,13 / 41,15 → 52,68 / 53,17 / 53,19 Mio |

Les chiffres résument les deux contextes par version après la correction `e913f84`. La première ouverture garde une forte dispersion. Après avoir retardé de 160 ms la réponse à une ancienne sélection, le test retrouve l’affiche et le synopsis de la sélection courante dans les quatre contextes. Sur 165 000 films, le synopsis en alternance arrive en 33 ms environ sur les deux versions. Le tas initial augmente de 12 Mio. La variation entre les ouvertures 20 et 40 est de 0,02 Mio pour cette série. Ces instantanés ne démontrent pas l’absence générale de fuite. Banc dans `Tests/Web/film-sheet-performance.mjs`.

## Fluide et Qualité sur 165 000 films dans Chrome

Sur le Mac M5, Chrome headless 158 a ouvert 40 fiches par contexte, deux fois par version et par profil graphique, soit 320 ouvertures. Chaque série vérifie la restitution de la bonne affiche et du bon synopsis après une réponse tardive de l’ancienne sélection. Les temps ci-dessous donnent les médianes de chaque passage, en millisecondes.

| Profil | Affiche et synopsis en alternance, socle → branche | Fermeture, socle → branche | Synopsis à chaud, socle → branche |
|---|---:|---:|---:|
| Fluide | 32,7–33,3 → 32,2–32,8 | 32,8–32,9 → 33,1 | 52,0–55,5 → 25,2–28,0 |
| Qualité | 32,6–32,9 → 32,5–32,8 | 32,9–33,6 → 33,0–33,2 | 25,2–58,4 → 22,2–29,0 |

La navigation alternée garde des délais voisins. Lors du premier passage de qualification, le synopsis à chaud attendait à nouveau le fournisseur. La fiche affiche maintenant les métadonnées déjà reçues dès son ouverture, puis les vérifie en arrière-plan. Les adresses de lecture et les corrections personnelles sont traitées séparément. L’index et le profil ajoutent environ 12 Mio de tas JS après récupération mémoire. À 40 ouvertures, on mesure 41,15 Mio sur le socle et 53,18–53,20 Mio sur la branche. Le banc se relance en réglant `FLUX_QUALITY_PRESET` sur `fluid` puis `quality`, `FLUX_CATALOG_SIZE=165000`, `FLUX_SHEET_OPENINGS=40`, `FLUX_SHEET_MODES=base,branche,branche,base` et `FLUX_BASE_WEB` sur le répertoire web du socle, pour `node Tests/Web/film-sheet-performance.mjs`.

## Lisibilité du guide sur Mac

Sur une capture native du guide en thème Verre, les titres étaient blancs tandis que les horaires, la mention « Programme non communiqué » et le résumé se dessinaient en sombre sur le décor. Le guide fixe désormais son environnement de lecture sombre et sa couleur de texte de premier plan sur macOS. Une seconde capture des mêmes vues confirme des horaires et un résumé clairs, avec le décor visible à travers le verre. Le banc a aussi rendu la grille Néon et le détail du programme.

## Journal du 12 décembre

- Passation intacte sur Mac arm64, macOS 27.2.1, Xcode 27.2, Swift 6.4.2, Node 24.18.0. Web 216/216. Swift 479 recensés, 477 réussis et 2 ignorés, aucun échec.
- F23 sur la passation avec les projets régénérés, simulateur tvOS 27.2 neuf. `testCountrySearchFiltersAndRestoresSelection` réussi en 36,952 s. Le défaut historique ne s’est pas reproduit dans cet essai.
- Appareils physiques, inspection uniquement. Chambre (Apple TV HD) 0.9.65/108, écran allumé. Séjour (Apple TV 4K première génération) 0.9.65/108, application en cours. Aucun lancement ni installation.
- Spark a accepté les revues. Claude Code 2.1.335 installé, exécution refusée faute de session authentifiée.
- Contrôle intégré au commit `92f6ad4`. Sur Mac, 499 tests Swift recensés, 497 réussis et 2 ignorés, et 230 tests web réussis. Les produits personnels macOS, tvOS et iOS ont été compilés avec Xcode 27.2 puis comparés aux exécutables inclus dans les paquets. Les deux Apple TV étaient toujours sur 0.9.65 (108) au second contrôle de l’état.
- Confirmations de l’application et fenêtre des réglages en lecture intégrées en `21ec564`. Le parcours de reprise avec Menu puis redémarrage depuis le début passe sur simulateur tvOS. Verre du studio et de l’éventail web en `24d4015`, contraste et transparence réduite contrôlés sur ces surfaces en `a5e600a`.
- Éditions personnelles compilées pour Mac arm64, iOS et tvOS. Les archives Release App Store de `21ec564` ont passé `scripts/check-app-store-archive.py` sur macOS universal (arm64 et x86_64) et tvOS arm64 avec le décodeur audité. Les IPA et archives Store de qualification sont non signées. L’évolution iOS de `e5cc2d8` ajuste exclusivement la taille et la présentation des cibles tactiles.
- Les 24 parcours ciblés du banc de navigation passent ensemble sur simulateur tvOS 27.2 en 632,6 s avec le banc `c4c9304`. Pour les parcours géométriques les titres synthétiques sont distincts, ce qui conserve 58 093 films et 15 796 séries après le regroupement. La rangée est vérifiée à partir de sa position mesurée à l’écran. Les tests de variantes conservent leurs doublons dédiés.
- Sur Windows Server 2025 x64 et Ubuntu 24.04 x64, les exécutables intégrant les derniers changements de verre et d’accessibilité ont passé 230/230 tests et les parcours du direct et de la bande-annonce. [Paquets validés sur les deux hôtes](https://github.com/M4D135/FluxIPTV/actions/runs/48967285240).
- Le banc AVPlayer du Mac Intel sous Xcode 26.3 passe après reprise. [Journal du moteur natif](https://github.com/M4D135/FluxIPTV/actions/runs/48967272985/job/150611272647). Sur Ubuntu, le journal ligne par ligne localise un blocage de l’annulation FoundationNetworking lors d’une réponse simultanée. Le correctif `f09d9ba` conserve le délai réseau et un test vérifie que la requête suspendue et l’appelant s’arrêtent.
- Verre du lecteur et des vignettes harmonisé avec le guide en `06b86ed`.

### Contrôles du guide, du direct et du Dock

- Les captures natives du simulateur Intel ont validé 46 scénarios de présentation, dont les bandeaux du direct, les pistes et le zapping. La mesure de pile sur simulateur Intel a porté sur 14 écrans, avec un maximum de 593 Ko pour une limite de 768 Ko. [Scénarios tvOS](https://github.com/M4D135/FluxIPTV/actions/runs/48970735130/job/150621026428) · [Mesures de pile](https://github.com/M4D135/FluxIPTV/actions/runs/48970735130/job/150621026436).
- Sur le Mac Apple Silicon, 91 scénarios hors écran ont produit leurs captures, dont les quatre positions du Dock. Le contrôle `c4737dd` vérifie que la flèche Bas atteint le dernier réglage d’apparence et qu’une pression supplémentaire revient au Dock.
- Dans le guide, une restauration différée de la sélection pouvait annuler la première flèche après la fermeture d’une fiche. Le cas a été reproduit avant `2848f65`. Sur Mac Intel, le guide réagit désormais à Échap puis Gauche et aux quatre flèches dans une fenêtre active. Le bandeau du direct et la recherche du pays ont également passé le contrôle au clavier. Sur simulateur tvOS 27.2, Menu puis Gauche sélectionne le bon programme et la sortie du guide rend la main au Dock. [Vérification AppKit et SwiftUI](https://github.com/M4D135/FluxIPTV/actions/runs/48976845504/job/150640173084).
- Les applications macOS et tvOS et leurs archives App Store ont été reconstruites depuis `2848f65`. Le contrôle des deux archives a vérifié la version 0.9.65 (108) et les architectures. L’IPA iOS de `e5cc2d8` a été contrôlée séparément.

### Direct et navigation sur deux versions de tvOS

Le bandeau a été exercé pendant la lecture de la même vidéo locale. Le guide est livré après le début du décodage. Le test vérifie l’émission courante, la suivante, la progression et l’identité du média toujours en lecture. Avant `22c6ccc`, les démarrages du bandeau et du guide perdaient le processus sur le simulateur Intel. Après la refonte des lignes du bandeau, les quatre parcours réussissent du premier coup sur tvOS 26.5 Intel et tvOS 27.2 Apple Silicon. Ils couvrent aussi le guide Néon, la navigation entre chaînes à horaire constant et le retour au direct après la consultation d’une émission. [Vérification Intel du bandeau et du guide](https://github.com/M4D135/FluxIPTV/actions/runs/48982605519/job/150658743580).

La carte de fin d’épisode prend la priorité sur la barre de transport. OK démarre l’épisode proposé et sa vignette porte l’indicateur de lecture à la réouverture de la liste. La barre reste disponible avec VoiceOver. Le scénario a reproduit la superposition avant `1cdc845` et passe après, sur simulateur local et Intel. Dans la fiche d’une série, Haut depuis une saison rend la sélection à la commande Lecture. Ce contrôle a reproduit le défaut avant `438a8fe` et passe après.

Avec la télécommande, le retour de la recherche au Dock, le retour au bouton Actualiser après une erreur, la page de diagnostic jusqu’à l’export puis à la dernière licence et l’offre de marquer les épisodes précédents ont passé leurs essais ciblés sur tvOS 27.2. Sur Mac, le dossier du Dock conserve la ligne sélectionnée lorsque le focus du système revient en retard sur son icône. Les parcours portent sur l’ouverture, la fermeture volontaire, la réouverture et le sous-dossier.

### Verre des avis et sélection des épisodes sur le web

Les avis Favoris et Reconnexion côté Apple, les raccourcis de recherche et de réglages de l’accueil, la télécommande à l’écran et les sections de réglages présentées seules utilisent le matériau du guide depuis `28d1d70`. La silhouette des touches de la télécommande reste celle du modèle choisi.

Dans le lecteur web, le triangle indique l’épisode en cours. Haut et Bas déplacent le cadre dans la même colonne, y compris si la barre de lecture s’est déjà effacée. Avant `424eda3`, dans le navigateur de bureau, Bas depuis le premier épisode déplaçait le focus sur la commande de marquage. Sur le bundle TV, la première flèche après l’effacement de la barre était absorbée. Les deux parcours ont été reproduits puis vérifiés dans Chrome avec les scripts `Tests/Web/personal-browser.mjs` et `Tests/Web/library-browser.mjs` en mode `FLUX_QA_MODE=androidtv`. Les 230 tests web passent.

### Clavier du guide et état des bancs

Sur le Mac Intel, le guide ouvert depuis le lecteur a pris le focus sur le programme courant. Échap suivi de Gauche a déplacé la sélection d’un programme à chacun des huit passages, avec une seule réception par touche. Le moniteur de fenêtre a récupéré sept de ces flèches pendant le remplacement du premier répondeur. Les trois parcours des dossiers du Dock et la recherche du pays ont également réussi. [Clavier en fenêtre active sur Intel](https://github.com/M4D135/FluxIPTV/actions/runs/48986287075/job/150670409100). Le banc hors écran sur Mac Apple Silicon a passé 92 scènes et les huit retours du guide. Lorsque la fenêtre inactive s’ouvre sur Retour, il vérifie qu’une seule flèche Bas rejoint le programme courant.

Après réutilisation d’un simulateur tvOS, deux tests retrouvaient les épisodes marqués par un essai précédent. Les deux scénarios de `0b16798` remettent leur saison synthétique dans l’état requis. Sur le même simulateur, le marquage des quinze épisodes précédents suivi du basculement vu puis non vu sur la fiche a réussi dans cet ordre. Sur le simulateur Intel tvOS 26.5, les huit parcours de contrôle du lecteur, du Dock et des réglages avaient également réussi dès la première tentative. [Huit parcours de la télécommande](https://github.com/M4D135/FluxIPTV/actions/runs/48983927750/job/150662923866).

Sur la révision produit `a177cd2`, le cœur compte 498 tests réussis sur Mac Apple Silicon et 496 sur Ubuntu, avec deux tests optionnels ignorés de chaque côté. Le banc AVPlayer du Mac Intel a mesuré des images distinctes et du son après la reprise. Sur Windows et Linux x64, les applications produites ont lu la chaîne HLS puis une bande-annonce distincte. [Cœur Linux](https://github.com/M4D135/FluxIPTV/actions/runs/48986424310/job/150671029807) · [AVPlayer](https://github.com/M4D135/FluxIPTV/actions/runs/48986424310/job/150671029510) · [Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/48986459582).

### Dernier contrôle des flèches du guide

En fenêtre active sur Mac Intel, une rafale Gauche puis Droite pouvait prendre deux fois pour origine la même émission. La trace enregistre le changement de sélection logique alors que le premier répondeur annonce encore l’ancienne case. La révision `2b32707` suit la dernière destination demandée pendant cet intervalle. Le banc envoie sept flèches consécutives suivies d’Entrée et vérifie les sept destinations dans leur ordre, puis le titre de la fiche. Cette séquence échouait avant le correctif. Elle passe sur Mac Apple Silicon et lors du [contrôle ciblé Intel](https://github.com/M4D135/FluxIPTV/actions/runs/48996848153/job/150703998057). Le clic sur une émission d’une autre chaîne après la flèche a également été vérifié sur Mac. Sur tvOS 27.2, les quatre parcours du bandeau et du guide passent en 69,2 s sur cette révision.

Sur `9746be8`, la classe intégrale de 106 méthodes a donné 95 réussites dès la première tentative et 11 méthodes conditionnelles ignorées sur chacun des deux simulateurs tvOS. Sur Apple Silicon 27.2, elle a duré 43 min 52 s. Sur Intel 26.5, les trois groupes ont terminé sans échec, y compris les parcours de l’épisode courant et de la sélection d’un autre épisode. [Groupe 1](https://github.com/M4D135/FluxIPTV/actions/runs/48988771728/job/150679860907) · [Groupe 2](https://github.com/M4D135/FluxIPTV/actions/runs/48988771728/job/150679860995) · [Groupe 3](https://github.com/M4D135/FluxIPTV/actions/runs/48988771728/job/150679861122).

Les cinq paquets personnels et Store Apple ont été reconstruits à partir de `2b32707`. Les paquets Android, Windows, Linux et web conservent les ressources de `424eda3`. Le lanceur LG ouvre le site publié. La PR reste en brouillon pendant la qualification matérielle.

Le contrôle intégral de `2b32707` sur Mac Intel a validé 92 scènes et produit 95 captures PNG. Sur un premier passage, le contrôle du repli d’une colonne s’était arrêté avant d’atteindre le guide. Au deuxième passage sur le même code, la colonne s’est repliée en 5,03 secondes. Les sept flèches ont suivi les sept programmes attendus et les huit fermetures de fiche ont chacune rendu une seule flèche au guide. [Parcours intégral Mac](https://github.com/M4D135/FluxIPTV/actions/runs/48996835489/job/150709199387) · [Captures](https://github.com/M4D135/FluxIPTV/actions/runs/48996835489/artifacts/16628145571).

Sur la fixture de reprise vidéo, l’installation d’une deuxième sonde audio sur le même élément pouvait remettre l’horloge du banc à zéro. L’incident a été reproduit en fenêtre avec 11 images différentes et du son. Le banc de `ead0873` conserve sa sonde avant et après le plein écran. À chaque mesure, il exige toujours trois images différentes, des horodatages qui progressent et de nouveaux blocs audio audibles. En fenêtre, la deuxième mesure tardive a observé trois images de 8,917 à 9,083 secondes et un nouveau bloc audio. Les sources livrées dans l’application sont celles de `2b32707`.
