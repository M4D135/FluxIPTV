# Validation de FLUX IPTV 0.9.18 — build 59

La 0.9.18 répond aux demandes du 28 novembre au soir, faites depuis l’iPhone (numéros de `SUIVI.md`) :

- 10 : « pour la tv notre systeme 3 colonnes avec apercu a part c nase … comme canal+ chaque chaine a sa vignette aperçu video qui demarre quand on est dessus … la vignette selectionné grandit comme on a fait sur le dock » ; « regarde bien la grille de chaine tv avec aperçu sur canal+ … en gardant ma barre de gauche mais une interface moins imposante plus compacte polices … plus fines petites moins de vide inutile … favoriser haut bas gauche droite valider retour play/pause » ;
- 9, la suite : « ça doit d'ailleurs faire cet effet grandir sur tout element selectionné et brillance et effet mouvment 3d apple ».

Elle part de la 0.9.17 (`50f35bd`).

## La télévision en vignettes

- **Une vignette par chaîne** (`LiveTVChannelTile`), comme chez Canal+ : l’image de la chaîne en 16:9, son numéro en haut à gauche, son nom et son groupe dessous, en 17 et 14 points, plus petits et plus fins que les lignes de la liste. La colonne de gauche reste.
- **L’aperçu démarre dans la vignette sélectionnée**, après une seconde comme avant (`LiveTVTilePreview`) : la vidéo prend la place de l’image de la chaîne, avec « EN DIRECT » et, pendant le chargement, un indicateur. Seule la vignette sélectionnée suit l’aperçu : les autres ne sont pas redessinées quand il change de chaîne. Le panneau d’aperçu de droite et ses touches disparaissent ; un panneau replié gardé par une version précédente est oublié.
- **La vignette sélectionnée grandit de 8 %**, comme les icônes du dock, s’incline et brille sous le pouce. Les marges du cadre, 24 points sur les côtés et 20 en haut et en bas, la gardent entière, coin arrondi compris.
- **Les touches** : haut, bas, gauche et droite d’une vignette à l’autre ; « Droite » au bout d’une rangée passe à la première vignette de la suivante ; OK regarde la chaîne ; un appui long ouvre les favoris et les listes ; « Bas » depuis la dernière rangée d’une page atteint « Page suivante ».

## Des rangées entières, sur toute la hauteur

- **Seulement des rangées entières** (`DeskChannelTiles`), comme les jaquettes depuis la 0.9.17. Parmi les nombres de colonnes qui gardent une vignette entre 255 et 374 points de large, celui qui montre le plus d’image l’emporte.
- **Pas de bande vide** : là où des vignettes aussi larges que la largeur le permet laisseraient une bande sous elles, comme au-dessus du dock, des vignettes un peu moins larges remplissent la hauteur avec une rangée de plus ; les écarts d’une rangée prennent le reste de la largeur, jusqu’à deux fois et demie le plus petit, comme ceux entre les rangées.
- **Rien sous le cadre** : les rangées s’écartent d’au moins 20 points, la marge du cadre, qui garde un point de moins sous la dernière rangée : la suivante commence sous son bord.

## Une interface plus fine, au profit du fond et des jaquettes

Demande du 28 novembre, vers minuit, sur une photo des films puis de la télévision, en 0.9.15 sur l’Apple TV de la chambre : « le gui est ptet un peu trop imposant et faudrait favoriser fond et jaquette je pense, barre gauche et recherche moins epais et moins large plus compacte », puis « idem tv et serie etc ».

