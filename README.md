# Dock IPTV · Port Rust

La branche locale `port/dock-iptv-parite` reprend le port initial `7c922f0` et les tests de comportement acceptés par Nanolize. La référence historique `b6b76be` reste disponible sur `fix/android-catalogue-tvos-hd`. Les paquets Rust ont leurs propres identifiants. Les profils et comptes de la version historique restent séparés.

## Essayer sur ordinateur

Ouvrir « Découvrir Dock IPTV » pour naviguer dans le catalogue local du banc de tests Swift. Il contient 24 chaînes, 12 films et une série. Toutes les lectures de démonstration utilisent la même mire silencieuse de deux minutes. L’option `--demo` isole les profils pendant l’essai. L’option `--verify-playback` contrôle la sortie du décodeur et le déplacement vers la 64e seconde.

- Déposer une liste M3U sur la fenêtre ou ouvrir Réglages › Sources. Xtream accepte une URL de liste ou un serveur avec ses identifiants. Préférer HTTPS. Une actualisation manquée conserve le dernier catalogue valide.
- La mémorisation est facultative. Le trousseau macOS, Credential Manager sous Windows ou le service de secrets Linux via `/usr/bin/secret-tool` conservent la source et la clé du catalogue local. Le catalogue est compressé puis chiffré avec AES-GCM. Un coffre indisponible empêche la mémorisation.
- Le clic droit sur une vignette donne accès aux listes, aux favoris et à la fiche. Les informations, le guide et le rattrapage dépendent de la source. Une bande-annonce YouTube s’ouvre sur demande dans le navigateur.
- Le menu du profil se trouve dans Réglages. Réglages › Bibliothèque donne accès aux profils enfants, aux listes, à l’historique et à la sauvegarde v1. Créer le code parental avant l’import d’un enfant. Associer explicitement l’alias de source. L’import crée de nouveaux profils. Les références absentes ou ambiguës sont ignorées.
- Les profils et la progression sont enregistrés dans `Dock IPTV Rust/household.json` sous le dossier des données utilisateur. Ils ne sont pas chiffrés. Une erreur de lecture suspend les écritures. Les anciens profils du premier port Rust sont lus à la première ouverture.
- Tab et Maj+Tab parcourent les zones du catalogue. Les flèches déplacent la sélection, Entrée ouvre et Échap revient en arrière. Maintenir Échap ramène à l’accueil. Les icônes du dock peuvent être déplacées.
- Espace suspend le lecteur. F bascule le plein écran, M coupe le son, R recale une vidéo navigable. Les flèches gauche et droite déplacent la lecture de quinze secondes. En direct, haut et bas changent de chaîne, gauche ouvre la liste.

## Dock d’origine et Liquid Glass

Dans **Réglages → Dock → Style du dock**, sélectionner **Liquid Glass**. Revenir à **Thème d’origine** restaure le choix précédent. Sur le bureau, la taille et la loupe Liquid Glass se règlent séparément du thème. La sélection suit le pointeur, les icônes voisines s’écartent et la pastille noire indique la rubrique ouverte. Le dock peut se placer sur les quatre bords dans les rubriques. L’accueil garde le dock en bas. Le réglage de réduction des animations coupe la loupe. Le rendu de bureau est calculé dans Rust avec les pictogrammes AppKit sur Mac et un reflet du fond. Les réglages du dock système restent inchangés.

En direct, l’aperçu apparaît dans la vignette après une seconde sur un profil neuf. Réglages → Vidéo permet de l’arrêter ou de choisir un autre délai. L’ouverture du même flux reprend la session VLC de la vignette. Le test `--verify-playback` vérifie le changement de position et le passage de la vignette au lecteur sur une mire locale.

Sur la fiche d’un film, cliquer sur le boîtier ou appuyer sur R le retourne. Le glisser horizontalement le fait pivoter et le glisser verticalement l’incline. Les titres antérieurs à 2000 utilisent un boîtier VHS quand une année est connue. Le verso reprend le titre et le résumé. La vidéo incrustée au dos et les étuis de collection du moteur 3D d’origine restent à porter.

