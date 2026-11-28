# Validation de FLUX IPTV 0.9.17 — build 58

La 0.9.17 répond aux demandes du 28 novembre au soir, faites depuis l’iPhone devant l’Apple TV de la chambre (numéros de `SUIVI.md`) :

- 3 : « une seule ligne c peu il faut au moins deux lignes de film et compacte le haut limite ou trouve une astuce » (photos des films et des séries) ;
- 4 et 5 : « description repliable pour mode grille avec 3 lignes minimum pour recherche rapide » ; « texte tronqué faut pouvoir lire la suite... » ;
- 6 : « par defaut pas de dock partout, on l'active dans option comme c actuellement mais par defaut on desactive » ;
- 7 : « apercu automatique des chaines tv activé 1s par defaut aussi » ;
- 8 : « en qualité on est pas mal sur l'apple tv chambre, bench moins severe » ; « je veux rester en qualité max tant que possible, quand on reduit on doit lever des choses peu visibles, ne pas nuire a la qualité » ;
- 9, en partie : « le genre de mouvement quand on glisse pas fort que ça fait dans l'app tv au menu principal … l'effet genre 3d de mouvement des icones » ;
- 13 : « prend bien toute la place sur les bords aussi là on gache trop de place a coup de marges etc, maximize au max recup de la place tant que posible pour afficher au mieux tout » ;
- 14 : « mieux », sur la capture sans dock à sept jaquettes par rangée ; puis « mais j'aime pas les jaquette hors cadre en base, c pas joli ça fait buggé », « hors cadre en bas ».

Elle part de la 0.9.16 (`770647d`) et de `6028483`, qui ne touche que la CI : sur la machine hébergée, un parcours de la télécommande qui échoue est rejoué une fois.

## Deux rangées de films, rien hors du cadre

En 0.9.16, sous la bannière des films et des séries, l’Apple TV montrait cinq jaquettes par rangée et une seule rangée entière ; la suivante passait sous le bord de l’écran.

- **La bannière se resserre** (`SelectionBanner`) : son nom de 48 à 40 points, son résumé un cran plus petit (du corps du texte à l’accroche), trois lignes au moins, la distribution sur une ligne. Sa hauteur au plus bas est celle de trois lignes de résumé (`selectionBannerFloor`).
- **Les jaquettes se resserrent** jusqu’à ce que deux rangées entières tiennent sous ce plancher (`sleeveColumns`, `updateDeskColumns`). Sur un téléviseur 1080p : sept par rangée sans le dock, la jaquette sélectionnée à 195 × 297 points, agrandie ; neuf avec le dock, 151 × 230. La page reste de douze rangées : 84 films par page sans le dock, 692 pages pour les 58 093 films du catalogue de démonstration ; 108 et 538 avec lui.
- **Le cadre ne tient que des rangées entières.** La bannière prend toute la hauteur que laissent les rangées entières (`selectionBannerHeight`, `wholeSleeveRows`) : un écran plus haut agrandit la bannière, pas une rangée coupée. Sur l’Apple TV, la grille coupe ce qui passe son bord (`.clipped()`), et la rangée suivante commence juste sous ce bord : une rangée qui défile y entre sans dépasser dessous.
- **La sélection reste dans le cadre.** La jaquette sélectionnée grandit de 6 % et suit le pouce ; les rangées de l’Apple TV s’écartent de 12 points au lieu de 8 (`sleeveRowGap`), et la dernière rangée garde cette place sous elle (`sleeveRowsEdges`). Avant cet écart, le banc trouvait la sélection de la dernière rangée coupée d’un demi-point à trois points par le cadre.

## Le résumé qui se déplie

La touche **Lire tout le résumé**, au bout de la ligne de la recherche, entre les pages et le rechargement, déplie le résumé en entier ; elle devient alors **Replier le résumé**. Il se lit au pied de la bannière (`SelectionBanner`, `low`), au-dessus d’une rangée de jaquettes ; l’image du titre remplit ce qu’il laisse au-dessus. La même touche le replie, et le choix reste d’un lancement à l’autre. Replié, le résumé tient trois lignes au moins.

## Toute la place de l’écran

