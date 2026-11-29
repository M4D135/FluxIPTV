# Suivi du travail — FLUX IPTV

Ce fichier dit où en est le travail et comment le reprendre si une session s’arrête en route, par exemple faute de jetons (« assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens », David, 28 novembre). Il est mis à jour à chaque étape et poussé sur GitHub :

- **`main`** porte la candidate demandée, poussée en avance rapide seulement ;
- `work/navigation-review-0.9.20` conserve les corrections et leur compte rendu ;
  `work/tvos-navigation-check-0.9.20` porte le passage natif ciblé. Les anciennes
  branches et copies citées plus bas appartiennent aux étapes précédentes.

Le détail de chaque version est dans `docs/ROADMAP.md` et `docs/VALIDATION-<version>.md`.

## Correctifs en cours — 29 novembre 2026 — candidate 0.9.20 (61)

### Dernier point de reprise

Les corrections décrites ci-dessous sont poussées à `f05895c` sur `main`,
`work/navigation-review-0.9.20` et `work/tvos-navigation-check-0.9.20`.
Le commit GitHub et la copie locale ont le même arbre vérifié. La CI de ce
commit confirme 266 tests du cœur sans échec, le contrôle de 137 fichiers Swift
et la régénération identique des projets Xcode. Les cinq jobs Apple n'ont pas
encore reçu de runner au relevé du 29 novembre à 12 h 50, heure de Paris.

- Validation complète : <https://github.com/M4D135/FluxIPTV/actions/runs/46258221618>.
- Douze parcours Apple TV : <https://github.com/M4D135/FluxIPTV/actions/runs/46258219293>.

Ce point d'attente ne vaut pas validation native des dernières corrections.
À la fin du ciblé, lire l'archive `tvos-navigation-readable` : vérifier les
grilles et le retour du focus, puis comparer les pages de synopsis à la fixture
complète et lire leurs captures finales. Le texte normalisé de la fixture
comporte 3 670 caractères et le marqueur `FIN_SYNOPSIS_COMPLET`. Ne pas se
contenter de la présence de ce marqueur pour exclure une coupure au milieu.

### Demandes et corrections

Demandes complémentaires sur les captures du 29 novembre :

- TV, Cinéma et Séries : OK sur une catégorie ou Droite vers la grille masque
  temporairement la colonne de gauche, avec glissement ; Gauche depuis la
  première colonne la rétablit sur la catégorie active. Le titre sélectionné
  reste le même quand la largeur et le nombre de colonnes changent. Les plis
  manuels enregistrés restent distincts de ce masquage temporaire.
- Grilles resserrées dans les trois sections, jaquettes occupant leur cellule,
  écarts réduits et rangées entières. Le relief reste léger pour ne pas envahir
  les titres voisins.
- Fiche film plein écran inspirée des captures : jaquette à droite, synopsis
  entier dans la fiche (pages sur place si nécessaire), réalisation/production,
  distribution avec les noms, rôles et portraits réellement fournis. Le bouton
  « Description complète » disparaît pour les films.
- Film précédent/suivant dans le catalogue filtré, y compris au-delà de la page
  courante ; commandes au bord, sans fermeture/réouverture de la grille.
- Une vidéo native fournie est préférée à YouTube, même si elle figure dans un
  autre champ de métadonnées ; les URLs signées sont conservées intégralement.
  YouTube sur Apple TV utilise le lien de l'application `youtube://watch/<id>`.
  Il s'agit d'une ouverture explicite dans YouTube, pas d'une lecture intégrée.
- Inclinaison et reflet fournis par l'effet natif `hoverEffect(.highlight)` de
  tvOS, qui conserve le moteur de focus de la télécommande. Le survol du Mac
  garde une inclinaison légère calculée depuis le pointeur. Réduction des
  animations et réglage des mouvements respectés.

La 0.9.20 (61) est poussée sur `main` : lot initial `2b033df`, relief natif et
bancs Mac `14d88bf`, garde de compatibilité tvOS 17 `870fd54`. La CI de ce
dernier commit est
<https://github.com/M4D135/FluxIPTV/actions/runs/46246913773>.
Ses 266 tests du cœur et les quatre compilations Apple passent. Les bancs
Keychain, aperçu vidéo, décompte/lecture de bande-annonce et IFrame YouTube
passent également. Les captures et parcours clavier Mac passent, y compris
le retour au catalogue. Les 13 écrans du banc de pile tvOS restent sous
768 Ko (maximum mesuré : 406 Ko). Le passage complet tvOS s'est terminé :
37 parcours passent, 7 mesures optionnelles sont ignorées, 9 parcours échouent
chacun deux fois. Les causes et les corrections ci-dessous motivent une
nouvelle validation ; ce passage n'est pas déclaré réussi.

