# Validation 0.9.20 — build 61

## Périmètre

Suite des demandes du 29 novembre 2026, à partir de `f383258` : bande-annonce
Apple TV, fiche film inspirée des captures, distribution et film précédent /
suivant, masquage automatique de la colonne et grilles compactes pour les trois
sections, inclinaison selon la position du doigt sur la télécommande.

Le lien X donné par erreur n'est pas une référence du travail. Les captures
jointes le remplacent. Aucun identifiant IPTV ni appareil réel n'a été utilisé.

## Comportement

### Catalogue et commandes

La colonne de catégories glisse hors champ lorsque l'utilisateur valide une
catégorie ou entre dans la grille à droite. La grille récupère cette largeur.
Gauche depuis sa première colonne rétablit la catégorie active ; Droite retrouve
le titre sélectionné même si la grille a changé son nombre de colonnes. Une
catégorie vide conserve ses commandes. Un bouton du bandeau permet aussi de
réafficher les catégories au pointeur. Retour et Accueil restent dans le bandeau.
Le masquage automatique est temporaire et ne remplace pas les plis manuels.

Les grilles TV, films et séries réduisent leurs marges et leurs écarts. Les
jaquettes vintage gardent leur format visuel sans perdre de largeur dans leur
cellule. Le calcul de hauteur continue de réserver des rangées entières.

### Relief tactile

Le relief tvOS utilise `hoverEffect(.highlight)`, disponible depuis tvOS 17,
qui fournit une projection, un reflet et une parallaxe dans une vue ayant le
focus. Le contour de survol personnalisé (`ContentShapeKinds.hoverEffect`)
est réservé à tvOS 18 et ultérieur ; tvOS 17 garde le contour natif du contrôle.
La télécommande conserve son routage UIKit : aucune navigation n'est
simulée à partir des valeurs analogiques. L'observateur de profils Game
Controller de la première candidate est retiré de la production, car Apple
documente l'exclusivité de ces deux chemins d'entrée.

Les commandes visibles concernées ne désactivent plus les effets de focus
de leurs enfants. Les cibles de navigation transparentes restent sans effet.
L'effet respecte le réglage des mouvements, Réduire les animations et l'état
actif de la scène. Sur Mac, le pointeur pilote une petite inclinaison sans être
déplacé. La pose imposée aux captures est seulement une illustration : elle
ne valide pas un geste physique de Siri Remote.

### Fiche et bandes-annonces

Le film s'ouvre plein écran, avec jaquette à droite, synopsis et crédits sur
place, distribution en bas. Un long synopsis utilise des pages mesurées avec
la police, la largeur et la hauteur réelles. Les flèches de distribution donnent
accès aux autres acteurs sans tronquer la liste. Les portraits et rôles absents
ne sont pas inventés.

Précédent / Suivant suivent l'ordre du catalogue filtré, au-delà des pages, sans
reboucler aux extrémités. Les directions parcourent d'abord les commandes ; une
flèche de bord se valide ou reçoit une nouvelle pression vers l'extérieur pour
changer de film. Une requête de métadonnées ancienne ne remplace pas la nouvelle.

Réduire, Retour et la fin d'une bande-annonce retrouvent la fiche et sa page de
synopsis, sans recommencer le décompte. Les URLs MP4/M4V/MOV/HLS sont préférées
aux liens YouTube à travers tous les champs et niveaux de métadonnées. Les URLs
signées ne sont plus tronquées comme un texte de synopsis. Un endpoint opaque
sans extension n'est pas présenté comme un média sans preuve de son contenu.

Sur Apple TV, les vidéos natives restent lues dans Flux après le décompte de
trois secondes. Un identifiant YouTube utilise `youtube://watch/<id>` et le
bouton « Voir dans YouTube ». Le callback d'ouverture permet de signaler un
échec, mais ne prouve pas que la vidéo a été lue. Aucun extracteur, navigateur
privé ou service de résolution tiers n'est ajouté.

Références primaires :

