# Dock IPTV · intégration Mac

Branche de travail `work/dock-evolution-mac-20261212`, issue de `f922f81`. Branche d’intégration vérifiée sur GitHub à `43fe492` (0.9.65, build 108). Les quatre commits de la passation sont déjà dans l’ascendance.

## Suivi des parcours

Les entrées indiquent le parcours cible. La preuve courante figure dans la dernière colonne et le journal ci-dessous.

| Point | Responsable | Dépendance | Entrée | Fichiers principaux | Contrôle attendu | État |
|---|---|---|---|---|---|---|
| F01 · Une seule œuvre, plusieurs versions accessibles | Catalogue Apple / Web | Identités et profil | Fiche → Versions | CatalogIndex.swift, app.mjs | Disparition et retour de variante | À qualifier |
| F02 · Dossiers intelligents dans le Dock | Catalogue Apple / Web | Identités et profil | Favoris et Dock | CatalogIndex.swift, app.mjs | Règle réévaluée après vu | À qualifier |
| F03 · Recherche enrichie et filtres combinables | Catalogue Apple / Web | Identités et profil | Recherche et guide | CatalogIndex.swift, app.mjs | Filtres composés et annulation | À qualifier |
| F04 · Replay fournisseur depuis le guide | Lecteur Apple / Web | Identités et profil | Guide → Revoir | ProgrammeGuideView.swift, catalogue.mjs | Archive datée suivie du direct | À qualifier |
| F05 · Accueil configurable et choix selon le temps disponible | Bibliothèque Apple / Web | Identités et profil | Accueil → Rangées | IPTVLibrary.swift, personal-library.mjs | Reclassement et durée connue | À qualifier |
| F06 · Séries suivies et nouveaux épisodes disponibles | Bibliothèque Apple / Web | Identités et profil | Fiche série → Suivre | IPTVLibrary.swift, personal-library.mjs | Inventaire complet puis nouvel épisode | À qualifier |
| F07 · Protection contre les spoilers | Bibliothèque Apple / Web | Identités et profil | Profil → Masquer les spoilers | IPTVLibrary.swift, personal-library.mjs | Titres et images en lecture | À qualifier |
| F08 · Collections et sagas ordonnées | Bibliothèque Apple / Web | Identités et profil | Favoris → Collections | IPTVLibrary.swift, personal-library.mjs | Ordre après restauration | À qualifier |
| F09 · Corriger localement une fiche ou une affiche | Bibliothèque Apple / Web | Identités et profil | Fiche → Corriger | IPTVLibrary.swift, personal-library.mjs | Rétablissement des données fournisseur | À qualifier |
| F10 · Masquage, sélection multiple et annulation | Bibliothèque Apple / Web | Identités et profil | Catalogue → Sélection | IPTVLibrary.swift, personal-library.mjs | Annulation et portée source | À qualifier |
| F11 · Bilan des changements après actualisation | Bibliothèque Apple / Web | Identités et profil | Sources → Actualiser | IPTVLibrary.swift, personal-library.mjs | Échec réseau sans retraits | À qualifier |
| F12 · Reconnexion VOD sans perdre la reprise | Lecteur Apple / Web | Session de lecture | Lecteur de films et séries | PlaybackController.swift, player.mjs | Coupure puis reprise bornée | À qualifier |
| F13 · Variante de secours proposée explicitement | Lecteur Apple / Web | Identités et profil | Lecteur → Autre version | PlaybackController.swift, player.mjs | Échec puis choix explicite | À qualifier |
| F14 · Préférences audio et sous-titres cohérentes | Lecteur Apple / Web | Session de lecture | Lecteur → Langues | PlaybackController.swift, player.mjs | Ordre des pistes et sous-titres forcés | À qualifier |
| F15 · Diagnostic lisible et exportable | Lecteur Apple / Web | Session de lecture | Lecteur → Diagnostic | PlaybackController.swift, player.mjs | Rapport expurgé | À qualifier |
| F16 · Aperçus pendant la recherche temporelle | Lecteur Apple / Web | Session de lecture | Lecteur → Position | PlaybackController.swift, player.mjs | Changement rapide de position | À qualifier |
| F17 · Minuterie et arrêt après des épisodes | Lecteur Apple / Web | Session de lecture | Lecteur → Minuterie | PlaybackController.swift, player.mjs | Fin en double et minuterie | À qualifier |
| F18 · Profils locaux et profil enfant | Bibliothèque Apple / Web | Identités et profil | Réglages → Profils | IPTVLibrary.swift, personal-library.mjs | Migration et refus enfant | À qualifier |
| F19 · Sauvegarde et restauration portables | Intégration | Identités et profil | Réglages → Sauvegarde | IPTVLibrary.swift, personal-library.mjs | Import Apple et web réciproque | À qualifier |
| F20 · Confort canapé et accessibilité | Bibliothèque Apple / Web | Catalogue et environnement | Réglages → Confort | IPTVLibrary.swift, personal-library.mjs | Focus, contraste et taille | À qualifier |
| F21 · Fiches plus rapides sur les petites machines | Intégration | Catalogue et environnement | Ouverture de fiche | CatalogIndex.swift, app.mjs | Froid/chaud sur même appareil | À qualifier |
| F22 · Tri naturel avec le coût du tri rapide | Catalogue Apple / Web | Catalogue et environnement | Catalogue → Tri | CatalogIndex.swift, app.mjs | 60 000 et 165 000 entrées | À qualifier |
| F23 · Sélecteur de pays/langues, clavier et sélection multiple | Intégration | Catalogue et environnement | Pays et langues → Recherche | LiveCountryPicker.swift, TVRemoteNavigationTests.swift | Clavier, Menu, ES et IT | À qualifier |
| F24 · Qualification réelle Apple TV HD/4K et lecture | Intégration | Catalogue et environnement | Appareils et distribution | scripts/, ports/ | Parcours sur HD et 4K | À qualifier |

## Journal du 12 décembre

- Passation intacte sur Mac arm64, macOS 27.2.1, Xcode 27.2, Swift 6.4.2, Node 24.18.0. Web 216/216. Swift 479 recensés, 477 réussis et 2 ignorés, aucun échec.
- F23 sur la passation avec les projets régénérés, simulateur tvOS 27.2 neuf. `testCountrySearchFiltersAndRestoresSelection` réussi en 36,952 s. Le défaut historique ne s’est pas reproduit dans cet essai.
- Appareils physiques, inspection uniquement. Chambre (Apple TV HD) 0.9.65/108, écran allumé. Séjour (Apple TV 4K première génération) 0.9.65/108, application en cours. Aucun lancement ni installation.
- Spark a accepté les revues. Claude Code 2.1.335 installé, exécution refusée faute de session authentifiée.
- Verre du lecteur et des vignettes harmonisé avec le guide en `06b86ed`.