La lecture des captures Mac a révélé deux finitions : les rôles d'acteurs
trop longs et une bande de la troisième rangée du grand catalogue de films.
Les rôles disposent désormais de deux lignes dans la même bande ; le portrait
leur cède la place. Le catalogue Mac supprime la réserve du défileur qui
rétrécissait les cartes. Le banc contrôle leurs vrais cadres AppKit et refuse
toute carte partiellement visible de plus d'un point. Ce lot est poussé à
`faf1651` sur `work/three-rooms-navigation-polish-0.9.20` pour conserver le run
tvOS de `main`. Les quatre compilations, 266 tests du cœur, bancs vidéo/YouTube
et 13 mesures de pile passent également sur ce code. Le nouveau contrôle Mac
a révélé une expression trop complexe à typer dans le banc ; `d2d419d` la
décompose en observations de cartes explicitement typées.

Le même code est envoyé au banc visuel Mac sur
`work/catalog-capture-0.9.20-polish` et aux parcours Apple TV ciblés sur
`work/tvos-navigation-check-0.9.20`. Ces passages utilisent les scripts natifs
existants, avec les mêmes assertions ; les runs complets restent distincts.
Après plus de 25 minutes sans runner ARM, les deux bancs ciblés sont affectés
au même pool Intel que la CI complète. Le banc Mac de `dc9a446` passe :
<https://github.com/M4D135/FluxIPTV/actions/runs/46252942584>.
Les captures ont été relues : les rôles longs sont entiers sur deux lignes,
et le catalogue à 58 093 films montre 14 cartes sur deux rangées complètes,
sans bande de troisième rangée. Leurs cadres réels sont tous contenus dans
celui de la grille. L'assertion intersecte aussi explicitement cette borne avec
le `visibleRect` du probe ; le calcul rejoué sur ces cadres natifs passe même
sans tolérance. Le compte rendu Mac est poussé à `c33d192`.

Le ciblé Apple TV de `dc9a446` est terminé sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46252944151> : 4 parcours sur
10 réussissent, dont le favori de section après relance ; 6 échouent deux fois.
La lecture des vidéos, cadres et textes a permis ces corrections :

- Grille Cinéma/Séries : le calcul demandait onze colonnes, puis un plafond de
  dix le contredisait et faisait dépasser la seconde rangée d'environ 11 points.
  Le résultat du calcul est maintenant conservé.
- Retour de fiche : les demandes concurrentes de restitution disposent d'une
  identité distincte et partagent la bonne destination pendant le fondu. Une
  ancienne demande ne peut plus libérer la nouvelle ; une restauration annulée
  libère sa préférence de focus. Aucune temporisation n'a été ajoutée.
- Catalogue vide : Droite n'est plus intercepté par l'entrée de grille ; la
  navigation native peut retrouver « Reconnecter la source ».
- Géométrie des panneaux : les bancs lisent leurs cadres UIKit, au lieu des
  conteneurs AX qui peuvent englober des descendants hors de leur zone visible.
  La dernière page d'acteurs est mesurée après stabilisation du focus. Les
  minima et les exigences de visibilité sont conservés.
- Synopsis : les trois valeurs de snapshot étaient chacune limitées à 512
  caractères. Une sonde réservée à la fixture expose le texte exact donné à
  `Text` en fragments de 256 unités UTF-16 au plus. Le banc les reconstitue et
  vérifie longueur, index, stabilité, préfixe AX et dernière phrase. Le texte
  et la pagination de production ne sont pas raccourcis.

Le prochain ciblé porte sur douze parcours, avec la reconnexion et le contrôle
plein écran de la fiche signalés par le run complet. Les journaux affichent
les résultats des tests au fil de l'exécution ; une archive de diagnostics
plus petite complète l'archive native intégrale. La validation de ces derniers
correctifs reste attendue. Aucun appareil physique n'a été installé.

