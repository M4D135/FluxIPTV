# Les cinq échecs de navigation tvOS — diagnostic et propositions

## Référence, portée et degré de preuve

Code étudié : **`99f433151bc1d3009e04996ac6b07f47445dec97`**, version désignée par la consigne sur `work/fluxiptv-web`. Tous les renvois `fichier:ligne` ci-dessous désignent ce commit, même lorsque le rapport est lu plus tard. [Ouvrir cette référence](https://github.com/M4D135/FluxIPTV/tree/99f433151bc1d3009e04996ac6b07f47445dec97).

**Aucun des cinq tests n'a été exécuté ici.** Leurs échecs sur simulateur Apple TV 4K, tvOS 27.2, 1080p, sont les observations fournies dans `CONSIGNE.md`, pas des résultats obtenus pendant cette analyse. L'environnement de lecture est Linux ; le lanceur du dépôt exige macOS, Xcode et un runtime tvOS installé ([scripts/test-tvos-catalog-ui.sh:10-22](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-catalog-ui.sh#L10-L22)). Les diffs ci-dessous sont des **propositions de travail**, non appliquées à l'application, non compilées et non validées sur simulateur ou appareil. Les quatre blocs, séparément puis ensemble, ont passé `git apply --check` sur le snapshot intact ; ce contrôle des contextes ne certifie ni la compilation ni le comportement.

Trois niveaux sont séparés : **fait du code** (lecture vérifiable), **déduction arithmétique** (modèle explicitement donné), **cause probable** (enchaînement UIKit à confirmer dans une trace). Un échec de focus ne prouve pas à lui seul un défaut de données ou de pagination ; les tests vérifient séparément existence, focus natif et focus logique ([Tests/Native/TVRemoteNavigationTests.swift:5045-5073](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L5045-L5073)).

| Test | Diagnostic principal | Certitude et proposition |
|---|---|---|
| `testFilmPreservesTheCatalogueUnderItsFicheAndAfterPlayback` | Deux définitions de la place disponible : `containerSize` pour le repos SwiftUI, `bounds` pour `reveal` et `anchor`. | Divergence confirmée ; écart de 25 points compatible exactement avec le résultat fourni. **A**. ([FluxIPTVMac/ContinuousCatalogGrid.swift:112-123](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L112-L123), [FluxIPTVMac/ContinuousCatalogGrid.swift:141-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L141-L165).) |
| `testEveryRowOfSleevesStandsWholeWhereverTheRemoteStops` | Le déplacement natif n'a pas de vérification de repos après son animation ; la politique de repos SwiftUI seule ne démontre pas le repos final du `UIScrollView`. | Cause probable, à départager d'un pas de rangée mal mesuré. **B**, après **A**. ([FluxIPTVMac/ContentView.swift:1378-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1378-L1397); [FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924).) |
| `testHeldDirectionRevealsHiddenDockWithoutLosingSearch` | Un passage transitoire par le champ de recherche peut remplacer une restitution explicite de focus par une nouvelle navigation Haut. | Course probable ; garde absente confirmée. **D**. ([FluxIPTVMac/ContentView.swift:1195-1218](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1195-L1218), [FluxIPTVMac/ContentView.swift:1958-1965](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1958-L1965).) |
| `testHorizontalCataloguesCrossFormerPagesInBothDirections` | Dans un appel de `scrollCatalog`, le succès déclaré du décalage UIKit peut court-circuiter la demande par identifiant d'une carte absente. | Le chemin est confirmé ; son rôle dans l'échec reste à tracer. **C**, après **A**, ne couvre que ce chemin effectivement appelé. ([FluxIPTVMac/ContentView.swift:780-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L803); [FluxIPTVMac/ContinuousCatalogGrid.swift:154-166](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L154-L166).) |
| `testVerticalFilmCatalogueCrossesFormerPagesInBothDirections` | Même frontière entre focus natif et bande paresseuse ; le numéro 100 n'est pas une nouvelle page. | **C** est le même candidat limité si `scrollCatalog` est appelé ; les restitutions répétées et le repos du test 2 restent à distinguer. ([Tests/Native/TVRemoteNavigationTests.swift:3455-3475](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3455-L3475); [FluxIPTVMac/ContentView.swift:780-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L803), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:7863-7893](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7863-L7893).) |

## Ce qui a déjà été corrigé et doit être conservé

Les trois commits demandés ont été relus avant les propositions. La séparation du focus « silencieux » et du rendu général, introduite dans `6c27b8b`, existe toujours : les déplacements ordinaires changent `browse`, avertissent ses lecteurs, et ne déclenchent pas une reconstruction complète volontaire de l'écran ([FluxIPTVMac/ContentView.swift:1363-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1363-L1397)). Le délai de fermeture et la restitution pendant le fondu existent également ; refaire une nouvelle animation de fiche n'est pas le remède proposé ici ([FluxIPTVMac/ContentView.swift:2359-2448](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L2359-L2448)).

Le registre de cellules a déjà été transformé en **compteur par titre**, et non plus en ensemble, par `21ce2f6`. Son commentaire explique le chevauchement apparition/disparition des cellules pendant le passage de cinq à sept colonnes. Il faut garder cette correction, sans réintroduire un `Set` ou publier ce registre à tout SwiftUI ([FluxIPTVMac/ContentView.swift:41-60](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L41-L60), [FluxIPTVMac/ContentView.swift:416-417](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L416-L417)). Le maintien du catalogue sous la fiche existe aussi ; l'échec 1 n'autorise donc pas à le remplacer systématiquement par une reconstruction ([FluxIPTVMac/ContentView.swift:6266-6285](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L6266-L6285)).

`b283721` a ajouté les bandes paresseuses avec demi-espacement, `FluxStripRest`, `FluxStripList` et le calcul `CatalogRowRest`. Ces mécanismes sont présents dans la référence étudiée : la proposition porte sur leurs coordonnées et leurs frontières avec UIKit, pas sur l'ajout d'une paresse qui serait absente ([FluxIPTVMac/ContinuousCatalogGrid.swift:53-75](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L53-L75), [FluxIPTVMac/ContinuousCatalogGrid.swift:104-167](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L104-L167); [Sources/FluxIPTVCore/DeskPanels.swift:176-223](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeskPanels.swift#L176-L223)). Voir aussi [l'analyse de fluidité](fluidite.md) pour le coût des reconstructions et des restitutions de focus.

## 1. Le catalogue revient à 616 au lieu de 641 ±2

### Ce que vérifie le test

Le scénario ouvre le dernier film d'un catalogue de 24 titres avec le dock dans le coin. Il mémorise le décalage et les cadres, puis les compare sous la fiche, après la lecture et au retour au catalogue. Il exige ensuite la même position verticale de la carte. C'est un contrat actuel et utile : **le catalogue sous la fiche doit conserver sa place** ([Tests/Native/TVRemoteNavigationTests.swift:2231-2275](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2231-L2275), [Tests/Native/TVRemoteNavigationTests.swift:2537-2599](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2537-L2599)).

### Cause la plus probable : des coordonnées incohérentes, à l'endroit indiqué

Le `reveal()` concerné est **`FluxStripList.reveal` dans `ContinuousCatalogGrid.swift`**, pas un `reveal` de `TVPointer.swift`. `FluxStripRest` appelle le calcul de repos avec `context.containerSize`, tandis que `FluxStripList.frame` prend `UIScrollView.bounds`. `reveal` ajoute pourtant déjà l'inset de début au décalage, puis borne ce décalage normalisé avec `length - frame`, sans retirer les insets de ce `frame` ([FluxIPTVMac/ContinuousCatalogGrid.swift:112-123](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L112-L123), [FluxIPTVMac/ContinuousCatalogGrid.swift:141-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L141-L165)).

La documentation Apple définit [`ScrollTargetBehaviorContext.containerSize`](https://developer.apple.com/documentation/swiftui/scrolltargetbehaviorcontext/containersize) comme les dimensions du scroll diminuées de ses insets. [`adjustedContentInset`](https://developer.apple.com/documentation/uikit/uiscrollview/adjustedcontentinset) décrit les insets effectivement ajustés. Ces définitions éclairent la divergence du code, mais **la somme effective des insets dans l'exécution signalée n'a pas été mesurée ici** ([FluxIPTVMac/ContinuousCatalogGrid.swift:143](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L143), [FluxIPTVMac/ContinuousCatalogGrid.swift:157-161](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L157-L161)).

Avec les nombres fournis, et à longueur de contenu identique : `683 - 658 = 25`, et `641 - 616 = 25`. Si le plafonnement est actif, les deux résultats impliquent la même longueur `1299` : `1299 - 683 = 616`, `1299 - 658 = 641`. Cette coïncidence est une explication arithmétique forte du saut. Ce n'est pas une capture de `contentSize` ; `1299` est **déduit des valeurs communiquées**, et les sondes existantes permettraient de le vérifier ([Tests/Native/TVCatalogUISmoke.swift:2072-2110](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L2072-L2110)).

La divergence touche aussi `anchor`, qui aligne une bande à partir du même `frame`, et pas uniquement la dernière ligne de `reveal`. Ne remplacer que le littéral du plafond par une correction fixe de 25 points laisserait l'autre chemin incohérent et casserait les autres dimensions ([FluxIPTVMac/ContinuousCatalogGrid.swift:146-161](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L146-L161); [Sources/FluxIPTVCore/DeskPanels.swift:205-214](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeskPanels.swift#L205-L214)).

### Proposition A — utiliser la place utile sur les deux axes

Ce diff conserve les insets, le débordement caché qui prémonte les rangées, les tailles des pochettes et le cadre de sélection. Il corrige la mesure utilisée par `anchor` et `reveal` ; il ne retire pas les marges du dessin ([FluxIPTVMac/ContentView.swift:3682-3725](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L3682-L3725); [FluxIPTVMac/ContinuousCatalogGrid.swift:141-161](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L141-L161)). **Avant de le retenir**, vérifier que la hauteur corrigée égale bien le `context.containerSize.height` observé et faire la même comparaison en horizontal.

```diff
diff --git a/FluxIPTVMac/ContinuousCatalogGrid.swift b/FluxIPTVMac/ContinuousCatalogGrid.swift
--- a/FluxIPTVMac/ContinuousCatalogGrid.swift
+++ b/FluxIPTVMac/ContinuousCatalogGrid.swift
@@ -140,7 +140,10 @@
     }
     private var frame: CGFloat {
         guard let view = known else { return 0 }
-        return axis == .vertical ? view.bounds.height : view.bounds.width
+        let inset = view.adjustedContentInset
+        return max(0, axis == .vertical
+            ? view.bounds.height - inset.top - inset.bottom
+            : view.bounds.width - inset.left - inset.right)
     }
 
     /// Where of the frame `strip` stands when the list opens on it.
```

### Vérification attendue

Conserver toutes les assertions de cadres et le ±2. Ajouter, dans une copie de qualification, `bounds`, `adjustedContentInset`, `containerSize`, `contentSize`, `pitch`, `bleed`, décalage brut/normalisé et plafond demandé au journal existant ; aucune URL fournisseur ni donnée de compte n'est nécessaire. Lire les valeurs avant la fiche et à chacun des trois contrôles. Le succès est **l'absence de déplacement du catalogue**, pas simplement le retour du focus sur le bon identifiant ([Tests/Native/TVRemoteNavigationTests.swift:2549-2577](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2549-L2577), [Tests/Native/TVRemoteNavigationTests.swift:2593-2599](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2593-L2599); [Tests/Native/TVCatalogUISmoke.swift:2104-2110](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L2104-L2110)).

## 2. Après deux Bas, seulement 285 points d'une pochette de 305 sont visibles

### Le test reste pertinent

Le test prend un cadre natif, enlève les six points de marge prévus et compare toutes les rangées qui le coupent. Il demande leur hauteur entière avec une tolérance de deux points, vérifie aussi qu'aucune bande inutile ne subsiste en haut ou en bas, puis marche sept rangées dans les deux sens et traverse une colonne. Il joue avec puis sans dock ([Tests/Native/TVRemoteNavigationTests.swift:3491-3548](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3491-L3548)). Il ne faut ni augmenter le ±2 jusqu'à couvrir 20 points, ni ignorer les rangées partielles, ni réduire la promenade aux premières rangées.

### Ce qui est certain et ce qui reste à trancher

Une liste de 58 093 films ne bute pas normalement sur sa fin après deux Bas. Le défaut de plafond du test 1 **ne suffit donc pas** à expliquer cette coupure au milieu ; les films de ce scénario sont réellement créés jusqu'à 58 093 ([Tests/Native/TVCatalogUISmoke.swift:1039-1067](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L1039-L1067)). Les deux écarts, 20 points de coupure et 25 points de restitution, ne sont pas assimilés.

Le code confie le mouvement ordinaire à UIKit quand le voisin est déclaré monté. Une fois le focus reçu, `moveQuietly` ne corrige plus le décalage : son commentaire suppose que le système l'a amené par bandes entières. Le seul calcul explicite de repos natif est alors `ScrollTargetBehavior`, sans contrôle après l'animation de focus ([FluxIPTVMac/ContentView.swift:1378-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1378-L1397), [FluxIPTVMac/ContentView.swift:7880-7888](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7880-L7888); [FluxIPTVMac/ContinuousCatalogGrid.swift:108-125](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L108-L125)). La [documentation Apple sur `ScrollTargetBehavior`](https://developer.apple.com/documentation/swiftui/scrolltargetbehavior) ne constitue pas une garantie que toute demande de focus UIKit passera par ce calcul. Le contrôleur reçoit déjà `didUpdateFocus` et son coordinateur, mais ne s'en sert pas pour vérifier le repos du catalogue ([FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924)).

**Hypothèse principale :** un déplacement de focus ou un second ajustement UIKit laisse finalement le scroll entre deux bandes, après ou hors du calcul de repos. **Hypothèse alternative à contrôler :** le `pitch` calculé et la distance réelle entre deux cartes divergent après une variation de taille. Le pas est calculé à partir de la largeur dans `mediaCatalogGrid`, les demi-espacements sont placés par la pile, et les bords visibles sont appliqués par plusieurs modificateurs ([FluxIPTVMac/ContentView.swift:3691-3725](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L3691-L3725); [FluxIPTVMac/ContinuousCatalogGrid.swift:55-72](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L55-L72)). Une différence de ces coordonnées ne se résout pas en remplaçant le `LazyVStack` par un `VStack`.

### Proposition B — vérifier le repos une fois l'animation native terminée

**Prototype à qualifier**, après A : utiliser le coordinateur de focus déjà disponible pour vérifier le repos une fois par animation directionnelle, avec un numéro de génération qui abandonne les anciennes transitions. La correction lit la vraie sélection, reste locale à `FluxStripList` et n'écrit pas `selectionEpoch`. Elle ne relance ni tri ni reconstruction de toutes les cartes ; `reveal` conserve son seuil de 0,5 point et ne fait rien si le décalage convient déjà ([FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924); [FluxIPTVMac/ContentView.swift:1006-1012](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1006-L1012), [FluxIPTVMac/ContentView.swift:1378-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1378-L1397); [FluxIPTVMac/ContinuousCatalogGrid.swift:160-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L160-L165)).

Apple documente la possibilité de fournir uniquement un bloc de fin à [`addCoordinatedAnimations(_:completion:)`](https://developer.apple.com/documentation/uikit/uifocusanimationcoordinator/addcoordinatedanimations%28_%3Acompletion%3A%29) ; cela justifie l'API retenue, sans garantir l'ordre de toutes les autres mises en page. Ce prototype évite de remettre un `scrollTo` à chaque déplacement silencieux, une voie déjà retirée lors des optimisations. Il ajoute un **contrôle de fin**, pas un pilotage permanent de l'animation. Si la trace montre que le `pitch` est faux, corriger d'abord cette divergence au lieu de compenser une mauvaise géométrie à chaque arrêt. L'absence de seconde secousse visible, le comportement sous appuis rapides et le périmètre du callback global restent à qualifier sur tvOS ([FluxIPTVMac/ContentView.swift:1372-1397](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1372-L1397); [FluxIPTVMac/TVPointer.swift:35-58](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L35-L58), [FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924)).

```diff
diff --git a/FluxIPTVMac/ContinuousCatalogGrid.swift b/FluxIPTVMac/ContinuousCatalogGrid.swift
--- a/FluxIPTVMac/ContinuousCatalogGrid.swift
+++ b/FluxIPTVMac/ContinuousCatalogGrid.swift
@@ -151,7 +151,7 @@
 
     /// Moves the list no further than it takes to see `strip`, whole strips
     /// in its frame. False where the list is not on the screen yet.
-    func reveal(_ strip: Int, shown: Int) -> Bool {
+    func reveal(_ strip: Int, shown: Int, animated: Bool = true) -> Bool {
         guard let view = known else { return false }
         let vertical = axis == .vertical
         let inset = vertical ? view.adjustedContentInset.top : view.adjustedContentInset.left
@@ -162,7 +162,7 @@
         guard abs(wanted - offset) > 0.5 else { return true }
         var target = view.contentOffset
         if vertical { target.y = wanted - inset } else { target.x = wanted - inset }
-        view.setContentOffset(target, animated: !UIAccessibility.isReduceMotionEnabled)
+        view.setContentOffset(target, animated: animated && !UIAccessibility.isReduceMotionEnabled)
         return true
     }
 }
diff --git a/FluxIPTVMac/TVPointer.swift b/FluxIPTVMac/TVPointer.swift
--- a/FluxIPTVMac/TVPointer.swift
+++ b/FluxIPTVMac/TVPointer.swift
@@ -81,6 +81,8 @@
     /// from (`FluxScreen.crossEdge`).
     var lastFocusFrame: CGRect?
     var lastFocusHeading: UIFocusHeading = []
+    /// A directional focus animation has finished on the current screen.
+    var catalogueFocusSettled: (() -> Void)?
 
     /// Whether a move command moves the selection of a screen that moves
     /// its own: with the pointer, a swipe moves the pointer only, and the
@@ -620,6 +622,7 @@
     /// The control the pointer asked the focus for: its arrival is no move
     /// of anyone else.
     private weak var requested: (any UIFocusItem)?
+    private var focusSettleGeneration: UInt = 0
     /// The control the pointer asked the focus for, and when.
     private var asking: (id: String, at: CFTimeInterval)?
     /// A press of the arrows still goes from one control to the next: while
@@ -892,6 +895,16 @@
     override func didUpdateFocus(in context: UIFocusUpdateContext, with coordinator: UIFocusAnimationCoordinator) {
         super.didUpdateFocus(in: context, with: coordinator)
         FluxPointerState.shared.lastFocusHeading = context.focusHeading
+        focusSettleGeneration &+= 1
+        let generation = focusSettleGeneration
+        if !context.focusHeading.isEmpty {
+            coordinator.addCoordinatedAnimations(nil) { [weak self] in
+                guard let self, self.focusSettleGeneration == generation,
+                      FluxPointerState.shared.controller === self,
+                      FluxPointerState.shared.movesSelection else { return }
+                FluxPointerState.shared.catalogueFocusSettled?()
+            }
+        }
         // Where the remote is, in either mode, for the edges of the screen.
         if let next = context.nextFocusedItem, let frame = frame(of: next), frame.width > 12, frame.height > 12 {
             FluxPointerState.shared.lastFocusFrame = frame
diff --git a/FluxIPTVMac/ContentView.swift b/FluxIPTVMac/ContentView.swift
--- a/FluxIPTVMac/ContentView.swift
+++ b/FluxIPTVMac/ContentView.swift
@@ -1009,6 +1009,9 @@
         let _ = selectionEpoch
         // The actions of this screen read its state when they run.
         let _ = (focusRelay.moved = { id in nativeFocusMoved(to: id) })
+        #if os(tvOS)
+        let _ = (FluxPointerState.shared.catalogueFocusSettled = { settleCatalogueStrips() })
+        #endif
         activeCatalogue
             // Read here once for every tile and every panel of the screens.
             .environment(\.fluxRichGlass, richGlass)
@@ -1396,6 +1399,17 @@
         FluxPointerState.shared.benchFocus = id
         #endif
     }
+    /// A native focus animation may leave its list between two strips.
+    /// Correct only the settled offset, without rebuilding the screen.
+    private func settleCatalogueStrips() {
+        guard page == .catalogue, heldItem == nil, !deskCovered, !modalOpen,
+              remoteHold == nil, !searchFocus, !liveGroupSearchFocus,
+              !voiceOverEnabled, let id = FluxFocusLedger.shared.real,
+              id == focusID, let index = visibleSlice.index(of: id) else { return }
+        let shown = max(1, catalogScrollAxis == .vertical ? catalogHorizontalRows : columns)
+        _ = scrolls.strips.reveal(index / catalogStripSpan, shown: shown, animated: false)
+    }
+
     /// Gives the remote to the row of the column that stands for what is
     /// shown. That row may be far down a list that builds its rows as they
     /// come on screen: the column is brought to it, and it is asked again
```

### Comment départager les hypothèses

Pour chacun des deux premiers Bas, relever les valeurs à trois moments : entrée/sortie de `updateTarget`, fin de l'animation de focus, capture de contrôle. Comparer le pas mesuré entre deux cartes au `pitch`; comparer le décalage final au multiple de ce pas, dans le même repère corrigé par A. Une cible correcte puis un décalage différent désigne un ajustement ultérieur ; un pas divergent désigne la géométrie. Le test utilise déjà une pause de repos de 0,9 s et imprime les cadres : prolonger seulement cette pause ne corrige pas un repos définitivement faux ([Tests/Native/TVRemoteNavigationTests.swift:3506-3529](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3506-L3529); [FluxIPTVMac/ContinuousCatalogGrid.swift:112-123](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L112-L123)).

## 3. Le retour du dock caché ne redonne pas le résultat de recherche

### Corriger d'abord la description du parcours

Le code du test fait **Bas tenu pendant 0,8 s pour révéler le dock, puis Haut bref pour revenir**. Il ne fait pas un Haut tenu au retour. Il répète cette visite deux fois, conserve la requête `dunes`, le filtre Films et un seul résultat, et interdit l'apparition de l'accueil ou de la carte du film 1 ([Tests/Native/TVRemoteNavigationTests.swift:3704-3739](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3704-L3739)). L'attente n'est pas dépassée : `focusMappedDock` mémorise justement l'origine sans ouvrir l'accueil, et `returnFromHeldDock` possède le chemin de retour ([FluxIPTVMac/ContentView.swift:1933-1973](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1933-L1973)).

### Course probable : le champ de recherche arbitre un retour qu'il ne possède pas

Sur le retour, le code efface l'origine temporaire, masque le dock puis appelle `handDeskFocus`. Celui-ci fixe la destination et installe `remoteHold` pour attendre le vrai focus ; le catalogue peut changer de taille pendant cette opération ([FluxIPTVMac/ContentView.swift:1958-1965](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1958-L1965), [FluxIPTVMac/ContentView.swift:8123-8132](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L8123-L8132), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876)). Le callback du focus natif ignore déjà une destination intermédiaire différente de `remoteHold` ([FluxIPTVMac/ContentView.swift:1243-1245](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1243-L1245)).

En revanche, le callback indépendant `onChange(searchFocus)` ne teste pas `remoteHold`. Si UIKit passe temporairement par la recherche avec un heading Haut, alors que le focus logique a déjà été écrit sur le film 0, ce callback calcule **un autre Haut depuis le film 0**, puis appelle `handEdge`. En haut de la grille, ce Haut conduit à `catalog-axis`, et la nouvelle demande remplace le token de la précédente. Le champ des catégories possède, lui, les gardes `deskReturnTarget == nil` et `remoteHold == nil` ([FluxIPTVMac/ContentView.swift:1195-1218](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1195-L1218), [FluxIPTVMac/ContentView.swift:1519-1529](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1519-L1529), [FluxIPTVMac/ContentView.swift:4861-4868](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4868); [Sources/FluxIPTVCore/DeskNavigation.swift:53-59](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeskNavigation.swift#L53-L59)).

**La fenêtre de course est prouvée par la lecture ; son occurrence dans le journal signalé n'est pas prouvée.** Il faut relever `searchFocus`, le heading, `remoteHold`, le token et le focus réel autour du Haut bref. Il n'y a pas de raison démontrée de changer la recherche ou l'attente `fixture-movie-0` du test ([Tests/Native/TVRemoteNavigationTests.swift:3730-3737](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3730-L3737)).

### Proposition D — donner priorité à la restitution explicite en cours

Le garde-fou ci-dessous ne s'applique que pendant une restitution déjà demandée vers une carte du catalogue. En dehors de cette fenêtre, la navigation Haut vers la recherche garde son comportement actuel. Il empêche ce callback précis de remplacer la demande en cours ; les autres chemins du dock restent à vérifier avec les deux visites du test ([FluxIPTVMac/ContentView.swift:1195-1207](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1195-L1207), [FluxIPTVMac/ContentView.swift:1958-1965](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1958-L1965)).

```diff
diff --git a/FluxIPTVMac/ContentView.swift b/FluxIPTVMac/ContentView.swift
--- a/FluxIPTVMac/ContentView.swift
+++ b/FluxIPTVMac/ContentView.swift
@@ -1194,6 +1194,12 @@
         #if os(tvOS)
         .onChange(of: searchFocus) { _, focused in
             if focused, page == .catalogue, heldItem == nil, !modalOpen {
+                // A requested return wins over a temporary native fallback
+                // while the hidden dock changes the catalogue's layout.
+                if let target = remoteHold, visibleSlice.item(id: target) != nil {
+                    searchFocus = false
+                    return
+                }
                 // Search spans the columns above the grid. At the top of
                 // the visible scroll area UIKit can jump there even when a
                 // previous catalogue row still exists above the viewport.
```

Le maintien de `dunes` et du filtre doit rester asserté après chaque visite. Ajouter un journal d'événements permet de distinguer « résultat conservé, focus perdu » de « filtre effacé ». Une trace qui n'entre jamais dans `onChange(searchFocus)` invaliderait cette cause particulière ; il faudrait alors examiner l'acquittement et l'expiration de `holdRemote`, sans annoncer D comme réparation certaine ([Tests/Native/TVRemoteNavigationTests.swift:3720-3737](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3720-L3737); [FluxIPTVMac/ContentView.swift:4861-4881](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4881)).

## 4. La carte 45 n'est pas matérialisée en horizontal

### Ce que le code et le test établissent

Le test marche vers la droite puis vers la gauche sur les films, les chaînes et les séries. Il mesure le nombre de rangées, calcule chaque destination dans l'ordre des colonnes et exige le même axe vertical au bout du trajet. L'assertion de présence précède celle du focus dans `assertFocus` : ne jamais obtenir la carte est un problème antérieur à sa sélection ([Tests/Native/TVRemoteNavigationTests.swift:3610-3640](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3610-L3640), [Tests/Native/TVRemoteNavigationTests.swift:5045-5065](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L5045-L5065)).

La grille horizontale est un `LazyHStack` de bandes. Une bande possède son identifiant **avant que ses cellules n'existent** ; les cellules sont construites dans une `VStack` et reçoivent leurs propres identifiants. Le système a donc déjà l'outil voulu pour demander explicitement une bande éloignée ([FluxIPTVMac/ContinuousCatalogGrid.swift:6-21](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L6-L21), [FluxIPTVMac/ContinuousCatalogGrid.swift:65-80](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L65-L80), [FluxIPTVMac/ContinuousCatalogGrid.swift:95-99](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L95-L99)). Il ne faut pas abandonner cette paresse ni matérialiser les milliers de titres pour faire passer le test.

### Cause probable : la demande de défilement et l'acquittement se confondent

Trois points rendent cette frontière fragile :

1. `reveal` borne la cible par le `contentSize` actuellement connu et renvoie `true` même quand le décalage n'a pas changé. Il ne vérifie ni la présence de la bande, ni le focus réel. Le `return` du correspondant dans `scrollCatalog` empêche alors le chemin `reader.scrollTo(FluxCatalogStripID(...))` de cette invocation ([FluxIPTVMac/ContinuousCatalogGrid.swift:154-166](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L154-L166); [FluxIPTVMac/ContentView.swift:798-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L798-L803)).
2. Le repli `.onMoveCommand` n'est autorisé que si focus logique, registre du focus réel et identifiant de la carte coïncident. Le repli dans `nativeFocusMoved` exige lui-même un identifiant non nul. Il existe donc une fenêtre où une destination absente et un focus transitoirement nul peuvent laisser la bande sans demande explicite ; l'ordre réel des callbacks doit être journalisé ([FluxIPTVMac/ContentView.swift:1296-1308](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1296-L1308), [FluxIPTVMac/ContentView.swift:7865-7870](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7865-L7870)).
3. Un repli **existe déjà** dans `holdRemote` : il appelle `scrollToRestoredItem`, donc un `scrollTo` par bande en mode ouverture, jusqu'à quinze fois à 100 ms. Il serait faux d'affirmer que l'application ne fait jamais cette demande. Ce repli recentre cependant aussi une cellule déjà montée tant qu'elle n'a pas le focus, au lieu de seulement attendre son acquisition ; il peut concurrencer un déplacement en cours ([FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:5097-5099](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5097-L5099), [FluxIPTVMac/ContentView.swift:789-796](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L789-L796)).

Sans la trace du premier appui perdu, on ne peut pas départager définitivement absence de demande, borne estimée, registre momentanément incohérent ou nouvelle demande de focus refusée. La proposition C corrige seulement le premier chemin : **lorsque `scrollCatalog` est effectivement appelé**, une carte non montée doit pouvoir emprunter son repli existant par identifiant de bande. Elle ne répare ni un callback absent, ni toutes les réinitialisations de focus ; les recentrages répétés de `holdRemote` restent un mécanisme à observer ([FluxIPTVMac/ContentView.swift:798-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L798-L803), [FluxIPTVMac/ContentView.swift:1296-1308](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1296-L1308), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:7865-7870](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7865-L7870)).

### Proposition C — conserver le repli par identifiant pour une carte absente

Ce diff minimal ajoute une seule condition au retour anticipé de `scrollCatalog`. Pour une carte absente du registre, il laisse atteindre le `reader.scrollTo` déjà présent, avec la même bande `revealed` et `anchor: nil`. La politique directionnelle de `CatalogRowRest.revealed` est conservée ; on ne substitue pas un ancrage d'ouverture à une navigation ordinaire. Le compteur, l'acquisition du focus, `.nativePress` et la boucle `holdRemote` gardent leur fonctionnement actuel ([FluxIPTVMac/ContentView.swift:798-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L798-L803), [FluxIPTVMac/ContentView.swift:1862-1869](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1862-L1869), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876); [Sources/FluxIPTVCore/DeskPanels.swift:200-202](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/DeskPanels.swift#L200-L202)). **Proposition non compilée, à qualifier dans le scénario qui emprunte ce chemin.**

```diff
diff --git a/FluxIPTVMac/ContentView.swift b/FluxIPTVMac/ContentView.swift
--- a/FluxIPTVMac/ContentView.swift
+++ b/FluxIPTVMac/ContentView.swift
@@ -798,7 +798,7 @@
             let from = previous.flatMap { visibleSlice.index(of: $0) }.map { $0 / span }
             let revealed = CatalogRowRest.revealed(row: strip, from: from, rows: shown, count: 1 + (visible.count - 1) / span)
             #if os(tvOS)
-            if scrolls.strips.reveal(revealed, shown: shown) { return }
+            if mountedBrowseFocusTargets.contains(id), scrolls.strips.reveal(revealed, shown: shown) { return }
             #endif
             reader.scrollTo(FluxCatalogStripID(number: revealed, axis: catalogScrollAxis), anchor: nil)
         }
```

**Limite de C :** un compteur `mounted` positif ne prouve pas que le contrôle est entièrement visible et peut déjà recevoir le focus. Cette condition choisit un chemin de défilement, elle ne constitue pas un acquittement de réussite. Le succès reste une carte effectivement présente et visible, puis la réponse de `FluxFocusLedger.shared.real` et celle d'XCTest, pas le `true` de `reveal` ni la valeur demandée de `systemFocus`. Le diff ne couvre pas une carte annoncée montée mais absente de l'arbre natif ; ce cas exige de qualifier le cycle apparition/disparition ([FluxIPTVMac/ContentView.swift:50-60](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L50-L60), [FluxIPTVMac/ContentView.swift:4869-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4869-L4876); [FluxIPTVMac/GlassStyle.swift:142-152](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/GlassStyle.swift#L142-L152); [Tests/Native/TVRemoteNavigationTests.swift:5060-5073](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L5060-L5073)).

La suppression des recentrages de `holdRemote` sur le seul critère `mounted` **n'est pas retenue** : une cellule peut être montée sans être visible. Les quinze tentatives et leur `scrollToRestoredItem` restent inchangés ; aucune baisse du nombre de recadrages répétés n'est promise par C ([FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:5097-5099](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L5097-L5099)).

L'interception anticipée de `.nativePress` **n'est pas retenue** non plus : `RemoteKeyInput` mémorise `consumed` pour toute cette pression ; il garde le minuteur de maintien mais ne délivre pas lui-même les répétitions d'une pression marquée native. Une interception pourrait interrompre l'autorépétition au premier voisin absent. Le chemin natif reste donc intact. Si la trace montre que le handler de défilement n'est jamais appelé, C ne suffira pas et il faudra concevoir séparément un repli qui préserve les appuis tenus et leur origine ([FluxIPTVMac/RemoteKeyInput.swift:113-127](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/RemoteKeyInput.swift#L113-L127), [FluxIPTVMac/RemoteKeyInput.swift:136-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/RemoteKeyInput.swift#L136-L165); [FluxIPTVMac/ContentView.swift:1862-1869](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1862-L1869), [FluxIPTVMac/ContentView.swift:1933-1939](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1933-L1939), [FluxIPTVMac/ContentView.swift:7865-7870](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7865-L7870)).

La trace minimale d'un échec doit donner : index d'origine et attendu, axe et span, compteur de montage, `bounds`/insets/pas, décalage avant/après, bande demandée, numéro de tentative, focus logique et focus réel. Une demande `scrollTo` exécutée ne vaut pas matérialisation constatée. Si les quinze tentatives expirent, le rapport de qualification doit rester en échec ; pas de saut de l'assertion ou de validation fondée sur le seul état logique ([FluxIPTVMac/ContentView.swift:4861-4881](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4881); [Tests/Native/TVRemoteNavigationTests.swift:5045-5073](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L5045-L5073)).

## 5. Le focus n'atteint pas le film 100 en vertical

### Pas de limite de catalogue ni de pagination à retirer

Le test part de l'index 1, mesure le nombre de colonnes, fait quatorze Bas puis quatorze Haut et attend à chaque étape `1 + rangée × colonnes`. À neuf colonnes, le titre 100 correspond simplement à la onzième rangée de ce trajet. Les identifiants attendus suivent le format mesuré, pas un ancien numéro de page ([Tests/Native/TVRemoteNavigationTests.swift:3455-3475](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3455-L3475), [Tests/Native/TVRemoteNavigationTests.swift:4786-4804](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4786-L4804)). La navigation du cœur calcule les voisins directement par index et span, sans frontière à 100 ([Sources/FluxIPTVCore/RemoteNavigation.swift:22-38](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Sources/FluxIPTVCore/RemoteNavigation.swift#L22-L38)).

Le scénario contient 58 093 films. Les images locales supplémentaires ne sont créées que pour les index inférieurs à 84, mais les titres suivants sont toujours ajoutés. Une carte sans jaquette utilise `SleevePrint` dans le même conteneur dimensionné : la disparition des fichiers d'image après 84 n'implique pas la disparition du film 100 ([Tests/Native/TVCatalogUISmoke.swift:1052-1067](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L1052-L1067); [FluxIPTVMac/CatalogSleeveArtwork.swift:18-21](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/CatalogSleeveArtwork.swift#L18-L21), [FluxIPTVMac/CatalogSleeveArtwork.swift:36-66](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/CatalogSleeveArtwork.swift#L36-L66); [FluxIPTVMac/ContentView.swift:3790-3792](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L3790-L3792)).

### Cause probable et diff proposé

La même fonction `scrollCatalog`, le même registre de cellules et la même boucle `holdRemote` servent aux deux axes. À une frontière de montage, le voisin vertical peut manquer comme le voisin horizontal. **C avec A est un candidat commun si la trace confirme un appel de `scrollCatalog` pour une carte absente** : C laisse alors agir le repli par bande existant. Il ne résout pas une absence de callback et ne réduit pas les recentrages de `holdRemote`. Une rangée partiellement visible, phénomène du test 2, reste une autre cause possible à départager ; B ne se justifie qu'après vérification du repos et de l'ordre des animations. Le diff C ci-dessus est donc aussi la proposition limitée pour ce cinquième test, sans constante propre au titre 100 ([FluxIPTVMac/ContentView.swift:780-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L780-L803), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:7863-7893](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7863-L7893); [FluxIPTVMac/ContinuousCatalogGrid.swift:154-165](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContinuousCatalogGrid.swift#L154-L165)).

Il faut vérifier la trajectoire complète vers le bas **et le retour vers le haut**, avec la même colonne, et non se contenter de faire apparaître le film 100 par une requête directe. Le test doit rester inchangé. Ajouter une capture autour des index 83/84 peut exclure une variation de géométrie liée au remplacement de l'image par l'impression du titre ; cela ne justifie pas de lui attribuer la cause sans mesure ([Tests/Native/TVRemoteNavigationTests.swift:3465-3475](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3465-L3475); [Tests/Native/TVCatalogUISmoke.swift:1057-1067](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVCatalogUISmoke.swift#L1057-L1067)).

## Qualification proposée, sans affaiblissement des tests

### Exécuter explicitement les cinq parcours

Le script accepte `FLUX_TVOS_FLOWS` pour jouer les seuls parcours indiqués et construit une copie de test jetable. Le workflow ciblé nomme quatre de ces cinq tests, mais **pas** `testEveryRowOfSleevesStandsWholeWhereverTheRemoteStops` dans sa liste de 24 : il faut donc l'inclure explicitement, pas conclure sur le seul jeu par défaut ([scripts/test-tvos-catalog-ui.sh:169-187](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-catalog-ui.sh#L169-L187), [scripts/test-tvos-catalog-ui.sh:521-541](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-catalog-ui.sh#L521-L541); [.github/workflows/tvos-navigation-check.yml:50-74](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/.github/workflows/tvos-navigation-check.yml#L50-L74), [.github/workflows/tvos-navigation-check.yml:94-111](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/.github/workflows/tvos-navigation-check.yml#L94-L111)). À lancer dans une copie complète du dépôt sur le Mac de qualification, et jamais sur la branche de rapports :

```bash
FLUX_TVOS_FLOWS='testFilmPreservesTheCatalogueUnderItsFicheAndAfterPlayback testEveryRowOfSleevesStandsWholeWhereverTheRemoteStops testHeldDirectionRevealsHiddenDockWithoutLosingSearch testHorizontalCataloguesCrossFormerPagesInBothDirections testVerticalFilmCatalogueCrossesFormerPagesInBothDirections' bash scripts/test-tvos-catalog-ui.sh /tmp/flux-tvos-cinq-tests
```

Cette commande utilise la sélection de runtime du script ; vérifier dans son journal le runtime effectivement choisi avant de comparer au signalement tvOS 27.2. Le script ne garantit pas par cette seule commande de forcer une version qui ne serait pas disponible ([scripts/test-tvos-catalog-ui.sh:76-128](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-catalog-ui.sh#L76-L128)).

### Ordre et critères de réception

1. **Référence intacte**, puis **A seule** : conserver les journaux des cinq tests, vérifier les insets et l'écart de 25 points. Le correctif ne doit déplacer ni les panneaux ni la carte au retour du film ([Tests/Native/TVRemoteNavigationTests.swift:2549-2599](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2549-L2599)).
2. **D** pour le scénario de dock : enregistrer les deux visites, vérifier le vrai focus, la requête et le filtre, et l'absence de l'accueil ([Tests/Native/TVRemoteNavigationTests.swift:3720-3737](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3720-L3737)).
3. **C**, après avoir tracé l'entrée dans `scrollCatalog` : vérifier qu'une carte absente atteint le repli `scrollTo` existant, puis vérifier sa matérialisation, sa visibilité et le focus réel. Rejouer films, séries et chaînes en horizontal, quatorze rangées dans les deux sens en vertical, et maintenir les contrôles d'absence de pagination. Si le handler n'est pas appelé, ou si la cellule est déjà déclarée montée, ce diff ne traite pas la cause constatée ([FluxIPTVMac/ContentView.swift:798-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L798-L803); [Tests/Native/TVRemoteNavigationTests.swift:3455-3477](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3455-L3477), [Tests/Native/TVRemoteNavigationTests.swift:3610-3637](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3610-L3637), [Tests/Native/TVRemoteNavigationTests.swift:4822-4828](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L4822-L4828)).
4. **B**, expérimental, si la trace confirme un repos non entier après l'animation native : tous les arrêts du test de rangées, avec et sans dock, puis appuis rapides. Vérifier qu'une correction finale ne produit pas une deuxième secousse et ne reprend pas une demande plus récente ([Tests/Native/TVRemoteNavigationTests.swift:3493-3548](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3493-L3548); [FluxIPTVMac/TVPointer.swift:892-924](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/TVPointer.swift#L892-L924)).
5. Rejouer aussi les voisins du périmètre : changement d'axe, repli de colonne et passage au dock depuis un catalogue long. Ils couvrent les changements de span et les origines conservées dont dépendent C et D ([Tests/Native/TVRemoteNavigationTests.swift:3552-3605](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3552-L3605), [Tests/Native/TVRemoteNavigationTests.swift:3643-3673](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3643-L3673); [FluxIPTVMac/ContentView.swift:806-815](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L806-L815)).

Les valeurs et destinations des assertions ne sont pas modifiées. La tolérance de deux points, les assertions `hasFocus`, la colonne ou rangée préservée, le retour de la fiche et les deux visites au dock restent des conditions de réception, pas des variables d'ajustement ([Tests/Native/TVRemoteNavigationTests.swift:2570-2577](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2570-L2577), [Tests/Native/TVRemoteNavigationTests.swift:3499-3548](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3499-L3548), [Tests/Native/TVRemoteNavigationTests.swift:3628-3635](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3628-L3635), [Tests/Native/TVRemoteNavigationTests.swift:3720-3737](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3720-L3737), [Tests/Native/TVRemoteNavigationTests.swift:5060-5073](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L5060-L5073)).

### Relier cette qualification à la fluidité sur Apple TV HD

Le banc de fluidité du dépôt mesure les phases `rest`, `grid`, `detail`, `video`, `return`, `settled` sur son parcours de films. Il faut le comparer avant/après sur l'Apple TV HD de référence, avec les mêmes effets, en observant les intervalles p95/p99/max, les rafraîchissements manqués, le temps processeur du fil principal et les compteurs. Une passe distincte avec piles est préférable pour expliquer les pauses ; ces métriques ne doivent pas être présentées comme obtenues ici ([Tests/Native/TVRemoteNavigationTests.swift:2330-2398](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2330-L2398); [Tests/Native/TVDisplayPerformance.swift:59-77](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L59-L77), [Tests/Native/TVDisplayPerformance.swift:97-115](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L97-L115); [scripts/test-tvos-display-performance.py:63-79](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L63-L79), [scripts/test-tvos-display-performance.py:127-136](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/scripts/test-tvos-display-performance.py#L127-L136)).

Le parcours de performance existant ne franchit pas à lui seul les longues frontières horizontales/verticales testées ici. Étendre **dans la copie de qualification** les phases mesurées autour des mêmes promenades permettrait de chiffrer C : mesurer le délai entre appui, demande par bande, matérialisation visible et acquisition du focus. C vise seulement à éviter qu'un retour anticipé court-circuite une demande utile ; aucun gain sur les recentrages répétés de `holdRemote` n'est établi. Vérifier également l'absence de régression des déplacements ordinaires à l'aide des compteurs existants `move-native`, `move-unmounted`, `move-quiet` et `move-loud` ([Tests/Native/TVRemoteNavigationTests.swift:2367-2373](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L2367-L2373), [Tests/Native/TVRemoteNavigationTests.swift:3455-3475](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3455-L3475), [Tests/Native/TVRemoteNavigationTests.swift:3610-3637](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVRemoteNavigationTests.swift#L3610-L3637); [FluxIPTVMac/ContentView.swift:798-803](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L798-L803), [FluxIPTVMac/ContentView.swift:1347-1349](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L1347-L1349), [FluxIPTVMac/ContentView.swift:4861-4876](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L4861-L4876), [FluxIPTVMac/ContentView.swift:7888-7893](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/FluxIPTVMac/ContentView.swift#L7888-L7893); [Tests/Native/TVDisplayPerformance.swift:114-115](https://github.com/M4D135/FluxIPTV/blob/99f433151bc1d3009e04996ac6b07f47445dec97/Tests/Native/TVDisplayPerformance.swift#L114-L115)).

## Ce qui reste non vérifié

- Les cinq échecs n'ont pas été reproduits ; les fichiers `.xcresult`, captures et séquences d'événements de leur exécution signalée n'ont pas été fournis.
- La valeur de 25 points des insets réels et leur égalité exacte à la différence `bounds - containerSize` n'ont pas été relevées. Le lien avec 616/641 est une déduction conditionnelle.
- Le passage effectif par `onChange(searchFocus)` pendant le retour du dock, et l'ordre des callbacks sur tvOS 27.2, restent à confirmer.
- Pour les cartes 45 et 100, le premier point où la bande, la cellule ou le focus cessent d'avancer n'est pas identifié par une trace. Les mécanismes de repli existants ont été lus, pas observés en exécution.
- Les diffs sont des propositions statiques : aucune compilation SwiftUI/UIKit, aucun résultat XCTest après correction, aucun chiffre de fluidité sur A8, aucune comparaison visuelle Mac/tvOS ne sont revendiqués.
- C ne couvre que le choix du repli dans un appel effectif de `scrollCatalog` pour une carte déclarée absente ; son rôle dans les échecs 4 et 5 reste à établir. La consommation native des appuis et les recentrages de `holdRemote` ne sont pas modifiés.
- B ajoute un callback de fin d'animation : son ordre d'exécution, son périmètre lorsque d'autres panneaux présentent un contrôleur de pointeur et son effet sous appuis rapprochés doivent être qualifiés avant intégration.
