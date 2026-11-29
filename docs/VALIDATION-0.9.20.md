# Validation 0.9.20 — build 61

## Dernier passage

Le lot corrigé est publié sur `main` à `f05895c`. Ses 266 tests du cœur,
la garde de déclarations sur 137 fichiers Swift et la vérification des projets
Xcode passent. La validation complète est suivie sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46258221618> et les douze
parcours Apple TV sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46258219293>.
Au relevé du 29 novembre 2026 à 12 h 50, heure de Paris, les jobs Apple sont
encore en file d'attente ; aucun résultat natif de ce commit n'est revendiqué.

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
focus. La télécommande conserve son routage UIKit : aucune navigation n'est
simulée à partir des valeurs analogiques. L'observateur de profils Game
Controller de la première candidate est retiré de la production, car Apple
documente l'exclusivité de ces deux chemins d'entrée.

Les commandes visibles concernées ne désactivent plus les effets de focus
de leurs enfants. Les cibles de navigation transparentes restent sans effet.
L'effet respecte le réglage des mouvements, Réduire les animations et l'état
actif de la scène. Sur Mac, le pointeur pilote une petite inclinaison sans être
déplacé. La pose imposée aux captures est seulement une illustration : elle
ne valide pas un geste physique de Siri Remote.

Le SDK Apple exige tvOS 18 pour `ContentShapeKinds.hoverEffect`, contrairement
à l'effet `HoverEffect.highlight` lui-même. La forme personnalisée est protégée
par `#available(tvOS 18.0, *)` ; tvOS 17 garde la forme par défaut de l'effet.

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
- CI de `870fd54` : les quatre compilations Apple, les captures et parcours
  clavier Mac, Keychain, aperçu local, cycle AVPlayer des bandes-annonces et
  fixture IFrame YouTube passent. Le démarrage AVPlayer est mesuré à 3,07 s.
- Banc de pile tvOS : 13 écrans réussis, maximum 406 Ko pour un seuil de 768 Ko.

La revue des captures Mac a isolé deux finitions : les rôles d'acteurs sur une
seule ligne et une bande de la troisième rangée du catalogue à 58 093 films.
Le correctif réserve deux lignes aux rôles et supprime le défileur Mac dont la
largeur modifiait celle des cartes. Un contrôle des vrais cadres et `visibleRect`
AppKit exige deux rangées et aucune carte partielle de plus d'un point.
Le banc natif de `dc9a446` passe sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46252942584>.
La lecture des captures confirme les rôles entiers et l'absence de troisième
rangée partielle. Le JSON des cadres réels contient 14 cartes visibles, deux
rangées et aucune carte partielle ; toutes les cartes tiennent aussi dans le
cadre propre de la grille, indépendamment du `visibleRect` AppKit de son probe.
L'assertion intersecte désormais explicitement ces deux limites avec celle
de la fenêtre : le probe SwiftUI peut déclarer tout le host visible. Le calcul
renforcé, rejoué avec `Foundation.CGRect` sur les cadres de ce run, confirme
les 14 cartes et deux rangées, même sans la tolérance d'un point. Cette dernière
modification concerne le banc, pas la géométrie de l'application capturée.

Les tests du cœur et l'analyse syntaxique ne remplacent pas la compilation avec
les SDK Apple ni une exécution réelle du moteur de focus.

### Diagnostics télécommande et corrections suivantes

Le passage ciblé de `dc9a446`,
<https://github.com/M4D135/FluxIPTV/actions/runs/46252944151>, a exécuté les dix
parcours : quatre réussissent, dont le favori de section après une relance ;
six échouent aux deux tentatives. Le bandeau, le favori de dossier imbriqué et
la conservation du pointeur passent dès la première tentative.

La vidéo confirme un débordement réel de la seconde rangée en Cinéma/Séries :
le calcul demandait onze colonnes, mais une seconde borne en imposait dix.
Cette borne est retirée ; les dimensions calculées d'environ 162 × 244 points
restent au-dessus du minimum du banc avec dock, 130 × 195. La colonne TV et
la dernière page d'acteurs sont visuellement entières ; leurs vérifications
utilisent maintenant le cadre UIKit du panneau, et attendent la stabilisation
de la page d'acteurs. Les limites de visibilité ne sont pas réduites.