## Compiler et contrôler

Utiliser la version stable de Rust, Cargo et un dossier commun pour les compilations. Les tests ne demandent aucun abonnement.

```sh
export CARGO_TARGET_DIR="$PWD/build/cargo"
cargo test --locked --release --workspace
cargo test --locked --release -p dock-core --no-default-features
cargo clippy --locked --release --workspace --all-targets -- -D warnings
cargo build --locked --release -p dock-iptv
```

Le workspace comprend le moteur, le SDK, le moniteur de lecture et le client de bureau. Les 18 fichiers de contrôle Nanolize sont sous `tests/nanolize_contracts`. Les empreintes de 28 sorties de scénarios proviennent de la référence Rust `c4f134a`. Le pilote `tests/contract.rs` les compare sans imprimer d’URL. Les clients pour téléviseurs et navigateur possèdent leurs propres manifestes et instructions.

- [Android TV](android/README.md)
- [Apple TV](tvos/README.md)
- [Navigateur WebAssembly](web/README.md)

Sur macOS Apple Silicon, fournir VLCKit 3 via `VLCKIT_FRAMEWORK` ou l’application FluxIPTV déjà installée. Le ZIP contient le framework et sa licence LGPL. Sa signature ad hoc est destinée aux essais locaux. Il n’est pas notarié.

```sh
rustc --edition 2021 desktop/package.rs -o build/package-mac
build/package-mac build/Dock-IPTV-Rust.zip
```

Windows x64 cherche libVLC 3 dans le répertoire de l’application ou dans Program Files/VideoLAN/VLC. Linux x64 cherche libvlc.so.5 sur le système ou dans ../lib. Installer les modules VLC correspondants. Les exécutables compilés sur un autre système nécessitent des essais sur le système cible.

## Comparer les interfaces

Les captures Mac sont rendues par l’application Rust sur les données du banc de test historique. Les identifiants des écrans vont de 0 à 6 dans l’ordre du dock. Ajouter `detail`, `back`, `live` ou `play` pour ouvrir la fiche, le dos du boîtier, l’aperçu direct ou la mire. `glass-1` place la loupe du dock Liquid Glass sur la deuxième icône. La commande de comparaison exige les mêmes dimensions et conserve tous les pixels, y compris les horloges. Elle calcule l’écart moyen absolu et quadratique RVB.

```sh
build/cargo/release/dock-iptv --preview build/accueil.png 0
build/cargo/release/dock-iptv --preview build/film.png 2 detail
build/cargo/release/dock-iptv --preview build/dock.png 0 glass-1
cargo run --release --locked -p dock-iptv --example compare -- original.png build/accueil.png
```

Le rendu change selon les polices système, la définition, les couleurs, la mise à l’échelle et le survol. Seul macOS emploie les symboles système AppKit. Les éléments de démonstration de `desktop/assets/demo` proviennent des fonctions de dessin de `Tests/Native/CatalogUISmoke.swift` dans le dépôt d’origine. Ce sont des logos et affiches individuels. Chaque écran est dessiné par le programme.

## Limites du candidat

La migration reste partielle. Les écarts incluent les jaquettes et boîtiers 3D, des animations, la navigation et la saisie sur téléviseur, la localisation, le mode souris, des sources de métadonnées et de bandes-annonces, certains paramètres des moteurs de lecture, la compatibilité des sauvegardes avancées et les mises à jour intégrées. Les parcours de publication et tous les anciens tests n’ont pas été portés. Une mire silencieuse ne permet pas de mesurer la synchro image-son du film de l’utilisateur.

Le code applicatif du candidat est en Rust. Les frameworks et décodeurs externes, les ressources, les gabarits HTML et CSS, le démarrage et les liaisons WebAssembly, les dépendances vidéo du navigateur et les ponts Android ont leurs propres formats ou langages. La présence de dépendances non Rust est nécessaire à ces paquets.
