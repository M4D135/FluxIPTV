# Validation de FLUX IPTV 0.9.15 — build 56

La 0.9.15 corrige l’arrêt de l’Apple TV au chargement de la liste. Sur l’Apple TV de la chambre, la 0.9.14 s’arrêtait dès que la liste des chaînes s’affichait, et la 0.9.12 déjà sur les films : la pile du fil principal s’épuisait pendant la construction de l’écran du bureau. Les grandes parties du bureau sont désormais tenues dans une boîte, et l’écran le plus profond descend de 934 Ko à 374 Ko au simulateur, 397 Ko sur l’Apple TV de la chambre. Rien ne change à l’écran.

David l’a signalé le 28 novembre 2026 : « la v14 plante au chargement de la liste », et « il faudra bien tester l'app une fois terminée sur l'app tv chambre ». Le même soir : « la philosohie de codage et de fluidité c bon pour ici aussi », à propos d’un code malin et peu gourmand, d’une qualité de premier plan.

Pour le reste, les validations de la 0.9.14 ([VALIDATION-0.9.14.md](VALIDATION-0.9.14.md)) et des versions précédentes valent toujours, avec leurs limites.

Les vérifications ont été faites le 28 novembre 2026 :
- sur un Mac Apple Silicon, macOS 27.2.1, Xcode 27.2 ;
- au simulateur Apple TV 4K (4e génération), en 1080p, sous tvOS 27.2 ;
- sur l’Apple TV de la chambre, une Apple TV HD sous tvOS 26.6.1 ;
- sur l’état final des sources.

## Le plantage

L’Apple TV de la chambre gardait sept rapports de plantage de Flux du 28 novembre :
- quatre de la 0.9.12 (build 53), entre 12 h 09 et 12 h 12, sur les films ;
- deux à 17 h 40, sans numéro de version dans le rapport ;
- un de la 0.9.14 (build 55), à 17 h 57, 72 s après son lancement.

Les sept portent la même signature : `EXC_BAD_ACCESS` (`SIGSEGV`, `KERN_PROTECTION_FAILURE`) à une adresse de la page de garde d’une pile (« Could not determine thread index for stack guard region »), sur le fil principal.

Celui de la 0.9.14 compte 110 cadres. Au plus profond se trouvent 36 cadres du moteur Swift, qui résout le type d’une vue. Au-dessous, 16 cadres de l’application et 39 de SwiftUI construisent l’écran du bureau, sur la boucle d’événements d’UIKit. Cela fait 110 cadres pour 1 Mo, plus de 9 Ko chacun en moyenne.

## La cause

Une Apple TV donne 1 Mo de pile à son fil principal ; un simulateur lui donne les 8 Mo du Mac. Tous les bancs tournent au simulateur, et la 0.9.14 les y passait tous.

L’écran du bureau est une seule valeur SwiftUI, construite d’un bloc sur le fil principal. Elle pesait 17 648 octets en 0.9.14 (`deskPane`), dont 10 321 pour le seul catalogue de la télévision.

Les types de SwiftUI sont opaques pour l’application. Chaque étage de la construction, un modificateur ou une condition, réserve sur la pile une copie entière de la valeur qu’il reçoit. Une condition est aussi grande que sa plus grande branche : la profondeur suit la taille du type, pas les données ni la page affichée.

Mesurée dans une compilation optimisée du banc d’écrans, au simulateur, la pile du fil principal allait en 0.9.14 de 772 Ko de profondeur (l’accueil) à 934 Ko (la liste des chaînes). Sur l’Apple TV, ce qui restait sous 1 Mo ne suffisait plus au moteur Swift pour résoudre un type de plus.

## Le correctif

`deskBoxed()` (`FluxIPTVMac/GlassStyle.swift`) tient une partie d’écran dans une boîte (`AnyView`). Ce qui la tient ne garde qu’un pointeur : un étage n’en recopie plus que 8 octets. La partie garde son identité, son état et ses transitions, car son type est toujours le même.

