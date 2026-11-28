# Validation de FLUX IPTV 0.9.16 — build 57

La 0.9.16 répond à trois demandes du 28 novembre au soir, faites sur l’Apple TV de la chambre :

- « les images de fond sont trop assombries, on doit pouvoir le régler ça parce que je trouve que c trop là » ;
- « tu fais dans le meu option le moyen de regler cette option » ;
- « et reorganise les options, interface, theme et dock etc les section c mal foutu je trouve ».

Elle part de la 0.9.15 (`a34d3f7`), installée sur l’Apple TV de la chambre le même soir, et du commit `aabaf54`, qui ne touche que la CI.

## L’image du titre

Depuis la 0.9.14, quand la sélection se pose sur un film ou une série, son image remplit le fond de l’écran. Le compositeur (`SelectionBackdropComposer.draw`) la pose en haut à droite, la fond à gauche et en bas dans sa couleur moyenne assombrie, puis pose trois voiles noirs : sous la bannière, en haut de l’écran et au pied, là où se lisent les titres. Les deux premiers suivent la luminosité de l’image à cet endroit, plus denses sur une image claire.

`SelectionShade` (cœur) en fait quatre niveaux. Fort reprend exactement les valeurs des 0.9.14 et 0.9.15 ; les autres en gardent une part :

| Niveau | Part du voile | Voile sous la bannière (image sombre → blanche) | Voile du haut | Voile du pied | Couleur du fond (part de la couleur moyenne) |
|---|---|---|---|---|---|
| Aucun | 0 | 0 | 0 | 0 | 70 % |
| **Léger** (par défaut) | 0,4 | 6 → 50 % | 3 → 40 % | 23 % | 56 % |
| Moyen | 0,7 | 11 → 58 % | 6 → 45 % | 41 % | 45 % |
| Fort (0.9.15) | 1 | 16 → 62 % | 8 → 50 % | 58 % | 34 % |

**Un plancher de lisibilité.** Un premier Léger posait seulement quatre dixièmes de chaque voile. Sur une image claire, le Spark a trouvé le résumé et la distribution difficiles à lire, et le gros plan de la capture le confirmait. Léger et Moyen ont donc un plafond de lumière sous le texte : sous la bannière, au plus la moitié de la lumière d’une image blanche en Léger, 42 % en Moyen ; en haut de l’écran, 60 % et 55 %. Quand l’image dépasse ce plafond, le voile monte juste assez pour l’y ramener (`SelectionShade.floored`). Une image sombre ou moyenne n’atteint pas le plafond : c’est là que l’image gagne le plus. Le voile garde aussi toute sa densité jusqu’à 68 % de la largeur de l’écran, sous toute la longueur des lignes, contre la moitié en Fort.

Pour une affiche étalée faute d’image large, le voile de sa couleur passe de 50 % (Fort) à 20 % (Léger). Sans assombrissement, le compositeur ne mesure plus la luminosité et ne pose aucun voile.

Le niveau se choisit dans Réglages › Apparence › **Image du titre** (« Assombrissement »), sur le Mac et sur l’Apple TV, où se tient cette image. La petite vue qui suit la sélection (`SelectionFollower`) le lit elle-même (`@AppStorage`) : un changement ne redessine qu’elle, pas l’écran. Il entre dans la clé du cache des images composées : en changer recompose l’image du titre affiché, qui passe à la nouvelle par le même fondu. Sans les jaquettes, l’écran garde son fond : le choix est alors grisé, et le dit.

## Les Réglages

| Jusqu’à la 0.9.15 | 0.9.16 |
|---|---|
| **Interface** : Studio d’apparence ; Couleurs · TV ; Couleurs · Films ; Couleurs · Séries ; Présentation et commandes (fiches, jaquettes, taille des cartes, télécommande virtuelle du Mac, « Apparence par défaut ») | **Apparence** : Studio d’apparence ; **Image du titre** ; **Thème** (venu de la page du dock) ; **Couleurs des écrans** (les trois écrans sous un seul titre) ; **Fiches et jaquettes** ; sur le Mac, **Télécommande à l’écran** |
| **Thème et dock** : Emplacement ; Thème ; Loupe et sélection ; Icônes (« Dock par défaut », qui remettait aussi le thème) ; Raccourcis et dossiers | **Dock** : Emplacement ; Loupe et sélection ; Icônes (« Dock par défaut », sans le thème) ; Raccourcis et dossiers |

