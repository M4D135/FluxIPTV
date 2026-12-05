# Versions regroupées et raccourcis du dock — livraison du 5 décembre 2026

## État de la livraison

Le code est livré dans [versions-dock.patch](versions-dock.patch), à appliquer sur une copie de **`99f433151bc1d3009e04996ac6b07f47445dec97`**. Les seuls fichiers publiés dans GitHub appartiennent à `analyses/`, sur **`analyses-0.9.58`**. Le patch n'est pas intégré à `work/fluxiptv-web` et aucune autre branche n'a été modifiée.

Ce complément suit le « go » pour commencer par le regroupement des versions, puis les deux demandes sur le dock. **Tout le choix de version et sa mémorisation restent locaux. La synchronisation entre appareils est reportée.** Les autres fonctionnalités évoquées dans les captures restent des étapes ultérieures.

Les résultats détaillés, les empreintes des fichiers vérifiés et les limites d'exécution figurent dans [versions-dock-validation.json](versions-dock-validation.json). Le rapport de fluidité et le diagnostic des cinq échecs tvOS restent dans [fluidite.md](fluidite.md) et [tests-tvos.md](tests-tvos.md). Ce patch constitue un lot fonctionnel distinct des correctifs proposés dans ces deux rapports.

## Ce que l'utilisateur obtient

| Situation | Comportement préparé |
|---|---|
| Plusieurs versions reconnues d'une œuvre | Une seule carte dans le catalogue et les résultats de recherche ; chaque flux réel reste disponible dans le choix **Version**. |
| Fiche film ou collection de série | Le bouton **Version** ouvre le choix natif. La fiche emploie les métadonnées de la version choisie et la lecture utilise son véritable identifiant fournisseur. |
| Chaîne regroupée | Le choix apparaît dans les commandes du lecteur et les menus contextuels disponibles. Le zapping et le retour continuent à viser la carte du catalogue. |
| Prochaine visite | Le choix explicite est retrouvé sur cet appareil, pour cette source et cette œuvre. **Version par défaut** efface ce choix local. |
| Filtre de langue sans choix explicite | La version par défaut privilégie une variante de la langue connue du filtre. Un choix explicite reste prioritaire. |
| Flèche au bout d'un éventail dossier | **Voir dans Favoris · Dock** ouvre directement le dossier exact, y compris un sous-dossier. Le geste fonctionne dès l'éventail visible, même lorsque d'autres titres restent hors de l'éventail. |
| Éventail « Autres » | La même flèche rejoint la section ou le dossier correspondant dans Favoris. |
| Survol ou focus d'un favori épinglé, d'un dossier ou d'une pile | Le fond **Favoris** s'affiche sans la jaquette de sélection derrière l'éventail. Le fond ordinaire revient en quittant cette zone. |

Les commandes de remontée dans les dossiers et les chemins de sous-dossiers restent utilisables. Depuis Favoris, Retour retrouve la destination précédente ; ouvrir un film puis revenir retrouve d'abord le même dossier. Un dossier vide ouvert par la flèche reste visible dans la colonne Favoris. **Autres** seul et les éléments récents gardent leur fond ordinaire ; un vrai dossier ouvert depuis Autres prend le fond Favoris.

## Reconnaître une œuvre sans mélanger les contenus

Le rapprochement repose uniquement sur les données du catalogue déjà présentes. Il n'ajoute aucune recherche réseau de métadonnées.

| Contenu | Conditions de regroupement |
|---|---|
| Films et collections de séries | Même source et même type. Identifiant TMDB numérique valide et édition compatible ; à défaut, titre normalisé de manière restrictive et année explicite. |
| Chaînes | Même source, même identifiant EPG exact, même nom nettoyé, même pays et même zone de catégorie. |
| Épisodes individuels | Identifiants conservés séparément ; aucune correspondance inventée entre épisodes de collections différentes. |
| Métadonnées contradictoires | Des années ou réalisateurs contradictoires empêchent la fusion, y compris lors du rapprochement entre deux actualisations. |
| Informations insuffisantes | Les entrées restent distinctes. |

La normalisation conserve les articles, numéros de suites, mentions d'édition et textes de crochets non techniques. Elle conserve aussi les signes « + » et les distinctions de chaînes régionales ou décalées. La normalisation plus permissive des bandes-annonces n'est pas utilisée comme identité d'œuvre.