- **La colonne** passe de 410 à 340 points de large, sur tous les écrans du catalogue et dans les Réglages : 330 au moins, et aussi large que le dock réduit, qui peut se tenir dessous. Ses lignes s’affinent (`LiveTVScopeLabel`) : le texte de 22 à 20 points, le nombre de 19 à 16, une ligne de 56 à 50 points de haut, 4 points entre deux lignes au lieu de 7, dans les colonnes du catalogue, des favoris, de la recherche et des pays. Le nom de la colonne passe de 25 à 21 points, le champ qui filtre les catégories de 70 à 46 points de haut, et la touche du pays ou de la langue de 62 à 44.
- **La recherche** passe de 83 à 52 points de haut, son texte de 23 à 20 points ; elle ne s’étend plus que jusqu’à 600 points de large, et laisse le reste de sa ligne à l’image derrière l’écran. Vide, un champ de l’Apple TV montre un fond du système d’environ 74 points de haut : il reste dans la recherche et dans le filtre des catégories, au lieu de passer au-dessus et au-dessous.
- **La ligne du haut** : le nom de l’écran de 30 à 27 points, ce qu’il contient de 19 à 17 ; les pages, le résumé et l’actualisation, comme les touches du pied d’une page, passent de 62 à 44 points de haut (`navButton(compact:)`).
- **Ce qui reste** va aux jaquettes, aux vignettes des chaînes et à l’image du titre.

## Grandir, briller, s’incliner sur tout élément sélectionné

- **Sur l’Apple TV, chaque touche sous la télécommande** grandit un peu, s’incline avec le pouce, et la lumière la parcourt, comme les jaquettes et les vignettes (`fluxFocusLift`) : les touches du bureau (`DeskFocusStyle`), celles du haut des écrans (`DeskHeaderButton`), celles de la fiche d’un film ou d’une série et ses épisodes (`MediaDetailControlStyle`, `MediaDetailEpisodeStyle`), celles du lecteur (`DeskKeyStyle`). Le mouvement est celui des jaquettes (`FluxFocusLean`), plus doux pour une touche ou une ligne. Le Mac, l’iPhone et l’iPad ne changent pas.

## Les bancs

- **Captures** : une chaîne sélectionnée doit mesurer au moins 250 × 180 points, sa vignette et ses lignes, au lieu d’une ligne de liste.
- **Parcours de la télécommande** : les flèches seules atteignent la recherche, la colonne, les vignettes le long de leurs rangées et jusqu’à la rangée suivante, et le dock, puis reviennent ; l’aperçu suit la vignette sous la télécommande. « Droite » après la dernière vignette d’une rangée mène à la première de la suivante. Les chaînes se tiennent en vignettes, quatre par rangée au moins à côté de la colonne, sans panneau d’aperçu ; la colonne se replie et revient ; « Bas » depuis la dernière rangée d’une page atteint « Page suivante », qui montre la page suivante depuis sa première chaîne.
- **Mac** : `keys-edge-right` vérifie que « Droite » parcourt une rangée de vignettes puis passe à la première de la suivante, quel que soit leur nombre par rangée ; `keys-fold-preview`, qui repliait le panneau d’aperçu, disparaît avec lui. Les touches d’un scénario comptent l’écart qu’il leur donne, pas l’horloge de la machine : une suite rapide s’arrête à un bord, une touche après une pause le franchit, sur une machine lente comme sur une rapide. Le journal donne la sélection après chaque touche (`Keys trace`).
- **Cœur** : `swift test` vérifie la disposition des vignettes (rangées entières, bornes de largeur, écarts, remplissage de la hauteur au-dessus du dock) et l’oubli d’un panneau d’aperçu replié.

## Exécuté

Au simulateur Apple TV (tvOS 27.2, Apple TV 4K en 1080p) et sur le Mac, dans la nuit du 28 au 29 novembre.