- **Les marges du bureau** (`Desk.screenMargins`) passent à 24 points en haut, 20 en bas et 28 sur les côtés, au lieu des 60 et des 80 que tvOS garde autour de l’image d’un téléviseur, pour les postes qui en coupent les bords. Le Mac garde les mêmes dans sa fenêtre, à son échelle.
- **UIKit les suit sur l’Apple TV** (`FluxTelevisionMargins`). Ignorer la zone sûre dans SwiftUI ne suffisait pas : UIKit gardait ses 60 points au pied de l’écran. La colonne passait sous le bord, et le moteur du focus tenait la dernière rangée hors de cette bande. Une vue sans taille pose désormais sur le contrôleur racine des marges supplémentaires négatives, qui ramènent celles du système à celles du bureau ; SwiftUI, les listes d’UIKit et le focus s’accordent sur les mêmes bords.
- **Les espaces internes se resserrent**, en points d’un téléviseur : de 24 à 16 entre la colonne et le contenu, de 32 à 8 de chaque côté du bureau, de 16 à 11 sous la ligne de la recherche, de 14 à 8 entre la bannière et les jaquettes, de 14 à 6 au-dessus du bureau.
- **Mesuré par le banc** sur l’accueil : la zone utile va de 28 à 1 892 points en largeur et de 24 à 1 060 en hauteur (1 864 × 1 036), contre 80 à 1 840 et 60 à 1 020 en 0.9.16 (1 760 × 960), soit 14 % de surface en plus. L’image du titre, les fonds et la vidéo vont toujours jusqu’au bord.

## Le dock, l’aperçu des chaînes, la qualité

- **Pas de dock par défaut** : `FluxDockVisibility.defaultValue` passe à faux. Réglages › Dock › Emplacement › « Afficher le dock sur les écrans » le rend.
- **L’aperçu des chaînes dans tous les préréglages**, Fluide compris ; il démarre après une seconde, comme avant.
- **Sur un appareil déjà réglé aussi.** David a redemandé ces deux réglages le 28 novembre à 23 h, l’Apple TV de la chambre encore en 0.9.15 : « par defaut pas de dock partout … par defaut on desactive », « apercu automatique des chaines tv activé 1s par defaut aussi ». Jusque-là, un choix enregistré par une version précédente restait : un dock montré par la remise à zéro de la page Dock ou par un essai de l’interrupteur, un aperçu coupé par le préréglage Fluide, que l’Apple TV HD recevait d’Automatique. Les trois clés changent avec la 0.9.17 (`fluxiptv.dock.shown.v2`, `fluxiptv.liveTV.automaticPreview.v2`, `fluxiptv.liveTV.previewDelay.v2`) : après la mise à jour, chaque appareil part sans dock, l’aperçu des chaînes après une seconde, et ce qu’on y règle ensuite reste. Le lancement efface les anciennes clés (`FluxRetiredPreferences`), avec la marque de la migration de la 0.9.4, devenue sans objet.
- **Automatique choisit Qualité** sur toutes les Apple TV, l’Apple TV HD comprise, et sur tous les Mac ; Équilibré sur un iPhone ou un iPad modeste. Jusqu’à la 0.9.16, l’Apple TV HD recevait Fluide, la première Apple TV 4K et un Mac Intel Équilibré. Équilibré ne retire plus que le reflet qui traverse un panneau ; Fluide retire le verre, les mouvements et ce reflet. Tous gardent les fonds et l’aperçu.
- **La taille de l’image du titre suit l’appareil**, plus le préréglage (`FluxDeviceClass.pictureWidth`) : 1 280 pixels de large sur une Apple TV HD, 1 600 sur la première Apple TV 4K et un Mac Intel, 1 920 ailleurs. Sur les appareils les plus lents (`modest`), la sélection se repose un peu plus longtemps avant que l’image soit composée.

## Le mouvement sous le pouce

- **L’Apple TV HD et la première Apple TV 4K inclinent de nouveau la sélection** (`FluxFocusLean`). Jusqu’à la 0.9.16, elles n’inclinaient rien : suivre le pouce à chacun de ses mouvements s’y voyait par saccades. Le pouce y est désormais lu vingt fois par seconde au plus (`RemoteTouch.gentleLeans`), et la jaquette ou la chaîne glisse en 50 ms d’une position à la suivante. Les Apple TV récentes gardent le suivi direct.
- **Une lumière parcourt la sélection avec le pouce** (`FluxFocusShine`), sur les jaquettes et sur les chaînes, comme sur les icônes de l’écran d’accueil de l’Apple TV : au repos en haut, elle suit le pouce. Seule cette vue lit le pouce : rien d’autre n’est redessiné. Les deux suivent le réglage des mouvements.
- Le reste de la demande 9, grandir, briller et s’incliner sur tout élément sélectionné, est pour la 0.9.18.