Dix-sept parties du bureau (`FluxIPTVMac/ContentView.swift`) y passent :
- la colonne ;
- la télévision : son catalogue, la liste des chaînes, l’aperçu et les avis ;
- les films et les séries : leur catalogue, sa grille et son contenu ;
- les Réglages ;
- la lecture et ses réglages ;
- la fiche d’une série et celle d’un titre tenu ;
- le panneau des listes d’un titre ;
- l’accueil d’une première source ;
- le dock ;
- l’avis du bureau.

| Partie | 0.9.14 | 0.9.15 |
|---|---|---|
| L’écran du bureau (`deskPane`) | 17 648 octets | 1 864 octets |
| Le catalogue de la télévision (`liveDeskCatalogue`) | 10 321 | 8 |
| La grille des films et des séries (`mediaCatalogGrid`) | 3 473 | 8 |
| La liste des chaînes (`liveDeskChannels`) | 3 440 | 8 |
| La colonne (`deskColumn`) | 2 649 | 8 |
| La fiche d’une série (`seriesDetail`) | 1 936 | 8 |

Ces tailles ont été relevées par `MemoryLayout`, sans construire les vues, dans une copie de travail des sources.

## Exécuté

| Vérification | Résultat |
|---|---|
| Vérification de types : Mac (production, et avec le banc du Mac), tvOS, tvOS du banc, parcours de la télécommande, variante App Store pour tvOS, et iPhone et iPad (simulateur) | Aucune erreur. |
| Tests du cœur (`swift test`) | 235 tests, aucun échec. |
| La pile au simulateur, dans une compilation optimisée (`scripts/test-tvos-stack.sh`), la 0.9.14 (`8d17f5c`) contre la 0.9.15 | Voir « La pile du fil principal ». Les douze écrans restent sous 512 Ko, en 2 min 28 s compilation comprise. |
| La pile sur l’Apple TV de la chambre : la même compilation du banc d’écrans, signée pour l’appareil, sept écrans | Voir « La pile du fil principal ». Aucun rapport de plantage de Flux, aucun arrêt pour la mémoire (`JetsamEvent`). Au premier passage, la liste de 24 665 chaînes n’a rendu aucun rapport en 80 s, sans plantage. Relancée, elle était prête en 13 s, et la petite liste en 12 s. L’application de banc a été désinstallée ensuite. |
| Banc Apple TV complet (`scripts/test-tvos-catalog-ui.sh`), Apple TV 4K (4e génération) en 1080p sous tvOS 27.2 | Les 39 écrans valides, et les 37 parcours de la télécommande réussis, aucun échec, en 22 min 30 (27 min 22 compilation comprise) ; les sept parcours de mesure, joués à part, sont laissés de côté. Le parcours de la bannière et de l’image réussit en 25,1 s, les deux du pied de page en 30,0 s et 18,3 s, celui du pointeur sur la liste des chaînes en 17,0 s. |
| Parcours de mesure (`TEST_RUNNER_FLUX_UI_MEASURE=1`) | Réussis, en 2 min 11. Voir « Fluidité ». |
| Les captures de ce banc contre celles de la 0.9.14, image par image (un écart de plus de 24 sur une couleur) | 42 captures communes : 30 identiques ; les 12 autres ne diffèrent que par l’heure affichée (16:38 contre 18:56), la phase de l’indicateur d’ouverture d’une chaîne et le numéro de version au pied de la colonne des Réglages, sur moins de 0,03 % de l’image. Rien ne change à l’écran. |
| Banc Mac avec la galerie (`FLUX_CATALOG_UI_BACKGROUND=1 FLUX_CATALOG_UI_GALLERY=1 scripts/test-catalog-ui.sh`) | 101 captures et 32 scénarios de touches, aucun échec ; 5 min 33 de la première capture à la dernière, 6 min 24 compilation comprise. Comme en 0.9.14, ce mode laisse de côté les scénarios de la recherche qui demandent la fenêtre active. Contre celles de la 0.9.14, image par image, 141 des 202 images sont identiques ; les autres ne diffèrent que par ce qui suit l’heure : l’horloge, l’image que le studio tire de son diaporama, la lueur du fond et la phase d’une animation. |