Les libellés SD, HD, FHD, UHD/4K et de langue proviennent des noms fournis. **Ils ne certifient ni le codec réellement reçu ni une compatibilité HDR/Dolby du lecteur.** Une catégorie TV française renseigne le pays ; elle n'est pas prise pour une preuve de piste audio française.

Une carte conserve un véritable identifiant du fournisseur. Changer de version ne reconstruit pas l'index, ne trie pas de nouveau les cartes et ne déplace pas leur sélection. Les filtres et la recherche examinent les variantes réelles avant de produire les œuvres correspondantes, une fois chacune. Une variante masquée reste un alias utilisable dans une tranche où son œuvre est effectivement présente.

## Continuité de lecture, des favoris et des mises à jour

### Choix et cache

`CatalogVersionPreferences` conserve le choix avec une clé d'œuvre stable et le UUID de la source. Il valide l'appartenance de la variante avant de l'enregistrer. Un choix indisponible revient au défaut disponible ; une disparition temporaire ne supprime pas le choix si cette variante revient. La suppression de la source retire ses choix. Les données malformées ou d'une version de format future ne sont pas appliquées.

L'index distingue `rawItems`, qui contient tous les flux actuels, de `items`, qui contient les représentants. Les sauvegardes du catalogue et les reprises de sections lors d'un chargement partiel utilisent les éléments bruts. Le cache ne perd donc pas les variantes masquées par le regroupement.

### Historique et favoris

Le lecteur garde le véritable élément à lire et une clé de progression distincte pour l'œuvre. La reprise initiale, le dialogue Reprendre, la relecture depuis le début, les réessais et l'arrêt utilisent la même clé. Pour les épisodes, cette clé reste l'identifiant propre de l'épisode.

Les anciennes progressions de variantes sont réunies sous leur représentant lorsque la correspondance est connue. La position et la durée de l'entrée la plus récente l'emportent ; sa date est conservée, ainsi que le fait que l'œuvre a déjà été vue en entier. Les autres sources et les épisodes inconnus de ce rapprochement restent intacts.

Une ancienne version marquée favorite reste reconnue depuis la carte regroupée. La décocher retire ses appartenances équivalentes dans la liste choisie. Les raccourcis ordinaires de film, chaîne ou série et les récents suivent le représentant. Les listes et raccourcis résolus sont persistés pendant que les anciens identifiants sont encore connus, afin qu'une **deuxième actualisation** ne perde pas leur lien.

### Retrait du représentant pendant l'utilisation

L'index peut recevoir les éléments du catalogue précédent. Il crée alors, seulement lorsque les preuves concordent, des correspondances temporaires entre un identifiant retiré et le représentant actuel. Ces correspondances ne conservent ni ancien catalogue complet ni ancienne URL, et ne réintroduisent pas les variantes retirées dans le choix de lecture.

La fiche, les mémoires de sélection et les destinations de Retour sont réajustées avant de résoudre le nouveau flux. La session du lecteur conserve aussi son représentant courant, ce qui permet de revenir à la bonne carte même après deux actualisations. Le flux déjà en lecture n'est pas changé spontanément par cette opération.

Pour une série, changer de version annule la fiche et les requêtes devenues obsolètes, vide les anciens épisodes puis charge ceux de la nouvelle collection. Les réponses tardives vérifient encore la collection réelle choisie. Un raccourci de saison ou d'épisode conserve sa collection réelle : **si cette version a disparu, il affiche un message et s'arrête**, sans substituer un épisode d'une autre collection.

## Vérification réellement effectuée

### Cœur Swift

**116 tests XCTest ciblés passent, zéro échec**, avec Swift 6.4.3 sur Linux x86_64. Le paquet isolé contient toutes les 64 sources du cœur et 14 fichiers de tests. Les 78 empreintes du contenu effectivement compilé ont été rapprochées des fichiers livrés.

| Couverture | Tests réussis |
|---|---:|
| Tests existants de catalogue, recherche, navigation, dock, langues, favoris et historique | 83 |
| Regroupement, filtres, ordre et alias entre actualisations | 22 |
| Préférences locales | 4 |
| Réconciliation de l'historique | 3 |
| Favoris, raccourcis et migrations | 4 |
| **Total** | **116** |