- <https://www.home-assistant.io/integrations/apple_tv/>
- <https://developer.apple.com/design/human-interface-guidelines/web-views>
- <https://developer.apple.com/documentation/uikit/uiapplication/open(_:options:completionhandler:)>
- <https://developer.apple.com/documentation/gamecontroller/gcmicrogamepad/reportsabsolutedpadvalues>
- <https://developer.apple.com/documentation/gamecontroller/gceventviewcontroller>
- <https://developer.apple.com/documentation/swiftui/hovereffect/highlight>
- <https://developer.apple.com/documentation/swiftui/view/focuseffectdisabled(_:)>

Le lien YouTube est documenté par l'intégration Apple TV de Home Assistant ; ce
n'est pas une garantie Google pour toute version de l'application YouTube tvOS.

## Vérifications effectuées

- Swift 6.2 sur Linux : **266 tests du cœur, zéro échec**, dont la sélection de
  bande-annonce native, la conservation des signatures, le lien tvOS, les crédits
  structurés, le calcul des grilles TV denses et la position du pointeur (centre,
  bornes et valeurs invalides). La première candidate avait 269 tests : les
  trois tests de l'observateur Game Controller retiré n'évaluent plus un chemin
  de production et sont supprimés avec lui.
- Analyse syntaxique des vues modifiées pour tvOS, iOS et macOS, incluant les
  branches des fixtures ; garde SwiftSyntax sur 137 fichiers, sans erreur.
- Contrôle des différences sans erreur d'espacement.

Les tests du cœur et l'analyse syntaxique ne remplacent pas la compilation avec
les SDK Apple ni une exécution réelle du moteur de focus.

## Parcours natifs à confirmer

- Les trois sections : OK sur catégorie, colonne masquée, grille élargie,
  deuxième rangée entière, Gauche sur son premier titre, catégorie active
  retrouvée, Droite conservant le même titre, puis changement de catégorie.
- Fiche film : plus de bouton de description séparée, crédits et portraits
  locaux, pagination des acteurs, film suivant / précédent et retour au titre.
- Bande-annonce locale : décompte, horloge AVPlayer qui avance, réduction vers
  le synopsis intégré, annulation de la relance automatique.
- Les parcours favoris, dossier imbriqué, pointeur libre et synopsis long de la
  candidate précédente sont maintenus.

## CI et limites

La 0.9.19 a échoué sur les compilateurs Apple à cause de l'inférence d'une seule
expression de navigation. Le correctif isolé `de82cf0` compile désormais sur
Mac, iOS, tvOS simulateur et tvOS appareil. Son banc AVPlayer de bande-annonce
passe. Son banc de pile a réussi sur 13 écrans (299 à 406 Ko, seuil 768 Ko).
Deux erreurs de banc Mac ont été identifiées dans ses journaux :

- WebKit renvoie `WKErrorDomain Code=5` pour le résultat JavaScript des commandes
  de la fixture. Chaque commande renvoie désormais `true` après son callback et
  une erreur éventuelle nomme l'étape. Les assertions du cycle de vie demeurent.
- `keys-back.png` héritait du réglage Retour `.plan` du scénario précédent,
  car effacer le domaine persistant de UserDefaults n'efface pas ses valeurs
  enregistrées. Le banc rétablit désormais le défaut `.bar` à chaque scénario.
  L'attente de focus sur `desk-back` est conservée.

Les parcours d'interface de cette base continuent sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46243682283>.

Le lot complet 0.9.20 est poussé sur `main` à `2b033df`. Ses 269 tests du cœur
passent en CI ; les compilations et les parcours natifs sont en cours sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46245266680>.
Les corrections des bancs et le relief natif doivent être confirmés par un
nouveau passage après leur publication.

Le correctif `14d88bf`, poussé sur `main`, passe les 266 tests du cœur en CI.
Sa compilation tvOS appareil a révélé une disponibilité plus récente pour
`ContentShapeKinds.hoverEffect` (tvOS 18), distincte de celle du modificateur
de survol (tvOS 17). Le contour personnalisé est maintenant protégé par un
test de disponibilité, sans relever la cible minimale ni désactiver le relief
sur tvOS 17. Échec observé :
<https://github.com/M4D135/FluxIPTV/actions/runs/46246184647/job/141293866908>.
Cette correction est poussée séparément sur `main` à `870fd54` :
<https://github.com/M4D135/FluxIPTV/actions/runs/46246913773>.
Les quatre compilations Mac, iOS, tvOS simulateur et tvOS appareil passent sur
ce commit. Les bancs Mac du trousseau silencieux, de l'aperçu TV, du décompte et
du décodeur de bande-annonce, et de l'API IFrame locale YouTube passent aussi.
Le banc Mac complet passe, y compris les captures et les parcours clavier.
Le contrôle de pile historique passe ses 13 écrans entre 304 et 406 Ko,
pour une limite de 768 Ko sur Intel. Les parcours complets tvOS ont depuis
terminé en échec ; leur diagnostic est consigné à la fin de ce document.

