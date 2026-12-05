# Consigne pour ChatGPT — fluidité de Dock IPTV (5/12/2026)

Tu travailles pour David avec Claude, comme agent d'analyse. Réponds et écris en français.

**Dépôt** : `M4D135/FluxIPTV` (public). **Code à lire** : branche `work/fluxiptv-web`, commit `99f4331` (0.9.56, dernière
version publiée ; la 0.9.57 est en cours de publication par un autre agent : traductions, fiche film, bandes-annonces,
guide). Application « Dock IPTV » : lecteur IPTV en SwiftUI (`FluxIPTVMac/*.swift` pour Mac, Apple TV et iPhone ;
`Sources/FluxIPTVCore/*.swift` pour le cœur ; tests dans `Tests/`), et un port web (`web/`).

## Règles
- Écris SEULEMENT sur la branche `analyses-0.9.58` (celle de cette consigne), dans le dossier `analyses/`. Ne modifie
  aucune autre branche ; pas de pull request, pas de tag, pas de release.
- Rien de secret dans ce que tu écris (aucune clé, aucun jeton, aucun identifiant).
- Chaque affirmation cite `fichier:ligne` au commit `99f4331`. Ce que tu n'as pas pu vérifier, dis-le clairement.
- Rien ne doit changer à l'écran : David veut la fluidité avant tout, le Mac comme référence d'aspect, rien qui se
  chevauche, le cadre de sélection rouge, Retour qui revient écran par écran comme un navigateur.

## Tâche 1 — `analyses/fluidite.md`
Les causes les plus probables de saccades sur l'**Apple TV HD** (puce A8, 1080p, 50 Hz : la référence de fluidité de
David), classées par gain attendu. Parcours : démarrage jusqu'à l'accueil ; défilement de l'accueil et de ses étagères ;
catalogues films et séries (plusieurs milliers de titres) dans les deux axes ; guide TV de 24 665 chaînes ; ouverture et
fermeture d'une fiche film et d'une fiche série ; recherche en tapant ; lancement d'une chaîne et zapping ; Retour.
Pour chaque cause :
- où (`fichier:ligne`) ;
- le mécanisme : `body` recalculés trop souvent, états trop larges, objets observés qui invalident tout, listes non
  paresseuses, `GeometryReader` imbriqués, ombres / flous / masques, images décodées sur le fil principal ou plus grandes
  que leur affichage, tri ou filtre de gros tableaux pendant le rendu, animations en cascade, minuteries, etc. ;
- le correctif proposé (diff minimal, même aspect) ;
- comment le mesurer avec les outils du dépôt (`scripts/test-tvos-display-performance.py`,
  `Tests/Native/TVDisplayPerformance.swift`, `scripts/name-tvos-display-stacks.py`).
Lis d'abord comment les commits `6c27b8b`, `21ce2f6` et `b283721` ont déjà gagné en fluidité, pour ne pas reproposer ce
qui est fait.

## Tâche 2 — `analyses/tests-tvos.md`
Cinq tests de `Tests/Native/TVRemoteNavigationTests.swift` échouent déjà sur `99f4331` (simulateur Apple TV 4K,
tvOS 27.2, 1080p) :
1. `testFilmPreservesTheCatalogueUnderItsFicheAndAfterPlayback` — après la fiche, le catalogue est à 616 au lieu de
   641 ±2. Cause donnée par l'autre agent : `reveal()` plafonne à `bounds.height` (683) au lieu de la place de repos
   (`containerSize`, 658). À confirmer ou corriger.
2. `testEveryRowOfSleevesStandsWholeWhereverTheRemoteStops` — après deux Bas, une rangée de pochettes ne tient pas
   entière dans le cadre (285 < 305).
3. `testHeldDirectionRevealsHiddenDockWithoutLosingSearch` — après un Haut tenu, le focus ne revient pas à
   `catalog-card-fixture-movie-0`.
4. `testHorizontalCataloguesCrossFormerPagesInBothDirections` — la carte `catalog-card-fixture-movie-45` n'est jamais
   matérialisée (liste paresseuse : le défilement n'atteint pas la bande visée).
5. `testVerticalFilmCatalogueCrossesFormerPagesInBothDirections` — le focus n'atteint pas
   `catalog-card-fixture-movie-100`.
Pour chacun : la cause la plus probable dans l'application (ou dans le test, s'il attend une conduite dépassée : dis
laquelle et pourquoi), et le correctif proposé (diff). Ne jamais affaiblir un test. Ils touchent au défilement des
catalogues : relie-les à la tâche 1 quand la cause est la même.

## Fin
Écris `analyses/FINI.md` : un résumé en dix lignes, puis la liste de ce que tu n'as pas pu vérifier.