Le run isolé `de82cf0` s'est terminé naturellement. Ses 39 autres parcours
de télécommande passent, dont favoris imbriqués/sections et pointeur libre ;
trois parcours échouent deux fois : nom du bandeau, dernière page du synopsis,
et trajet depuis l'ancien bouton Description vers la bande-annonce. Ce dernier
trajet est supprimé par la fiche actuelle, qui revient directement sur le
bouton de bande-annonce. Le groupe d'accessibilité du bandeau reçoit désormais
le nom explicite du titre sans regrouper son texte paginé. Le test de synopsis
attend maintenant chaque changement de page et en conserve la trace. Le
parcours du bandeau rejoint la sélection ciblée, qui comporte dix tests.

Le présent correctif remplace l'observateur Game Controller du relief par
l'effet tvOS : Apple documente que la lecture des profils et le routage UIKit
du focus sont exclusifs. Les captures de pose synthétique ne sont pas des
essais du pavé physique. Les désactivations de focus qui bloquaient aussi les
effets de survol sont retirées des commandes concernées sur tvOS.
Ce correctif passe localement 266 tests du cœur et le contrôle de 137 fichiers
Swift ; trois tests liés à l'observateur retiré disparaissent avec ce code.
Le SDK Apple a confirmé que seule la forme de survol personnalisée requiert
tvOS 18 ; elle est désormais gardée par `#available`. tvOS 17 conserve le même
effet natif avec sa forme par défaut. Les runs précédents de la candidate ont
été remplacés après leurs erreurs, sans prétendre avoir validé leurs parcours.

La CI du correctif isolé `de82cf0` a confirmé les quatre compilations Apple,
AVPlayer et les 13 écrans du banc de pile (299 à 406 Ko, seuil 768 Ko).
Elle a révélé deux erreurs du banc Mac, corrigées sans abaisser les assertions :
les commandes JavaScript YouTube doivent renvoyer une valeur sérialisable ;
chaque scénario clavier doit rétablir le défaut de la commande Retour dans
le domaine enregistré de UserDefaults.
Le lot complet de la 0.9.20 reste une candidate jusqu'à ses vérifications natives.
Les derniers contrôles locaux réussis sont consignés dans
`docs/VALIDATION-0.9.20.md`. Aucun appareil réel n'a été installé.

## Candidate précédente — 0.9.19 (60)

La candidate a été poussée à la demande de David sur `main` (`f383258`).
La CI a révélé une expression de navigation trop complexe pour le compilateur
Apple dans `ContentView.focusRows` ; elle est maintenant décomposée en ajouts
explicitement typés, sans changer l'ordre des commandes. Les 249 tests du cœur
passent ; les tests natifs restent bloqués tant que cette compilation n'est pas
confirmée par un nouveau passage de CI.

Demandes suivantes en cours : bande-annonce sur Apple TV, fiche sans détour
« Description complète », acteurs/crédits, film précédent/suivant, barre de
gauche qui glisse hors champ en entrant dans la grille et revient au bord gauche
dans TV/Cinéma/Séries, grilles compactes inspirées des captures fournies.

La demande du 29 novembre porte sur les favoris du dock, la fiche film plein écran,
le décompte de bande-annonce de trois secondes, le synopsis entier, le pointeur
sans repositionnement automatique et les commandes de télécommande/clavier.
Le travail de cette demande est sur **`work/three-rooms-navigation-0.9.19`**,
parti de `main` à `58854a5`. Aucun appareil réel n'est installé.

- Étoile fondée sur toutes les listes et tous les dossiers/sections du dock ;
  le menu relit les appartenances enregistrées et conserve les retraits ciblés.
- Fiche film plein écran, dock masqué pendant sa présentation, synopsis paginé.
  Une bande-annonce vidéo native démarre après un décompte visible de trois secondes ;
  une action volontaire l'annule, la commande manuelle reste disponible.
  Réduire ou Retour depuis la vidéo ouvre le synopsis entier, sans relance automatique.
- YouTube : lecteur officiel IFrame sur Mac/iPhone ; ouverture externe explicite
  sur Apple TV, aucun extracteur de flux YouTube.
- Pointeur conservé entre les panneaux ; résumé du catalogue paginé selon la
  place réelle, commande de réduction accessible depuis la première rangée.
- Cinq parcours tvOS ajoutés (section, dossier imbriqué, pointeur, vidéo réelle,
  synopsis complet), deux parcours clavier Mac, deux bancs natifs de lecteur.

Vérifications Linux : 249 tests du cœur réussis, analyse syntaxique des trois cibles
Apple et garde SwiftSyntax réussies. **Compilations et exécutions natives encore
à valider par la CI**. Le détail et les limites sont consignés dans
`docs/VALIDATION-0.9.19.md`. Ne pas déclarer la candidate validée avant leurs résultats.

