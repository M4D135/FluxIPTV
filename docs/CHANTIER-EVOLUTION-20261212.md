# Dock IPTV — chantier d’évolution du 12 décembre 2026

## Mandat et base

David a validé l’exécution des vingt améliorations et des quatre finitions proposées le 12 décembre. Base : `43fe492226cb0b6e238525c3b9221aa3855b5b11`, 0.9.65 (108), branche `work/claude-0964`. Travail d’intégration sur `agent/dock-evolution-20261212`.

La synchronisation centrale reste reportée. Les données personnelles restent locales. Les sources, la progression et les raccourcis existants doivent survivre aux migrations. Les interfaces Apple et web/Android/webOS/bureau doivent garder leurs fonctions et leur navigation. L’Apple TV HD reste une cible de performance.

## Périmètre accepté

1. Versions regroupées, choix local et continuité des favoris/reprises.
2. Dossiers du Dock alimentés par des règles enregistrées.
3. Recherche enrichie, filtres combinables, programmes TV.
4. Archives du fournisseur accessibles depuis le guide.
5. Accueil configurable et choix selon le temps disponible.
6. Séries suivies et nouveaux épisodes réellement disponibles.
7. Protection des épisodes non vus contre les spoilers.
8. Collections de sagas et ordre de visionnage.
9. Corrections locales des fiches et affiches.
10. Masquage et actions sur plusieurs contenus, avec annulation.
11. Bilan des ajouts et retraits après actualisation.
12. Reconnexion des films avec position et pistes conservées.
13. Proposition explicite de variante de secours.
14. Préférences audio et sous-titres cohérentes.
15. Diagnostic de lecture lisible et partageable, sans identifiants.
16. Aperçus de recherche temporelle sur les médias compatibles.
17. Minuterie et arrêt après un nombre d’épisodes.
18. Profils locaux, organisation et historique distincts ; profil enfant sur liste autorisée.
19. Sauvegarde/restauration de l’organisation, avec aperçu avant import.
20. Confort canapé : texte, contraste, mouvements et accessibilité.
21. Réduire les délais de fiches sur les machines modestes.
22. Tri naturel performant.
23. Terminer le sélecteur pays/langues, Menu et sélection multiple.
24. Qualification Apple TV HD/4K et lecture réelle, distincte des tests de code.

## Organisation des agents

- **Catalogue** : index, identité/variantes, recherche et règles, tris ; fichiers cœur de catalogue et modules web de catalogue ; raccordement `IPTVLibrary.swift`.
- **Lecteur** : moteurs Apple et web, reprise, audio, diagnostics, minuterie, archives et aperçus ; contrôleurs et commandes de lecture. Les modifications aux parseurs partagés se coordonnent avec Catalogue.
- **Bibliothèque personnelle** : modèles et stockage des profils, favoris enrichis, collections, suivis, corrections, masquage, sauvegardes ; nouveaux modules isolés Swift/JS et leurs interfaces de gestion.
- **Intégration** : `ContentView.swift`, fiches, accueil, `web/app.mjs`, réglages web, styles, traductions, génération Xcode, documentation, tests transverses et Git.

Les agents ne font pas de commit/push et ne modifient pas les fichiers d’un autre propriétaire sans coordination. L’intégrateur garde les opérations Git. Les nouvelles fonctionnalités doivent être raccordées aux parcours d’interface ; un module isolé ne vaut pas une livraison.

## Vérification

Tests ciblés sur les identités ambiguës, migrations, profils, import malformé, changement de source, données absentes, annulation et reprise après coupure. Tests web existants puis scénarios de navigateur accessibles. Compilation Swift cœur si l’outillage est disponible ; compilation/qualification Apple via un environnement Apple ou la CI accessible. Aucune mesure sur appareil ne sera revendiquée sans exécution réelle.

## Accès au démarrage

GitHub et environnement Linux accessibles. La connexion navigateur du Mac n’est pas disponible dans cette session ; Claude sur Mac et le Spark ne sont pas directement joignables à ce stade. Le travail de code continue avec les agents disponibles. Les étapes matérielles restent identifiées jusqu’à disponibilité du bon environnement.

## État de passation — reprise demandée sur le Mac

