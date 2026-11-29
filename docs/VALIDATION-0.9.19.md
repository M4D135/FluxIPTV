# Validation 0.9.19 — build 60

## Demande et état

Candidate préparée depuis `58854a5` le 29 novembre 2026, sur
`work/three-rooms-navigation-0.9.19`. Les vérifications Apple sont en attente
au moment de ce premier point de reprise.

## Correctifs

- `FavoriteMembership` réunit toutes les listes et toutes les sections/dossiers
  contenant un titre. Les récents seuls ne donnent pas une étoile.
  L'appartenance à une liste explicitement demandée reste une requête précise.
- Le panneau des favoris relit ses sélections à chaque présentation/changement
  de titre et ne remplace pas par un ensemble vide une sélection non initialisée.
  L'étoile du lecteur ouvre le même menu de listes et de dossiers.
- La fiche film occupe toute la surface disponible, sans carte flottante ; le
  dock se retire pendant son affichage. Le synopsis est paginé et conserve son
  accès à la description complète.
- Le décompte de trois secondes n'existe que pour une bande-annonce lisible dans
  l'app. Le contrôleur possède son propre AVPlayer ; aucune bande-annonce n'est
  ajoutée à l'historique du film. Navigation volontaire, menu, fermeture et mise
  en arrière-plan annulent le décompte ou libèrent le lecteur.
- Réduire, Retour et fin de vidéo ramènent au synopsis complet. La lecture
  automatique ne recommence pas en revenant à la fiche.
- Le pointeur conserve sa position dans la fenêtre quand les couches de menus
  changent. Seules les directions explicitement données peuvent repositionner
  le pointeur pour accompagner leur sélection.
- Le résumé déplié du catalogue utilise des pages mesurées avec la police native,
  avec accès à la page précédente/suivante et à la commande de repli.

## Sources des bandes-annonces

La fiche utilise les métadonnées du fournisseur ; elle n'invente pas de vidéo.
MP4/M4V/MOV/HLS : lecteur natif dans l'app sur les trois plateformes.
YouTube : lecteur IFrame officiel dans WKWebView sur Mac/iPhone, avec identité
du bundle dans l'origine et le référent, événements réels de lecture et gestion
du refus de lecture automatique. Le bandeau de commandes se trouve hors du
lecteur officiel.

Sur Apple TV, un lien YouTube propose une ouverture externe explicitement
demandée ; il n'est pas présenté comme un flux natif et ne déclenche pas de
décompte automatique. Aucune extraction YouTube ni nouvelle dépendance.
Une page web non lisible comme vidéo ne produit pas de faux écran de lecture.

Références d'implémentation :

- <https://developers.google.com/youtube/iframe_api_reference>
- <https://developers.google.com/youtube/terms/required-minimum-functionality>

## Vérifications

### Dans l'environnement Linux

- `swift test` (Swift 6.2) : 249 tests, zéro échec.
- Garde des déclarations par SwiftSyntax.
- Analyse syntaxique avec cibles macOS 14, iOS 17 et tvOS 17.
- Régénération des deux projets Xcode, cohérence du build 60.
- Syntaxe des scripts shell et `git diff --check`.

Ces contrôles ne remplacent ni une compilation avec les SDK Apple ni une
exécution dans les fenêtres et simulateurs natifs.

### Bancs Apple ajoutés

`scripts/test-trailer-preview.sh` utilise un vrai AVPlayer et une vidéo H.264
locale : délai mesuré avant allocation, annulation, remplacement, horloge média
qui avance, pause/reprise, erreur réelle, reprise, fin et nettoyage à la destruction.

`scripts/test-youtube-trailer.sh` utilise un vrai WKWebView avec une API IFrame
factice locale : commandes, événements, refus d'autoplay, callbacks périmés,
absence de rechargement et nettoyage. Cela ne vérifie pas la disponibilité
d'une vidéo YouTube externe.

Nouveaux parcours XCUIRemote :

- `testAFilmRecognizesAndRemovesItsDockSectionFavorite`
- `testAFilmRecognizesAndRemovesItsNestedDockFavorite`
- `testThePointerKeepsItsPositionWhenAListOpensAndCloses`
- `testTheFilmTrailerPlaysAndReducesToTheCompleteDescription`
- `testTheExpandedSynopsisCanBeReadToItsEndAndFoldedAgain`

Les bancs Mac/tvOS mesurent le cadre plein écran, gardent les assertions de
jaquette et de lecture, et vérifient toujours qu'une fiche sans bande-annonce
ne crée aucun lecteur. Les scénarios clavier Mac ajoutent l'ouverture et le
repli du résumé. Les données et la vidéo sont locales, sans compte IPTV.

## Résultats CI

Le run de `main` à `f383258` échoue en compilation sur les quatre cibles Apple :
<https://github.com/M4D135/FluxIPTV/actions/runs/46242483712>.
L'expression qui construisait la ligne de navigation de `ContentView.focusRows`
dépasse le temps d'inférence du compilateur. Elle est décomposée en ajouts
explicitement typés dans `de82cf0`, sans modifier l'ordre des commandes.
Les tests du cœur passent ; les nouveaux bancs natifs n'ont pas été exécutés
par ces jobs bloqués à la compilation. Le suivi de la suite est dans
`VALIDATION-0.9.20.md`.