## Les bancs

- **Taille des jaquettes** : le banc de l’Apple TV refuse une jaquette sélectionnée de moins de 170 × 255 points sans le dock et de 130 × 195 avec lui, au lieu de 240 × 350 ; les saisons d’une série gardent 240 × 350.
- **Captures en plus** : la grande grille des films sans le dock (`nodock:`) et avec le résumé déplié (`story:`), 42 écrans en tout.
- **Zone sûre** : le banc lit celle de l’application (`appSafeFrame`), plus celle de la fenêtre, pour juger qu’un élément sélectionné est entièrement visible.
- **Parcours de la télécommande** : ils ne supposent plus cinq jaquettes par rangée ; ils comptent celles de la première rangée (`sleevesPerRow`) et en tirent la taille des pages, la dernière rangée et le milieu de la grille. Sur le Mac, le parcours des touches du haut passe par la nouvelle touche du résumé.
- **Cœur** : `swift test` vérifie le dock masqué par défaut, Qualité sur toutes les Apple TV et tous les Mac, la taille des images par appareil, et l’aperçu dans chaque préréglage.

## Exécuté

Au simulateur Apple TV (tvOS 27.2, Apple TV 4K en 1080p) et sur le Mac, le 28 novembre au soir.

- **Compilations et cœur** : l’application de l’Apple TV telle qu’elle part sur l’App Store et celle des bancs, les parcours de la télécommande, l’iPhone et l’iPad, le Mac et sa version App Store compilent ; l’application du Mac se construit en production ; `swift test` passe 242 tests.
- **Apple TV, captures choisies**, après le dernier changement : onze écrans sans erreur — les films, la grande grille des films avec et sans le dock et avec le résumé déplié, les séries, un résultat de recherche, la grande liste des chaînes, l’accueil, les Réglages, la lecture d’un film. Sans le dock, deux rangées entières de sept jaquettes, rien sous le cadre ; avec le résumé déplié, une rangée sous le résumé.
- **Apple TV, banc complet**, construit depuis une copie figée de `669e4c6` : les 44 scénarios capturés sans erreur ; 35 des 37 parcours de la télécommande passent (7 mesures sautées, comme dans toute livraison). Les deux autres supposaient l’ancienne grille, et l’application y était juste :
  - « Bas » depuis chaque chaîne de la dernière rangée comptait quatre chaînes par rangée ; il y en a cinq depuis les marges de la 0.9.17. Le parcours compte désormais celles de la première rangée.
  - « Menu » qui retrace les écrans descendait au dock depuis le premier film ; à neuf jaquettes par rangée, celui-ci ne passe plus au-dessus du dock, et « Bas » mène, à juste titre, à la touche Accueil de la barre. Le parcours part désormais du troisième film.
  Les deux parcours corrigés (`7fa7f91`) passent, rejoués depuis une copie figée de `9de9254`.
- **Séries** : le banc capture aussi la grande grille des séries, avec et sans le dock (`series-many`, 15 796 séries), sans erreur : deux rangées entières de sept jaquettes sans le dock, de neuf avec lui, rien sous le cadre.
- **Pile du fil principal** : les 14 écrans restent sous 512 Ko ; le plus profond est toujours la série (374 Ko).
- **Mac** : le banc en local passe, en 414 s sur le worktree puis en 419 s sur la copie figée de `669e4c6`, avec 208 images. Les scénarios de la recherche, qui demandent la fenêtre active, ne se jouent pas en local.
- **Après le changement des clés** (`f775676`, le 28 novembre de 23 h 11 à 23 h 33) : toutes les cibles compilent, `swift test` passe 242 tests. Depuis une copie figée de ce commit, cinq écrans de l’Apple TV sans erreur — le dock et ses raccourcis, l’accueil, la grande grille des films sans le dock, la grande liste des chaînes, les Réglages — et les huit parcours de la télécommande qui passent par le dock ou l’aperçu des chaînes : les zones de l’écran aux flèches, aucun appui sans effet, Menu comme le retour d’un navigateur, un écran sans le dock, le pointeur sur les touches du haut des Réglages, la barre de l’accueil, les raccourcis et le dossier du dock, l’heure d’un film. Le banc du Mac passe, en 394 s, avec 208 images.