La revue de reprise ajoute au banc de pile optimisé le scénario `movie`, qui
était absent des 13 écrans historiques. La fiche film est ouverte avec ses
12 entrées de distribution, un portrait local, ses crédits et un synopsis long.
Le contrôle couvre désormais 14 écrans sans modifier les seuils de 512 Ko par
défaut et 768 Ko sur Intel. Il mesure le rendu initial de cette fiche ; ses
interactions restent vérifiées par les parcours de télécommande séparés.
Cet ajout est poussé à `b44ec22`, sur
`work/three-rooms-native-validation-0.9.20`, avec sa propre CI :
<https://github.com/M4D135/FluxIPTV/actions/runs/46247185128>.
Ses 266 tests du cœur passent. L'archive de sources contient 323 fichiers dont
les blobs correspondent tous au commit, ainsi que le projet Apple TV dédié et
son schéma partagé `FluxIPTVTV`. La version et le build sont bien 0.9.20 / 61.
L'empreinte SHA-256 de l'archive de sources interne est
`d8ebc5eb8630aeffa4e4654df0fd4b11487ae9b7b9ee1436b1a83cc5983620e0`.

La revue des voisins confirme que `adjacentHeldFilm` parcourt `visibleSlice`
(le résultat filtré complet), et que `revealCatalogItem` rend la page du nouveau
titre accessible au retour. Le parcours natif existant ne franchit pas une
frontière de page : ce point est examiné dans le code, sans être présenté comme
une preuve d'interaction du simulateur. Les réponses de métadonnées annulées
ou d'un ancien titre sont écartées par la tâche et son jeton.

La revue des parcours a également repéré une sortie de colonne oubliée :
sur tvOS, Droite depuis le bouton Pays/Langue utilisait le déplacement natif
sans demander le masquage. Ce bouton appelle maintenant le même mécanisme
que les catégories. Le parcours de restauration exige désormais le retour
direct sur la chaîne mémorisée et une colonne réellement masquée ; la correction
par des pressions Bas supplémentaires a été retirée du test. Gauche doit
rétablir la catégorie active et le filtre France, puis Droite retrouver la même
chaîne. L'analyse syntaxique tvOS 17, production et fixture, passe ; l'exécution
native renforcée doit encore confirmer le correctif.

La revue visuelle des captures Mac de `870fd54` a révélé un début de troisième
rangée sous les films et de cinquième rangée sous les chaînes. Le banc passait
mais n'affirmait pas encore l'absence de ces bandes. Deux dimensions différaient
de leur calcul : l'ascenseur Mac réservait de la largeur dans la grille de
films, et les légendes TV utilisaient leur hauteur typographique naturelle
au lieu de la hauteur annoncée à la grille. Le catalogue de films Mac utilise
maintenant `.scrollIndicators(.never)`, comme la liste d'épisodes existante ;
les deux lignes TV utilisent les mêmes hauteurs que `captionHeight`.
Le banc Mac mesure maintenant les rectangles des cartes montées et du cadre
réellement découpé, après avoir enregistré les PNG. Une carte non sélectionnée
visible sur plus d'un point doit tenir entièrement en hauteur ; les contrôles
exigent deux rangées de films et quatre de TV à 1440 × 900. Le relief de la
sélection est exclu de cette vérification. Les rapports `*-rows.json` gardent
les rectangles et intersections observés, sans recopier les formules de grille.
Les nouvelles captures natives doivent confirmer ces assertions. Les formules
du cœur, les polices, les limites de lignes et les seuils mémoire sont conservés.

