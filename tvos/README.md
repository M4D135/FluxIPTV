# Dock IPTV Rust pour tvOS

Le code applicatif et l’outil d’assemblage sont en Rust. UIKit, AVKit, AVFoundation, Security et le décodeur tiers VLCKit sont appelés avec leur ABI native arm64. La version d’essai utilise son propre identifiant `com.m4d135.FluxIPTV.RustTV`. Elle ne lit pas le trousseau de la version historique.

## Construire

Depuis `tvos/` sur macOS Apple Silicon, avec Xcode et les SDK tvOS installés, utiliser le même VLCKit 4 que le projet d’origine. La version testée correspond à [VLCKit 4.0 du 9 novembre 2026](https://download.videolan.org/cocoapods/unstable/VLCKit-4.0-20261109-1916.zip), SHA-256 de l’archive `1fec7232f88e706f44d9a015133e08d742166eb2666cb44915c9f570bf339463`. Réutiliser le XCFramework local si disponible. Les structures et sélecteurs de ce lecteur ne sont pas compatibles avec VLCKit 3.

```sh
rustup target add aarch64-apple-tvos aarch64-apple-tvos-sim
export VLCKIT_XCFRAMEWORK="/chemin/vers/VLCKit.xcframework"
mkdir -p ../build/tvos ../build/cargo
export CARGO_TARGET_DIR="$(cd ../build/cargo && pwd)"
cargo test --locked
rustc --edition 2021 package.rs -o ../build/tvos/package
../build/tvos/package sim
../build/tvos/package device
```

Le simulateur reçoit une app signée ad hoc. L’archive pour matériel réel est `../build/tvos/appletvos/Dock-IPTV-Rust-tvOS.ipa`, pour tvOS 17 ou plus récent. La signature et le profil de provisionnement de développement restent nécessaires avant installation. L’outil ne publie et n’installe rien.

## Vérification hors ligne

Choisir un simulateur tvOS de test et définir `SIM_TV` avec son UDID. Utiliser un simulateur sans installation existante de ce prototype. La mire et les données de démonstration sont locales.

```sh
app=com.m4d135.FluxIPTV.RustTV
xcrun simctl boot "$SIM_TV"
xcrun simctl bootstatus "$SIM_TV" -b
xcrun simctl install "$SIM_TV" ../build/tvos/appletvsimulator/Payload/DockTV.app
xcrun simctl launch "$SIM_TV" "$app" --demo
xcrun simctl launch --terminate-running-process "$SIM_TV" "$app" --test-guide
xcrun simctl launch --terminate-running-process "$SIM_TV" "$app" --test-settings
xcrun simctl launch --terminate-running-process --console "$SIM_TV" "$app" --test-video --simulate-hd
```

Le contrôle de lecture écrit `PASS lecture` à partir de cinq secondes, puis revient au bureau. Arrêter la commande de console après le retour. Reprendre la dernière commande en ajoutant `--vlc` pour le second moteur. Ajouter aussi `--test-controls` pour exercer le recalage manuel et le filtre d’image pendant douze secondes. Terminer avec `xcrun simctl uninstall "$SIM_TV" "$app"` puis `xcrun simctl shutdown "$SIM_TV"`.

Les autres scénarios utilisent les mêmes vues et les mêmes lecteurs que le client. Les options de test injectent un catalogue fictif, choisissent une position de départ ou exercent des actions.

| Argument | Vérification |
|---|---|
| `--test-path` | Favoris, épinglage, navigation par saison, guide et apparence |
| `--test-focus` | Contrôle du véritable élément focalisé par UIKit, de l’accueil à la fiche, aux réglages, aux saisons et aux épisodes |
| `--test-zap` | Ouverture de la liste, choix de catégorie, changement de chaîne et retour |
| `--test-zapping-list` | Affichage de la liste superposée à la lecture de la mire locale |
| `--test-video --test-engine --simulate-hd` | Passage d’AVPlayer à VLC puis retour à AVPlayer, avec mesure du temps repris |
| `--test-channels`, `--test-films`, `--test-series`, `--test-title`, `--test-search` | Choix d’un écran de catalogue |
| `--test-appearance`, `--test-connect`, `--test-settings` | Choix d’un écran de réglage |
| `--test-nodock` | Masquage du dock dans les catalogues |
| `--test-glass` | Activation, désactivation et retour au dock Liquid Glass par le réglage de profil |
| Avec `--test-glass`, ajouter `--glass-settings`, `--glass-edge` ou `--glass-browse` | Écran du réglage, dock latéral ou dock actif dans le catalogue |
| Avec `--test-glass`, ajouter `--glass-max` ou `--test-focus` | Loupe à son maximum ou parcours du focus de tvOS |
| Avec `--test-glass`, ajouter `--simulate-hd` ou `--glass-static` | Variante allégée HD ou simulation des réductions de mouvement et de transparence |

Le profil HD et la règle de suspension du filtre se testent sans simulateur, avec des compteurs synthétiques.

```sh
mkdir -p ../build/tvos
rustc --edition 2021 --test src/quality.rs -o ../build/tvos/quality
../build/tvos/quality
```

## Utiliser l’application

- Entrer l’URL M3U ou le serveur Xtream avec les identifiants. Préférer HTTPS. L’accès HTTP reste autorisé pour les fournisseurs qui l’imposent. Le trousseau local accepte seize sources et leurs guides. Le compte Xtream garde le même identifiant stable quand le mot de passe change. Les anciennes références locales sont migrées au chargement du catalogue puis des épisodes.
- L’accueil présente les titres de la destination sélectionnée. Maintenir OK sur une destination pour la déplacer. Dans le catalogue, Lecture/Pause fait le tour des zones. Maintenir Lecture/Pause active le pointeur. Le studio permet de choisir le thème, le décor et l’emplacement du dock.
- Dans **Réglages → Dock**, activer **Liquid Glass** pour retrouver la barre translucide, les icônes sombres à pictogramme coloré, le point de la destination active et la bulle au-dessus de la sélection. La loupe agrandit les voisins et atteint 1,75× au réglage maximal. La désactivation rétablit l’habillage choisi. Le réglage est propre à chaque profil et inactif par défaut.
- Le mode utilise une seule surface de verre native si le système la propose, avec un flou de remplacement sur les anciens systèmes. Sur Apple TV HD la barre est teintée sans flou et la loupe est atténuée sans animation. Les options d’accessibilité de tvOS pour réduire les animations ou la transparence désactivent respectivement les déplacements et le verre translucide.
- Les profils séparent favoris, listes, réglages, historique et positions. Le profil enfant ne peut ouvrir que les titres autorisés par un adulte et la sortie requiert le code parental du trousseau.
- Dans Profils, « Sauvegarder » conserve une copie locale complète des préférences. « Sauvegarde portable v1 » conserve une deuxième copie validée selon le format commun, sans adresse de flux. Ces deux copies restent dans les préférences de cette Apple TV. Le client ne propose pas encore de transfert de fichier entre appareils. Une restauration v1 est refusée lorsque des titres ne correspondent pas à la source ouverte.
- Filtrer le catalogue par type, groupe ou mots. Sur la fiche d’une série, ouvrir les saisons. Le déplacement dans une rangée affiche la saison et le résumé de l’épisode visé. OK ouvre la fiche, Lecture/Pause lance la vidéo. Le bouton d’enchaînement commande la lecture automatique du prochain épisode. Sur une chaîne, le guide demande d’abord la grille Xtream de la chaîne, puis utilise XMLTV si nécessaire. Le replay dépend des droits et des dates annoncées par la source.
- Le mode automatique privilégie VLC pour plusieurs conteneurs dont MKV et TS. Le délai de démarrage et le nombre de tentatives de reprise se règlent dans Réseau. Le lecteur essaie aussi les formats alternatifs proposés pour ce titre. Les coupures rapprochées augmentent temporairement la mémoire tampon.
- AVPlayer conserve ses commandes système pour la vidéo à la demande. Maintenir Lecture/Pause ouvre le bandeau commun aux deux moteurs. Sous VLC et en direct, OK ouvre aussi ce bandeau. Réglages permet de changer de moteur en cours de lecture en conservant la position, même lorsque l’historique est désactivé.
- Sous VLC, Lecture/Pause suspend la lecture et les flèches horizontales déplacent de la durée choisie. Hors du direct, Haut change de piste audio et Bas de sous-titres. En direct, Haut et Bas zappent, Gauche ouvre la liste. Dans cette liste, Haut et Bas sélectionnent une chaîne, Gauche et Droite changent de catégorie. OK lance la chaîne et conserve le volet. Menu ferme le volet ou revient à l’écran précédent. Les réglages VLC proposent un décalage sonore de ±3 secondes par pas de 50 ms et une légère hausse du contraste et de la saturation, désactivée par défaut.
- Si le filtre est actif, VLC le suspend pour la lecture en cours après deux périodes consécutives de deux secondes avec au moins six images perdues et 20 % de pertes chacune. Le contrôle laisse trois secondes de stabilisation après le démarrage, une pause, un déplacement ou une remise à zéro des compteurs. La préférence reste disponible pour la vidéo suivante. Seul le réglage de l’utilisateur définit un éventuel décalage audio.
- Le contrôle automatique de la vidéo à la demande cible l’Apple TV HD. AVPlayer compare les horodatages des images au temps du lecteur. VLC mesure les images présentées et perdues et l’activité audio. Ce dernier contrôle détecte surtout les gels. Une image erronée dotée d’un horodatage plausible peut lui échapper. L’Apple TV 4K conserve la lecture ordinaire. Le drapeau de simulation ne change pas la puissance du matériel.

La mire silencieuse vérifie le rendu vidéo et la navigation. Elle ne permet pas de mesurer la synchro son/image, le décodage 4K ni les performances du boîtier Chambre. Les sources réelles, les pistes multilingues et les commandes de la télécommande physique restent à tester. Les noms et les numéros de chaîne dépendent des données du catalogue. Le numéro affiché dans cette version correspond au rang dans la sélection active. Les rangées de saisons suivent l’ordre des épisodes transmis par le fournisseur. Les captures originales et Rust présentent des écarts. La série dispose de commandes supplémentaires et de rangées paginées. Le lecteur AVKit conserve ses commandes système et le lecteur VLC utilise un bandeau commun. Le guide, les profils, les listes et les dialogues de réglage secondaires utilisent une présentation simplifiée. La version Rust reste en français. L’ancrage des éléments, les effets de focus et les gestes tactiles diffèrent selon les vues. Les parcours du banc Swift ne sont pas tous transposés. Ce prototype ne garantit pas la parité avec l’ancienne interface et ses intégrations.

## Comparer les captures sur macOS

```sh
rustc --edition 2021 -O checks/screens.rs -o ../build/tvos/screens
../build/tvos/screens "/chemin/original" "/chemin/candidat" home.png live.png movies.png
```

Le contrôle exige deux images de mêmes dimensions. Il mesure l’écart absolu moyen des canaux rouge, vert et bleu, l’écart quadratique moyen et la proportion de pixels dont au moins un canal diffère. L’horloge, l’image vidéo, les textes et la sélection comptent dans la mesure. Une faible erreur moyenne ne prouve ni l’identité graphique ni la parité fonctionnelle.

Les icônes, les décors, les packs du dock et la déclaration de confidentialité proviennent du projet historique. La mire reprend `Tests/Native/Fixtures/trailer.mp4`. La licence du lecteur VideoLAN est fournie dans `VLCKit-LGPL.txt`. La bibliothèque est liée dynamiquement.