## La pile du fil principal

Au simulateur, le banc d’écrans est compilé en Release, comme sur une Apple TV. Il tourne sur une Apple TV 4K (4e génération) en 1080p sous tvOS 27.2, et la peinture couvre 4 032 Ko des 8 Mo.

Sur l’Apple TV de la chambre, c’est la même compilation, signée pour l’appareil, sous tvOS 26.6.1. La peinture couvre 944 Ko de son 1 Mo.

Le tableau donne, en Ko, la profondeur la plus grande atteinte quand l’écran est prêt :

| Écran | 0.9.14, simulateur | 0.9.15, simulateur | 0.9.15, Apple TV de la chambre |
|---|---|---|---|
| L’accueil (`home`) | 772 | 292 | 291 |
| 24 665 chaînes (`live-many`) | 934 | 292 | 291 |
| La télévision, 18 chaînes (`live`) | 934 | — | 291 |
| 58 093 films (`movies-many`) | 916 | 292 | 291 |
| Un résultat de recherche (`search-result`) | 916 | 292 | 291 |
| Le dock (`dock`) | 916 | 292 | — |
| La fiche d’une série (`series`) | 844 | 374 | 397 |
| Les saisons (`seasons`) | 844 | 292 | — |
| Les Réglages (`settings`) | 844 | 301 | 319 |
| La lecture (`player`) | 844 | 292 | — |
| Les réglages de la lecture (`player-settings`) | — | 301 | — |
| Le zapping (`zapping`) | — | 292 | — |
| Les listes (`lists`) | — | 292 | — |

- **Un plancher de 291 à 292 Ko** est commun à tous les écrans. C’est ce qui se tient sous le bureau : la racine de l’application (`FluxScreen`, 5 986 octets), la boucle d’événements et SwiftUI lui-même.
- **Le simulateur et l’Apple TV** s’accordent à 1 Ko près sur les écrans faits des mêmes parties. La fiche d’une série et les Réglages descendent 18 à 23 Ko plus bas sur l’Apple TV, sous tvOS 26.6.1.
- **La 0.9.14 n’a pas été mesurée sur l’Apple TV** : elle s’y arrêtait.

## Fluidité

Une boîte coûte au processeur une allocation et une comparaison de type chaque fois que l’écran qui la tient est recalculé. Le Spark, relisant le changement, craignait davantage : que l’écran ne puisse plus éviter de recalculer ce qu’elle contient, pendant une course dans une liste. Les trois parcours de mesure, joués au simulateur sur les sources finales, en Debug comme les bancs, trois passes chacun, le démentent.

Seules des séries prises en alternance se comparent pour le temps de calcul ([VALIDATION-0.9.14.md](VALIDATION-0.9.14.md)). Celle-ci a été prise seule, après le banc complet. Le tableau compare donc les instructions, la mémoire et ce qui se reconstruit, qui varient peu d’une série à l’autre, à la moyenne des deux séries de la 0.9.14 sur ses sources finales.

| Parcours | Mesure | 0.9.14 | 0.9.15 |
|---|---|---|---|
| 58 093 films parcourus à la télécommande | instructions | 4 165 millions | 4 161 millions |
| | mémoire au plus haut | 133,8 Mo | 132,2 Mo |
| | reconstruits : jaquettes ; écran, bande et barre | 310 ; 0 | 310 ; 0 |
| La sélection posée une seconde sur dix films | instructions | 3 286 millions | 3 267 millions |
| | mémoire au plus haut | 130,3 Mo | 129,8 Mo |
| | reconstruits : jaquettes ; écran, bande et barre | 110 ; 0 | 110 ; 0 |
| L’accueil au repos | mémoire au plus haut | 39,2 Mo | 38,1 Mo |

