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
Elle doit encore être confirmée par les compilations Apple.

La revue de reprise ajoute au banc de pile optimisé le scénario `movie`, qui
était absent des 13 écrans historiques. La fiche film est ouverte avec ses
12 entrées de distribution, un portrait local, ses crédits et un synopsis long.
Le contrôle couvre désormais 14 écrans sans modifier les seuils de 512 Ko par
défaut et 768 Ko sur Intel. Il mesure le rendu initial de cette fiche ; ses
interactions restent vérifiées par les parcours de télécommande séparés.

L'ouverture réelle de YouTube et le ressenti du doigt sur une Siri Remote
nécessitent une Apple TV physique ; aucun résultat matériel n'est revendiqué.