- **Compilations et cœur** : l’application de l’Apple TV telle qu’elle part sur l’App Store et celle des bancs, les parcours de la télécommande, l’iPhone et l’iPad, le Mac et sa version App Store compilent ; `swift test` passe 243 tests, dont la disposition des vignettes.
- **Captures choisies de l’interface plus fine**, depuis une copie figée de `c298f1b` : les films, les séries et la télévision avec et sans le dock, la colonne repliée, les Réglages, un résultat de recherche. Elles ont montré un défaut, corrigé dans `b3867b2` : vide, un champ de l’Apple TV dessine un fond du système d’environ 74 points de haut, quelle que soit la hauteur qu’on lui donne ; il passait au-dessus et au-dessous de la recherche affinée et du filtre des catégories. Revérifié depuis une copie figée de `b3867b2` : les films avec et sans le dock, la télévision, la recherche vide et avec un résultat, le choix du pays.
- **Apple TV, banc complet**, construit depuis une copie figée de `b3867b2` : les 45 captures sans erreur, dont 42 écrans où le focus natif tient sur le contrôle voulu ; les 37 parcours de la télécommande passent (7 mesures sautées, comme dans toute livraison). Sur `727a33a`, deux parcours échouaient parce qu’ils supposaient l’ancienne liste ; l’application y était juste :
  - « Menu » qui retrace les écrans vérifiait que la première chaîne restait à l’écran ; après la descente le long des rangées, les vignettes ne gardent chargé que ce qui se voit autour. Le parcours vérifie la chaîne que la télécommande a quittée.
  - Le pointeur tiré vers la gauche, depuis la troisième vignette de la première rangée, devait sortir de la liste ; à la largeur d’une liste de lignes, le pouce du banc n’allait pas assez loin pour traverser quatre vignettes. Le parcours tire jusqu’à sortir, puis revient sur la première vignette.
  Ces deux parcours passent, rejoués depuis la copie de `b3867b2` avant le banc complet, puis dans celui-ci. Sous la télécommande, le champ de recherche devient blanc dans son cadre (captures des parcours).
- **Mac** : le banc en local passe en 390 s, avec 206 images, depuis une copie figée de `cc51162`. Il n’avait pas encore tourné sur les vignettes : son premier passage s’arrêtait sur `keys-edge-right`, qui attendait le panneau d’aperçu de droite ; l’application y était juste. Les 31 parcours de touches passent, et les captures de la télévision montrent 20 vignettes entières avec le dock, cinq par rangée, 16 plus grandes sans lui, quatre par rangée, la sélection entière dans son cadre. Les scénarios de la recherche, qui demandent la fenêtre active, ne se jouent pas en local.
- **La CI de la 0.9.17** (`50f35bd`) a échoué sur le banc du Mac, et seulement là, sur les deux branches : `keys-folder` finissait sur Actualiser au lieu du dossier du dock sur `main`, et une capture lançait une lecture sur `work/three-rooms-0.9.0`. Le banc y joue ses touches dans une fenêtre visible. Une première piste, la première sélection native de la fenêtre arrivée après les premières touches, a donné `cc51162` : les touches l’attendaient, et le journal donnait la sélection après chaque touche.
- **La CI de la 0.9.18** (`7e5fc0d`) a échoué au même endroit, sur `keys-dossier` sur `main` et sur `keys-folder` sur la branche. La trace des touches a écarté cette piste et montré la cause. Une flèche qui suit une pause de 0,4 s est un appui frais, qui franchit un bord : « Bas » sur le dock mène en haut de l’écran, « Droite » au bout de la ligne du haut mène au dock. Le banc enchaîne ses touches à 60 ms, mais sur la machine hébergée, qui dessine la fenêtre à l’écran, une touche attendait derrière la précédente plus longtemps que cette pause : la troisième flèche « Bas » passait du dock à la recherche, puis les flèches parcouraient la ligne du haut et revenaient au dock. Depuis `0f19544`, les touches d’un scénario comptent l’écart qu’il leur donne, pas l’horloge, et l’attente de `cc51162` revient à ce qu’elle était. Vérifié hors de l’écran, le fil principal bloqué 0,45 s après chaque touche comme sur une machine lente : sans la correction, `keys-folder` échoue avec la trace de la CI ; avec elle, les 31 parcours de touches passent ; le banc complet, sans le blocage, passe en 403 s avec 206 images, et l’Apple TV et l’iPhone compilent. L’application n’était pas en cause : une pause de l’utilisateur franchit le bord, comme voulu. La CI de `3b0fad2` le confirme sur la machine hébergée : le banc du Mac y passe en entier, et `keys-folder` comme `keys-dossier` s’arrêtent au bord du dock ; sur `main`, toute cette CI passe, l’Apple TV comprise.
- **Le reste de la CI de la 0.9.18** (`7e5fc0d`, sur `work/three-rooms-0.9.0`) passe : le cœur, l’iPhone, l’Apple TV pour l’appareil, et le banc complet de l’Apple TV au simulateur, sur la machine hébergée.
- **Pile du fil principal** : les 14 écrans restent sous 512 Ko ; le plus profond est toujours la série (374 Ko), la grande liste des chaînes en vignettes en prend 299, comme les autres.

