# Fluidité de Dock IPTV sur Apple TV HD — analyse de référence

## Conclusion et portée

**Les premiers travaux à qualifier sont la cohérence du défilement/focus des catalogues, l'isolation du focus de zapping et la construction des fiches.** Le code a déjà reçu plusieurs optimisations importantes ; les refaire ne répondrait pas aux défauts restants. Les preuves correspondantes sont détaillées dans les sections 1 à 3 et dans [les cinq tests tvOS](tests-tvos.md).

Référence unique : **`99f433151bc1d3009e04996ac6b07f47445dec97`**, commit demandé sur `work/fluxiptv-web`. Les liens `fichier:ligne` visent tous ce commit. La mention de version 0.9.56 provient de la consigne ; ce rapport ne tire aucune conclusion sur les travaux ultérieurs de 0.9.57. Le matériel cible demandé est l'Apple TV HD, A8, 1080p, 50 Hz. Les cinq échecs fournis concernent un simulateur Apple TV 4K, tvOS 27.2 : ces deux contextes ne sont pas assimilés.

**Lecture statique et contrôle textuel des propositions seulement.** Aucun lancement Xcode, test tvOS, relevé Instruments, capture comparative ni mesure sur A8 n'a été exécuté ici. Les nombres d'échec viennent de `CONSIGNE.md` ; les nombres de performance historiques viennent des sources citées. Les gains sont donc attendus et conditionnels, jamais mesurés après ces propositions. Les diffs sont inclus dans les rapports pour revue ; aucune modification d'application n'est effectuée.