Les boîtes ne font rien reconstruire de plus, et ne coûtent pas d’instructions mesurables : 0,1 % de moins pour la course, 0,6 % de moins pour la sélection posée. Le temps de calcul de cette série, pris seul, est de 0,708 s pour la course et de 0,852 s pour la sélection posée, contre 0,695 s et 0,954 s en 0.9.14 ; il ne départage rien.

## Ce que les bancs vérifient de nouveau

- **La pile.** `scripts/test-tvos-stack.sh` compile le banc d’écrans en Release, comme sur une Apple TV, et lance douze écrans au simulateur. Il échoue si l’un d’eux descend plus bas que `FLUX_STACK_LIMIT_KB` : 512 Ko par défaut, la moitié de ce qu’a la télévision. Sur la CI, dont les simulateurs exécutent du code Intel, la limite est de 768 Ko ; il y tourne dans le travail tvOS-device. Ce code ne se mesure pas sur un Mac à puce Apple : un simulateur tvOS y refuse une application compilée pour Intel, même sous Rosetta (« does not contain code for any platform and CPU architecture combination that is runnable on this device »). La limite de la CI se resserrera sur ce que donneront ses premiers passages.
- **Chaque lancement du banc d’écrans** peint au démarrage la partie libre de la pile. Son rapport donne la profondeur atteinte quand l’écran est prêt (`mainStackPeakKB`, `mainStackPaintedKB`), dans les bancs en Debug aussi, sans limite.

## Non vérifié

- **Avec la liste de David.** Sur l’Apple TV de la chambre, les écrans ont été mesurés avec la fixture du banc (24 665 chaînes, 58 093 films), pas avec sa source Xtream, dont Claude ne saisit jamais les identifiants. Flux n’était plus installé sur cette Apple TV : la 0.9.15 de production y a été installée et lancée à 19 h 17. David a dit ensuite trouver le fond des titres trop sombre (« les images de fond sont trop assombries »), sans signaler d’arrêt, et l’Apple TV ne gardait à 19 h 27 aucun rapport de plantage de Flux ni d’arrêt pour la mémoire. La pile n’y a pas été mesurée avec sa liste.
- **Les autres écrans sur l’Apple TV.** Les saisons, la lecture et ses réglages, le zapping, le dock et les listes ne sont mesurés qu’au simulateur.
- **L’Apple TV 4K de première génération du séjour** n’a pas été essayée.
- **iPhone et iPad.** Leur écran ne passe pas par le bureau. La vérification de types passe, et seule la CI les compile entièrement.
- **La CI de GitHub.** Elle tourne après la publication, et son étape de la pile y passe pour la première fois. Celle de la 0.9.14 (`8d17f5c`) était verte sur `main` pour le cœur, le Mac, l’iPhone et l’iPad et la compilation pour l’Apple TV ; elle y jouait encore les parcours de l’Apple TV quand cette version a été écrite. Sur la branche, son travail Apple TV s’est arrêté pendant la compilation, le runner hébergé ayant perdu le contact avec GitHub (« The hosted runner lost communication with the server »).

## Limites connues

- **La pile peut encore s’alléger.** Le plancher de 292 Ko, commun à tous les écrans, et la fiche d’une série, 397 Ko sur l’Apple TV, sont les prochaines pistes (voir la feuille de route).
- **Une grande partie ajoutée au bureau sans boîte** ramènerait la profondeur. Le banc de la pile la verrait sur la CI.
- **Le chargement retélécharge tout le catalogue à chaque lancement.** Il fait sept demandes : la connexion, puis, en parallèle, les chaînes, les films et les séries avec leurs catégories. Il ne télécharge pas de guide des programmes et ne remplit pas de base locale. David le compte sous 30 s, quand d’autres applications mettent 2 à 3 minutes. Garder le catalogue sur l’appareil est dans la feuille de route.