Le retour de fiche peut déclencher trois restitutions sur le même identifiant.
Elles portent désormais une identité de requête ; seule la dernière peut écrire
ou libérer sa destination. Le titre de retour reste partagé entre les observers
pendant le fondu. Une restauration de catalogue annulée libère sa préférence
de focus. Les durées d'attente existantes restent inchangées.

Les valeurs du synopsis retournées par les snapshots mesurent exactement
512 caractères sur chaque page, alors que les pages couvrent les chapitres
1–3, 4–6 et 7–8. La fixture expose donc, en petits fragments UIKit, la chaîne
exactement donnée au `Text` de production. Les tests reconstituent cette chaîne,
vérifient sa longueur UTF-16, son index, le préfixe AX et sa stabilité pendant
la lecture, puis conservent leurs exigences sur la dernière phrase, les cadres
et les commandes. Le découpage des fragments a aussi été vérifié avec accents,
graphèmes composés et emoji ; aucune unité UTF-16 n'est perdue et chaque fragment
reste sous 256 unités. Cette instrumentation n'est pas compilée dans l'application
livrée et ne modifie pas la pagination de production.

Le run complet de `870fd54` se termine avec 37 parcours réussis, 7 mesures
optionnelles ignorées et 9 parcours échoués chacun deux fois (62 exécutions,
18 échecs). Il révèle aussi le retour vers Reconnecter : la commande Droite de
la colonne interceptait le geste même sans titres, puis rendait le focus à la
même ligne. Le handler est maintenant absent dans ce cas, et `ScopeKey.hasGrid`
invalide correctement le cache quand les titres apparaissent ou disparaissent.
Le clic OK conserve son entrée différée. Le contrôle plein écran de la fiche
utilise lui aussi le cadre UIKit, avec les mêmes minima de largeur et de hauteur.

Ces deux parcours rejoignent le ciblé, qui compte désormais douze tests. Les
corrections restent à confirmer par une nouvelle exécution Apple. Les archives
complètes sont conservées, accompagnées de journaux, traces et PNG dans une
archive plus petite pour éviter la limite de téléchargement du connecteur.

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

Les parcours d'interface de cette base se sont terminés sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46243682283> : 52 exécutions,
7 mesures optionnelles ignorées et 6 échecs, soit trois parcours échoués puis
rejoués une fois. Les 39 autres parcours passent, dont les suppressions de
favoris du dock et les parcours du pointeur. Le nom du groupe d'accessibilité
du bandeau est corrigé explicitement. Le test du synopsis doit attendre son
index et son texte après chaque appui pour distinguer une page figée d'une
lecture trop tôt. L'ancien trajet Description → Bande-annonce n'existe plus
dans la fiche actuelle ; celle-ci revient directement sur sa commande manuelle.

Les quatre compilations Apple et les bancs vidéo/pile passent aussi sur les
finitions `faf1651`. Leur nouvelle observation de grille Mac a révélé une
expression de banc trop complexe pour le compilateur ; `d2d419d` la décompose
en champs explicitement typés. Les nouvelles captures et tous les parcours
clavier Mac passent à `dc9a446`. Les résultats du ciblé tvOS sur dix parcours
et du passage complet sont détaillés ci-dessus, avec leurs corrections.
Ces deux bancs utilisent le pool Intel après plus de 25 minutes sans runner
ARM. Ils complètent les runs complets et ne les remplacent pas.

Le lot complet 0.9.20 a été poussé à `2b033df` (269 tests du cœur et builds Mac,
iOS et tvOS simulateur réussis avant son remplacement). `14d88bf` ajoute le
relief natif et les corrections des bancs ; son SDK tvOS a signalé la forme de
survol disponible seulement à partir de tvOS 18. La garde correspondante est
poussée à `870fd54`. Ses 266 tests du cœur, les quatre compilations Apple, les
bancs Keychain, aperçu vidéo local, décompte/lecture de bande-annonce, IFrame
YouTube, captures/parcours clavier Mac et mesures de pile tvOS passent. Les
parcours télécommande tvOS ont échoué sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46246913773>, selon le bilan
détaillé ci-dessus ; une nouvelle validation est nécessaire.
L'ouverture réelle de YouTube et le ressenti du doigt sur une Siri Remote
nécessitent une Apple TV physique ; aucun résultat matériel n'est revendiqué.