La référence avait d'abord passé 77 tests ciblés. Six autres tests existants de favoris ont ensuite été inclus dans la sélection commune. La tentative du paquet complet sous Linux rencontre un problème préexistant d'import `FoundationNetworking` dans `ListLoadingTests.swift` ; ce fichier n'a pas été modifié. **116 n'est donc pas le résultat de toute la suite du dépôt.**

Le script livré `scripts/test-catalog-versions.sh` recrée cette sélection dans un répertoire temporaire, sans modifier les sources ni les tests d'origine :

```bash
SWIFT_BIN=/chemin/vers/swift bash scripts/test-catalog-versions.sh
```

Le paramètre `SWIFT_BIN` peut être omis si Swift est déjà dans le `PATH`. `KEEP_CATALOG_TESTS=1` conserve la copie compilée pour inspection. Le script annonce explicitement sa portée.

### Application et interfaces Apple

L'analyse syntaxique Swift frontend des cinq fichiers d'application modifiés réussit pour **tvOS 17, macOS 14 et iOS 17**, avec `FLUX_CATALOG_UI_TESTING`. Les deux fichiers natifs de tests ont aussi été analysés syntaxiquement sur leur plateforme. Les types des nouvelles API et les chemins de lecture/sauvegarde ont fait l'objet d'une revue manuelle.

**Aucun SDK Apple, Xcode, simulateur tvOS ou Apple TV n'était disponible pour compiler ou exécuter l'application.** L'analyse syntaxique ne remplace pas un contrôle de types avec SwiftUI/UIKit/AppKit. Les 116 tests du cœur ne prouvent pas le focus natif, le rendu des éventails ni le seek d'un flux réel.

Les scénarios natifs ajoutés sont prêts :

- `testNestedDockFolderArrowOpensItsFavoriteShelfAndReturns` remplace le parcours vers l'ancien écran d'organisation par le parcours demandé vers le vrai sous-dossier, puis vérifie la fiche et les retours successifs.
- `testPinnedDockFavoritesKeepTheirBackdropThroughTheFan` contrôle le fond Favoris sans jaquette, sa conservation dans l'éventail et la restauration du fond ordinaire.
- Le scénario d'accueil existant est prolongé pour le survol des éléments épinglés. L'assertion existante **Autres → Accueil** est conservée.
- `CatalogVersionLibrarySmoke`, appelé par le runner Mac existant, vérifie la sélection persistée, la stabilité des tranches, les filtres de langue, les favoris, la reprise et deux actualisations successives avec retrait du représentant.

Les cinq échecs tvOS signalés dans la consigne initiale ne sont pas déclarés corrigés ou verts par ce lot. Leur diagnostic demeure dans `tests-tvos.md`.

## Coût mesuré du nouveau regroupement

Les mesures portent sur deux catalogues synthétiques de **60 000 lignes**, avec SwiftPM Release, sous Linux x86_64. Trois processus neufs alternent référence et candidat pour chaque jeu. La création des données est exclue du temps de construction ; chaque échantillon de recherche enchaîne 20 requêtes avec filtre français. Les observations et empreintes complètes sont dans [versions-dock-mesures.json](versions-dock-mesures.json).

| Jeu synthétique | Mesure, médiane de 3 | Référence `99f4331` de la passe finale | Patch final |
|---|---|---:|---:|
| 30 000 œuvres × 2 variantes | Construction de l'index | 161,5 ms | 1 718,9 ms |
| 30 000 œuvres × 2 variantes | 20 recherches avec filtre | 11,37 ms | 14,00 ms |
| 30 000 œuvres × 2 variantes | Pic RSS du processus | 68,3 Mio | 115,6 Mio |
| 60 000 entrées non regroupables | Construction de l'index | 150,8 ms | 260,3 ms |
| 60 000 entrées non regroupables | 20 recherches avec filtre | 10,48 ms | 10,70 ms |
| 60 000 entrées non regroupables | Pic RSS du processus | 68,2 Mio | 69,3 Mio |

