# Dock IPTV Rust pour tvOS

Le code applicatif et l’outil d’assemblage sont en Rust. UIKit, AVKit, AVFoundation, Security et le décodeur tiers VLCKit sont appelés avec leur ABI native arm64. La version d’essai utilise son propre identifiant `com.m4d135.FluxIPTV.RustTV`. Elle ne lit pas le trousseau de la version historique.

## Construire

Depuis `tvos/` sur macOS Apple Silicon, avec Xcode et les SDK tvOS installés, utiliser le même VLCKit 4 que le projet d’origine. La version testée correspond à [VLCKit 4.0 du 9 novembre 2026](https://download.videolan.org/cocoapods/unstable/VLCKit-4.0-20261109-1916.zip), SHA-256 de l’archive `1fec7232f88e706f44d9a015133e08d742166eb2666cb44915c9f570bf339463`. Réutiliser le XCFramework local si disponible. Les structures et sélecteurs de ce lecteur ne sont pas compatibles avec VLCKit 3.

```sh
rustup target add aarch64-apple-tvos aarch64-apple-tvos-sim
export VLCKIT_XCFRAMEWORK="/chemin/vers/VLCKit.xcframework"
mkdir -p ../build/tvos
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

Le contrôle de lecture écrit `PASS lecture` à partir de cinq secondes, puis revient à la fiche. Arrêter la commande de console après le retour. Reprendre la dernière commande en ajoutant `--vlc` pour le second moteur. Ajouter aussi `--test-controls` pour exercer le recalage manuel et le filtre d’image pendant douze secondes. Terminer avec `xcrun simctl uninstall "$SIM_TV" "$app"` puis `xcrun simctl shutdown "$SIM_TV"`.

Le profil HD et la règle de suspension du filtre se testent sans simulateur, avec des compteurs synthétiques.

```sh
mkdir -p ../build/tvos
rustc --edition 2021 --test src/quality.rs -o ../build/tvos/quality
../build/tvos/quality
```

## Utiliser l’application

- Entrer l’URL M3U ou le serveur Xtream avec les identifiants. Préférer HTTPS. L’accès HTTP reste autorisé pour les fournisseurs qui l’imposent. Le trousseau local peut retenir une source. Les préférences n’enregistrent que des empreintes pour les favoris, l’historique et les positions.
- Filtrer le catalogue par type, groupe ou mots. Ouvrir une série pour consulter ses épisodes. Sur une chaîne, le guide demande d’abord la grille Xtream de la chaîne, puis utilise XMLTV si nécessaire. Le replay dépend des droits et des dates annoncées par la source.
- Le mode automatique privilégie VLC pour plusieurs conteneurs dont MKV et TS. Un échec de démarrage ou une absence de vidéo après 22 secondes autorise une tentative avec l’autre lecteur.
- AVPlayer utilise les commandes système. Sous VLC, Lecture/Pause suspend la lecture, les flèches horizontales déplacent de 15 secondes, le centre recale une vidéo navigable sur sa position, Haut change de piste audio et Bas de sous-titres. Menu quitte la vidéo. Les réglages VLC proposent un décalage sonore de ±3 secondes par pas de 50 ms et une légère hausse du contraste et de la saturation, désactivée par défaut.
- Si le filtre est actif, VLC le suspend pour la lecture en cours après deux périodes consécutives de deux secondes avec au moins six images perdues et 20 % de pertes chacune. Le contrôle laisse trois secondes de stabilisation après le démarrage, une pause, un déplacement ou une remise à zéro des compteurs. La préférence reste disponible pour la vidéo suivante. Seul le réglage de l’utilisateur définit un éventuel décalage audio.
- Le contrôle automatique de la vidéo à la demande cible l’Apple TV HD. AVPlayer compare les horodatages des images au temps du lecteur. VLC mesure les images présentées et perdues et l’activité audio. Ce dernier contrôle détecte surtout les gels. Une image erronée dotée d’un horodatage plausible peut lui échapper. L’Apple TV 4K conserve la lecture ordinaire. Le drapeau de simulation ne change pas la puissance du matériel.

La mire silencieuse vérifie le rendu vidéo et la navigation. Elle ne permet pas de mesurer la synchro son/image, le décodage 4K ni les performances du boîtier Chambre. Les sources réelles, les pistes multilingues et les commandes de la télécommande physique restent à tester. Ce prototype ne garantit pas la parité avec l’ancienne interface et ses intégrations.

Les icônes et la déclaration de confidentialité proviennent du projet historique. La mire reprend `Tests/Native/Fixtures/trailer.mp4`. La licence du lecteur VideoLAN est fournie dans `VLCKit-LGPL.txt`. La bibliothèque est liée dynamiquement.
