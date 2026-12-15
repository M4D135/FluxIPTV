# Ouverture des fiches Apple du 12 décembre 2026

Sur le catalogue synthétique de 120 000 films, le bouton Lecture reçoit le focus en médiane après 373 ms à la première ouverture et 366 ms à la réouverture, contre 377 et 379 ms sur la référence. Les six lancements ont retrouvé le titre de la pochette sélectionnée et le focus de retour lors de chacune des 30 ouvertures.

## Télécommande et affichage

Le Mac Apple M5 sous macOS 27.2.1 a exécuté un simulateur tvOS 27.2 avec Xcode 27.2 (27B52). Le banc Release optimisé déclare le modèle AppleTV5,3 et conserve le préchauffage des petites machines. Les 30 ouvertures utilisent le préréglage Qualité avec mode automatique désactivé, verre et mouvements actifs, reflet de panneau, fond Orbite et aperçus des chaînes actifs. Chaque lancement repart d’une nouvelle installation du bundle de qualification. Une fois le catalogue chargé et la première pochette sélectionnée, XCUIRemote ouvre le film, le rouvre, avance d’une pochette, revient à la première et la rouvre encore. Le temps à froid commence à la validation de la pochette dans ce lancement.

La référence A est `43fe492`. La branche B est `96573e9` et comprend le changement de fiche `d2c90b6`. Les sources et le banc du premier binaire de référence ont été reconstruits à partir de 507 fichiers aux empreintes identiques. Les six essais, en ordre **A / B / B / A / A / B**, utilisent les produits déjà compilés sur le même simulateur pendant un créneau réservé. Les paramètres thermiques rapportés sont nominaux. Les données suivantes concernent ces deux révisions.

| Parcours | Ouvertures par version | Titre A → B | Focus Lecture A → B | Plus long intervalle entre images A → B |
| --- | ---: | ---: | ---: | ---: |
| Première fiche | 3 | 297 → 294 ms | 377 → 373 ms | 125 → 96 ms |
| Même fiche rouverte | 3 | 305 → 292 ms | 379 → 366 ms | 101 → 77 ms |
| Navigation répétée entre deux films | 9 | 303 → 293 ms | 384 → 370 ms | 117 → 79 ms |

Le titre visible par XCTest et le focus natif donnent deux latences distinctes. La dernière colonne prend le maximum observé par le lien d’affichage de l’application. La fixture écarte les affiches distantes pour cette mesure à grande échelle. Le banc de décodage ci-dessous les couvre séparément.

Le binaire de branche a également passé un parcours télécommande en Fluide sur sa fixture de films avec synopsis et favoris. Le verre, les mouvements et l’aperçu automatique sont désactivés pour ce modèle. Le fond Orbite et la bordure simple sont conservés. Le parcours ouvre la fiche plein écran, visite les favoris, ferme le panneau et rend le focus à la pochette d’origine. Ce contrôle fonctionnel est distinct des 30 chronométrages.

Une première campagne en deux séries, avec d’autres builds sur le Mac, donnait 1 020 → 1 795 ms jusqu’au bouton à froid et 782 → 1 346 ms à chaud. La dispersion était forte, avec un essai à 4 376 ms. L’alternance au calme sert de référence pour la comparaison. L’ancien chiffre relevé sur l’Apple TV « Chambre » provient d’une autre campagne.

## Métadonnées et première image exploitable

Le banc Mac appelle le véritable `IPTVLibrary.info(for:)`, annule une requête déjà partie, puis contrôle le synopsis, la relecture depuis le disque après recréation de la bibliothèque et le nombre d’appels au fournisseur en mémoire. Un serveur temporaire limité à la boucle locale envoie la même image JPEG 1920 × 1080 sous une adresse distincte par essai. Le chargeur HD de l’application doit produire les pixels et retrouver le même objet décodé à la deuxième demande.

| Mesure médiane de trois essais | Référence | Branche |
| --- | ---: | ---: |
| Récupération du synopsis auprès du fournisseur en mémoire | 0,323 ms | 0,306 ms |
| Synopsis déjà présent en mémoire | 0,001 ms | 0,004 ms |
| Synopsis conservé sur le disque | 0,095 ms | 0,101 ms |
| Réception et décodage du JPEG à sa première demande | 14,231 ms | 14,099 ms |
| Réutilisation des pixels décodés | 0,007 ms | 0,009 ms |

Les valeurs en microsecondes caractérisent ce processus de test. L’enrichissement réel dépend de la latence du fournisseur. Le délai jusqu’aux pixels décodés exclut le passage au compositeur et à la dalle du téléviseur. Dans le produit, les données déjà disponibles sont rendues dès l’ouverture. Une demande distante conserve son délai d’annulation de 160 ms et vérifie l’identité de la fiche, du profil et de la source avant de publier sa réponse.

## Mémoire

L’empreinte de processus médiane au début du parcours, au pic échantillonné puis trois secondes après le retour au catalogue passe de **170,2 / 182,4 / 175,5 Mio** à **185,2 / 193,4 / 187,9 Mio**. Le niveau de repos après cinq fiches augmente de 12,4 Mio entre les deux révisions. Une partie de l’écart est déjà présente avant la première ouverture. La différence entre début et repos est de 5,3 Mio sur la référence et de 2,7 Mio sur la branche.

Dans des passages distincts du chronométrage, l’outil système `leaks` a signalé 5 allocations inaccessibles totalisant 160 octets sur la référence après cinq fiches. Sur la branche, il en a signalé 3 après la première fiche (112 octets), puis 6 après cinq fiches (208 octets) sur un autre lancement. Une capture complémentaire avec les piles d’allocation activées rapporte 240 octets. Un contexte de closure de 48 octets provient de l’initialisation unique de SwiftUI et DesignLibrary. Deux allocations de 48 octets remontent au chargement d’images binaires du runtime Objective-C. Les trois blocs de 32 octets restants n’ont pas de pile exploitable. Cette observation courte laisse ouverte la qualification des sessions longues sur appareil.

## Reproduire

- `bash scripts/test-list-refresh.sh --fiches` exerce le fournisseur en mémoire et utilise le JPEG local. Il vérifie annulation, mémoire, disque et pixels sans compte fournisseur.
- `python3 scripts/test-tvos-display-performance.py --simulator --sim-device "Dock IPTV fiches F21" --force-machine AppleTV5,3 --detail-openings --samples 3 --keep-products --liste "$LISTE" --sources "$SOURCES" --output "$RESULTATS"` prépare la fixture et conserve son bundle et son pilote XCTest. Fournir le même jeu synthétique de P1 et un dossier de résultats neuf pour chaque révision.
- Pour une alternance sans compilation, relancer `testRepeatedFilmDetailOpenings` avec `xcodebuild -xctestrun` et `test-without-building` sur les deux dossiers `Products` conservés. Transmettre `TEST_RUNNER_FLUX_PERF_LISTE` vers une nouvelle copie de la même liste synthétique accessible au simulateur (le banc efface sa copie en fin de parcours), désinstaller uniquement les deux bundles de qualification entre lancements et garder le même simulateur. Les journaux portent les marqueurs `TV_DETAIL_OPEN`. Les fichiers `pacing-detail-*.json` du cache de l’app donnent les mesures de mémoire et d’affichage.