La première passe du candidat exposait deux surcoûts évitables : environ 258 à 289 ms pour ces 20 recherches, et 1 619 ms de construction même sans aucune entrée regroupable. Ils ont motivé une correction limitée : exclusion précoce des identités inexploitables, suppression des structures de singleton inutiles, absence de projection/facettes supplémentaires quand aucun groupe ne l'exige, et projection des résultats par positions entières précomptées. Le tri de secours conserve l'ordre des représentants lorsque les variantes arrivent dans un ordre différent. Les règles d'identité et les assertions fonctionnelles ont été conservées.

**Le regroupement effectif conserve un coût initial matériel : environ 1,72 seconde, contre 0,16 seconde pour la référence, et 47,3 Mio de pic RSS supplémentaire sur le jeu apparié.** Il ne faut pas présenter ce lot comme une accélération générale. La construction de l'index de production demeure dans les tâches détachées existantes ; le choix explicite d'une version ne relance pas cette construction. Il reste nécessaire de vérifier le temps de chargement, le pic mémoire et les interactions sur Apple TV HD.

Le nombre de cartes passe de 60 000 à 30 000 dans le jeu apparié et reste à 60 000 dans le jeu non regroupable. Les sommes de contrôle des nombres de résultats et de catégories sont identiques entre référence et candidats pour ces charges ; elles complètent les tests fonctionnels sans les remplacer.

Le pic RSS est celui du **processus entier**, avec le runtime, l'entrée et les temporaires. Il ne représente ni des allocations exactes ni uniquement la mémoire retenue par l'index. Ces jeux ne mesurent pas les actualisations avec ancien catalogue, les chaînes, le réseau, le décodage vidéo, les images ou le défilement. Les premières et dernières passes ont leurs propres références dans le JSON ; leurs médianes ne sont pas mélangées. Aucun de ces chiffres n'est extrapolé à l'A8.

Le [script autonome de reproduction](benchmark-versions-dock.py) incorpore la même charge Swift et prépare des copies séparées :

```bash
python3 benchmark-versions-dock.py \
  --reference /chemin/vers/copie-99f4331 \
  --candidate /chemin/vers/copie-avec-patch \
  --swift /chemin/vers/swift \
  --output /chemin/vers/nouveau-dossier-de-mesures \
  --repetitions 3
```

Ce script consolidé a été contrôlé syntaxiquement et son aide exécutée. Les chiffres archivés proviennent des deux campagnes initiales avec leurs runners séparés et la même source Swift ; aucune troisième campagne n'est revendiquée.

## Intégration et réception native

Le patch contient **20 fichiers concernés** : cœur et préférences, raccordement bibliothèque/lecteur, fiches et dock, tests et script de vérification, ainsi que les deux projets Xcode. Les deux nouvelles sources sont référencées dans les cibles macOS/iOS/tvOS ; les numéros de version et de build sont conservés.

`git apply --check` a réussi sur les fichiers exacts de la référence. Une application réelle du patch dans une copie isolée a ensuite produit les mêmes SHA-256 que les 20 fichiers préparés. Le snapshot de référence est resté propre.

Dans une copie de test du commit indiqué :

```bash
git apply --check /chemin/vers/versions-dock.patch
git apply /chemin/vers/versions-dock.patch
bash scripts/test-catalog-versions.sh
```

Sur Mac avec Xcode, le runner existant inclut déjà le nouveau smoke de bibliothèque :

```bash
bash scripts/test-catalog-ui.sh
```

Les deux parcours tvOS ciblés peuvent être sélectionnés avec le mécanisme existant :

```bash
FLUX_TVOS_FLOWS='testNestedDockFolderArrowOpensItsFavoriteShelfAndReturns testPinnedDockFavoritesKeepTheirBackdropThroughTheFan' \
  bash scripts/test-tvos-catalog-ui.sh
```

La réception restante doit couvrir la compilation des trois cibles, le choix film → reprise → Retour, les changements rapides de collection A→B→A avec réponse tardive, la disparition d'une version pendant une fiche ou une lecture, les deux directions de zapping, la petite largeur sur iPhone, les dossiers imbriqués et le fond de leur éventail. Sur Apple TV HD, il faut mesurer séparément l'importation de l'index et les interactions une fois chargé, avec le protocole de `fluidite.md`.

Les contrôles visuels attendus restent le focus exact, le cadre de sélection, l'absence de chevauchement, la lisibilité de l'éventail et les retours écran par écran. Aucune assertion native n'a été assouplie pour obtenir un résultat local.