La candidate intègre aussi `faf1651`, arrivé en parallèle sur la branche
`work/three-rooms-navigation-polish-0.9.20`. Les rôles de la distribution utilisent
désormais deux lignes et les portraits laissent la place correspondante dans
la même bande. Le correctif de largeur des films de cette branche est identique
à celui déjà présent ; il n'est pas appliqué deux fois. Le contrôle natif des
rangées retenu couvre les films et la TV, en excluant le relief de la sélection.
La fusion conserve l'ascendance des deux branches et doit être validée sur son
propre commit avant de déclarer ces finitions livrées.

L'ouverture réelle de YouTube et le ressenti du doigt sur une Siri Remote
nécessitent une Apple TV physique ; aucun résultat matériel n'est revendiqué.

## Candidate réunie et observations natives

`80a14b0` réunit les corrections et les rôles sur deux lignes. Sa passe :
<https://github.com/M4D135/FluxIPTV/actions/runs/46250373791>.
Le cœur passe ses 266 tests, la garde ses 137 fichiers et les projets Xcode
restent cohérents. Les quatre compilations Apple passent : Mac, iOS, tvOS
simulateur et tvOS appareil. Le banc Mac complet passe : trousseau, aperçu TV, décompte
et lecture AVPlayer, pont IFrame local, captures, clavier et recherche.
Les rapports `catalog-tv-rows.json` et `catalog-films-pages-rows.json` observent
respectivement quatre et deux rangées entières, sans carte non sélectionnée
partiellement visible. La relecture des PNG confirme ces rangées et les rôles
de la distribution sur deux lignes, sans ellipse ni recouvrement sur la fixture.
Le banc de pile étendu passe ses 14 écrans entre 304 et 406 Ko. La nouvelle fiche
film avec crédits et synopsis long atteint 386 Ko, sous le seuil Intel de
768 Ko. La compilation tvOS appareil et son paquet non signé sont réussis.

L'archive source de `80a14b0` correspond à ses 323 blobs Git, avec le projet
Apple TV dédié et son schéma, version 0.9.20 / build 61. SHA-256 du ZIP source
interne : `e63e309e4bba180be83bc9ab6036cf18d3873c7d9474b74a98876db033f0dcef`.

Le banc ciblé introduit par `d2d419d`, réuni dans `ff8353f`, utilise Apple
silicon et les mêmes sources de production que `80a14b0`. Il conserve les
délais et assertions de la suite complète. Les observations suivantes sont
ajoutées après le résultat terminal de la base `de82cf0` :

- `testTheBannerAndThePictureFollowTheSelection` lisait le label du conteneur
  `selection-banner`, alors que `f383258` a remplacé `.combine` par `.contain`
  pour exposer les pages du synopsis. Les quatre assertions lisent désormais
  le `Text` enfant dont le titre correspond exactement ; le focus et l'image
  de fond restent vérifiés comme avant. La production n'est pas modifiée.
- `testTheExpandedSynopsisCanBeReadToItsEndAndFoldedAgain` attend désormais
  une valeur différente après chaque validation et journalise le numéro de
  page, sa longueur et la présence du marqueur final. La limite de 24 pages,
  le marqueur `FIN_SYNOPSIS_COMPLET`, la géométrie et le pliage sont conservés.
  Une dernière page annoncée sans marqueur échoue explicitement. Ce changement
  améliore l'observation ; il ne prouve pas à lui seul une correction de produit.
- L'ancien échec du retour manuel à la bande-annonce concernait le panneau de
  description de 0.9.19. Le parcours 0.9.20 revient à la fiche intégrée et est
  déjà adapté ; sa réussite reste à établir par exécution native.

Le banc ciblé comprend onze méthodes, titre et fond de la sélection inclus.
Il publie les journaux, JSON et pièces jointes texte dans un artefact séparé,
car l'archive tvOS de la base atteint 850 Mo. L'archive complète, les captures
et le bundle Xcode restent conservés. Aucune assertion ni limite mémoire n'est
abaissée. Les passes de `main` et des branches parallèles restent intactes.

### Fusion des observations et du repli sur Intel