Les mêmes dimensions, le cadre rouge, les effets demandés et le parcours Retour doivent être conservés. Le profil automatique est déjà **Qualité**, y compris sur Apple TV HD ; le flou système plein écran est déjà exclu sur les générations antérieures à 11. Baisser la qualité ne constitue donc pas le correctif proposé ([Sources/FluxIPTVCore/DeviceQuality.swift:53-64](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeviceQuality.swift#L53-L64); [FluxIPTVMac/GlassStyle.swift:396-418](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/GlassStyle.swift#L396-L418); [FluxIPTVMac/ContentView.swift:2223-2231](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L2223-L2231)). La pile de navigation est bornée à 24 étapes ; `back()` et `stopPlayback()` assurent les retours successifs à préserver ([Sources/FluxIPTVCore/NavigationHistory.swift:7-38](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/NavigationHistory.swift#L7-L38); [FluxIPTVMac/ContentView.swift:5629-5705](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5629-L5705)).

## Classement par gain attendu

Le classement privilégie le potentiel visible sur le parcours concerné. Une forte confiance dans un chemin de code n'établit pas son poids dans une saccade. Les quatre dernières lignes sont de petits retraits de travail ; leurs limites évitent de leur attribuer le bénéfice d'un refactoring plus large qui n'est pas livré.

| Rang | Cause et parcours | Gain attendu, condition | Premier changement proposé et preuve |
|---|---|---|---|
| 1 | Coordonnées de repos et frontières entre défilement, montage et focus ; films/séries dans les deux axes, fermeture de fiche, Retour | Élevé sur les sauts et blocages signalés ; gain CPU non établi | Unifier la place utile, demander la bande absente par son identifiant ; prototypes séparés pour repos natif et retour du dock. [FluxIPTVMac/ContinuousCatalogGrid.swift:112-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L112-L165); [FluxIPTVMac/ContentView.swift:780-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L803), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876). |
| 2 | Focus de zapping détenu par l'écran entier | Élevé localement si les compteurs confirment les reconstructions | État observé seulement par la liste et voie de focus silencieuse. [FluxIPTVMac/ContentView.swift:580-587](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L580-L587), [FluxIPTVMac/ContentView.swift:1343-1354](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1343-L1354), [FluxIPTVMac/ContentView.swift:4176-4182](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4176-L4182), [FluxIPTVMac/ContentView.swift:4268-4337](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4268-L4337). |
| 3 | Grandes compositions des fiches et travail de crédits répété | Moyen à élevé pour la première fiche ; petit gain régulier pour les crédits | Limites de type internes et crédits préparés ; le rail série demande encore une isolation plus large. [FluxIPTVMac/MediaDetailPresentation.swift:147-149](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L147-L149), [FluxIPTVMac/MediaDetailPresentation.swift:1513-1540](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1513-L1540), [FluxIPTVMac/MediaDetailPresentation.swift:1738-1769](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1738-L1769), [FluxIPTVMac/MediaDetailPresentation.swift:1850-1876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1850-L1876). |
| 4 | Consultations UI du tampon TS sous le verrou des E/S | Potentiellement élevé sur certains pics pendant une chaîne VLC/TS ; nul hors de ce chemin | Instantané de consultation protégé par un verrou court distinct ; création et arrêt restent synchrones. [FluxIPTVMac/LiveTransportBuffer.swift:47-52](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L47-L52), [FluxIPTVMac/LiveTransportBuffer.swift:104-107](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L104-L107), [FluxIPTVMac/LiveTransportBuffer.swift:124-157](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L124-L157), [FluxIPTVMac/LiveTransportBuffer.swift:277-299](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L277-L299); [FluxIPTVMac/PlaybackController.swift:839-850](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L839-L850), [FluxIPTVMac/PlaybackController.swift:1076-1119](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1076-L1119). |
| 5 | Concurrence des conversions bitmap sur matériel modeste | Moyen si une compétition CPU est mesurée ; peut être nul ou négatif | Expérience à deux conversions, connexions et résolution conservées. [FluxIPTVMac/ArtworkView.swift:120-123](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L120-L123), [FluxIPTVMac/ArtworkView.swift:198-235](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L198-L235). |
| 6 | Identités de focus du guide incluant tout le programme | Faible pour le seul hash ; potentiel plus large du rendu à mesurer | Hash léger, égalité complète conservée ; lignes déjà paresseuses. [FluxIPTVMac/ProgrammeGuideView.swift:51-65](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L51-L65), [FluxIPTVMac/ProgrammeGuideView.swift:240-245](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L240-L245), [FluxIPTVMac/ProgrammeGuideView.swift:327-379](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L327-L379). |
| 7 | Publications redondantes pendant la recherche tapée | Faible pour les gardes ; l'invalidation du vrai texte demeure | Éviter les valeurs identiques sans toucher au moteur ni aux délais. [FluxIPTVMac/IPTVLibrary.swift:543-549](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L543-L549), [FluxIPTVMac/IPTVLibrary.swift:659-689](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L659-L689), [FluxIPTVMac/IPTVLibrary.swift:755-779](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L755-L779). |
| 8 | Réveils à la minute d'étagères non sélectionnées | Faible, concentré autour des changements de minute | Échéancier sans entrées futures pour les autres destinations, sans démontage. [FluxIPTVMac/HomeShelfView.swift:371-378](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L371-L378); [FluxIPTVMac/ContentView.swift:8638-8695](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8638-L8695). |
| 9 | Nouveau scan des genres à l'installation du catalogue | Faible à moyen, une fois par installation selon l'ordre des titres | Utiliser l'index déjà construit. [FluxIPTVMac/IPTVLibrary.swift:693-710](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L693-L710), [FluxIPTVMac/IPTVLibrary.swift:948-953](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L948-L953), [FluxIPTVMac/IPTVLibrary.swift:1219-1236](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1219-L1236). |

## Optimisations historiques relues avant les propositions

Les diffs complets des trois commits demandés ont été relus. Les preuves ci-dessous sont celles de leur état encore présent au commit de référence, afin de ne pas confondre une ancienne optimisation avec une proposition nouvelle.

| Commit relu | Acquis toujours présents et preuves à `99f4331` | Conséquence |
|---|---|---|
| [`6c27b8b`](https://github.com/M4D135/FluxIPTV/commit/6c27b8bb3777d5867f4d9645738f1e6e2588037f) | Focus de catalogue non publié et lecteurs locaux ; progression séparée dans `PlaybackProgress` ; recherche différée hors MainActor. [FluxIPTVMac/IPTVLibrary.swift:157-162](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L157-L162), [FluxIPTVMac/IPTVLibrary.swift:659-689](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L659-L689), [FluxIPTVMac/IPTVLibrary.swift:755-779](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L755-L779); [FluxIPTVMac/ContentView.swift:92-125](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L92-L125), [FluxIPTVMac/ContentView.swift:1367-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1367-L1397); [FluxIPTVMac/PlaybackController.swift:53-64](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L53-L64). | Étendre l'isolation là où elle manque, au lieu de recommander encore de dépublier le focus ordinaire ou de sortir la recherche du fil principal. |
| [`21ce2f6`](https://github.com/M4D135/FluxIPTV/commit/21ce2f6d5f74fd1ff902977e72b17f972a502e01) | `DeskTopBandChooser` évite les essais de champs UIKit par `ViewThatFits` ; registre de cellules par compteurs non observés ; guide indexé. [FluxIPTVMac/ContentView.swift:41-60](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L41-L60), [FluxIPTVMac/ContentView.swift:164-195](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L164-L195); [Sources/FluxIPTVCore/ProgrammeGuide.swift:32-102](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/ProgrammeGuide.swift#L32-L102); [SUIVI.md:458-477](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/SUIVI.md#L458-L477). | Conserver ces frontières. Une cellule reconstruite peut apparaître avant la disparition de son ancienne occurrence : ne pas revenir à un ensemble. |
| [`b283721`](https://github.com/M4D135/FluxIPTV/commit/b283721e679913208205b8074cb0c533359270b2) | Égalité rapide d'une même fenêtre de catalogue ; géométrie pointeur silencieuse hors mode souris ; reconnaissance du maintien centralisée ; bitmaps préparés hors fil principal, cache tvOS 144 Mio, six connexions, préchargement après 180 ms. [Sources/FluxIPTVCore/CatalogIndex.swift:80-96](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/CatalogIndex.swift#L80-L96); [FluxIPTVMac/TVPointer.swift:300-355](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L300-L355), [FluxIPTVMac/TVPointer.swift:2237-2270](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L2237-L2270); [FluxIPTVMac/ArtworkView.swift:120-157](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L120-L157), [FluxIPTVMac/ArtworkView.swift:178-254](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L178-L254). | Ni nouveau cache général ni décodage hors main à proposer comme absents. Le repos par bandes existe déjà mais ses coordonnées et son articulation avec UIKit restent à qualifier. [FluxIPTVMac/ContinuousCatalogGrid.swift:104-167](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L104-L167). |

Les mesures consignées après le deuxième lot étaient **historiques**, sur Apple TV HD tvOS 26.6.1, Release, 50 Hz, avec XCTest : pire intervalle des déplacements 559→220 ms, ouverture de fiche 1 000→826 ms, Retour 1 290→552 ms. Ce sont les résultats de cette comparaison antérieure, pas des mesures de `99f4331` réalisées ici ([SUIVI.md:462-477](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/SUIVI.md#L462-L477)). De même, les 35,8→9,9 milliards d'instructions et 6,4→4,4 s du catalogue simulé ne sont pas des nombres de l'A8 physique ([SUIVI.md:26-52](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/SUIVI.md#L26-L52)).

## 1. Catalogues et Retour : même origine que les cinq tests

La première divergence est localisée : le repos SwiftUI travaille avec `context.containerSize`, mais `FluxStripList.frame`, utilisé par `anchor` et `reveal`, prend `UIScrollView.bounds`. Le décalage est déjà normalisé avec l'inset de début, tandis que son plafond utilise la hauteur non corrigée. Avec les valeurs fournies, 683−658 et 641−616 valent tous deux 25 points ; l'explication est cohérente, mais les insets de cette exécution n'ont pas été enregistrés ici ([FluxIPTVMac/ContinuousCatalogGrid.swift:112-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L112-L165)). Le **diff A** et les contrôles de coordonnées des deux axes figurent dans [tests-tvos.md, proposition A](tests-tvos.md#proposition-a--utiliser-la-place-utile-sur-les-deux-axes).

Les listes sont déjà paresseuses, par rangées ou colonnes. `reveal == true` indique qu'un décalage a été demandé ou jugé assez proche ; ce booléen ne prouve ni montage, ni visibilité, ni focus réel. Le repli par identifiant de bande existe, tout comme les quinze tentatives de `holdRemote` : il faut corriger leur contrat, sans les décrire comme absents ([FluxIPTVMac/ContinuousCatalogGrid.swift:53-80](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L53-L80), [FluxIPTVMac/ContinuousCatalogGrid.swift:154-166](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L154-L166); [FluxIPTVMac/ContentView.swift:780-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L803), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876)). Le **diff C** conserve la politique directionnelle et emprunte le repli existant quand la carte visée n'est pas montée ; il ne promet pas de réparer un callback qui ne serait jamais reçu. Voir [le diagnostic des cartes 45 et 100](tests-tvos.md).

La rangée coupée après deux Bas demande un diagnostic distinct du plafond de fin de contenu : la sélection native suppose actuellement que le scroll repose déjà par bandes entières. **B** propose une vérification locale à la fin de l'animation, à retenir seulement si la trace la justifie et sans seconde secousse. **D** protège la restitution explicite contre un focus temporaire de recherche ; le scénario réel fait Bas tenu puis Haut bref. Les diffs complets, leurs limites et les assertions inchangées sont dans l'autre rapport ([FluxIPTVMac/ContentView.swift:1195-1218](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1195-L1218), [FluxIPTVMac/ContentView.swift:1378-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1378-L1397); [FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924); [Tests/Native/TVRemoteNavigationTests.swift:3493-3548](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3493-L3548), [Tests/Native/TVRemoteNavigationTests.swift:3704-3739](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3704-L3739)).

**Mesure :** commencer par les cinq tests sans changer leurs destinations, leurs tolérances ni leurs contrôles de focus. Puis étendre le parcours de cadence aux mêmes longues promenades sur l'A8, deux axes, dock montré/caché, et Retour film → fiche → catalogue. Compter les voies native/silencieuse/non montée et les demandes de défilement ; une correction fonctionnelle n'est pas à elle seule une preuve de gain CPU. Les compteurs existent et la mesure d'affichage est détaillée plus bas ([FluxIPTVMac/ContentView.swift:1347-1349](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1347-L1349), [FluxIPTVMac/ContentView.swift:7888-7893](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7888-L7893); [Tests/Native/TVDisplayPerformance.swift:59-77](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L77), [Tests/Native/TVDisplayPerformance.swift:97-115](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L115); [Tests/Native/TVRemoteNavigationTests.swift:2330-2398](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2330-L2398)).

## 2. Zapping : le focus du zapping redessine l'écran propriétaire

**Gain attendu : élevé dans la liste de zapping si les compteurs confirment les reconstructions du lecteur ; faible hors de ce parcours. Confiance : forte sur le mécanisme, amplitude à mesurer.**

Les cinq propriétés `zapFocusID`, `zapKeyboard`, `zapListTask`, `zapFocusRequest` et `zapNativeFocus` sont des `@State` de `FluxScreen` ([FluxIPTVMac/ContentView.swift:580-587](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L580-L587)). Une ligne native modifie focus réel, requête, sélection puis minuterie ([FluxIPTVMac/ContentView.swift:4176-4182](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4176-L4182), [FluxIPTVMac/ContentView.swift:4217-4224](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4217-L4224)) ; le parcours logique modifie clavier, sélection et minuterie ([FluxIPTVMac/ContentView.swift:4250-4265](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4250-L4265)). Le `body` racine, instrumenté par `FluxProbe.hit("screen")`, dépend de l'état de cet écran ([FluxIPTVMac/ContentView.swift:1006-1022](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1006-L1022)). La liste n'est qu'une propriété calculée de cet écran ; `zapRow` relit ce même focus ([FluxIPTVMac/ContentView.swift:4268-4273](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4268-L4273), [FluxIPTVMac/ContentView.swift:4375-4393](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4375-L4393)). Une nouvelle sélection invalide donc le propriétaire de tout le lecteur alors que le changement visuel concerne les lignes sélectionnées, le défilement et éventuellement une nouvelle fenêtre de 60 chaînes.

Un deuxième chemin doit être traité dans le même lot : `nativeFocusMoved(to:)` laisse les identifiants `zap-…` tomber dans le cas général `focusID = id` ([FluxIPTVMac/ContentView.swift:1343-1354](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1343-L1354)). Ce setter appelle `selectionChanged()`, qui incrémente `selectionEpoch`, explicitement lu par le `body` ([FluxIPTVMac/ContentView.swift:344-351](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L344-L351), [FluxIPTVMac/ContentView.swift:371-375](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L371-L375), [FluxIPTVMac/ContentView.swift:1006-1009](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1006-L1009)). Isoler uniquement `zapFocusID` laisserait donc subsister des reconstructions. Le focus natif est déjà détenu par `ContentView` et transmis à l'écran équatable ; ce mécanisme doit être conservé ([FluxIPTVMac/ContentView.swift:208-222](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L208-L222)).

Il ne faut pas attribuer ce coût à 24 665 vues simultanées : la fenêtre est déjà de 60 éléments et le contenu est un `LazyVStack` ([FluxIPTVMac/ContentView.swift:4271-4273](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4271-L4273), [FluxIPTVMac/ContentView.swift:4298-4303](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4298-L4303)). Les changements de page à 60 titres recréent volontairement la liste pour ne pas hériter d'un décalage hors de la catégorie suivante ([FluxIPTVMac/ContentView.swift:4306-4309](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4306-L4309)).

### Correctif proposé, complet et applicable au snapshot

Conserver le panneau et ses fonctions, mais déplacer les cinq valeurs dans une classe `FluxZapState`, détenue par `@State` et observée uniquement par `FluxZapReader`. Seule la sélection dessinée est publiée ; les requêtes, acquittements de focus, mode clavier et tâches restent des valeurs non observées. Les petites propriétés calculées conservent les appels existants et l'initialiseur de fixture initialise le nouvel état. La visibilité du panneau et son origine restent dans `FluxScreen`, car ouvrir/fermer le panneau change réellement la composition du lecteur.

Une branche tvOS limitée aux identifiants de lignes appartenant à la tranche courante évite aussi `selectionEpoch`. Elle reproduit la mise à jour du focus logique, de sa valeur déjà traitée, du compteur de mouvements silencieux, du focus système et du pointeur. Le principe reprend les mouvements de catalogue/accueil déjà silencieux ([FluxIPTVMac/ContentView.swift:1367-1390](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1367-L1390), [FluxIPTVMac/ContentView.swift:8203-8215](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8203-L8215)). Elle n'envoie pas de `scrollTo` au lecteur de défilement du catalogue : la ligne native suit déjà le focus et la liste de chaînes conserve ses propres demandes de défilement aux changements de fenêtre ([FluxIPTVMac/ContentView.swift:780-785](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L785), [FluxIPTVMac/ContentView.swift:4146-4171](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4146-L4171), [FluxIPTVMac/ContentView.swift:4309-4312](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4309-L4312), [FluxIPTVMac/ContentView.swift:4366-4371](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4366-L4371)). La sélection de chaîne reste acquittée par `zapRowFocused`, y compris sa garde contre un focus provisoire pendant une demande.

Le diff suivant a été généré depuis une copie séparée, puis contrôlé par `git apply --check` contre le commit de référence, avec résultat 0. Le dépôt source reste inchangé. Cela vérifie les contextes textuels, **pas** la compilation Swift, l'isolation d'acteurs ni le comportement de SwiftUI/tvOS.

```diff
diff --git a/FluxIPTVMac/ContentView.swift b/FluxIPTVMac/ContentView.swift
--- a/FluxIPTVMac/ContentView.swift
+++ b/FluxIPTVMac/ContentView.swift
@@ -120,6 +120,28 @@
 /// A view that shows the selection, rebuilt when it changes.
 private struct FluxBrowseReader<Content: View>: View {
     @ObservedObject var selection: FluxBrowseSelection
+    @ViewBuilder let content: () -> Content
+
+    var body: some View { content() }
+}
+
+/// Held by the screen, observed only by the channel list. Requests, native
+/// acknowledgements and the timer do not change what the list draws.
+@MainActor private final class FluxZapState: ObservableObject {
+    @Published var focusID: String?
+    var keyboard: Bool
+    var listTask: Task<Void, Never>?
+    var focusRequest: String?
+    var nativeFocus: String?
+
+    init(focusID: String? = nil, keyboard: Bool = false) {
+        self.focusID = focusID
+        self.keyboard = keyboard
+    }
+}
+
+private struct FluxZapReader<Content: View>: View {
+    @ObservedObject var state: FluxZapState
     @ViewBuilder let content: () -> Content
 
     var body: some View { content() }
@@ -578,13 +600,31 @@
     }
     // Channel list over the picture, to change channel without leaving it.
     @State private var zapListVisible = false
-    @State private var zapFocusID: String?
-    @State private var zapKeyboard = false
-    @State private var zapListTask: Task<Void, Never>?
+    @State private var zapState = FluxZapState()
+    private var zapFocusID: String? {
+        get { zapState.focusID }
+        nonmutating set {
+            if zapState.focusID != newValue { zapState.focusID = newValue }
+        }
+    }
+    private var zapKeyboard: Bool {
+        get { zapState.keyboard }
+        nonmutating set { zapState.keyboard = newValue }
+    }
+    private var zapListTask: Task<Void, Never>? {
+        get { zapState.listTask }
+        nonmutating set { zapState.listTask = newValue }
+    }
     /// Channel of the list whose row is asked to take the remote.
-    @State private var zapFocusRequest: String?
+    private var zapFocusRequest: String? {
+        get { zapState.focusRequest }
+        nonmutating set { zapState.focusRequest = newValue }
+    }
     /// Channel of the row that really has it, told by the row itself.
-    @State private var zapNativeFocus: String?
+    private var zapNativeFocus: String? {
+        get { zapState.nativeFocus }
+        nonmutating set { zapState.nativeFocus = newValue }
+    }
     /// The key Chaînes opened the list: its commands return when it closes.
     @State private var zapOpenedFromKey = false
     @State private var keyboardPointer: CGPoint?
@@ -634,8 +674,7 @@
             fixturePictureStandIn = true
             _page = State(initialValue: .player)
             _zapListVisible = State(initialValue: true)
-            _zapKeyboard = State(initialValue: true)
-            _zapFocusID = State(initialValue: fixtureSelection?.id)
+            _zapState = State(initialValue: FluxZapState(focusID: fixtureSelection?.id, keyboard: true))
         }
         if fixtureHome { _page = State(initialValue: .home) }
         if let fixtureZone {
@@ -1344,7 +1383,10 @@
             #if os(tvOS)
             // A move of the remote is one update of the screen: what follows
             // the selection is set with it, not after it.
-            if page == .catalogue, !pendingBrowseRestore, let item = visibleSlice.item(id: id) {
+            if page == .player, zapListVisible, id.hasPrefix("zap-"),
+               visibleSlice.item(id: String(id.dropFirst("zap-".count))) != nil {
+                moveQuietlyInZapList(to: id)
+            } else if page == .catalogue, !pendingBrowseRestore, let item = visibleSlice.item(id: id) {
                 if movesQuietly(to: id) { FluxProbe.hit("move-quiet"); moveQuietly(to: item) }
                 else { FluxProbe.hit("move-loud"); revealCatalogItem(id); setPreview(item); focusID = id }
             } else if showsHome, let tile = HomeTileFocus(id), let from = focusID, from == browse.handledFocusID,
@@ -4170,6 +4212,22 @@
         guard zapListVisible, zapFocusRequest == id else { return }
         systemFocus = "zap-\(id)"
     }
+    /// The native row already brings its own list into view. Mirror the
+    /// logical focus and the pointer without rebuilding the player or
+    /// asking the unrelated catalogue scroll view to follow that row.
+    private func moveQuietlyInZapList(to id: String) {
+        browse.focusID = id
+        browse.handledFocusID = id
+        browse.movedQuietly()
+        browse.changed()
+        if systemFocus != id { systemFocus = id }
+        let part = deskZone(of: id)
+        if litPart != part { litPart = part }
+        FluxPointerTargets.shared.focusedID = id
+        #if FLUX_CATALOG_UI_TESTING
+        FluxPointerState.shared.benchFocus = id
+        #endif
+    }
     /// A row says that it has the remote, or that it lost it: the channel
     /// under the remote is the one OK will show. While a row is awaited, the
     /// one the system falls back on is not a choice.
@@ -4266,6 +4324,9 @@
     }
 
     private var zapList: some View {
+        FluxZapReader(state: zapState) { zapListContents }
+    }
+    private var zapListContents: some View {
         let playingID = zapPlayingID
         let anchor = zapFocusID ?? playingID
         let size = 60
```

Les corps d'ouverture, fermeture, catégorie, sélection/lancement, Retour, demande de focus et minuterie de douze secondes restent identiques. La fenêtre de soixante titres, la géométrie, les couleurs de sélection, l'animation de 0,24 s et les identifiants de focus/accessibilité ne changent pas ([FluxIPTVMac/ContentView.swift:4127-4337](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4127-L4337), [FluxIPTVMac/ContentView.swift:4391-4417](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4391-L4417)). Le changement d'une catégorie, le début d'une lecture et la première entrée dans une autre zone peuvent toujours reconstruire l'écran ; le but est de retirer les invalidations propres à chaque déplacement entre lignes, pas de supprimer les mises à jour utiles.

### Mesure et garde fonctionnelle

Réutiliser `testZappingKeepsTheRemoteOnTheWatchedChannel` ([Tests/Native/TVRemoteNavigationTests.swift:3268](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3268)), puis créer une phase de mesure de la liste à catégorie fixe, avec les sondes déjà présentes dans `FluxScreen.body` et la sonde de pauses ([FluxIPTVMac/ContentView.swift:1007](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1007), [Tests/Native/TVDisplayPerformance.swift:59-77](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L77)). Comparer `probes.screen` par déplacement après ouverture, pauses et CPU avec exactement les mêmes lignes et gestes ; aucune valeur n'a été mesurée ici. Le banc automatique actuel requiert une extension de scénario.

Vérifier sur tvOS le focus réel et la sélection rouge, le franchissement des lignes 60/61 dans les deux sens, une chaîne courante éloignée, le passage à une catégorie plus courte, la sélection qui change effectivement la chaîne, l'expiration du minuteur et Retour depuis une ouverture par l'image ou par la touche Chaînes. Vérifier également que les requêtes tardives ne reprennent pas le focus après fermeture. Les lecteurs `FluxBrowseReader` doivent continuer à exposer le focus logique aux sondes ; le test doit comparer le focus natif, pas seulement la valeur publiée. Une passe macOS assure que clavier et survol gardent le défilement existant. Aucun de ces parcours n'a été exécuté dans cette analyse.

## 3. Fiches film et série : construction et recalculs locaux

**Priorité attendue : élevée pour la première ouverture ; confiance moyenne sur le gain actuel.** L'historique attribue 28 % du délai de première fiche à l'instanciation des types génériques, et le reste à la construction SwiftUI ([SUIVI.md:477](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/SUIVI.md#L477)). Il faut le reprofiler : la fiche a changé depuis. Le code courant compose encore, dans un seul type de vue de fiche, commandes, synopsis mesuré, distribution et média ([FluxIPTVMac/MediaDetailPresentation.swift:1513-1540](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1513-L1540), [FluxIPTVMac/MediaDetailPresentation.swift:1580-1661](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1580-L1661)). Le parent possède bien une limite `deskBoxed`, mais seulement après `MediaDetailPresentation`, pas entre ces grands sous-ensembles ([FluxIPTVMac/ContentView.swift:2473-2487](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L2473-L2487)). Le rail série et la colonne d'information sont construits dans la même composition ([FluxIPTVMac/MediaDetailPresentation.swift:1738-1769](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1738-L1769)).

**Correctif proposé.** Commencer par des limites de type internes aux grands sous-ensembles, sans modifier leurs dimensions, leurs identités, leurs transitions ni leurs contrôles. `deskBoxed()` a précisément cet usage dans le dépôt ([FluxIPTVMac/GlassStyle.swift:101-111](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/GlassStyle.swift#L101-L111)). Le diff complet de cette première expérience est regroupé à la fin de cette section avec la préparation des crédits.

Ce changement réduit la taille des types assemblés par le parent ; il n'empêche pas, à lui seul, les sous-vues d'être évaluées. Si les piles montrent surtout des évaluations répétées et peu de métadonnées génériques, extraire de vraies sous-vues à entrées immuables plutôt que multiplier les `AnyView`. Ne pas préconstruire la fiche sur l'accueil : déplacer son coût vers le démarrage n'est pas une amélioration démontrée.

**Mesure.** Le banc existant ouvre un film, le lit puis revient, exactement les phases utiles à cette expérience ([Tests/Native/TVRemoteNavigationTests.swift:2330-2396](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2330-L2396)). Comparer la première ouverture par lancement et une seconde ouverture ajoutée au parcours ; ne pas agréger les deux. Comparer les passes sans échantillonnage, puis une passe diagnostique `--stacks` pour la part des métadonnées génériques et de construction. Le nommage des piles se fait par le script existant ([scripts/name-tvos-display-stacks.py:1-8](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L1-L8), [scripts/name-tvos-display-stacks.py:65-83](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L65-L83)). Vérifier les mêmes rectangles, textes, commandes, cadre rouge et trajet Retour ; ni réduction de synopsis ni retrait de distribution.

### La fiche série garde des invalidations plus larges que les cartes du catalogue

**Priorité attendue : moyenne à élevée dans une grande série ; confiance élevée sur le travail répété, moyenne sur son poids.** Un changement de focus met à jour `focusedID`, et, pour un épisode, `selectedEpisodeID`, dans la fiche entière ([FluxIPTVMac/MediaDetailPresentation.swift:254-275](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L254-L275)). Lorsque ces onglets sont réévalués, chacun recompte ses épisodes vus avec `filter(...).count` ; les cartes d'épisodes n'ont pas la protection `FluxStable` des catalogues ([FluxIPTVMac/MediaDetailPresentation.swift:1850-1876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1850-L1876), [FluxIPTVMac/MediaDetailPresentation.swift:2005-2098](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L2005-L2098) contre [FluxIPTVMac/ContentView.swift:3771-3784](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L3771-L3784)). Le rail est **déjà paresseux** : son problème n'est pas une construction de tous les épisodes d'emblée ([FluxIPTVMac/MediaDetailPresentation.swift:1955-1958](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1955-L1958)). La sélection et le numéro de secours utilisent des parcours linéaires d'épisodes, répétés par les cartes visibles ([FluxIPTVMac/MediaDetailPresentation.swift:140-141](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L140-L141), [FluxIPTVMac/MediaDetailPresentation.swift:1993-1994](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1993-L1994), [FluxIPTVMac/MediaDetailPresentation.swift:2005-2012](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L2005-L2012)).

**Correctif proposé.** Le premier petit correctif ci-dessous normalise les crédits lors de la construction de la valeur de fiche ; son comportement reste à compiler et qualifier. Pour traiter ensuite les invalidations du rail, étendre aux cartes d'épisodes l'isolation déjà appliquée aux cartes catalogue, avec une clé qui contient toutes leurs valeurs graphiques (épisode, sélection, focus, histoire, numéro, image, texte affiché, couleur et réduction des animations). Garder les actions hors de la partie figée, afin que `startPlayback()` lise la sélection actuelle. Ce découpage supplémentaire reste à écrire et profiler ; le patch concret de cette analyse ne prétend pas résoudre tout le rail. Les statistiques des saisons devraient également être recalculées seulement quand leurs épisodes ou l'historique changent ([FluxIPTVMac/MediaDetailPresentation.swift:1875](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1875), [FluxIPTVMac/MediaDetailPresentation.swift:2005-2098](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L2005-L2098)).

Une amélioration plus petite, indépendante du découpage, évite de refaire plusieurs fois les crédits d'une même fiche. `titleCredits` reconstruit actuellement les personnes et refait leur fusion à chaque lecture ([FluxIPTVMac/MediaDetailPresentation.swift:147-149](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L147-L149)), et les appelle depuis le corps, la distribution et l'équipe ([FluxIPTVMac/MediaDetailPresentation.swift:245](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L245), [FluxIPTVMac/MediaDetailPresentation.swift:1000-1004](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1000-L1004), [FluxIPTVMac/MediaDetailPresentation.swift:1530](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1530), [FluxIPTVMac/MediaDetailPresentation.swift:1667](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1667)). La fusion normalise et déduplique effectivement les noms ([Sources/FluxIPTVCore/IPTVModels.swift:136-174](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/IPTVModels.swift#L136-L174)). La préparer lors de la construction de la valeur de fiche conserve le recalcul quand le parent reçoit de nouveaux détails. Le diff regroupé ci-dessous reste à qualifier, et ne constitue pas un cache permanent entre plusieurs constructions de cette valeur.

**Mesure.** Dupliquer la séquence de mesure existante pour une fiche série ; plusieurs saisons, une saison longue, déplacements le long du rail, changement de saison et Retour. Ajouter des compteurs de corps de fiche, onglet et face d'épisode, car le compteur `sleeve` du catalogue ne les couvre pas ([FluxIPTVMac/ContentView.swift:3784](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L3784) ; [Tests/Native/TVDisplayPerformance.swift:113-115](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L113-L115)). La sonde fournit p95/p99/max, rafraîchissements manqués, état thermique et mémoire ([Tests/Native/TVDisplayPerformance.swift:97-122](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L122)). Rejouer les tests de retour série déjà présents, notamment `testSeriesFicheDefaultsToFirstEpisodeAndChangesSeason` et `testSeriesFicheColumnsOpenOnWhatIsSelected` ([Tests/Native/TVRemoteNavigationTests.swift:2030](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2030), [Tests/Native/TVRemoteNavigationTests.swift:2072](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2072)). Aucun gain en millisecondes n'est établi ici.

### Diff proposé pour les fiches

```diff
diff --git a/FluxIPTVMac/MediaDetailPresentation.swift b/FluxIPTVMac/MediaDetailPresentation.swift
--- a/FluxIPTVMac/MediaDetailPresentation.swift
+++ b/FluxIPTVMac/MediaDetailPresentation.swift
@@ -110,7 +110,7 @@
         self.favorite = favorite
         self.isFavorite = isFavorite
         self.remoteEvent = remoteEvent
-        self.credits = credits
+        self.credits = credits.fillingMissing(from: IPTVTitleCredits(details: details))
         self.initialSeasons = initialSeasons
         self.initialSeasonNumber = initialSeasonNumber
         self.initialEpisodeID = initialEpisodeID
@@ -144,9 +144,7 @@
         let value = details.synopsis?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
         return value.isEmpty ? InterfaceLanguage.text("Aucune description fournie pour ce titre.") : value
     }
-    private var titleCredits: IPTVTitleCredits {
-        credits.fillingMissing(from: IPTVTitleCredits(details: details))
-    }
+    private var titleCredits: IPTVTitleCredits { credits }
     private var metadata: String {
         [details.year, details.duration, details.genre].compactMap { value in
             guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, text != "0" else { return nil }
@@ -1523,12 +1521,12 @@
             }
             .deskFocusSection()
             HStack(alignment: .top, spacing: gap) {
-                filmInformation
-                filmMedia.frame(width: mediaWidth)
+                filmInformation.deskBoxed()
+                filmMedia.frame(width: mediaWidth).deskBoxed()
             }
             .frame(maxHeight: .infinity)
             if !titleCredits.cast.isEmpty {
-                filmCastStrip.frame(height: min(Desk.tv(240), max(Desk.tv(154), sheet.height * 0.21)))
+                filmCastStrip.frame(height: min(Desk.tv(240), max(Desk.tv(154), sheet.height * 0.21))).deskBoxed()
             }
             controlsHint
         }
@@ -1749,6 +1747,7 @@
             HStack(alignment: .top, spacing: Desk.tv(26)) {
                 seriesInformation
                     .frame(maxWidth: Desk.tv(900), maxHeight: .infinity, alignment: .topLeading)
+                    .deskBoxed()
                 MediaDetailCaseArtwork(item: item, year: caseYear, expanded: expanded, hero: hero, showsFormat: false, sideMargin: 0)
                     .frame(maxWidth: .infinity, maxHeight: .infinity)
             }
@@ -1756,8 +1755,8 @@
             // One part for the remote, whichever tab it comes up from.
             .deskFocusSection()
             VStack(alignment: .leading, spacing: 0) {
-                seasonTabs.frame(height: tabs).deskFocusSection()
-                episodeRail.frame(height: rail).deskFocusSection()
+                seasonTabs.frame(height: tabs).deskFocusSection().deskBoxed()
+                episodeRail.frame(height: rail).deskFocusSection().deskBoxed()
             }
             // The lines go to the edges of the screen, and keep their own room below.
             .padding(.horizontal, -Self.lineBleed).padding(.bottom, -Self.lineInset)
```

## 4. Chaînes TS : le tampon TS peut faire attendre le fil principal sur les entrées/sorties

**Gain attendu : potentiellement élevé sur les pics à l'ouverture, au zapping et au Retour d'une chaîne VLC en TS ; aucune portée démontrée pour HLS/AVPlayer ou les défilements hors lecture. Confiance : forte sur le chemin d'attente, fréquence réelle non mesurée.**

Le contrôleur crée `LiveTransportBuffer` directement dans `startVLCIfReady`, pour le seul chemin direct VLC + extension TS ([FluxIPTVMac/PlaybackController.swift:839-850](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L839-L850)). Son stockage initialise jusqu'à 32 Mio de `Data`, puis crée un fichier anonyme ([FluxIPTVMac/LiveTransportBuffer.swift:241-252](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L241-L252)). La création est synchrone dans ce contrôleur annoté MainActor ; son moniteur est aussi explicitement sur MainActor ([FluxIPTVMac/PlaybackController.swift:109-110](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L109-L110), [FluxIPTVMac/PlaybackController.swift:954-963](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L954-L963)).

Le risque le plus net n'est pas seulement cette allocation :

- `arrival` et `available` prennent `condition`, le verrou commun du tampon ([FluxIPTVMac/LiveTransportBuffer.swift:47-52](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L47-L52), [FluxIPTVMac/LiveTransportBuffer.swift:104-107](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L104-L107)).
- Le moniteur principal lit `arrival` et la plage capturée ([FluxIPTVMac/PlaybackController.swift:1076](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1076), [FluxIPTVMac/PlaybackController.swift:1089](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1089), [FluxIPTVMac/PlaybackController.swift:1119](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1119), [FluxIPTVMac/PlaybackController.swift:1346-1349](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1346-L1349)).
- Le producteur tient **ce même verrou** pendant l'indexation, la copie mémoire, la consultation de capacité libre et `pwrite` ([FluxIPTVMac/LiveTransportBuffer.swift:124-157](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L124-L157), [FluxIPTVMac/LiveTransportBuffer.swift:262-299](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L262-L299)). La lecture différée le tient aussi pendant `pread` ([FluxIPTVMac/LiveTransportBuffer.swift:357-380](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L357-L380), [FluxIPTVMac/LiveTransportBuffer.swift:313-327](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L313-L327)).
- L'arrêt du lecteur appelle `transportReader.close()` puis `transportBuffer.stop()` synchroniquement ([FluxIPTVMac/PlaybackController.swift:1548-1549](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1548-L1549)). Ces deux chemins attendent ce verrou ; `stop()` ferme ensuite le stockage ([FluxIPTVMac/LiveTransportBuffer.swift:71-80](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L71-L80), [FluxIPTVMac/LiveTransportBuffer.swift:351-354](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L351-L354)). Le changement d'écran attend `playback.stop()` ([FluxIPTVMac/ContentView.swift:5678-5686](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5678-L5686)).

Ainsi, des E/S lancées par les autres fils peuvent quand même retenir le fil de l'interface par contention. La borne actuelle de 64 Kio limite le travail d'indexation par section critique, **pas** la latence d'un appel disque ([FluxIPTVMac/LiveTransportBuffer.swift:119-139](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L119-L139), [FluxIPTVMac/LiveTransportBuffer.swift:293](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L293)). Cette borne existe déjà : l'augmenter ou la reproposer ne traite pas la cause.

### Diff minimal proposé : dissocier les consultations UI des E/S

Le premier diff concret porte seulement sur `arrival` et `available`. Un instantané de scalaires et de plage est publié **après** écriture, indexation et éviction cohérentes, sous un verrou distinct très court ; l'UI ne prend plus le verrou qui entoure `pwrite` ou `pread`. Les calculs temporels de `arrival` restent effectués à la consultation. Le lecteur et le stockage gardent leur verrou actuel ([FluxIPTVMac/LiveTransportBuffer.swift:47-52](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L47-L52), [FluxIPTVMac/LiveTransportBuffer.swift:104-115](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L104-L115), [FluxIPTVMac/LiveTransportBuffer.swift:124-157](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L124-L157), [FluxIPTVMac/LiveTransportBuffer.swift:357-380](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L357-L380)).

L'ordre proposé est uniquement verrou E/S → verrou d'instantané ; `inspect()` ne reprend jamais le verrou E/S. La plage disponible devient consultative et peut être ancienne pendant une écriture ou une éviction ; `reader(at:)` reprend le verrou principal et choisit sa position à partir de l'index courant. Il ne faut donc pas traiter cette plage comme une réservation de lecture ([FluxIPTVMac/LiveTransportBuffer.swift:109-116](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L109-L116)). Cette sémantique et l'absence de régression de détection vidéo/fin/refus restent à qualifier. Le diff a passé le contrôle textuel d'application, pas la compilation ni un test concurrent.

```diff
--- a/FluxIPTVMac/LiveTransportBuffer.swift
+++ b/FluxIPTVMac/LiveTransportBuffer.swift
@@ -11,6 +11,38 @@
     }
 
     private let condition = NSCondition()
+    /// A committed readout for the UI, never protected by the I/O lock.
+    private struct Inspection {
+        var bytes: Int64 = 0
+        var refused: Int?
+        var ended = false
+        var programmeSince: TimeInterval?
+        var lastArrival: TimeInterval = 0
+        var namesVideo = false
+        var noVideoPackets = true
+        var available: ClosedRange<Double>?
+    }
+    private let inspectionLock = NSLock()
+    private var inspection = Inspection()
+
+    private func inspect() -> Inspection {
+        inspectionLock.lock(); defer { inspectionLock.unlock() }
+        return inspection
+    }
+
+    /// Called only with `condition` held, after the bytes and index are committed.
+    private func publishInspection() {
+        let range = points.first.flatMap { first -> ClosedRange<Double>? in
+            seconds > first.seconds ? first.seconds...seconds : nil
+        }
+        let next = Inspection(bytes: written, refused: refused, ended: ended,
+                              programmeSince: programmeSince, lastArrival: lastArrival,
+                              namesVideo: videoPID >= 0, noVideoPackets: videoPackets == 0,
+                              available: range)
+        inspectionLock.lock()
+        inspection = next
+        inspectionLock.unlock()
+    }
     private let capacity: Int
     private let storage: Storage
     private var written: Int64 = 0
@@ -45,11 +77,12 @@
         var pictureless = false
     }
     var arrival: Arrival {
-        condition.lock(); defer { condition.unlock() }
+        let current = inspect()
         let now = ProcessInfo.processInfo.systemUptime
-        let runs = programmeSince.map { now - $0 >= 4 && now - lastArrival < 3 } ?? false
-        return Arrival(bytes: written, refused: refused, ended: ended, programme: programmeSince != nil,
-                       namesVideo: videoPID >= 0, pictureless: runs && videoPackets == 0)
+        let runs = current.programmeSince.map { now - $0 >= 4 && now - current.lastArrival < 3 } ?? false
+        return Arrival(bytes: current.bytes, refused: current.refused, ended: current.ended,
+                       programme: current.programmeSince != nil,
+                       namesVideo: current.namesVideo, pictureless: runs && current.noVideoPackets)
     }
 
     init(capacity: Int = Int.max, retention: Double = 900) {
@@ -74,6 +107,7 @@
         storage.close()
         tail = Data()
         points.removeAll()
+        publishInspection()
         condition.broadcast()
         condition.unlock()
         network?.invalidateAndCancel()
@@ -85,7 +119,10 @@
         let status = (response as? HTTPURLResponse)?.statusCode ?? 200
         let accepted = (200...299).contains(status)
         if !accepted {
-            condition.lock(); refused = status; condition.unlock()
+            condition.lock()
+            refused = status
+            publishInspection()
+            condition.unlock()
         }
         completionHandler(accepted ? .allow : .cancel)
     }
@@ -97,14 +134,13 @@
     func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
         condition.lock()
         ended = true
+        publishInspection()
         condition.broadcast()
         condition.unlock()
     }
 
     var available: ClosedRange<Double>? {
-        condition.lock(); defer { condition.unlock() }
-        guard let first = points.first, seconds > first.seconds else { return nil }
-        return first.seconds...seconds
+        inspect().available
     }
 
     func reader(at requested: Double? = nil) -> Reader {
@@ -153,6 +189,7 @@
             oldestOffset = floor
             if seconds > retention, let first = points.first { oldestOffset = max(oldestOffset, first.offset) }
             storage.discard(before: oldestOffset)
+            publishInspection()
             condition.broadcast()
             condition.unlock()
             start = end
```

**Limite précise :** ce changement ne retire ni l'allocation/création du stockage sur MainActor, ni l'attente de `close()`/`stop()` à la sortie. Si les piles attribuent les pics à ces étapes, la suite doit créer et détruire le stockage sur une file propriétaire, garder l'ordre des lectures/écritures et revalider la génération, la chaîne et la surface avant installation. Un simple `await Task.detached` collé dans `startVLCIfReady`, actuellement synchrone, ne serait pas un correctif intégrable ; aucun tel pseudo-diff n'est proposé ([FluxIPTVMac/PlaybackController.swift:717-730](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L717-L730), [FluxIPTVMac/PlaybackController.swift:831-856](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L831-L856), [FluxIPTVMac/PlaybackController.swift:1518-1556](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1518-L1556); [FluxIPTVMac/LiveTransportBuffer.swift:71-80](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L71-L80), [FluxIPTVMac/LiveTransportBuffer.swift:241-258](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/LiveTransportBuffer.swift#L241-L258)).

### Mesure

Ajouter au parcours de mesure une source TS locale reproductible, ouvrir, laisser remplir, zapper et revenir ; inclure une lecture différée pour exercer `pread`. La fixture de zapping seule simule le lecteur et ne couvre pas ce tampon ([FluxIPTVMac/PlaybackController.swift:536-556](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L536-L556)). Chercher dans `hitches` des pauses longues avec peu de CPU du fil principal, puis une passe distincte `--stacks` : le banc enregistre durée et CPU par pause, et son script nomme les piles ([Tests/Native/TVDisplayPerformance.swift:63-77](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L63-L77), [scripts/test-tvos-display-performance.py:90-104](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L90-L104), [scripts/name-tvos-display-stacks.py:64-85](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L64-L85)). Une faible consommation CPU ne prouve pas une contention : la pile doit la corroborer. Vérifier également arrêt de l'ancienne connexion, absence de vieux son/images, fonctionnement pause/reprise et Retour écran par écran ; le tampon et les lecteurs sont volontairement conservés jusqu'à l'arrêt effectif de VLC ([FluxIPTVMac/PlaybackController.swift:869-895](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L869-L895)).

## 5. Images : concurrence de conversion à mesurer sur A8

**Priorité attendue : conditionnelle et inférieure aux corrections de calcul/focus.** Six requêtes d'images peuvent chacune aller jusqu'au décodage et à la préparation d'affichage dans un travail détaché ; le jeton de `ArtworkGate` n'est rendu qu'après la fin de ce travail ([FluxIPTVMac/ArtworkView.swift:120-123](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L120-L123), [FluxIPTVMac/ArtworkView.swift:198-235](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L198-L235)). Les trois tâches de préchargement utilisent le même mécanisme ([FluxIPTVMac/ArtworkView.swift:178-195](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L178-L195)). Cette concurrence peut rivaliser avec le fil principal sur A8, mais seule une mesure de temps CPU et d'affichage peut l'attribuer ; le code prouve la concurrence possible, pas une saturation réelle.

**Expérience minimale proposée**, à garder seulement si la latence des images visibles ne régresse : limiter séparément la conversion bitmap à un ou deux travaux sur le matériel modeste en gardant les six connexions. Le même `ArtworkGate` existe déjà ([Sources/FluxIPTVCore/ArtworkGate.swift:1-31](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/ArtworkGate.swift#L1-L31)).

```diff
diff --git a/FluxIPTVMac/ArtworkView.swift b/FluxIPTVMac/ArtworkView.swift
--- a/FluxIPTVMac/ArtworkView.swift
+++ b/FluxIPTVMac/ArtworkView.swift
@@ -120,6 +120,7 @@
 enum ArtworkLoader {
     private static let connections = 6
     private static let gate = ArtworkGate(limit: connections)
+    private static let decodeGate = ArtworkGate(limit: FluxGraphics.device.modest ? 2 : connections)
     private static let flights = ArtworkFlights()
     /// Several screens of sleeves. At 32 MB it held 46 of them, two screens
     /// of a television: going back up a list asked the network for pictures
@@ -211,6 +212,7 @@
         // Re-check after waiting; another view may have filled the cache.
         if let image = cached(url,wallpaper:wallpaper,caseHD:caseHD) {return image}
         guard let data = await ArtworkTransfer().data(from: url, using: session), !Task.isCancelled else { return nil }
+        guard await decodeGate.acquire() else { return nil }
         let worker = Task.detached(priority: .utility) { () -> FluxBitmap? in
             guard !Task.isCancelled else { return nil }
             let sourceOptions = [kCGImageSourceShouldCache as String: false] as CFDictionary
@@ -230,6 +232,7 @@
             #endif
         }
         let result = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
+        await decodeGate.release()
         guard !Task.isCancelled, let result else { return nil }
         (caseHD ? caseCache : wallpaper ? wallpaperCache : cache).setObject(result, forKey: url.absoluteString as NSString, cost: result.image.bytesPerRow * result.image.height)
         return result
```

La valeur deux est une hypothèse d'expérience et non un optimum établi. Le travail détaché, les tailles 512/1024/1536 et `preparingForDisplay()` sont conservés ([FluxIPTVMac/ArtworkView.swift:214-234](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L214-L234)). Ne pas réduire arbitrairement le cache de 144 MiB : le dépôt explique justement la réapparition des placeholders au retour lorsque le cache ne tenait que deux écrans ([FluxIPTVMac/ArtworkView.swift:124-136](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L124-L136)).

**Mesure.** Galerie verticale et horizontale avec images locales déterministes puis avec réponses réseau contrôlées ; premier passage sans cache, second en sens inverse, déplacements continus et repos de 180 ms. Relever les compteurs d'arrivées d'images, les délais de remplissage visibles et la mémoire en plus des hitches CPU. Si les piles de pauses n'impliquent pas ce travail et qu'il ne réduit pas les pertes de rafraîchissement sans retarder les pochettes, ne pas livrer cette modification.

Le jeton du budget réseau actuel reste détenu pendant la conversion ; le nouveau verrou borne les conversions, sans promettre six transferts continuellement actifs. Une attente du décodeur peut retarder le prochain transfert : cette raison supplémentaire impose de mesurer aussi la latence des images visibles ([FluxIPTVMac/ArtworkView.swift:208-235](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L208-L235)).

## 6. Guide TV : état de sélection trop haut et identités de focus lourdes

**Gain attendu : faible pour le seul hash proposé ; potentiel plus large du rendu à mesurer. Confiance : forte sur les dépendances, moyenne sur leur contribution aux saccades.**

`highlighted`, `detail`, `returnToListing`, `focus` et `cursorTime` appartiennent tous à `ProgrammeGuideView` ([FluxIPTVMac/ProgrammeGuideView.swift:60-65](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L60-L65)). Un déplacement met à jour la sélection et le focus dans cette vue ([FluxIPTVMac/ProgrammeGuideView.swift:123-125](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L123-L125), [FluxIPTVMac/ProgrammeGuideView.swift:273-308](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L273-L308)). Le `body` reconstruit alors la structure qui contient la barre, la grille et l'aperçu ([FluxIPTVMac/ProgrammeGuideView.swift:88-111](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L88-L111)). Chaque ligne matérialisée recalcule sa liste de programmes, puis les dates et les boutons de sa fenêtre ([FluxIPTVMac/ProgrammeGuideView.swift:327-379](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L327-L379)). Le `TimelineView(.everyMinute)` permet aussi une mise à jour régulière voulue ; ce n'est pas une animation à 50 Hz ([FluxIPTVMac/ProgrammeGuideView.swift:99-104](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L99-L104)).

La structure est déjà `LazyVStack` ; le nombre exact de lignes réévaluées et le travail d'identités internes de SwiftUI sont inconnus sans compteur. Il serait faux d'affirmer que les 24 665 lignes sont construites à chaque touche ([FluxIPTVMac/ProgrammeGuideView.swift:240-245](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L240-L245)).

### Limite du petit diff et suite conditionnelle

Si les compteurs confirment ce coût, extraire la ligne en sous-vue stable et conserver la liste de programmes de sa fenêtre tant que chaîne, fenêtre temporelle, langue et révision du guide restent identiques. Passer seulement l'identité de sélection propre à cette ligne. Séparer l'aperçu du bas pour qu'un déplacement de focus ne reconstruise pas sa voisine non concernée. La géométrie, les deux heures de fenêtre et la position temporelle lors d'un déplacement vertical restent inchangées ([FluxIPTVMac/ProgrammeGuideView.swift:67-70](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L67-L70), [FluxIPTVMac/ProgrammeGuideView.swift:229-271](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L229-L271), [FluxIPTVMac/ProgrammeGuideView.swift:298-305](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L298-L305), [FluxIPTVMac/ProgrammeGuideView.swift:327-382](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L327-L382)). Le cache doit être invalidé lors du remplacement de `guideIndex`, y compris un guide servi depuis le cache ; s'appuyer uniquement sur le nom de la chaîne ou sur la minute courante serait incorrect ([FluxIPTVMac/IPTVLibrary.swift:1743-1755](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1743-L1755)).

Un premier micro-correctif réellement limité peut réduire le poids des clés : `Listing: Hashable` synthétise actuellement son hash à partir de la chaîne complète et du programme complet ([FluxIPTVMac/ProgrammeGuideView.swift:51-57](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L51-L57)) ; le programme comprend notamment sa description ([Sources/FluxIPTVCore/ProgrammeGuide.swift:14-22](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/ProgrammeGuide.swift#L14-L22)). Surcharger uniquement le hash, en gardant l'égalité synthétisée, ne change pas la sélection visible.

```diff
diff --git a/FluxIPTVMac/ProgrammeGuideView.swift b/FluxIPTVMac/ProgrammeGuideView.swift
--- a/FluxIPTVMac/ProgrammeGuideView.swift
+++ b/FluxIPTVMac/ProgrammeGuideView.swift
@@ -51,6 +51,11 @@
     private struct Listing: Hashable {
         let channel: IPTVItem
         let programme: EPGProgramme?
+
+        func hash(into hasher: inout Hasher) {
+            hasher.combine(channel.id)
+            hasher.combine(programme?.id)
+        }
     }
 
     private enum Target: Hashable {
```

Ce diff conserve l'égalité complète ; des programmes d'une même identité mais d'un texte révisé peuvent avoir le même hash et rester inégaux, ce qui est autorisé. Il vise le coût du hash, **pas** l'essentiel des reconstructions. Le bénéfice est hypothétique tant que les piles ne montrent pas `hash`/comparaisons ; ne pas le classer devant les défauts de géométrie des catalogues ([FluxIPTVMac/ProgrammeGuideView.swift:51-57](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L51-L57)).

### Mesure

Reprendre `testGuideGridKeepsTheTimeSlotAcrossChannels` ([Tests/Native/TVRemoteNavigationTests.swift:3106](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3106)), agrandir son catalogue à 24 665 chaînes synthétiques sans données de compte, et mesurer navigation verticale, horizontale, changement de jour, détail/Retour. Ajouter compteurs temporaires de `ProgrammeGuideView.body`, des lignes, et des appels `visibleProgrammes`. Après le correctif, une touche doit laisser identiques les captures et la position temporelle ; elle doit réduire les reconstructions mesurées, pas seulement le nombre de lignes du code ([FluxIPTVMac/ProgrammeGuideView.swift:298-308](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L298-L308), [FluxIPTVMac/ProgrammeGuideView.swift:323-328](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L323-L328)). Utiliser la sonde de pauses et la passe de piles séparée comme précédemment ([Tests/Native/TVDisplayPerformance.swift:59-77](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L77), [Tests/Native/TVDisplayPerformance.swift:97-122](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L122), [scripts/name-tvos-display-stacks.py:64-85](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L64-L85)).

## 7. Recherche : isoler le texte tapé, pas réécrire le moteur

**Gain attendu : faible pour les gardes de publication ci-dessous ; potentiel plus élevé pendant une saisie si une isolation plus large est ensuite justifiée par les compteurs. Confiance : forte sur l'invalidation, moyenne sur le coût restant après les frontières stables.**

Le champ tvOS est lié directement à `$library.search` ([FluxIPTVMac/ContentView.swift:9357-9362](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L9357-L9362)). `search` est publié par la bibliothèque entière ([FluxIPTVMac/IPTVLibrary.swift:33-35](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L33-L35), [FluxIPTVMac/IPTVLibrary.swift:82-90](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L82-L90)), observée à la racine `FluxScreen` ([FluxIPTVMac/ContentView.swift:223-224](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L223-L224)). Le délai de 150 ms retarde le calcul mais pas cette publication du texte ni les remises à zéro de navigation ([FluxIPTVMac/IPTVLibrary.swift:543-549](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L543-L549), [FluxIPTVMac/IPTVLibrary.swift:679-688](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L679-L688)). Chaque caractère peut donc provoquer une passe de construction de l'écran avant qu'un nouveau résultat n'existe. Certaines sous-vues sont déjà stabilisées : le bandeau utilise `FluxStable(...).equatable()` et sa clé comprend le texte ([FluxIPTVMac/ContentView.swift:9427-9445](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L9427-L9445)) ; il faut mesurer ce qui échappe à cette protection.

### Première petite passe, applicable au snapshot

Éviter des publications identiques pendant la saisie et à la restitution d'un calcul. Cela ne supprime pas l'invalidation du vrai changement de texte, et son gain peut être faible si SwiftUI regroupe déjà les émissions d'un même tour.

```diff
diff --git a/FluxIPTVMac/IPTVLibrary.swift b/FluxIPTVMac/IPTVLibrary.swift
--- a/FluxIPTVMac/IPTVLibrary.swift
+++ b/FluxIPTVMac/IPTVLibrary.swift
@@ -543,7 +543,7 @@
     private func browsingFilterChanged() {
         guard !restoringBrowsing else { return }
         restoringBrowsing = true
-        catalogPage = 0
+        if catalogPage != 0 { catalogPage = 0 }
         browseItemID = nil
         restoringBrowsing = false
         rememberBrowsingChange()
@@ -676,7 +676,7 @@
             return
         }
         if clear || catalogResults.kind != kind { catalogResults = CatalogResults(kind:kind) }
-        isFiltering = true
+        if !isFiltering { isFiltering = true }
         let index = catalogIndex
         filterTask = Task { @MainActor [weak self] in
             if debounce { try? await Task.sleep(nanoseconds:150_000_000) }
@@ -776,6 +776,6 @@
             let counts = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
             guard let self, let counts, !Task.isCancelled, self.searchScreen,
                   self.search.trimmingCharacters(in: .whitespacesAndNewlines) == term else { return }
-            self.searchCounts = counts
+            if self.searchCounts != counts { self.searchCounts = counts }
         }
     }
```

Références : [FluxIPTVMac/IPTVLibrary.swift:543-549](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L543-L549), [FluxIPTVMac/IPTVLibrary.swift:679](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L679), [FluxIPTVMac/IPTVLibrary.swift:779](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L779). Ce petit diff conserve les valeurs observables utiles ; il ne faut pas annoncer qu'il suffit à isoler la saisie. Ses contextes, ceux du hash du guide et ceux de la réconciliation ci-dessous ont été vérifiés ensemble avec `git apply --check` (résultat 0). Compilation et tests natifs restent à faire.

Si `probes.screen` confirme un coût dominant, déplacer la requête dans un objet de recherche observé par le champ et les composants concernés, comme `PlaybackProgress` pour le temps. Garder l'ouverture immédiate de l'écran Recherche au premier caractère, sa colonne, son comportement à requête vide, les délais de 150/300 ms, les jetons d'annulation et le retour au contexte de départ. Le rendu de la grille doit recevoir la révision du résultat plutôt que le texte en cours ; les règles de focus doivent continuer à lire le texte courant, afin de ne pas réactiver une demande appartenant à la requête précédente ([FluxIPTVMac/IPTVLibrary.swift:82-90](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L82-L90), [FluxIPTVMac/IPTVLibrary.swift:716-740](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L716-L740), [FluxIPTVMac/ContentView.swift:716-729](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L716-L729), [FluxIPTVMac/ContentView.swift:2099-2113](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L2099-L2113)). Ce refactoring de propriété a plusieurs consommateurs : le rapport ne doit pas le présenter comme un changement d'une ligne.

### Mesure

Ajouter un parcours « taper / effacer / retaper » sur la fixture de catalogue, avec cadence fixée et taille de catalogue identique. Mesurer séparément saisie rapide et saisie plus lente que 150 ms, et le délai jusqu'au résultat correct ; contrôler `probes.screen`, les pauses/piles et le focus à la fermeture du clavier. Garder `testTheSearchIsAScreenOfItsOwn` et les assertions liées à la recherche ([Tests/Native/TVRemoteNavigationTests.swift:4228](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4228), [FluxIPTVMac/ContentView.swift:5228-5237](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5228-L5237)). Le banc actuel demande une extension de scénario ([scripts/test-tvos-display-performance.py:98-114](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L98-L114)).

## 8. Accueil et étagères : limiter les réveils des destinations non sélectionnées

**Gain attendu du petit diff : faible hors changement de minute ; coût initial des colonnes à mesurer séparément. Confiance élevée sur la structure, moyenne sur la saccade.** `HomeShelfView` utilise un `HStack` pour les groupes et un autre pour toutes leurs colonnes ([FluxIPTVMac/HomeShelfView.swift:233-273](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L233-L273)). Ce n'est pas un problème de milliers de titres : le modèle borne les films et séries à 5 reprises et 16 nouveautés, les chaînes à 12, les favoris à 8 listes de 8 titres, et les recherches à 8 ([Sources/FluxIPTVCore/HomeShelf.swift:138-183](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/HomeShelf.swift#L138-L183)). Mais l'écran conserve aussi toutes les destinations visitées, seulement masquées par opacité, hit testing et accessibilité ([FluxIPTVMac/ContentView.swift:8638-8695](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8638-L8695)). Une étagère invisible garde donc ses `ArtworkView`, ainsi que les `TimelineView(.everyMinute)` des chaînes ([FluxIPTVMac/HomeShelfView.swift:335-377](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L335-L377), [FluxIPTVMac/HomeShelfView.swift:432-437](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L432-L437)). `opacity(0)` ne constitue aucune annulation explicite dans ce code.

**Petit correctif complet proposé : supprimer seulement les réveils périodiques des destinations non sélectionnées.** Il ne virtualise pas les colonnes, ne démonte pas les cartes et n'annule aucune image. Le booléen existe déjà dans `HomeShelfKey` ([FluxIPTVMac/ContentView.swift:8664-8683](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8664-L8683)) ; le transmettre jusqu'au `TimelineView` de `HomeShelfView.channel`, là où l'échéancier est réellement créé ([FluxIPTVMac/HomeShelfView.swift:371-378](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L371-L378)). `HomeChannelTile` reçoit déjà le programme calculé et n'a pas d'échéancier à suspendre ([FluxIPTVMac/HomeShelfView.swift:413-426](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L413-L426)).

```diff
diff --git a/FluxIPTVMac/HomeShelfView.swift b/FluxIPTVMac/HomeShelfView.swift
--- a/FluxIPTVMac/HomeShelfView.swift
+++ b/FluxIPTVMac/HomeShelfView.swift
@@ -210,10 +210,22 @@
 
 // MARK: - A shelf
 
+/// Keep the same minute boundaries in front; an invisible shelf has no
+/// future entries. A new schedule starts with the current minute again.
+private struct HomeProgrammeSchedule: TimelineSchedule {
+    let active: Bool
+
+    func entries(from startDate: Date, mode: Mode) -> AnySequence<Date> {
+        let minutes = EveryMinuteTimelineSchedule().entries(from: startDate, mode: mode)
+        return active ? AnySequence(minutes) : AnySequence(minutes.prefix(1))
+    }
+}
+
 struct HomeShelfView: View {
     let shelf: HomeShelf
     let destination: FluxDockItem
     let metrics: HomeShelfMetrics
+    var active = true
     /// The tile that the keys are on; a television shows its own focus.
     let selected: String?
     let favorites: Set<String>
@@ -370,7 +382,7 @@
 
     /// A channel, and what it broadcasts now: told again every minute.
     private func channel(_ item: IPTVItem, focused: Bool) -> some View {
-        TimelineView(.everyMinute) { context in
+        TimelineView(HomeProgrammeSchedule(active: active)) { context in
             let now = programme(item, context.date)
             HomeChannelTile(item: item, favorite: favorites.contains(item.id), focused: focused, accent: accent,
                             size: metrics.screen, unit: metrics.unit, text: metrics.screenText,
diff --git a/FluxIPTVMac/ContentView.swift b/FluxIPTVMac/ContentView.swift
--- a/FluxIPTVMac/ContentView.swift
+++ b/FluxIPTVMac/ContentView.swift
@@ -8682,7 +8682,7 @@
         let key = HomeShelfKey(shelf: shelf, metrics: metrics, active: item == homeItem, selected: item == homeItem ? selected : nil,
                                favorites: favorites, theme: theme, guide: library.guideStatus)
         return FluxStable(key) {
-            HomeShelfView(shelf: shelf, destination: item, metrics: metrics, selected: key.selected, favorites: favorites, accent: themeAccent,
+            HomeShelfView(shelf: shelf, destination: item, metrics: metrics, active: key.active, selected: key.selected, favorites: favorites, accent: themeAccent,
                           reduceMotion: reduceMotion, preview: livePreview, focus: nativeFocus, programme: { [library] item, date in library.currentProgramme(for: item, at: date) },
                           activate: { tile in pointerSelect(HomeTileFocus(item, tile.id).id); openHomeTile(tile) },
                           hold: { chooseFavoritesAtHome($0) },
```

La documentation primaire d'Apple confirme le contrat `TimelineSchedule.entries(from:mode:)`, le constructeur d'`EveryMinuteTimelineSchedule` et son premier élément au début de la minute courante : un élément antérieur à `startDate` sert à la première mise à jour immédiate. La séquence complète est donc conservée à l'écran ; seul le futur de la séquence invisible est retiré. Sources de l'API proposée : [TimelineSchedule](https://developer.apple.com/documentation/swiftui/timelineschedule.md), [première entrée d'EveryMinuteTimelineSchedule](https://developer.apple.com/documentation/swiftui/everyminutetimelineschedule/entries(from:mode:).md), [constructeur](https://developer.apple.com/documentation/swiftui/everyminutetimelineschedule/init().md). Le renouvellement effectif de l'échéancier et la reprise immédiate après réactivation restent à vérifier sur tvOS avec un compteur : aucune compilation ni exécution n'a eu lieu.

Le gain de ce petit patch sera faible hors du changement de minute ; il ne corrige pas le coût initial des `HStack`. Ne pas remplacer aveuglément `HStack` par `LazyHStack` : le modèle de navigation peut boucler de la première colonne à la dernière et attend de trouver la destination ; la matérialisation doit précéder le focus ([Sources/FluxIPTVCore/HomeShelf.swift:113-125](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/HomeShelf.swift#L113-L125) ; [FluxIPTVMac/ContentView.swift:8175-8220](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8175-L8220)). Ce risque rejoint les tests de catalogues qui échouent aux frontières paresseuses.

**Mesure.** Ajouter une variante du banc pour `home-full` : visiter Films, Séries, Favoris et Télévision, défiler les étagères, revenir puis laisser reposer plus d'une minute. Compter les cellules montées, les demandes d'images et les mises à jour de programme par étagère, active/inactive. Le parcours de performance actuel commence directement dans `movies`, donc il ne mesure pas ce démarrage ([Tests/Native/TVRemoteNavigationTests.swift:2344](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2344)). Les mesures doivent vérifier à la fois la première arrivée et le retour, sans perte de place, de focus ni changement de transition.

Le booléen transmis est `item == homeItem` : ce diff suspend les autres destinations conservées. Il ne suspend pas à lui seul toute mise à jour lorsque la destination courante est masquée par un panneau ou par le dock déployé ; ne pas lui attribuer cette portée supplémentaire ([FluxIPTVMac/ContentView.swift:8682-8695](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8682-L8695)).

## 9. Démarrage : finir l'installation de catalogue sans le reparcourir sur MainActor

**Gain attendu : faible à moyen au changement de source ou à la fin du chargement, selon l'ordre et la taille des titres ; non candidat principal au défilement. Confiance : forte sur le scan, gain non mesuré.**

Après la construction de l'index hors du fil principal, `installCatalog` appelle `reconcileCatalog(index.items)` sur la bibliothèque MainActor ([FluxIPTVMac/IPTVLibrary.swift:33](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L33), [FluxIPTVMac/IPTVLibrary.swift:693-710](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L693-L710), [FluxIPTVMac/IPTVLibrary.swift:1219-1236](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1219-L1236)). `reconcileCatalog` effectue des `contains` dans l'ensemble du catalogue pour savoir si le genre courant existe, puis éventuellement pour trouver le premier genre disponible ([FluxIPTVMac/IPTVLibrary.swift:948-953](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L948-L953)). Les mêmes informations sont déjà conservées dans `CatalogIndex.unfiltered(kind).all.items.count` ([Sources/FluxIPTVCore/CatalogIndex.swift:497-502](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/CatalogIndex.swift#L497-L502), [Sources/FluxIPTVCore/CatalogIndex.swift:530](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/CatalogIndex.swift#L530)). Selon l'ordre des sections, un `contains` peut parcourir une grande partie du catalogue ; aucun coût observé n'est disponible ici.

```diff
diff --git a/FluxIPTVMac/IPTVLibrary.swift b/FluxIPTVMac/IPTVLibrary.swift
--- a/FluxIPTVMac/IPTVLibrary.swift
+++ b/FluxIPTVMac/IPTVLibrary.swift
@@ -704,7 +704,7 @@
         loadedCatalogSourceID = selectedSourceID
         detailCache.removeAll(); detailOrder.removeAll()
         restoringBrowsing = true
-        reconcileCatalog(index.items)
+        reconcileCatalog(index)
         restoringBrowsing = false
         restoreBrowsingContext()
         updateResults(clear: true)
@@ -945,10 +945,10 @@
         }
     }
 
-    private func reconcileCatalog(_ loaded: [IPTVItem]) {
-        if presets.reconcileMigratedM3U(loaded) { persistPresets() }
-        if loadedKinds.contains(contentKind), !loaded.contains(where: { $0.kind == contentKind }), selectedPresetID == nil,
-           let availableKind = IPTVMediaKind.allCases.first(where: { kind in loaded.contains { $0.kind == kind } }) {
+    private func reconcileCatalog(_ index: CatalogIndex) {
+        if presets.reconcileMigratedM3U(index.items) { persistPresets() }
+        if loadedKinds.contains(contentKind), index.unfiltered(contentKind).all.items.isEmpty, selectedPresetID == nil,
+           let availableKind = IPTVMediaKind.allCases.first(where: { !index.unfiltered($0).all.items.isEmpty }) {
             contentKind = availableKind
         }
     }
```

La migration historique des favoris M3U reste intacte ; elle revient immédiatement si aucune migration n'est en attente ([Sources/FluxIPTVCore/FavoritePresets.swift:107-118](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/FavoritePresets.swift#L107-L118)). Il n'est pas nécessaire de rendre toute la bibliothèque asynchrone pour ce petit retrait de travail redondant.

Au tout premier affichage, les préférences et l'historique sont encore décodés synchroniquement ([FluxIPTVMac/IPTVLibrary.swift:233-261](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L233-L261), [FluxIPTVMac/PlaybackController.swift:155](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L155)). Leur taille réelle manque : ils sont à mesurer avant tout déplacement qui pourrait provoquer un premier écran incomplet ou des réglages arrivant tard. Le catalogue complet, lui, est déjà décodé sur son acteur et indexé hors MainActor ([FluxIPTVMac/CatalogStore.swift:75-84](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/CatalogStore.swift#L75-L84), [FluxIPTVMac/IPTVLibrary.swift:1219-1236](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1219-L1236)).

La fin du chargement peut également attendre le guide et un délai volontaire de lisibilité de 0,4 s ou 1,2 s ([FluxIPTVMac/IPTVLibrary.swift:1117](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1117), [FluxIPTVMac/IPTVLibrary.swift:1139-1152](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L1139-L1152)). Ces `await` et `Task.sleep` ne bloquent pas le fil principal. C'est une latence de parcours, pas la preuve d'une saccade. Retirer cette étape changerait le comportement demandé du chargement ; ce n'est pas recommandé comme correctif de fluidité.

Mesurer séparément lancement cache frais, cache périmé, absence de cache, et installation de la liste après téléchargement, sans mêler latence fournisseur et temps CPU. La phase de mesure doit commencer avant le travail de lancement ; le banc actuel injecte sa fixture à la place du point d'entrée de production ([scripts/test-tvos-display-performance.py:45-47](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L45-L47)) et ne qualifie pas directement ce démarrage. Contrôler que les mêmes listes, comptes, favoris et choix de section sont rétablis ([FluxIPTVMac/IPTVLibrary.swift:693-710](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L693-L710), [FluxIPTVMac/IPTVLibrary.swift:948-953](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/IPTVLibrary.swift#L948-L953)).

## 10. Pistes conditionnelles et contrat de Retour

Les chemins suivants méritent des compteurs ou des piles avant un refactoring. Ils ne sont pas présentés comme des correctifs supplémentaires prêts à appliquer.

### Fonds au démarrage : chargements simultanés non partagés

**Priorité attendue : faible à moyenne, conditionnelle ; confiance élevée sur le chemin, faible sur le gain de fluidité.** L'accueil monte six espaces, sept s'il garde aussi son fond propre ([FluxIPTVMac/ContentView.swift:8381-8387](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8381-L8387)). Tous construisent leur fond, même lorsqu'ils sont transparents ([FluxIPTVMac/ContentView.swift:8421-8428](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8421-L8428)). Le paramètre `active` arrête les changements périodiques, mais l'image initiale est tout de même posée dans `shown`, et `StagePictureImage` ne reçoit pas `cachedOnly: !active` ([FluxIPTVMac/ProceduralStage.swift:185-194](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L185-L194), [FluxIPTVMac/ProceduralStage.swift:199-214](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L199-L214)). Ses miss de cache lancent chacun un `Task.detached`; aucun registre des vols ne déduplique ces décodages ([FluxIPTVMac/ProceduralStage.swift:131-144](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L131-L144)). Pour un même fond choisi dans plusieurs espaces, des miss simultanés peuvent donc produire plusieurs bitmaps que chaque vue retient. Le travail est déjà hors fil principal et plafonné à 1920 pixels sur tvOS ([FluxIPTVMac/ProceduralStage.swift:14-23](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L14-L23), [FluxIPTVMac/ProceduralStage.swift:55-69](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L55-L69)) : ne pas le présenter comme un décodage JPEG synchrone dans `body`.

**Exploration, sans correctif livré dans le patch.** Si ce coût est confirmé, partager les chargements par clé `StageRaster.key`, comme les jaquettes le font déjà dans `ArtworkFlights` avec gestion de l'annulation des consommateurs ([FluxIPTVMac/ArtworkView.swift:17-54](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L17-L54), [FluxIPTVMac/ArtworkView.swift:198-205](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ArtworkView.swift#L198-L205)). Il faudra centraliser la fonction qui remplit le cache pour que `StageRaster.preload` et `StagePictureImage` passent par la même requête partagée ([FluxIPTVMac/ProceduralStage.swift:76-84](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L76-L84), [FluxIPTVMac/ProceduralStage.swift:131-144](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProceduralStage.swift#L131-L144)). Le registre doit conserver une tâche tant qu'au moins un consommateur attend, puis l'annuler quand le dernier part.

Ne pas simplement désactiver les fonds cachés : leur préchargement assure le fond instantané lorsqu'on passe d'une icône à l'autre ([FluxIPTVMac/ContentView.swift:8377-8380](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8377-L8380)). Si un budget commun est ajouté aux décodages A8, prioriser l'image visible et vérifier que le préchargement voisin reste prêt ; une sérialisation arbitraire pourrait déplacer le retard vers le prochain écran. Cette piste reste hors des diffs concrets proposés : les compteurs doivent d’abord établir son poids.

**Mesure.** Démarrage à froid puis à chaud, avec un fond commun à plusieurs destinations puis six fonds distincts. Compter lancements de décodage, pics de travaux simultanés et bitmaps distincts par clé. Mesurer délai jusqu'à l'accueil et pertes de rafraîchissement pendant les premiers déplacements ; ajouter le début de la mesure dans l'app, puisque la phase actuelle commence après `ready` ([Tests/Native/TVRemoteNavigationTests.swift:2344-2367](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2344-L2367)). Conserver les fonds et leurs fondus de référence.

### Retour : conserver le parcours et attribuer les travaux synchrones en sortie

Le contrat « écran par écran » est explicitement implémenté par la pile bornée, et `back()` ferme d'abord les panneaux spécifiques ([Sources/FluxIPTVCore/NavigationHistory.swift:3-38](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/NavigationHistory.swift#L3-L38), [FluxIPTVMac/ContentView.swift:5629-5660](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5629-L5660)). `stopPlayback` arrête le lecteur avant de restaurer fiche, série, accueil ou chaîne ([FluxIPTVMac/ContentView.swift:5678-5705](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5678-L5705)). Les optimisations doivent garder cet ordre logique, ainsi que les gardes contre les réponses tardives ; elles ne doivent pas court-circuiter les écrans pour raccourcir artificiellement le parcours.

Deux sources de pause à distinguer : le verrou du tampon TS décrit plus haut, et la sauvegarde de progression VOD. `stop()` appelle `saveProgress`, qui enregistre puis encode l'historique complet sur le contrôleur MainActor ([FluxIPTVMac/PlaybackController.swift:169-176](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L169-L176), [FluxIPTVMac/PlaybackController.swift:1587-1595](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1587-L1595)). L'historique est borné à 1 000 entrées, avec un tri quand la borne est dépassée ([Sources/FluxIPTVCore/ViewingHistory.swift:19-27](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/ViewingHistory.swift#L19-L27)). La même sauvegarde peut survenir toutes les vingt secondes pendant la lecture ([FluxIPTVMac/PlaybackController.swift:1046](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1046)) ; un parcours de dix secondes ne prouve donc pas son absence.

**Priorité secondaire, conditionnée par mesure** : comparer Retour avec historique vide et historique proche de 1 000 entrées. Si l'encodage/écriture apparaît dans les piles, conserver l'enregistrement mémoire immédiat et sérialiser l'encodage d'instantanés sur une seule file ; garantir l'ordre des écritures, l'effacement et la sauvegarde de fin de session. Une simple `Task.detached` par sauvegarde sans ordre pourrait réécrire une version plus ancienne après une plus récente. La proposition nécessite ces garanties, pas un remplacement aveugle d'une ligne ([FluxIPTVMac/PlaybackController.swift:167-176](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L167-L176), [FluxIPTVMac/PlaybackController.swift:1046](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1046), [FluxIPTVMac/PlaybackController.swift:1587-1595](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/PlaybackController.swift#L1587-L1595)).

La structure `FluxNavigationHistory` ne justifie aucun remaniement pour la performance, et le correctif géométrique de retour au catalogue doit rester dans le lot des cinq tests. Le test de navigation en ordre inverse est `testMenuRetracesTheScreensLikeTheBackOfABrowser` ([Tests/Native/TVRemoteNavigationTests.swift:585](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L585)) ; il doit être conservé sans alléger ses assertions.

## Faux diagnostics à écarter et limites de qualification

- La présence de `GeometryReader` imbriqués dans une carte, une fiche ou une barre ne suffit pas à prouver un cycle de layout : la fiche est dimensionnée par son conteneur, et le code fournit déjà des limites de cellules ([FluxIPTVMac/CatalogSleeveArtwork.swift:18-89](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/CatalogSleeveArtwork.swift#L18-L89) ; [FluxIPTVMac/MediaDetailPresentation.swift:1513-1538](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1513-L1538)). Il faut les relier aux piles et aux compteurs.
- Le décompte de bande-annonce à 20 Hz est déjà isolé dans une petite sous-vue ; il n'est pas une publication périodique de la fiche entière ([FluxIPTVMac/MediaDetailPresentation.swift:1142-1164](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1142-L1164)). Le contrôleur ne publie pas un temps courant chaque image ([FluxIPTVMac/TrailerPreviewController.swift:10-17](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TrailerPreviewController.swift#L10-L17)).
- Le fond sélectionné est composé hors fil principal, caché et adapté à la machine ; il ne fait pas tourner un flou plein écran à chaque image ([FluxIPTVMac/SelectionBanner.swift:138-191](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/SelectionBanner.swift#L138-L191) ; [Sources/FluxIPTVCore/DeviceQuality.swift:67-81](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeviceQuality.swift#L67-L81)).
- Les optimisations proposées n'autorisent ni l'abandon du rouge de sélection ni le retrait des effets : garder `FluxSelectionFrame` / `FluxSelection` et leurs dimensions ([FluxIPTVMac/HomeShelfView.swift:357](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L357), [FluxIPTVMac/HomeShelfView.swift:452](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/HomeShelfView.swift#L452) ; [FluxIPTVMac/MediaDetailPresentation.swift:2049-2056](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L2049-L2056)).
- Aucun pourcentage de gain des propositions n'est mesuré ; les cinq échecs signalés, l'Apple TV HD physique, la RAM réelle, la température, le coût GPU et le rendu avec les préférences de David n'ont pas été reproduits dans cette analyse.

Le guide indexe déjà ses programmes par chaîne et borne sa fenêtre ; le zapping est déjà limité à une fenêtre de 60 lignes ; le rail série est déjà paresseux. Aucune preuve ne permet d'affirmer que 24 665 lignes de guide ou tous les épisodes sont construits à chaque touche ([Sources/FluxIPTVCore/ProgrammeGuide.swift:32-102](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/ProgrammeGuide.swift#L32-L102); [FluxIPTVMac/ContentView.swift:4271-4309](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4271-L4309); [FluxIPTVMac/MediaDetailPresentation.swift:1955-1958](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/MediaDetailPresentation.swift#L1955-L1958)). Les comparaisons de performance doivent compter les évaluations effectives, pas déduire leur nombre du seul volume du catalogue.

Les blocs de diff sont des propositions complètes dans leur périmètre, contrôlées textuellement contre le snapshot intact. Cela ne prouve pas leur compilation Swift, leur isolation d'acteurs, leur compatibilité tvOS ni leur équivalence visuelle. Les grands découpages de recherche, guide et rail d'épisodes, la propriété asynchrone du tampon TS et la persistance ordonnée restent des suites conditionnelles, pas des implémentations livrées. Le détail des vérifications non faites est repris dans [FINI.md](FINI.md).

## Protocole de mesure et périmètre de preuve

### Ce que le banc actuel mesure réellement

Le script construit une application de qualification en **Release, `-O`, arm64**, dans une copie temporaire, en utilisant les sources désignées par `--sources` et les tests de la copie du script. Il conserve les empreintes des entrées, de l'exécutable et son UUID, ainsi que l'appareil, le système et Xcode. Il installe puis désinstalle ses seuls bundles de qualification. Les six noms de phases sont fixes : `rest`, `grid`, `detail`, `video`, `return`, `settled`. Références : [scripts/test-tvos-display-performance.py:18-19](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L18-L19), [scripts/test-tvos-display-performance.py:39-60](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L39-L60), [scripts/test-tvos-display-performance.py:63-124](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L63-L124).

Le parcours fourni part de **`movies`**, attend que l'application et sa sélection soient prêtes, puis joue dix directions, ouvre une fiche de film, lance la vidéo locale, appuie deux fois sur Menu et attend. Ce n'est pas une mesure du lancement jusqu'à l'accueil, de l'ensemble des étagères, du guide à 24 665 chaînes, d'une recherche tapée, d'une fiche série ou d'un flux réseau réel. Le scénario de 58 093 films est distinct (`movies-many`) ; son enrichissement est conditionné à ce nom. Références : [Tests/Native/TVRemoteNavigationTests.swift:2330-2398](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2330-L2398), [Tests/Native/TVCatalogUISmoke.swift:1028-1063](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L1028-L1063).

L'appareil de référence demandé est l'Apple TV HD à 50 Hz : un cycle représente **20 ms** (1 000 / 50, calcul). Vérifier la fréquence effectivement enregistrée dans `displayHz`, sans la déduire du nom de l'appareil. Les intervalles `CADisplayLink` décrivent le service des rappels par le fil principal, pas directement chaque image effectivement présentée ni les pertes du décodeur. Les pertes AVPlayer et les blocages de lecture sont enregistrés séparément lorsqu'ils sont disponibles. Références : [Tests/Native/TVDisplayPerformance.swift:7-12](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L7-L12), [Tests/Native/TVDisplayPerformance.swift:59-87](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L87), [Tests/Native/TVDisplayPerformance.swift:97-130](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L130).

Pour chaque phase comparer `maxMs`, `p95Ms`, `p99Ms`, `missedRefreshes`, la liste `hitches`, son temps processeur, `firstCallbackMs`, l'empreinte maximale échantillonnée et l'état thermique. Attention : `overTwoRefreshes` utilise `Int((elapsed / period).rounded()) > 2`, pas un seuil continu exactement égal à 40 ms ; `probes` est cumulatif depuis le lancement. Les différences entre rapports successifs couvrent l'intervalle entre deux fins de phase, y compris les vérifications intermédiaires ; pour attribuer strictement les reconstructions à une phase, enregistrer les compteurs à son début et à sa fin. La mémoire n'est observée qu'environ toutes les 250 ms ; les intervalles commencent après le premier rappel, dont le délai est conservé séparément. Références : [Tests/Native/TVDisplayPerformance.swift:35-56](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L35-L56), [Tests/Native/TVDisplayPerformance.swift:59-85](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L85), [Tests/Native/TVDisplayPerformance.swift:97-122](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L122); [Tests/Native/TVRemoteNavigationTests.swift:2375-2379](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2375-L2379), [Tests/Native/TVRemoteNavigationTests.swift:2384](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2384).

### Comparaison de référence / candidat sur l'appareil

Proposition de procédure : même Apple TV HD, même sortie 1080p/50 Hz, mêmes préférences et même catalogue synthétique ; un seul banc à la fois. Alterner référence/candidat trois fois, sans échantillonnage des piles pour cette comparaison, plutôt que comparer deux séries exécutées dans des conditions différentes. Conserver séparément première ouverture après lancement et ouverture à chaud, puis les mesures avec le dock montré et caché et les deux axes. Les paramètres et les métadonnées conservées rendent la comparaison réexaminable ; le passage de qualification fixe les effets au maximum et désactive la bande-annonce automatique. Références : [scripts/test-tvos-display-performance.py:77-118](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L77-L118), [scripts/test-tvos-display-performance.py:127-136](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L127-L136), [Tests/Native/TVRemoteNavigationTests.swift:2335-2344](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2335-L2344), [Tests/Native/TVCatalogUISmoke.swift:1549-1573](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L1549-L1573).

Exemple pour **le parcours existant**, depuis une copie complète du dépôt sur le Mac. Les variables doivent être renseignées localement ; aucun identifiant d'appareil ni de signature ne doit être publié :

```bash
python3 scripts/test-tvos-display-performance.py \
  --device "$FLUX_QA_DEVICE" --team "$FLUX_QA_TEAM" \
  --sources "$FLUX_REFERENCE_TREE" --samples 1 \
  --output "$FLUX_BASE_RESULTS"
python3 scripts/test-tvos-display-performance.py \
  --device "$FLUX_QA_DEVICE" --team "$FLUX_QA_TEAM" \
  --sources "$FLUX_CANDIDATE_TREE" --samples 1 \
  --output "$FLUX_CANDIDATE_RESULTS"
```

Répéter cette paire trois fois avec des répertoires neufs, le même script et la même fixture dans les deux cas. `--sources` ne remplace pas les tests que le script copie depuis son propre `ROOT`. Références : [scripts/test-tvos-display-performance.py:39-47](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L39-L47), [scripts/test-tvos-display-performance.py:129-142](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L129-L142).

Faire ensuite un **passage de diagnostic distinct**, sur le scénario où le gain ou le blocage doit être expliqué :

```bash
python3 scripts/test-tvos-display-performance.py \
  --device "$FLUX_QA_DEVICE" --team "$FLUX_QA_TEAM" \
  --sources "$FLUX_CANDIDATE_TREE" --stacks --samples 1 \
  --output "$FLUX_DIAGNOSTIC_RESULTS"
python3 scripts/name-tvos-display-stacks.py \
  "$FLUX_DIAGNOSTIC_RESULTS/sample-1" \
  --symbols "$FLUX_TVOS_SYMBOLS" \
  --phases grid detail video return --top 20
```

Utiliser le dSYM de cet exécutable et les symboles de **la version tvOS de l'appareil**, pas un chemin historique recopié. L'échantillonnage des piles perturbe les mesures et n'existe que sur arm64 physique ; comparer les temps des passes simples, utiliser les piles pour attribuer le travail. XCTest active l'accessibilité : conserver sa part dans les résultats, sans appliquer une soustraction forfaitaire de 40 % tirée d'une ancienne mesure. Références : [scripts/test-tvos-display-performance.py:77-100](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L77-L100), [scripts/name-tvos-display-stacks.py:2-9](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L2-L9), [scripts/name-tvos-display-stacks.py:20-35](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L20-L35), [scripts/name-tvos-display-stacks.py:64-85](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/name-tvos-display-stacks.py#L64-L85), [Tests/Native/TVDisplayPerformance.swift:186-195](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L186-L195), [SUIVI.md:450-477](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/SUIVI.md#L450-L477).

### Couvrir les parcours absents sans inventer des options au script

Le script n'a ni option `--scenario` ni option pour choisir un test : il vise une méthode déterminée. Étendre **une copie de qualification**, avec le même instrument et la même fixture pour référence et candidat : ajouter les phases à la fois au test, à l'observateur `TVDisplayPhases` et à `PHASES` côté Python. Pour le lancement, démarrer la sonde avant la préparation et enregistrer séparément préparation, lecture locale/réseau, indexation et premier accueil utilisable ; le parcours actuel attend déjà la disponibilité avant de commencer. Références : [scripts/test-tvos-display-performance.py:18](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L18), [scripts/test-tvos-display-performance.py:98-114](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L98-L114), [scripts/test-tvos-display-performance.py:127-136](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L127-L136), [Tests/Native/TVCatalogUISmoke.swift:18-53](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L18-L53), [Tests/Native/TVRemoteNavigationTests.swift:2344-2367](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2344-L2367).

| Parcours demandé | Expérience à ajouter / associer | Ce qui doit rester vrai |
|---|---|---|
| Démarrage → accueil | Source synthétique de taille comparable, cache absent puis présent ; sonde dès la préparation, premier focus de l'accueil | Pas de demande réseau cachée dans la mesure du cache ; même catalogue final. Le stockage de catalogue a déjà son banc : [Tests/Native/CatalogStoreSmoke.swift:1-25](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/CatalogStoreSmoke.swift#L1-L25). |
| Accueil, étagères | Fixture `home-full`, visite de chaque destination, aller-retour sur une longue étagère ; repos après plusieurs destinations visitées | Tuile retrouvée, aperçu et fiche inchangés. Parcours existants : [Tests/Native/TVRemoteNavigationTests.swift:2927-3103](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2927-L3103) ; scénarios : [Tests/Native/TVCatalogUISmoke.swift:665-669](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L665-L669). |
| Films / séries, deux axes | `movies-many` et `series-many`, franchissement des anciennes pages, rangées entières, arrêt sur chaque position, dock montré/caché | Focus UIKit et logique sur la même carte ; aucun saut au Retour. Tests ciblés : [Tests/Native/TVRemoteNavigationTests.swift:3455-3640](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3455-L3640). |
| Guide à 24 665 chaînes | Nouvelle fixture de guide de cette taille, plusieurs programmes par chaîne, changement de créneau et fiche | Même heure retenue, vidéo sous-jacente continue. La liste de chaînes est paresseuse : [FluxIPTVMac/ProgrammeGuideView.swift:229-269](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ProgrammeGuideView.swift#L229-L269) ; le parcours existant est [Tests/Native/TVRemoteNavigationTests.swift:3106-3265](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3106-L3265). |
| Fiche film / série | Première ouverture puis réouvertures, changement saison/épisode, lancer puis Retour lecteur → fiche → catalogue | Même titre, même saison/épisode, mêmes coordonnées du catalogue. Tests : [Tests/Native/TVRemoteNavigationTests.swift:2030-2108](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2030-L2108), [Tests/Native/TVRemoteNavigationTests.swift:2537-2608](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2537-L2608). |
| Recherche tapée | Saisie puis effacement, plusieurs caractères rapprochés, changements de type pendant une recherche ; compter publications et `screen` | Dernière requête seule installée, focus clavier conservé, retour au catalogue mémorisé. Test fonctionnel : [Tests/Native/TVRemoteNavigationTests.swift:4228-4298](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4228-L4298). |
| Chaîne et zapping | Flux local déterministe HLS puis TS, avec arrivée normale/lente, ouverture liste et changement chaîne ; distinguer délai première image et pauses UI | Image/audio et sélection suivent la chaîne, Retour retrouve la bonne liste. Parcours : [Tests/Native/TVRemoteNavigationTests.swift:3268-3451](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3268-L3451) ; métriques de décodeur distinctes : [Tests/Native/TVDisplayPerformance.swift:123-130](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L123-L130). |

Les mesures CPU des grands catalogues existent également, mais ne sont pas des mesures de cadence : `testMeasureTheRemoteDownALongList`, `testMeasureTheRemoteThroughALargeCatalogue` et `testMeasureTheSelectionRestingOnFilms`, avec trois itérations de `XCTCPUMetric`, `XCTMemoryMetric` et `XCTClockMetric`. Garder les assertions de reconstruction existantes : trois pas dans un rang n'autorisent ni nouvelle jaquette, ni bandeau ni barre reconstruits, et au plus deux évaluations de l'écran. Références : [Tests/Native/TVRemoteNavigationTests.swift:4520-4572](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4520-L4572), [Tests/Native/TVRemoteNavigationTests.swift:4604-4629](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4604-L4629), [Tests/Native/TVRemoteNavigationTests.swift:4660-4690](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4660-L4690).

Critère proposé d'acceptation : cinq tests corrigés sans relâcher leurs assertions, aspect comparé aux captures de référence, puis réduction reproductible des pauses du parcours visé sur l'A8 sans aggravation de la mémoire, des autres parcours ni des pertes vidéo. Le banc disponible fournit des mesures et des contrôles de validité, pas une assertion garantissant un budget universel de 20 ms : [scripts/test-tvos-display-performance.py:111-118](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L111-L118), [Tests/Native/TVRemoteNavigationTests.swift:2330-2398](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2330-L2398).