## État — 29 novembre 2026, 4 h 11

| | |
|---|---|
| En ligne (`main`) | **0.9.18 — build 59** (`64658b8`), poussée le 29/11 vers 1 h 49 sur `main` et `work/three-rooms-0.9.0` ; vers 2 h 40, la correction du banc du Mac (`0f19544`) et son suivi (`3b0fad2`), sur les deux ; vers 4 h 11, ce suivi sur `main`. |
| CI | Celle de la 0.9.17 (`50f35bd`) puis celle de la 0.9.18 (`7e5fc0d`) ont échoué sur le seul banc du Mac, sur les deux branches. La trace des touches a montré la cause : une flèche après une pause de 0,4 s franchit un bord, et sur la machine hébergée les touches du banc, enchaînées à 60 ms, attendaient parfois plus que cette pause. Reproduite en local sur un Mac ralenti et corrigée dans `0f19544` (`docs/VALIDATION-0.9.18.md`). **Celle de `3b0fad2` sur `main` passe entièrement** (cœur, Mac, iPhone, Apple TV au simulateur et pour l’appareil), la première depuis `6028483` ; celle de `7e5fc0d` sur la branche passait partout sauf le banc du Mac. `work/three-rooms-0.9.0` reste à `3b0fad2` pendant sa CI ; ce suivi l’y rejoindra avec la prochaine version. Ne rien pousser sur une branche dont la CI tourne, un push l’annule. |
| **0.9.17 — build 58** | Validée et livrée dans `~/Downloads/FluxIPTV-0.9.17` (`docs/VALIDATION-0.9.17.md`) : demandes 3 à 8, 13 et 14, une partie de la 9. Pas encore installée sur l’Apple TV de la chambre. |
| **0.9.18 — build 59** | Validée et livrée dans `~/Downloads/FluxIPTV-0.9.18` (`docs/VALIDATION-0.9.18.md`) : demandes 9, 10, 15 et 16 — la télévision en vignettes 16:9 comme Canal+, l’aperçu dans la vignette sélectionnée, des rangées entières sur toute la hauteur, une interface plus fine (colonne de 410 à 340 points, recherche de 83 à 52 de haut), et sur l’Apple TV toutes les touches qui grandissent, s’inclinent et brillent. Banc complet de l’Apple TV (45 captures, 37 parcours, dont deux corrigés pour les vignettes), pile sous 512 Ko, banc du Mac (103 captures, 31 parcours de touches). Mesurée contre la 0.9.17 en séries alternées, sans le dock : la télévision et l’accueil au repos à 2 % près, les films +2 % d’instructions ; vingt « Bas » puis vingt « Haut » dans les chaînes coûtent 30 % de moins, sur un chemin plus court (une page de vignettes tient huit rangées) ; la télévision au repos tient 77 Mo au lieu de 99. Les brouillons restent sur `work/tv-vignettes` (de `0c7e301` à `9e8750d`). |
| Apple TV de la chambre | 0.9.15. La 0.9.17 ou la 0.9.18 ne s’y installe qu’avec l’accord de David (l’installation ferme l’application). |
| Travaux mis de côté | Branches `wip/ipad-bureau` (l’iPhone et l’iPad sur le bureau commun) et `wip/couleurs-theme` (les couleurs dans le thème), poussées sur GitHub, à reprendre. |

## Les demandes de David, 28 novembre au soir

Envoyées depuis l’iPhone pendant la préparation de la 0.9.16 ; les douze dernières sont restées en file d’attente jusqu’à 20 h 40. Les 15 et 16 sont arrivées vers minuit, sur deux photos de l’Apple TV de la chambre, encore en 0.9.15. Mots de David entre guillemets.