La fusion de `a2a0ba4` et `dc9a446` conserve nos contrôles de rangées films/TV,
le retour Pays/Langue, les 14 mesures de pile et les onze parcours ciblés.
Le seul changement de production depuis `c5b82b2` nomme le groupe accessible
de `SelectionBanner` avec le titre sélectionné ; `.accessibilityElement(children:
.contain)` est conservé. Le test de bannière continue de lire le `Text` enfant
avec son titre exact, et vérifie toujours le focus, le fond et leur conservation
après le retour à la colonne.

Le parcours du synopsis adopte l'observation plus détaillée de la branche
parallèle : toutes les pages et leurs numéros sont joints comme texte, les
indices doivent avancer un à un avec un total stable, et chaque OK doit changer
à la fois l'indice et le contenu. La dernière page doit contenir le marqueur
final. La limite de 24 pages, la géométrie, le focus et le pliage sont conservés.
Ces assertions précisent le diagnostic sans présumer un défaut de pagination.

Les bancs ciblés demandent maintenant `macos-26-intel` après plus de 25 minutes
sans runner ARM. Le banc visuel Mac dispose des mêmes 20 minutes de capture
que la CI complète. Les onze méthodes, la patience de 3 et les délais de focus
restent inchangés. Le petit artefact texte ciblé est conservé et la CI complète
ajoute `apple-text-diagnostics-tvOS-*` : uniquement les LOG, JSON et TXT sous
`build/logs`, hors bundles `.xcresult`. L'archive complète est toujours publiée,
avec une rétention de 14 jours pour les deux formats.

La candidate réunie doit encore confirmer ces parcours. La prochaine passe
complète remplace celle de `80a14b0`, dont les builds et bancs courts ont réussi
mais dont la suite conserve l'ancienne assertion de bannière.

### Résultats tvOS et corrections de géométrie

`90882a8` réunit les observations sur Intel. Ses quatre compilations Apple,
ses 266 tests du cœur et son banc Mac complet réussissent :
<https://github.com/M4D135/FluxIPTV/actions/runs/46253516618>.
Sa passe ciblée est distincte :
<https://github.com/M4D135/FluxIPTV/actions/runs/46253514873>.
Elle termine avec cinq méthodes réussies dès leur première tentative : retour
Pays/restauration, bannière interrogée par son vrai texte, favoris de section,
favoris imbriqués et pointeur conservé. Les six autres méthodes échouent deux
fois, soit 17 exécutions et 12 échecs, sur les mêmes causes que le ciblé `dc9a446`.
La relecture de ses captures TV et des dernières images décodées des deux
vidéos confirme trois rangées entières, y compris après retour stabilisé de
la colonne, sans début de quatrième rangée sous le dock. Ce constat porte sur
les hauteurs de légendes déjà corrigées dans `90882a8` ; le défaut restant du
test TV est le cadre d'accessibilité de la barre.

La passe complète `870fd54` termine avec 62 exécutions, dont 7 mesures
ignorées et 18 échecs correspondant à neuf méthodes répétées deux fois.
Le ciblé parallèle `dc9a446` termine avec six méthodes en échec répété et
un échec initial de focus des favoris qui passe à la deuxième tentative :
<https://github.com/M4D135/FluxIPTV/actions/runs/46252944151>.
Ses captures, vidéos et traces accessibles fournissent les diagnostics suivants.

| Observation native | Cause et correction |
|---|---|
| Cinéma et séries : deuxième rangée à y=640…909, panneau finissant vers y=899 | Le calcul demandait onze colonnes pour deux rangées ; un plafond final de dix l'annulait. Ce plafond final est retiré, celui de la densité initiale reste inchangé. |
| Barre entière à l'image mais cadre AX débordant largement de l'écran | Le grand gradient incliné puis masqué du reflet entre dans le cadre du groupe. Le contour d'accessibilité suit désormais le rectangle réel de la barre. |
| Fiche visuellement plein écran mais hauteur AX de 523 points ; derniers acteurs visibles hors de ce cadre | La fiche et les cartes d'acteurs fixent aussi leur contour AX à leur rectangle de layout. Les assertions existantes de dimensions et de containment sont conservées ; nom et rôle du dernier acteur sont contrôlés dans sa carte. |
| Synopsis catalogue 1/3 → 2/3 → 3/3, mais marqueur absent de `.value` | Chaque valeur lue ne contient que 512 caractères. La dernière page réelle en contient 860 ; son marqueur commence au caractère 840. La vidéo montre la fin complète, tout comme la fiche page 5/5. |
| Droite ne retrouve pas Reconnecter après Gauche | Le nouveau passage colonne → grille renvoyait à la catégorie lorsque la grille était vide. Si le contrôle Reconnecter est effectivement affiché, la branche vide lui rend le focus en conservant la colonne visible. |