## Fluidité

Mesures alternées de la 0.9.16 et de la 0.9.17, au simulateur Apple TV 4K (tvOS 27.2, 1080p), le 28 novembre de 22 h 35 à 22 h 50. Chaque version a été construite depuis une copie figée de ses sources (`e80329b` et `669e4c6`). On a joué deux séries de chaque version, l’une après l’autre (0.9.16, 0.9.17, 0.9.16, 0.9.17), de trois passages chacune. Les parcours gardent le dock, comme le banc : neuf jaquettes par rangée en 0.9.17, le plus qu’elle dessine. Les chiffres sont en millions d’instructions du processus de l’application :

| Parcours | 0.9.16 | 0.9.17 | Écart |
|---|---|---|---|
| La sélection posée sur dix films | 3 427 et 3 400 | 4 943 et 4 953 | +45 % |
| La télécommande à travers un grand catalogue | 4 169 et 4 201 | 7 360 et 7 314 | +75 % |
| L’accueil au repos | 106 et 108 | 107 et 107 | — |

- **D’où vient l’écart** : chaque appui sur « Bas » fait entrer une rangée entière de jaquettes, et une rangée en compte neuf avec le dock au lieu de cinq. Les jaquettes redessinées passent de 110 à 186 sur la sélection et de 310 à 546 sur le grand catalogue : une rangée par appui, comme avant, soit 1,7 à 1,8 fois plus de jaquettes. Les instructions suivent la même proportion : chaque jaquette coûte autant qu’en 0.9.16, l’écran en montre plus. Aucun écran entier, aucun bandeau, aucune barre n’est redessiné.
- **Mémoire** : au plus 153 Mo sur la sélection et 156 Mo sur le grand catalogue, contre 131 et 133 Mo : les jaquettes de plus, gardées en mémoire vive.
- **Temps de calcul** : de 0,79 et 0,97 s à 0,98 et 1,23 s sur la sélection ; de 0,72 et 0,82 s à 0,93 et 1,05 s sur le grand catalogue.
- **Sans le dock, comme l’application s’ouvre par défaut** (`TEST_RUNNER_FLUX_UI_DOCK_HIDDEN=1`, copie figée de `9de9254`, dont l’application est celle de `669e4c6`) : deux séries de plus, prises de 23 h 03 à 23 h 11, après les quatre autres et sans alternance. Sept jaquettes par rangée : la sélection posée sur dix films coûte 3 428 et 3 456 millions d’instructions, autant que la 0.9.16 (+0,8 %) ; le grand catalogue 5 650 et 5 622, soit +35 %, pour 427 jaquettes redessinées au lieu de 310. Au plus 139 et 148 Mo de mémoire ; 0,70 et 0,72 s de calcul sur la sélection, 0,89 et 0,91 s sur le grand catalogue. L’accueil au repos donne 106 puis 136 millions : le même écart du simulateur qu’entre les séries de la 0.9.15.

## Non vérifié

- **La mise à jour d’un appareil déjà réglé** : le passage aux nouvelles clés ne s’essaie qu’au simulateur, sur des réglages neufs, et `swift test` vérifie l’effacement des anciennes ; il est à voir sur l’Apple TV de la chambre, encore en 0.9.15.
- **Sur une Apple TV** : la 0.9.17 n’y est pas installée ; celle de la chambre attend l’accord de David. L’inclinaison adoucie et la lumière sous le pouce ne s’essaient pas au simulateur, qui n’a pas de surface tactile : seule leur position est vérifiée. Elles sont à juger sur l’Apple TV HD de la chambre.
- **Les bords d’un téléviseur** : un poste réglé pour couper les bords de l’image (surbalayage) couperait aussi les 24 et 28 points du bureau. Sur un téléviseur réglé en image entière, rien n’est coupé.
- Au Mac, les scénarios qui demandent la fenêtre active.

## Limites connues

- Une rangée de jaquettes qui entre à l’écran coûte 1,4 fois celle de la 0.9.16 sans le dock (sept jaquettes au lieu de cinq), 1,8 fois avec lui (neuf) : chaque jaquette coûte autant, la rangée en compte plus.
- Les marges du bureau ne se règlent pas dans l’application : un téléviseur qui coupe les bords de l’image se règle dans ses propres menus, en image entière.
- Le résumé déplié ne laisse qu’une rangée de jaquettes ; il se replie de la même touche.