David a ensuite demandé : « ah merde bah fais un prompt pour codex ». Les agents ont donc arrêté les nouvelles fonctions et stabilisé les modules déjà écrits. Cette branche est un **point de reprise expérimental, pas une nouvelle version livrée**. Aucune interface, aucun contrôleur de lecture ni l'index principal n'est raccordé à ces nouveaux modules. Il reste à relire, compiler, intégrer et qualifier le programme complet ci-dessus.

La base de production de cette analyse reste `43fe492226cb0b6e238525c3b9221aa3855b5b11`, 0.9.65 (108). Vérifier l'évolution de `work/claude-0964` avant de poursuivre : elle peut avoir avancé depuis ce point.

### Ce qui existe réellement dans cette branche

| Lot | Fichiers et comportement préparés | Ce qui manque |
| --- | --- | --- |
| Catalogue | `CatalogQuery.swift`, `SmartShelf.swift`, `CatalogVersions.swift`, `web/catalog-discovery.mjs`, `web/catalog-versions.mjs` et deux suites de tests web. Filtres sur données connues, règles enregistrables, identités/alias/choix de variantes ; tri naturel côté module web. | Raccordement à `CatalogIndex`, `IPTVLibrary`, `web/app.mjs`, stockage par profil, migrations, sélecteur de versions, dossiers visibles ; tests Swift et mesures natives. |
| Bibliothèque personnelle | `PersonalLibrary.swift`, `web/personal-library.mjs` et tests Swift/web. Schéma portable commun pour profils, organisation, suivis, corrections, masquage, préférences et sauvegarde. Store web avec contrôle PIN, annulation et changements de profil. | `PersonalLibraryStore` natif, verrou PIN natif, tous les écrans, adaptateurs de l'état existant, filtrage effectif de tous les chemins et compatibilité export/import Swift↔JS prouvée. |
| Lecture | `CatchupPlayback.swift`, `PlaybackExperience.swift`, tests associés ; champs optionnels dans `IPTVModels`, parseurs M3U/Xtream, réglages et diagnostic. | Raccordement des archives au guide, reconnexion VOD, commande de minuterie, application des pistes, collecte de mesures, lecteur web, variantes de secours et aperçus temporels. |
| Intégration | Ce document, régénération des ressources de compatibilité TV pour garder l'empreinte cohérente avec les sources. | Toute l'intégration produit et les compilations Apple. La régénération TV ne rend pas les modules préparatoires actifs. |

### Contrats utiles, à vérifier dans les fichiers avant chaque appel

- `CatalogQuery` : texte, genre, personne, bornes d'année/durée et état vu/en cours/non vu ; `matches` utilise les métadonnées déjà connues. Une valeur inconnue n'est pas inventée.
- `SmartShelfRule` : identifiant, nom, type, requête, tri, source facultative. Ce n'est pas encore un dossier du Dock.
- `CatalogVersions` : accès aux entrées brutes, représentants, variantes, alias, choix et rapprochement d'historique. Fournir l'index précédent au suivant pour conserver les alias lors de plusieurs actualisations. Garder les sources séparées ; filtrer les variantes avant projection en œuvres.
- `CatalogVersionPreferences` : modèle de préférences ; aucun raccordement UserDefaults existant. Les identifiants réellement lus doivent rester distincts de l'identité de l'œuvre utilisée pour l'organisation et la reprise.
- `createPersonalLibrary({storage, legacyState, onChange})` côté web : profils, capture/restauration de l'ancien état, `switchProfile`, règles de visibilité, collections, suivis, corrections, masquage, bilan d'actualisation et sauvegarde. Aucun appel n'est ajouté dans l'application. Les instantanés bruts de migration ne doivent jamais devenir le format de sauvegarde portable.
- `PersonalLibraryDocument`, `PersonalProfile`, `PersonalPortableState` et `PersonalBackup` côté Swift sont des modèles ; il n'existe pas encore de store natif ni d'interface de gestion. Les favoris, dossiers du Dock, reprises et pistes doivent être convertis explicitement depuis l'état actuel.
- `CatchupPlayback.item(channel:programme:liveURL:now:)` construit un élément distinct de type film pour un programme archivé. L'URL canonique vient de la source réelle. `IPTVLibrary.catchupItem(for:programme:)` était une proposition de contrat : **elle n'est pas écrite**.
- `OnDemandRecovery.delay`, `PlaybackSleepTimer`, `PlaybackLanguagePolicy` et `PlaybackReport` sont des politiques ou structures pures. Aucun moteur ne les utilise encore ; aucune mesure réelle n'alimente le rapport.

