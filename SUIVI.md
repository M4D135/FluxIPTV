# Suivi du travail — FLUX IPTV

Ce fichier dit où en est le travail et comment le reprendre si une session s’arrête en route, par exemple faute de jetons (« assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens », David, 28 novembre). Il est mis à jour à chaque étape et poussé sur GitHub :

- la branche **`work/dock`** porte le travail en cours ; elle ne déclenche pas la CI ;
- **`main`** et `work/three-rooms-0.9.0` reçoivent chaque version validée, en avance rapide seulement.

Le détail de chaque version est dans `docs/ROADMAP.md` et `docs/VALIDATION-<version>.md`.

## État — 28 novembre 2026, 22 h 05

| | |
|---|---|
| En ligne (`main`) | **0.9.16 — build 57** (`e80329b`, `770647d`), puis `6028483`, qui ne touche que la CI : sur la machine hébergée, un parcours de la télécommande qui échoue est rejoué une fois. Poussée le 28/11 à 21 h 27 sur `main` et `work/three-rooms-0.9.0`. |
| CI de `6028483` | En cours sur `main` et `work/three-rooms-0.9.0` (une heure et demie environ). Ne rien pousser sur ces deux branches avant sa fin : un push annule la CI en cours de la même branche. Celle de `aabaf54` est finie : réussie sur `work/three-rooms-0.9.0`, deux parcours de la télécommande en échec sur `main`, d’où `6028483`. |
| **0.9.16 — build 57** | Validée et livrée dans `~/Downloads/FluxIPTV-0.9.16` : l’image du titre moins assombrie et réglable, les Réglages rangés. Mesurée contre la 0.9.15 en séries alternées : +3 % d’instructions sur la sélection, mêmes vues redessinées, même mémoire. Pas encore installée sur l’Apple TV de la chambre. |
| **0.9.17 — build 58** | Sur `work/dock` : demandes 3 à 8, 13 et 14, et une partie de la 9 (`docs/VALIDATION-0.9.17.md`). Toutes les cibles compilent, `swift test` passe (242 tests), le banc du Mac passe, onze écrans de l’Apple TV sont capturés sans erreur. En cours : banc complet de l’Apple TV, pile du fil principal, mesures alternées contre la 0.9.16 ; puis livraison dans `~/Downloads/FluxIPTV-0.9.17`. |
| Apple TV de la chambre | 0.9.15. Une nouvelle version ne s’y installe qu’avec l’accord de David (l’installation ferme l’application). |
| Travaux mis de côté | Branches `wip/ipad-bureau` (l’iPhone et l’iPad sur le bureau commun) et `wip/couleurs-theme` (les couleurs dans le thème), poussées sur GitHub, à reprendre. |

## Les demandes de David, 28 novembre au soir

Envoyées depuis l’iPhone pendant la préparation de la 0.9.16 ; les douze dernières sont restées en file d’attente jusqu’à 20 h 40. Mots de David entre guillemets.