| # | Demande | Version | État |
|---|---|---|---|
| 1 | « les images de fond sont trop assombries, on doit pouvoir le régler » ; « tu fais dans le menu option le moyen de regler cette option » | 0.9.16 | Fait : Réglages › Apparence › Image du titre, Aucun / Léger (par défaut) / Moyen / Fort (= 0.9.15), avec un plancher qui garde le texte lisible sur une image claire. |
| 2 | « reorganise les options, interface, theme et dock etc les section c mal foutu » | 0.9.16 | Fait : pages Apparence et Dock. |
| 3 | « une seule ligne c peu il faut au moins deux lignes de film et compacte le haut limite ou trouve une astuce » (photos des films et des séries) | 0.9.17 | Fait : bannière plus basse ; les jaquettes se resserrent pour que deux rangées entières tiennent dessous. |
| 4 | « description repliable pour mode grille avec 3 lignes minimum pour recherche rapide » | 0.9.17 | Fait : le résumé replié tient au moins trois lignes. |
| 5 | « texte tronqué faut pouvoir lire la suite... » | 0.9.17 | Fait : la touche « Lire tout le résumé », au bout de la ligne de la recherche, le déplie en entier, une rangée de jaquettes dessous. |
| 6 | « par defaut pas de dock partout, on l'active dans option comme c actuellement mais par defaut on desactive » | 0.9.17 | Fait : `FluxDockVisibility.defaultValue` à faux. Redemandé le 28/11 à 23 h : la clé change (`fluxiptv.dock.shown.v2`), un appareil déjà réglé perd aussi son dock à la mise à jour. |
| 7 | « apercu automatique des chaines tv activé 1s par defaut aussi » | 0.9.17 | Fait : le délai est d’une seconde ; tous les préréglages gardent l’aperçu, Fluide compris. Redemandé le 28/11 à 23 h : ses deux clés changent aussi (`fluxiptv.liveTV.automaticPreview.v2`, `fluxiptv.liveTV.previewDelay.v2`), l’aperçu revient à une seconde sur un appareil déjà réglé, l’Apple TV HD que Fluide en privait comprise. |
| 8 | « en qualité on est pas mal sur l'apple tv chambre, bench moins severe » ; « je veux rester en qualité max tant que possible, quand on reduit on doit lever des choses peu visibles, ne pas nuire a la qualité » | 0.9.17 | Fait : Automatique choisit Qualité sur toutes les Apple TV et les Mac, Équilibré sur un iPhone ou un iPad modeste ; Équilibré ne retire que le reflet, Fluide le verre et les mouvements. La taille des images suit l’appareil, pas le préréglage. |
| 9 | « le genre de mouvement quand on glisse pas fort que ça fait dans l'app tv au menu principal … l'effet genre 3d de mouvement des icones » | 0.9.17 puis 0.9.18 | Fait : en 0.9.17, l’inclinaison sous le pouce revient sur l’Apple TV HD, adoucie, et une brillance suit le pouce sur les jaquettes et les chaînes ; en 0.9.18, toutes les touches de l’Apple TV grandissent, s’inclinent et brillent sous la télécommande (bureau, haut des écrans, fiches, lecteur). |
| 10 | « pour la tv notre systeme 3 colonnes avec apercu a part c nase … comme canal+ chaque chaine a sa vignette aperçu video qui demarre quand on est dessus … la vignette selectionné grandit comme on a fait sur le dock » ; « regarde bien la grille de chaine tv avec aperçu sur canal+ … en gardant ma barre de gauche mais une interface moins imposante plus compacte polices … plus fines petites moins de vide inutile … favoriser haut bas gauche droite valider retour play/pause » | 0.9.18 | Fait : une vignette 16:9 par chaîne, son numéro, son nom et son groupe dessous, plus petits et plus fins ; l’aperçu démarre dans la vignette sélectionnée après une seconde, et elle grandit de 8 % ; le panneau d’aperçu de droite disparaît, la colonne reste. Des rangées entières sur toute la hauteur : 5 × 4 sans le dock, 4 × 3 avec, 6 × 4 la colonne repliée. |
| 11 | « barre de progress pour aperçu full screen bande annonce si on bouge pas » — « pour film serie » | 0.9.18 | Question à David : d’où vient la vidéo. L’Apple TV ne lit pas YouTube (pas de navigateur intégré), et l’extracteur de flux YouTube a été retiré en 0.9.10 (conditions de YouTube et de l’App Store). |
| 12 | « assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens » | — | Fait : ce fichier, mis à jour à chaque étape. |
| 13 | « prend bien toute la place sur les bords aussi là on gache trop de place a coup de marges etc, maximize au max recup de la place tant que posible pour afficher au mieux tout » | 0.9.17 | Fait : marges du bureau 24 / 20 / 28 points au lieu de 60 / 80 (système d’un téléviseur), espaces internes resserrés. |
| 14 | « mieux » (capture sans dock, sept jaquettes par rangée) ; « mais j'aime pas les jaquette hors cadre en base, c pas joli ça fait buggé » ; « hors cadre en bas » | 0.9.17 | Fait : le cadre des jaquettes ne tient que des rangées entières, et rien ne dépasse sous lui. |
| 15 | « le gui est ptet un peu trop imposant et faudrait favoriser fond et jaquette je pense, barre gauche et recherche moins epais et moins large plus compacte » (photo des films) | 0.9.18 | Fait : la colonne de 410 à 340 points de large, ses lignes de 56 à 50 ; la recherche de 83 à 52 points de haut, 600 de large au plus ; les touches du haut de 62 à 44 ; le reste va aux jaquettes et à l’image du titre. |
| 16 | « idem tv et serie etc » (photo de la télévision) | 0.9.18 | Fait : la même finesse sur la télévision, les séries, les favoris, la recherche, le choix du pays et les Réglages. |

