# Validation de FLUX IPTV 0.9.14 — build 55

La 0.9.14 nomme le titre sélectionné en haut des films et des séries, et en fait le fond de l’écran. Sur le Mac et sur l’Apple TV, d’un même code, une bannière au-dessus du catalogue donne la catégorie du titre qui a la sélection, son nom, l’année, la durée et les genres, sa note, son résumé et sa distribution. Quand la sélection se pose, le fond de l’écran devient l’image large du titre, ou, faute d’image large, son affiche étalée. Les jaquettes du catalogue perdent leur légende, que la bannière remplace.

David l’a demandé le 28 novembre 2026, après l’exploration de Plex et de Canal+ sur l’Apple TV de la chambre : « le fait de faire le fond d'ecran de la jaquette du film ou serie selectionnée c sympa ». Le même jour : « je veux version appltv et macosx etc identiques », puis « on tire partie du maximum du materiel mais on garde une fluidité intacte, c'est la priorité ».

Pour le reste, les validations de la 0.9.13 ([VALIDATION-0.9.13.md](VALIDATION-0.9.13.md)) et des versions précédentes valent toujours, avec leurs limites.

Les vérifications ont été faites le 28 novembre 2026 :
- sur un Mac Apple Silicon, macOS 27.2.1, Xcode 27.2 ;
- au simulateur Apple TV 4K (4e génération), en 1080p, sous tvOS 27.2 ;
- sur l’état final des sources.

## Ce qui change pour la vérification