| # | Demande | Version | État |
|---|---|---|---|
| 1 | « les images de fond sont trop assombries, on doit pouvoir le régler » ; « tu fais dans le menu option le moyen de regler cette option » | 0.9.16 | Fait : Réglages › Apparence › Image du titre, Aucun / Léger (par défaut) / Moyen / Fort (= 0.9.15), avec un plancher qui garde le texte lisible sur une image claire. |
| 2 | « reorganise les options, interface, theme et dock etc les section c mal foutu » | 0.9.16 | Fait : pages Apparence et Dock. |
| 3 | « une seule ligne c peu il faut au moins deux lignes de film et compacte le haut limite ou trouve une astuce » (photos des films et des séries) | 0.9.17 | Fait sur `work/dock`, banc complet en cours : bannière plus basse ; les jaquettes se resserrent pour que deux rangées entières tiennent dessous. |
| 4 | « description repliable pour mode grille avec 3 lignes minimum pour recherche rapide » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : le résumé replié tient au moins trois lignes. |
| 5 | « texte tronqué faut pouvoir lire la suite... » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : la touche « Lire tout le résumé », au bout de la ligne de la recherche, le déplie en entier, une rangée de jaquettes dessous. |
| 6 | « par defaut pas de dock partout, on l'active dans option comme c actuellement mais par defaut on desactive » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : `FluxDockVisibility.defaultValue` à faux ; un choix déjà enregistré reste. |
| 7 | « apercu automatique des chaines tv activé 1s par defaut aussi » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : le délai est déjà d’une seconde ; tous les préréglages gardent l’aperçu, Fluide compris. |
| 8 | « en qualité on est pas mal sur l'apple tv chambre, bench moins severe » ; « je veux rester en qualité max tant que possible, quand on reduit on doit lever des choses peu visibles, ne pas nuire a la qualité » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : Automatique choisit Qualité sur toutes les Apple TV et les Mac, Équilibré sur un iPhone ou un iPad modeste ; Équilibré ne retire que le reflet, Fluide le verre et les mouvements. La taille des images suit l’appareil, pas le préréglage. |
| 9 | « le genre de mouvement quand on glisse pas fort que ça fait dans l'app tv au menu principal … l'effet genre 3d de mouvement des icones » | 0.9.17 puis 0.9.18 | En partie : en 0.9.17, l’inclinaison sous le pouce revient sur l’Apple TV HD, adoucie, et une brillance suit le pouce sur les jaquettes et les chaînes ; en 0.9.18, sur tout élément sélectionné. |
| 10 | « pour la tv notre systeme 3 colonnes avec apercu a part c nase … comme canal+ chaque chaine a sa vignette aperçu video qui demarre quand on est dessus … la vignette selectionné grandit comme on a fait sur le dock » ; « regarde bien la grille de chaine tv avec aperçu sur canal+ … en gardant ma barre de gauche mais une interface moins imposante plus compacte polices … plus fines petites moins de vide inutile … favoriser haut bas gauche droite valider retour play/pause » | 0.9.18 | À faire : la télévision en grille de vignettes, l’aperçu dans la vignette sélectionnée. |
| 11 | « barre de progress pour aperçu full screen bande annonce si on bouge pas » — « pour film serie » | 0.9.18 | À faire : sans geste, la bande-annonce passe en plein écran, avec sa barre de progression. |
| 12 | « assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens » | — | Fait : ce fichier, mis à jour à chaque étape. |
| 13 | « prend bien toute la place sur les bords aussi là on gache trop de place a coup de marges etc, maximize au max recup de la place tant que posible pour afficher au mieux tout » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : marges du bureau 24 / 20 / 28 points au lieu de 60 / 80 (système d’un téléviseur), espaces internes resserrés. |
| 14 | « mieux » (capture sans dock, sept jaquettes par rangée) ; « mais j'aime pas les jaquette hors cadre en base, c pas joli ça fait buggé » ; « hors cadre en bas » | 0.9.17 | Fait sur `work/dock`, banc complet en cours : le cadre des jaquettes ne tient que des rangées entières, et rien ne dépasse sous lui. |

## Prochaines étapes, dans l’ordre

1. **0.9.16** : faite (livrée, sur `main`) ; installation sur la chambre avec l’accord de David, ou directement la 0.9.17.
2. **0.9.17** : banc complet de l’Apple TV, pile, mesures alternées contre la 0.9.16 ; compléter `docs/VALIDATION-0.9.17.md`, commit, livraison ; `main` après la CI de `6028483`.
3. **0.9.18** : demandes 9 (sur tout élément), 10 et 11.
4. Puis la feuille de route : l’iPhone et l’iPad sur le bureau commun, le dock en mode édition, les couleurs dans le thème, les saisons en onglets, le programme TV, le catalogue gardé sur l’appareil, la version web sur flux.estrasse.fr (après l’accord de David).

## Reprendre le travail

- **Copies** : le worktree `~/Projects/FluxIPTV-dock` (branche `work/dock`) sert au travail ; le dépôt `~/Projects/FluxIPTV` (branche `work/three-rooms-0.9.0`) sert à publier.
- **Version** : `MARKETING_VERSION` et le build se règlent dans `scripts/generate-xcodeproj.py`, puis `python3 scripts/generate-xcodeproj.py` régénère les deux projets Xcode.
- **Bancs**, au simulateur seulement :
  - `swift test` — le cœur ;
  - `FLUX_CATALOG_UI_BACKGROUND=1 FLUX_CATALOG_UI_GALLERY=1 bash scripts/test-catalog-ui.sh <dossier>` — le Mac et ses captures, 7 minutes environ ;
  - `bash scripts/test-tvos-catalog-ui.sh <dossier>` — l’Apple TV : 35 scénarios et les parcours de la télécommande, 30 minutes environ ; `FLUX_TVOS_CAPTURES="…"` ne prend que ces écrans, `FLUX_TVOS_FLOWS="…"` ne joue que ces parcours ;
  - `bash scripts/test-tvos-stack.sh` — la pile du fil principal de chaque écran, sous 512 Ko (une Apple TV en a 1 Mo).
- **Publier** : vérifier `gh run list` ; puis, depuis `~/Projects/FluxIPTV`, `git merge --ff-only work/dock` et `git push origin work/three-rooms-0.9.0 work/three-rooms-0.9.0:main`. Jamais de force-push.
- **Livrer** : chaque version dans un nouveau dossier `~/Downloads/FluxIPTV-<version>`.
- **Règles** :
  - Ne jamais lire ni saisir les identifiants Xtream de David.
  - Le dépôt est public : aucune adresse de serveur, aucun identifiant d’appareil ou d’équipe Apple, aucun secret.
  - Tests au simulateur ; rien ne s’installe sur une Apple TV sans l’accord de David.
  - Mesurer avant d’optimiser ; la fluidité d’abord, à qualité égale.