## Prochaines étapes, dans l’ordre

1. **0.9.18** : si le banc du Mac échoue de nouveau sur la CI, la trace des touches du journal (`Keys trace`) dit où ; l’installer sur l’Apple TV de la chambre seulement avec l’accord de David, et y juger les vignettes, l’interface plus fine, l’inclinaison et la lumière sous le pouce (le simulateur n’a pas de surface tactile).
2. **Demande 11** (bande-annonce plein écran) : selon la réponse de David sur la source de la vidéo.
3. **Fluidité des vignettes** : dans les chaînes, l’écran entier se reconstruit 5 fois par passage au lieu de 3 ; le mesurer de près (un parcours qui reste dans la grille) avant d’y toucher.
4. Puis la feuille de route : l’iPhone et l’iPad sur le bureau commun, le dock en mode édition, les couleurs dans le thème, les saisons en onglets, le programme TV, le catalogue gardé sur l’appareil, la version web sur flux.estrasse.fr (après l’accord de David).

## Reprendre le travail

- **Copies** : le worktree `~/Projects/FluxIPTV-dock` (branche `work/dock`) porte la version à valider ; le worktree `~/Projects/FluxIPTV-tv` (branche `work/tv-vignettes`) garde les brouillons de la 0.9.18, réunis en un commit sur `work/dock` ; le dépôt `~/Projects/FluxIPTV` (branche `work/three-rooms-0.9.0`) sert à publier.
- **Version** : `MARKETING_VERSION` et le build se règlent dans `scripts/generate-xcodeproj.py`, puis `python3 scripts/generate-xcodeproj.py` régénère les deux projets Xcode.
- **Bancs**, au simulateur seulement :
  - `swift test` — le cœur ;
  - `FLUX_CATALOG_UI_BACKGROUND=1 FLUX_CATALOG_UI_GALLERY=1 bash scripts/test-catalog-ui.sh <dossier>` — le Mac et ses captures, 7 minutes environ ;
  - `bash scripts/test-tvos-catalog-ui.sh <dossier>` — l’Apple TV : 45 captures et 44 parcours de la télécommande, 30 minutes environ ; `FLUX_TVOS_CAPTURES="…"` ne prend que ces écrans, `FLUX_TVOS_FLOWS="…"` ne joue que ces parcours ;
  - `TEST_RUNNER_FLUX_UI_MEASURE=1 FLUX_TVOS_FLOWS="testMeasureTheSelectionRestingOnFilms …" bash scripts/test-tvos-catalog-ui.sh <dossier>` — les mesures, depuis une copie figée de chaque version, en séries alternées (ancienne, nouvelle, ancienne, nouvelle) ; `TEST_RUNNER_FLUX_UI_DOCK_HIDDEN=1` mesure sans le dock ;
  - `bash scripts/test-tvos-stack.sh` — la pile du fil principal de chaque écran, sous 512 Ko (une Apple TV en a 1 Mo).
- **Publier** : vérifier `gh run list` ; puis, depuis `~/Projects/FluxIPTV`, `git merge --ff-only work/dock` et `git push origin work/three-rooms-0.9.0 work/three-rooms-0.9.0:main`. Jamais de force-push.
- **Livrer** : chaque version dans un nouveau dossier `~/Downloads/FluxIPTV-<version>`.
- **Règles** :
  - Ne jamais lire ni saisir les identifiants Xtream de David.
  - Le dépôt est public : aucune adresse de serveur, aucun identifiant d’appareil ou d’équipe Apple, aucun secret.
  - Tests au simulateur ; rien ne s’installe sur une Apple TV sans l’accord de David.
  - Mesurer avant d’optimiser ; la fluidité d’abord, à qualité égale.