### Limites connues de ces premières briques

1. Aucun de ces modules ne vaut une fonctionnalité livrée. L'usage réel doit être raccordé et prouvé sur les parcours concernés.
2. Aucun test Swift propre aux trois nouveaux modules de catalogue n'a encore été écrit. Les dix-sept nouveaux tests Swift des lots lecteur et bibliothèque n'ont pas été exécutés, car la compilation globale est bloquée dans un fichier de la base sous l'outillage Linux utilisé ici.
3. Le regroupement doit rester prudent pour éditions, remakes, saisons/épisodes, chaînes régionales et décalées. La conservation des alias seulement en mémoire ne suffit pas à démontrer leur persistance après relancement : compléter et tester les migrations.
4. Le store web prépare un PIN parent avec PBKDF2 et temporisation persistante. Cela ne démontre ni l'absence de contournement par les écrans ni le verrouillage natif ; auditer les API mutables, les entrées directes et les exports.
5. Replay : modèles M3U `default`, `append`, `shift` ; `xc` seulement avec une URL canonique `/live/utilisateur/motdepasse/id.ext`. Les jetons inconnus sont refusés. `flussonic`, `vod` et `{catchup-id}` ne sont pas implémentés. Le fuseau Xtream est UTC par défaut : vérifier la convention réelle du fournisseur avant validation.
6. La correction d'une fiche doit conserver tous les champs de l'élément, y compris les capacités d'archive ajoutées par l'autre lot. Tester cette interaction.
7. Le test web synthétique de 60 000 entrées n'est ni une mesure comparative ni une qualification Apple TV. Le catalogue cible de performance reste de l'ordre de 165 000 titres.

### Vérifications de la passation

- Base intacte : `node --test Tests/Web/*.test.mjs` → **190/190 réussis**.
- Nouveaux tests ciblés : **13/13 catalogue**, **13/13 bibliothèque personnelle** réussis.
- Suite web globale après régénération : **216/216 réussis, aucun échec ni test ignoré**.
- Ressources TV : régénérées avec `npm ci --no-audit --no-fund && npm run build` depuis `scripts/web-tv` ; un premier passage global signalait uniquement cette empreinte devenue obsolète après l'ajout de modules. Rejouer la suite globale après tout changement de source web.
- Analyse syntaxique Swift des fichiers nouveaux/modifiés et des nouveaux tests : réussie avec `swiftc -frontend -parse`. Ce contrôle ne remplace pas une compilation/type-check ni l'exécution des tests.
- `swift test` sous Swift 6.4.3 / Debian 13 : échec dans `ProgrammeGuide.swift`, comparaison des métatypes `NSNumber` avec `!==` (ligne 560 de la base). **Même échec reproduit sur une copie de travail séparée et intacte de `43fe492`**. Aucun résultat Swift vert n'est revendiqué pour cette passation. Utiliser l'outillage du Mac et comparer avec la base avant toute correction de compatibilité.
- Aucun lancement de l'application, test de navigateur, build Xcode, test de télécommande, test de lecture ni test sur appareil physique effectué sur ces modules.
- Aucun changement de version, aucune fusion dans la branche de publication, aucune installation sur les appareils.

### Reprise pratique

1. Lire ce document, le haut de `SUIVI.md` et les consignes locales du Mac. Vérifier les branches et travaux en cours sans rien effacer.
2. Reprendre cette branche dans une copie de travail isolée, ou reporter ses commits après revue sur une branche fondée sur la dernière base validée. Ne pas écraser le travail de Claude ou du Spark.
3. Exécuter un état initial des tests, puis compiler les nouvelles briques. Réparer les défauts du point de reprise avant de construire les écrans.
4. Convenir des contrats d'identité, de profil et de lecture ; réaliser ensuite les raccordements Apple et web en parallèle avec des propriétaires de fichiers distincts.
5. Traiter les 24 points du mandat et consigner pour chacun le code, l'entrée d'interface, le test exécuté et les limites matérielles. Ne pas marquer « terminé » un module isolé.
