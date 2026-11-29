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

Le lien YouTube est documenté par l'intégration Apple TV de Home Assistant ; ce
n'est pas une garantie Google pour toute version de l'application YouTube tvOS.

## Vérifications effectuées

- Swift 6.2 sur Linux : **269 tests du cœur, zéro échec**, dont la sélection de
  bande-annonce native, la conservation des signatures, le lien tvOS, les crédits
  structurés, le calcul des grilles TV denses et la position tactile (axes,
  bornes, repos, plusieurs télécommandes et déconnexion).
- Analyse syntaxique des vues modifiées pour tvOS, iOS et macOS, incluant les
  branches des fixtures ; garde SwiftSyntax sans erreur.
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
passe. Son banc IFrame YouTube a échoué et son diagnostic est en cours ; les
parcours d'interface continuent sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46243682283>.

La validation native du lot complet 0.9.20 sera consignée ici après son push.
L'ouverture réelle de YouTube et le ressenti du doigt sur une Siri Remote
nécessitent une Apple TV physique ; aucun résultat matériel n'est revendiqué.