- **La bannière.** Elle suit la sélection d’elle-même, comme l’aperçu, sans reconstruire l’écran : un appui le long d’un rang ne reconstruit toujours ni l’écran ni une jaquette. Elle prend ce que le catalogue laisse au-dessus d’une rangée entière de jaquettes, entre 170 et 330 points de l’Apple TV, et tient trois lignes du résumé sur une Apple TV en 1080p. Son texte s’arrête aux six dixièmes de sa largeur : l’image se voit à droite, comme sur Plex.
- **Les informations.** Ce que la liste connaît s’affiche aussitôt. Une fois la sélection posée, la source est interrogée : pour Xtream, `get_vod_info` ou `get_series_info`, qui donnent aussi l’image large (`backdrop_path`), jusqu’ici laissée de côté ; 96 réponses sont gardées. L’année, la durée (« 1 h 48 » pour « 01:48:00 », « 108 » ou « 108 min »), les genres, la note (« 8,4 ») et les noms passent par les mêmes fonctions dans la bannière et dans la fiche (`TitleFacts`), couvertes par cinq nouveaux tests du cœur.
- **L’image du fond.** Elle n’est demandée et composée qu’une fois la sélection posée depuis 0,38 s, 0,65 s sur une Apple TV HD, que l’application tient en Fluide : une course dans la liste ne décode rien. Elle est composée une fois, hors du fil principal, en une seule image opaque : l’image large calée en haut à droite, fondue vers la gauche et vers le bas dans une teinte tirée de sa couleur moyenne, puis assombrie sous le texte de la bannière et sous l’en-tête d’autant plus qu’elle y est claire — un ciel de jour bien plus qu’une nuit —, et au pied sous les jaquettes. Faute d’image large, l’affiche, réduite à douze pixels puis étalée sous la même teinte. 1 920 pixels de large sur une Apple TV 4K récente et sur un Mac à puce Apple, 1 600 sur une Apple TV 4K de première génération et sur un Mac Intel, 1 280 sur une Apple TV HD, selon le réglage que l’application recommande à chacune ; l’affiche étalée, qui n’est que des couleurs, au quart. Quatre images composées restent en mémoire, 40 Mo au plus.
- **Le fondu.** L’image tient dans une seule couche ; Core Animation la fond dans la suivante en 0,45 s, de lui-même, sans travail de l’application pendant le fondu, et sans fondu quand les animations sont réduites. Aucun masque ni flou en direct, sinon le flou déjà appliqué au fond quand une fiche s’ouvre.
- **Le fond du thème** revient quand aucun titre n’est sélectionné : l’accueil, la télévision, les Réglages, la lecture.
- **Le pied d’une page.** Sur l’Apple TV, Bas depuis n’importe quel titre de la dernière rangée d’une page mène à Page suivante, ou à Page précédente sur la dernière page, sous les chaînes comme sous les films et les séries. La télécommande ne descend que vers ce qui se tient sous le titre : la colonne et l’aperçu repliés, quatre chaînes par rangée, seule la troisième avait Page suivante sous elle, et sous la deuxième ne se tenait que Page précédente, inactive en première page (« impossible d'aller sur boutons page precedente suivante », photo du téléviseur, 28 novembre). Le pied de page répond désormais comme un tout, de toute sa largeur (`focusSection`) ; venue d’un titre, la télécommande y passe de Page précédente à Page suivante, comme depuis la 0.9.12.
- **L’ascenseur, seulement pendant le défilement.** En mode souris, sur le tableau des chaînes, la grille des films et des séries et les listes de la colonne, le pointeur reste un pointeur ; il ne prend la forme de l’ascenseur que pendant que Haut ou Bas font défiler la liste sous lui, et la quitte dès que la liste s’arrête (0,45 s) ou qu’il part en travers (24 points). Il entre dans la liste là où il arrive, sans sauter vers son milieu ; au-dessus ou au-dessous du milieu, Haut et Bas l’y mènent d’abord, puis font défiler la liste ; la liste au bout, ils le mènent jusqu’à sa première ou sa dernière rangée, et ne l’en font sortir qu’au-delà (« pas top cet ascenseur qui pop perma la c jusque quand on est sur le tableau et qu'on fait haut ou bas c tout sinon pointeur », photo du téléviseur, 28 novembre : l’ascenseur sur une chaîne, la sélection deux rangées plus bas). Le pouce qui appuie sur une flèche du pourtour, puis 0,3 s après, ne déplace plus le pointeur : la flèche déplace la sélection, et le pointeur la suit.
- **Les jaquettes sans légende.** Dans le bureau du Mac et de l’Apple TV, une jaquette ne porte plus son nom, son format ni sa catégorie : la bannière les donne. Sa barre de progression se pose sur l’image, et une jaquette sans image écrit son nom. L’iPhone et l’iPad gardent leurs légendes.

## Exécuté

| Vérification | Résultat |
|---|---|
| Vérification de types : Mac (production, et avec le banc du Mac), tvOS, tvOS du banc, parcours de la télécommande, variante App Store pour tvOS, et iPhone et iPad (simulateur) | Aucune erreur. |
| Tests du cœur (`swift test`) | 235 tests, aucun échec, dont les cinq nouveaux et celui du pointeur sur une liste, réécrit pour l’ascenseur. |
| Captures Apple TV des écrans touchés (`FLUX_TVOS_CAPTURES`) : films, grande grille, grille légère, recherche, dock, fiche d’un film, fiche d’une série, saisons, accueil, télévision, fiche au thème Art déco, films la colonne repliée | Toutes valides. Chaque écran de films attend l’image du film sélectionné et la nomme dans son rapport (`selectionBackdropShown`) ; l’accueil et la télévision gardent le fond du thème. Regardées par le Spark, puis par Claude, en trois passes : voir plus bas. |
| Le nouveau parcours (`testTheBannerAndThePictureFollowTheSelection`) et celui qui compte ce qu’un appui reconstruit | Réussis, en 25,5 s et 26,0 s dans le banc complet. Le long d’un rang de 58 093 films, trois appuis ne reconstruisent ni l’écran, ni une jaquette, ni la bande du haut, ni la barre : zéro partout, comme en 0.9.13. |
| Les deux parcours du pied de page (`testDownFromEveryChannelOfTheLastRowReachesTheFoot`, `testDownFromTheFirstSleeveOfTheLastRowReachesTheFoot`), sans le correctif, sur une copie des sources finales | Échouent tous les deux, comme sur la photo : Bas depuis la deuxième chaîne de la dernière rangée, à quatre chaînes par rangée, ne donne pas la télécommande à Page suivante (ligne 1246), ni Bas depuis le premier film de la dernière rangée (ligne 1275). |
| Les mêmes avec le correctif, et le parcours des panneaux repliés et celui des pages d’un grand catalogue, qui passaient en 0.9.13 | Les deux parcours du pied réussis, en 32,4 s et 19,1 s, et celui des panneaux repliés, en 47,9 s. Celui des pages échouait : il attendait les jaquettes juste sous la ligne de la recherche, à moins de 240 points du haut de l’écran ; la bannière s’y tient désormais, et les jaquettes commencent à 479 points. Il attend maintenant la bannière sous la recherche et les jaquettes sous la bannière, et réussit, en 27,2 s. |
| Les neuf parcours du pointeur et celui des pages, sur les sources de l’ascenseur | Tous réussis. Celui de la liste des chaînes, en 18,1 s, trace : le pointeur entre dans la liste, sous sa forme (`shape:pointer`) ; la liste défile sous lui, qui prend la forme de l’ascenseur (`scrolling:scroll`), garde sa hauteur, puis reprend la sienne une fois la liste arrêtée (`rested:pointer`) ; la sélection passe de la huitième chaîne à la dix-huitième ; remonté au-delà du haut de la liste, il donne la télécommande à la deuxième chaîne de la première rangée (`top:first-row`) ; tiré vers la gauche, il sort, revient, et son clic regarde la première chaîne. |
| Banc Mac avec la galerie (`FLUX_CATALOG_UI_BACKGROUND=1 FLUX_CATALOG_UI_GALLERY=1 scripts/test-catalog-ui.sh`) | 101 captures et 32 scénarios de touches, aucun échec ; 5 min 29 de la première capture à la dernière, 6 min 32 compilation comprise. Comme en 0.9.13, ce mode laisse de côté les scénarios de la recherche qui demandent la fenêtre active. Les écrans des films, des séries et de la télévision, regardés par le Spark puis par Claude : la bannière se lit sur l’image du film, et la télévision garde le fond du thème. Le Spark prenait pour des légendes les titres peints dans les affiches de la fixture ; sous les jaquettes, il n’y en a pas. |
| Banc Apple TV complet (`scripts/test-tvos-catalog-ui.sh`), Apple TV 4K (4e génération) en 1080p sous tvOS 27.2 | Les 39 écrans valides, et les 37 parcours de la télécommande réussis, aucun échec, en 22 min 47 (27 min 49 compilation comprise) ; les sept parcours de mesure, joués à part, sont laissés de côté. Sur ces sources finales, les deux parcours du pied réussissent en 30,1 s et 18,7 s, celui des panneaux repliés en 47,1 s, celui des pages en 26,6 s, et celui du pointeur sur la liste des chaînes en 17,3 s, avec la même trace. |
| Mesures au simulateur, la 0.9.13 (`c8e3620`) contre la 0.9.14 | Voir « Mesures ». |

## Trois passes sur les captures

- **Première passe.** Les images larges de la fixture étaient des aplats portant le titre en grand ; derrière les jaquettes, ce texte brouillait tout. Elles sont devenues des paysages sans texte, de jour, au crépuscule et en mer, plus proches d’une vraie image de film. Le texte de la bannière courait sur toute la largeur, jusque sur la partie la plus claire de l’image : il s’arrête désormais aux six dixièmes, et l’image entre par un fondu plus long.
- **Deuxième passe.** Sur le paysage de jour, le plus difficile sous un texte blanc, le résumé, la distribution et le haut de l’écran se lisaient mal. Un voile plus fort partout aurait éteint les images sombres : l’image est assombrie sous le texte et sous l’en-tête d’autant plus qu’elle y est claire, mesurée sur l’image composée.
- **Troisième passe.** Le texte se lit sur les trois paysages ; l’image garde sa lumière à droite. Le Spark jugeait encore illisibles la recherche au crépuscule et les saisons en mer ; à pleine taille, ce n’est pas le cas, et rien n’a été changé pour eux.

## Mesures

Au simulateur, en Debug comme les bancs, trois passes par parcours, sur le même Mac et sur les sources finales : la 0.9.13 (`c8e3620`, avec le même parcours de mesure ajouté) et la 0.9.14 en alternance, deux séries chacune (0.9.13, 0.9.14, 0.9.13, 0.9.14). Le tableau donne la moyenne des deux séries. Le temps de calcul compte tous les fils de l’application.

| Parcours | Mesure | 0.9.13 | 0.9.14 |
|---|---|---|---|
| L’accueil au repos | temps de calcul | 0,167 s | 0,147 s |
| | mémoire au plus haut | 38,8 Mo | 39,2 Mo |
| 58 093 films parcourus à la télécommande | temps de calcul | 0,800 s | 0,695 s (−13 %) |
| | instructions | 5 698 millions | 4 165 millions (−27 %) |
| | mémoire au plus haut | 137,9 Mo | 133,8 Mo |
| | reconstruits : jaquettes ; écran, bande et barre | 310 ; 0 | 310 ; 0 |
| La sélection posée une seconde sur dix films | temps de calcul | 0,662 s | 0,954 s (+44 %) |
| | instructions | 2 909 millions | 3 286 millions (+13 %) |
| | mémoire au plus haut | 123,3 Mo | 130,3 Mo |
| | reconstruits : jaquettes ; écran, bande et barre | 110 ; 0 | 110 ; 0 |
| La même, l’image du fond masquée (essai, série de mise au point) | temps de calcul | — | 0,572 s |
| La même, sans verre ni mouvements (`FLUX_UI_EFFECTS=light`, séries de mise au point prises l’une après l’autre) | temps de calcul | 0,366 s | 0,482 s |

- **Une course dans la liste coûte moins** qu’en 0.9.13 : 13 % de calcul et 27 % d’instructions en moins, 4 Mo de mémoire en moins. Les jaquettes n’ont plus de légende à dessiner, et rien ne se compose pendant la course : les 310 jaquettes reconstruites sont celles des rangées qui entrent à l’écran, comme en 0.9.13.
- **La sélection posée coûte plus** : 0,954 s pour dix films, contre 0,662 s, soit 29 ms de calcul de plus par film. Sans verre ni mouvements, comme en Fluide sur une Apple TV HD, l’écart tombe à 12 ms par film (0,482 s contre 0,366 s), surtout pour composer l’image, hors du fil principal. Avec le verre, l’image masquée par essai, le parcours ne coûte que 0,572 s, moins que la 0.9.13 : le reste vient de l’image à l’écran. Échantillonnée au même moment du même parcours, la 0.9.14 passe ce temps dans le verre de l’écran, que SwiftUI anime image après image pour l’adapter à l’image passée derrière lui (`GlassAnimatableMaterialValue`, `SDFLayer`), ce que la 0.9.13, au fond immobile, ne fait pas. Le verre ne court que sur les machines réglées en Équilibré ou en Qualité ; rien de cela ne court pendant une course dans la liste.
- **D’une série à l’autre**, le temps de calcul varie plus que le travail. Prises en alternance, les deux séries de chaque version ne s’écartent pas de 2 % pour la course et la sélection posée. Une série de la 0.9.14 prise juste après le banc complet a donné 0,715 s pour la sélection posée, pour les mêmes 3,3 milliards d’instructions : seules des séries prises en alternance se comparent. L’accueil au repos, très court, varie d’un quart d’une série à l’autre, dans les deux versions : il ne départage rien.
- **Ce qui a été essayé**, en séries de mise au point : la première version, fondue par SwiftUI, coûtait 1,389 s ; l’affiche étalée composée au quart de la largeur, 1,295 s ; sans fondu du tout, 0,969 s ; l’image dans une seule couche que Core Animation fond seule, à part des informations, qui ne redessinent plus la bannière quand la source ne fait que redire la liste, 0,941 s : c’est la version livrée.

## Ce que les bancs vérifient de nouveau

- **La bannière et l’image.** Un parcours part des films : la bannière doit nommer le film qui a la télécommande, et le fond devenir son image une fois la sélection posée. Droite mène à un film sans image large, dont l’affiche doit être étalée ; deux fois Gauche traversent un film sans s’y arrêter, et l’image est celle du film où la sélection se pose ; Gauche encore mène à la colonne, qui garde la bannière et l’image du film quitté. Trois captures en gardent la trace : `banner-01-wide-picture`, `banner-02-poster-spread` et `banner-03-column-keeps-the-film`.
- **Les captures attendent l’image.** Les écrans des films, de la recherche et du dock ne sont pris qu’avec l’image du film sélectionné en fond ; celui du Mac attend de même l’image d’un film ou d’une série.
- **L’ascenseur.** Le parcours du pointeur sur la liste des chaînes vérifie désormais que le pointeur garde sa forme au repos sur la liste, ne prend celle de l’ascenseur que pendant que la liste défile et la quitte une fois la liste arrêtée, et que, remonté au-delà du haut de la liste, il atteint sa première rangée. Sa capture devient `pointer-list-01-pointer-on-the-first-row`. La règle elle-même (le milieu de la liste, l’approche, le bout et la sortie) est couverte par le test du cœur `testOverAListThePointerScrollsItAndLeavesByItsSides`, réécrit.
- **La bannière entre la recherche et les jaquettes.** Le parcours des pages d’un grand catalogue attendait les jaquettes juste sous la ligne de la recherche ; il attend désormais la bannière juste sous cette ligne, et les jaquettes juste sous la bannière.
- **Un septième parcours de mesure**, joué à la demande : la sélection posée une seconde sur dix films de suite, qui compose chaque fois une image.

## Non vérifié

- **Sur une Apple TV.** Rien n’a été installé sur une Apple TV pour cette version : la composition sur une Apple TV HD, son décodage d’une vraie image large et le fondu sur son processeur graphique ne sont pas mesurés.
- **Le pouce sur une flèche.** Le simulateur n’a pas de surface tactile : qu’une pression du pourtour ne déplace plus le pointeur, et qu’un vrai pouce fasse paraître puis disparaître l’ascenseur, n’est vérifié que par la lecture du code et par le parcours, qui déplace le pointeur sans pouce.
- **Un vrai fournisseur Xtream.** Les images larges et les détails viennent de la fixture du banc ; la lecture de `backdrop_path` est vérifiée par les tests du cœur, sur des réponses écrites pour eux, pas sur celles d’un fournisseur.
- **iPhone et iPad** : leur écran ne change pas ; la vérification de types passe, et seule la CI les compile entièrement.
- **La CI de GitHub** : elle tourne après la publication. Celle de la 0.9.13 (`c8e3620`) est verte sur `main` ; sur la branche, la tâche du Mac s’est arrêtée pendant ses captures, le runner hébergé ayant perdu le contact avec GitHub (« The hosted runner lost communication with the server »), alors que la même étape passait sur `main`.

## Limites connues

- **L’iPhone et l’iPad** n’ont ni la bannière ni l’image du titre : ils gardent la disposition de la 0.8.9 jusqu’à leur passage au bureau commun, qui est le prochain lot.
- **Le voile sous le texte** est placé pour l’écran de l’Apple TV ; dans une fenêtre du Mac d’une autre forme, il tombe un peu à côté, sans gêner la lecture dans les captures du banc.
- **Une fenêtre du Mac plus haute que l’écran d’une télévision** montre sous la première rangée de jaquettes le haut de la suivante, coupé net.
- **Les couleurs des écrans** (Réglages › Interface) donnent toujours aux thèmes leurs deux couleurs ; les ranger dans le thème reste pour une prochaine version.