## Fluidité

Mesures alternées de la 0.9.17 et de la 0.9.18, au simulateur Apple TV 4K (tvOS 27.2, 1080p), le 29 novembre de 1 h 06 à 1 h 28, sans le dock, comme l’application s’ouvre par défaut (`TEST_RUNNER_FLUX_UI_DOCK_HIDDEN=1`). Chaque version a été construite depuis une copie figée de ses sources (`50f35bd` et `b3867b2`) ; deux séries de chaque, l’une après l’autre (0.9.17, 0.9.18, 0.9.17, 0.9.18), de trois passages chacune. Les chiffres sont en millions d’instructions du processus de l’application :

| Parcours | 0.9.17 | 0.9.18 | Écart |
|---|---|---|---|
| La télévision au repos, 24 665 chaînes | 85 et 85 | 85 et 84 | — |
| Vingt appuis sur « Bas » puis vingt sur « Haut » dans les chaînes | 8 802 et 8 776 | 6 081 et 6 174 | −30 % |
| La sélection posée sur dix films | 3 428 et 3 432 | 3 509 et 3 497 | +2 % |
| La télécommande à travers un grand catalogue de films | 5 660 et 5 614 | 5 754 et 5 777 | +2 % |
| L’accueil au repos | 105 et 107 | 107 et 109 | +2 % |

- **Les chaînes** : le parcours n’est plus le même. Dans la liste de la 0.9.17, vingt appuis sur « Bas » descendaient vingt lignes. Dans les vignettes, une page tient huit rangées de cinq chaînes : les huit premiers appuis la descendent jusqu’à « Page suivante », les autres restent sans effet, et « Haut » remonte de même jusqu’à la ligne de la recherche. Il coûte 30 % de moins en tout, mais il fait moins de chemin : par passage, 47 chaînes redessinées au lieu de 67, et l’écran entier reconstruit 5 fois au lieu de 3 environ (15 et 8 sur les trois passages), ce qui reste à expliquer. Rapporté aux appuis qui ont un effet, une rangée de vignettes qui entre à l’écran coûte plus qu’une ligne de la liste.
- **Mémoire** : la télévision au repos tient au plus 77 Mo au lieu de 99 : le panneau d’aperçu de droite n’existe plus. Ailleurs, 1 à 2 Mo de plus.
- **Les films** : autant de jaquettes redessinées qu’en 0.9.17 (427 sur le grand catalogue, 147 sur la sélection, sur les trois passages), sept par rangée sans le dock comme avant, un peu plus grandes ; 2 % d’instructions de plus.
- **Temps de calcul** : sur les chaînes, de 1,45 et 1,39 s à 1,16 et 1,14 s par passage ; ailleurs, il varie d’une série à l’autre plus que d’une version à l’autre.

## Non vérifié

- **Sur une Apple TV** : la 0.9.18 n’y est pas installée ; celle de la chambre est en 0.9.15 et attend l’accord de David. La lumière et l’inclinaison sous le pouce, maintenant sur chaque touche, ne s’essaient pas au simulateur, qui n’a pas de surface tactile : seuls la taille et la place de la sélection sont vérifiées. Elles sont à juger sur l’Apple TV HD de la chambre, comme l’aperçu dans une vignette sur un vrai flux.
- Au Mac, les scénarios qui demandent la fenêtre active.

## Limites connues

- Le panneau d’aperçu de droite et sa touche n’existent plus : l’aperçu se regarde dans la vignette sélectionnée.
- Une rangée de vignettes qui entre à l’écran coûte plus qu’une ligne de la liste, et l’écran entier se reconstruit environ 5 fois par passage au lieu de 3 dans les chaînes : c’est à mesurer de près avant d’y toucher.
- Sous la télécommande, un champ de l’Apple TV devient blanc, comme le système le dessine ; vide, son fond reste dans son cadre.