« Apparence par défaut » remet tout ce que montre sa page : fiches, jaquettes, taille des cartes, couleurs des écrans, assombrissement, et le thème là où la page le montre. L’ordre des pages et leurs identifiants (`settings-page-appearance`, `settings-page-dock`) ne changent pas : les parcours de la télécommande et du pointeur qui les traversent restent valables. Le studio reste en tête de la page Apparence, où le pointeur de l’Apple TV se pose en entrant (`studio-dock`).

## Exécuté

Au simulateur Apple TV (tvOS 27.2, Apple TV 4K en 1080p) et sur le Mac, le 28 novembre au soir.

- **Compilations et cœur** : l’application de l’Apple TV telle qu’elle part sur l’App Store et les parcours de la télécommande compilent ; l’application du Mac se construit en production ; `swift test` passe 241 tests, dont les six de `SelectionShadeTests`.
- **Apple TV, banc complet**, avant le plancher de lisibilité : 35 scénarios, 40 écrans capturés, 37 parcours de la télécommande sur 37, en 1 662 s. La capture `settings-appearance` montre la page Apparence, la sélection sur son studio.
- **Apple TV, après le plancher** : les écrans qu’il change sont capturés de nouveau, sans erreur : un film, les films, la grande grille des films, les séries, les saisons, un résultat de recherche. Les parcours ne dépendent pas du compositeur.
- **Pile du fil principal** : les treize écrans mesurés restent sous 512 Ko ; la page Apparence en prend 298, autant que les Réglages, qui en prenaient 301 en 0.9.15.
- **Mac**, après le plancher : le banc en local passe en 392 s, avec 208 images, dont la page Apparence et le même film sans assombrissement et au plus sombre. Les scénarios de la recherche, qui demandent la fenêtre active, ne se jouent pas en local.

## Lisibilité

Luminosité moyenne (0 à 255) mesurée sur les captures, sous la bannière et sur l’écran entier :

| Capture | 0.9.15 (Fort) | Premier Léger | Léger avec plancher | Aucun |
|---|---|---|---|---|
| Apple TV, un film sur une image claire — bannière | 89,0 | 135,5 | 113,8 | — |
| Apple TV, même capture — écran entier | 69,9 | 98,5 | 89,2 | — |
| Mac, un film sur une image plus sombre — bannière | 68,6 | 87,4 | 85,7 | 102,8 |

Sur l’image claire de l’Apple TV, le plancher reprend une partie du gain, et le Spark, sur un gros plan de la capture, lit le résumé et la distribution jusqu’au bout des lignes ; l’image reste nettement plus claire qu’en 0.9.15, avec un contraste un peu juste en haut à droite. Sur l’image plus sombre du Mac, le plancher ne joue presque pas.

## Fluidité

Mesures alternées de la 0.9.15 et de la 0.9.16, au simulateur Apple TV 4K (tvOS 27.2, 1080p), le 28 novembre de 20 h 53 à 21 h 08. Chaque version a été construite depuis une copie figée de ses sources (`a34d3f7` et `e80329b`). On a joué deux séries de chaque version, l’une après l’autre (0.9.15, 0.9.16, 0.9.15, 0.9.16), de trois passages chacune. Les chiffres sont en millions d’instructions du processus de l’application :

| Parcours | 0.9.15 | 0.9.16 | Écart |
|---|---|---|---|
| La sélection posée sur dix films | 3 287 et 3 285 | 3 397 et 3 382 | +3,1 % |
| La télécommande à travers un grand catalogue | 4 200 et 4 190 | 4 193 et 4 196 | 0,0 % |
| L’accueil au repos | 108 et 136 | 108 et 108 | — |

- **Vues redessinées et mémoire** : elles ne changent pas. Sur la sélection, 110 jaquettes et aucun écran entier sont redessinés, pour 130 Mo au plus de mémoire ; sur le grand catalogue, 310 jaquettes, pour 132 Mo.
- **Temps de calcul** : il reste dans le bruit des séries, soit 0,89 s en 0.9.15 contre 0,91 s en 0.9.16 sur la sélection.
- **Accueil au repos** : la deuxième série de la 0.9.15 (136) s’écarte des trois autres (108), deux de ces trois étant de la 0.9.16. C’est un écart du simulateur, pas de la version.

Une première série, prise seule avant le plancher, donnait +4,7 % sur la sélection. L’alternance ramène l’écart à 3 %.

## Non vérifié

- Sur une Apple TV : la 0.9.16 n’y est pas installée ; celle de la chambre attend l’accord de David.
- Au Mac, les scénarios qui demandent la fenêtre active.

## Limites connues

- Le plafond porte sur la luminosité moyenne de la zone du texte : un détail petit et très clair peut y rester un peu juste en contraste.
- Un seul niveau vaut pour tous les écrans ; un écran ne garde pas le sien.