Le synopsis conserve sa pagination de production. Son test contrôle maintenant
`FIN_SYNOPSIS_COMPLET` par OCR Vision de la capture du `Text` de la dernière
page. Le PNG et la transcription brute sont conservés ; seul l'espacement,
les underscores et la casse sont normalisés. Le parcours garde les indices
consécutifs, un total stable, les bornes, un texte différent après OK, la limite
de 24 pages et le pliage. La fiche vérifie aussi Suivant désactivé en butée,
puis le retour à la page N−1 avec une autre valeur et Suivant réactivé.

Références des API utilisées :

- <https://developer.apple.com/documentation/swiftui/contentshapekinds/accessibility>
- <https://developer.apple.com/documentation/vision/vnrecognizetextrequest>

Le banc ciblé inclut désormais treize méthodes, avec les deux régressions
supplémentaires de reconnexion et de focus de fiche. Trois groupes disjoints
les exécutent en parallèle ; la garde vérifie treize noms uniques présents
dans le même fichier que la suite complète. Les délais et assertions restent
identiques. Les correctifs ne sont pas déclarés validés avant cette nouvelle
exécution native.

Ces corrections sont publiées à `cf99549`, dont les 266 tests du cœur passent
en CI. Les treize parcours sont suivis sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46257818754> ; les quatre
plateformes et la suite complète sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46257820007>.
Le groupe 1 réussit ses quatre méthodes au premier essai, sans échec ni saut,
en 318,846 secondes : cinéma/colonne, bannière, synopsis complet et pointeur.
L'OCR de la dernière page contient 860 caractères et `FIN_SYNOPSIS_COMPLET`.
Les trois valeurs AX de 512 caractères restent utilisées pour vérifier la
progression ; elles ne servent plus à affirmer une fin qu'elles ne contiennent
pas. Le groupe 2 passe aussi ses quatre méthodes dès la première tentative,
sans échec ni saut, en 572,060 secondes : Séries/colonne, crédits et voisins,
favori de section et reconnexion. Le groupe 0 reste à confirmer.

La finition documentaire parallèle `c33d192` est également réunie : le README
décrit le relief natif depuis tvOS 17. Son resserrement du cadre observé par
AppKit est déjà présent dans le contrôle TV/films retenu, qui intersecte le
cadre du probe, son `visibleRect` et la fenêtre. Les sources et tests restent
identiques à `cf99549` pour cette réconciliation.

### État de la grille après retour de la colonne

Le PNG cinéma `sidebar-movies-03-active-category-restored` de `cf99549` montre
une troisième rangée sous le dock, malgré le succès du parcours. Il est pris
plus de huit secondes après Gauche ; les cartes commencent à environ y=270,
521 et 773, la dernière rangée descendant vers y=1012. Le test contrôlait les
rangées seulement juste après masquage. Après retour de la colonne, il contrôlait
le focus et le rectangle de la barre, ce qui laissait ce défaut visuel passer.
La capture Séries/retour de colonne du groupe 2 reproduit les mêmes trois
rangées jusque sous le dock. Les captures de la fiche confirment en revanche
les noms et rôles des derniers acteurs entièrement visibles dans la page.

Le journal indique que Bas recentrait la deuxième rangée déjà visible, dont
la jaquette passait vers y=517. Cet offset était conservé après redimensionnement.
Les scrolls liés au focus des jaquettes tvOS utilisent maintenant `anchor: nil` :
SwiftUI ne déplace alors que ce qui est nécessaire pour rendre la cible visible.
Les autres sections, contrôles et plateformes gardent leur ancre précédente.
Le ScrollView tvOS active aussi explicitement son clipping natif avec
`scrollClipDisabled(false)`, en conservant le masque de son cadre extérieur.

L'observation ajoutée à la fixture n'impose aucun état UIKit. Deux probes
identifient le viewport extérieur et le premier UIScrollView ancêtre du contenu.
Leur readout expose des rectangles convertis dans la fenêtre, l'offset réel,
la taille du contenu et `clipsToBounds`. Il n'est actif que sous
`FLUX_UI_SIDEBAR_FIXTURE=1`. Les parcours cinéma/séries ajoutent :

- stabilité de l'offset lors du passage à la deuxième rangée déjà visible ;
- containment de la jaquette mémorisée dans le viewport natif ;
- clipping actif, viewport au-dessus du dock et bord inférieur aligné sur celui
  de la colonne lorsque celle-ci est revenue ;
- OCR de la capture après Gauche et après Droite, avec au moins deux vrais titres
  reconnus et aucun titre rendu sous la grille ; PNG et transcription conservés.

L'analyse syntaxique des cibles tvOS ARM64/Intel, iOS et Mac ainsi que la garde
SwiftSyntax sur 137 fichiers passent. La compilation et la vérification natives
de cette dernière correction restent à confirmer.

Le correctif est publié à `638d375`. Sa passe complète
<https://github.com/M4D135/FluxIPTV/actions/runs/46260855010> confirme les 266 tests,
la garde SwiftSyntax et les projets Xcode ; son archive source est disponible.
Les jobs Apple et le ciblé
<https://github.com/M4D135/FluxIPTV/actions/runs/46260853381> attendent un runner.
En parallèle, `cf99549` a terminé ses 14 mesures de pile avec succès : 304 à
406 Ko, dont 386 Ko pour la fiche film, sous la limite Intel de 768 Ko. Ses builds
iOS, tvOS simulateur et tvOS appareil passent ; son Mac reste en attente.

Références primaires :

- <https://developer.apple.com/documentation/swiftui/scrollviewproxy/scrollto(_:anchor:)>
- <https://developer.apple.com/documentation/swiftui/view/scrollclipdisabled(_:)>

### Réconciliation de la restitution du focus et des observations de texte

`main` a avancé à `f05895c`, parent `c33d192` déjà intégré dans notre historique.
Sa correction de restitution de la télécommande est conservée dans la fusion :
`remoteHoldToken` différencie deux demandes portant sur le même identifiant,
`caseToken` invalide les tâches d'une fiche périmée, et la destination de retour
reste partagée pendant sa fermeture. Les quinze essais et leurs délais restent
inchangés. Le défilement utilise toujours l'ancre minimale pour les jaquettes
tvOS et l'ancre précédente ailleurs.

Pour une source vide, `ScopeKey.hasGrid` invalide le cache de la catégorie et
retire son handler Droite afin de laisser le moteur natif rejoindre les actions.
Notre résolution explicite de Reconnecter dans la demande d'entrée reste en
place pour les autres chemins ; aucune catégorie ne disparaît.

Les observations natives sont complémentaires :

- les probes UIKit de panneaux donnent leurs vrais cadres et s'ajoutent aux
  assertions des cadres accessibles corrigés, sans réduire leurs minima ;
- le probe de contenu conserve le vrai ScrollView, son offset et son clipping,
  avec les contrôles de pixels au retour de la colonne ;
- les fragments de synopsis de `f05895c`, limités à 256 unités UTF-16, permettent
  de reconstituer chaque chaîne passée au `Text`, au-delà de la limite AX de
  512 caractères. Le banc vérifie longueur, index, total, stabilité et accord
  avec le préfixe exposé par le texte de production ;
- l'OCR de la dernière page reste exigé pour prouver que la fin est réellement
  rendue. Les traces intégrales permettent aussi de comparer l'ensemble des
  pages au texte complet de la fixture, afin de repérer une coupure intermédiaire.

Les treize parcours en trois groupes et les quatorze mesures de pile restent
requis. Les archives compactes PNG/texte sont publiées avant les archives
complètes, et le journal conserve les lectures de géométrie et d'OCR. Cette
fusion doit encore être compilée et exécutée avec les SDK Apple.
