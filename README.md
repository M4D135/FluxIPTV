# Dock IPTV · port Rust

Ce candidat expérimental peut cohabiter avec les applications historiques. La branche locale `fix/android-catalogue-tvos-hd` conserve le code, les tests, les outils de distribution et les avis de licences de la référence `b6b76be`. Les comptes et les données de cette version restent séparés. Aucune migration automatique.

## Ouvrir la version ordinateur

La démo « Tester le lecteur avec une mire » fonctionne sans compte. Pour ouvrir une liste, déposer le fichier M3U sur la fenêtre ou entrer un lien. Pour Xtream, utiliser le lien de liste complet ou entrer le serveur et les identifiants. Préférer HTTPS. L’adresse de la source reste en mémoire pendant la session. Le catalogue précédent reste utilisable quand une actualisation échoue.

Cliquer sur un titre pour consulter sa fiche, ses épisodes ou sa grille. Le guide dépend du fournisseur. Les programmes disponibles en rattrapage proposent « Revoir ». Les liens directs de bandes-annonces utilisent le lecteur. Les liens YouTube s’ouvrent dans le navigateur sur demande. Le menu du profil sépare favoris, positions et réglages. Les données persistent dans `Dock IPTV Rust/profiles.json` sous le répertoire des données utilisateur. Un fichier invalide suspend la sauvegarde pour le préserver.

Espace met la lecture en pause. Les flèches déplacent de quinze secondes. R recale une vidéo navigable sur le temps du lecteur. F bascule en plein écran et Échap revient au catalogue. « Pistes et réglages » donne accès au son, aux sous-titres, au décalage audio, à la vitesse, au contraste des vidéos de basse définition et à la minuterie. « Diagnostic » affiche les compteurs du décodeur.

## Construction et vérification

Utiliser Rust stable et Cargo. L’espace de travail regroupe le SDK `dock-iptv-sdk`, `core` pour les sources et programmes, `playback` pour l’historique et les décisions de récupération, et le client `desktop`. Les cibles des téléviseurs et du navigateur ont leurs propres manifestes et verrous Cargo pour isoler les SDK et les options de compilation.

```sh
export CARGO_TARGET_DIR="$PWD/build/cargo"
cargo test --locked --workspace
cargo test --locked -p dock-core --no-default-features
cargo run --locked -p dock-playback --example recovery
cargo run --locked --release -p dock-iptv -- --verify-playback
cargo run --locked --release -p dock-iptv
```

Le test de lecture décode la mire H.264 du projet puis se repositionne à 64 secondes. La mire est silencieuse. Les scénarios de blocage audio/vidéo utilisent des compteurs simulés. Ils vérifient les limites de récupération et les délais de stabilisation. Seule une lecture avec du son sur le matériel concerné permet de vérifier un décalage réel.

Le lecteur ordinateur charge dynamiquement libVLC 3. Sur macOS, l’outil d’assemblage utilise `VLCKIT_FRAMEWORK`, ou à défaut le framework local de FluxIPTV. Le ZIP contient le framework et sa licence LGPL. La signature ad hoc convient aux essais locaux. Le binaire n’est pas notarié.

```sh
cargo build --locked --release -p dock-iptv
rustc --edition 2021 desktop/package.rs -o build/package-mac
build/package-mac build/Dock-IPTV-Rust.zip
```

Les chemins de chargement Windows et Linux prévoient VLC 3 dans Program Files ou libvlc.so.5 sur le système. Ces deux configurations restent à valider.

- [Android TV](android/README.md) utilise NativeActivity et VideoView. Son test hôte se lance avec `cargo test --locked --manifest-path android/Cargo.toml --lib`.
- [Apple TV](tvos/README.md) utilise AVPlayer et VLCKit 4. La politique de filtre peut se tester sans appareil avec `rustc --edition 2021 --test tvos/src/quality.rs -o build/quality && build/quality`.
- [Navigateur](web/README.md) utilise Rust compilé en WebAssembly et le lecteur du navigateur. Les règles d’accès aux sources et les codecs du navigateur s’appliquent.

## Périmètre

Les sources applicatives et les outils d’assemblage développés dans cette branche sont en Rust. Les manifestes, les ressources, le balisage web, les liaisons WebAssembly générées, le système et les décodeurs externes gardent leur format ou leur langage. La mire et les éléments graphiques proviennent du projet d’origine. Les licences VLCKit sont fournies dans les dossiers des clients concernés.

Le port ne reproduit pas encore tous les comportements historiques. Entre autres, la personnalisation du dock et les thèmes, les contrôles parentaux, les sauvegardes interplateformes, les intégrations de métadonnées et d’illustrations, les mises à jour et les outils de distribution restent incomplets ou absents. Les fonctions diffèrent selon les clients. Ce candidat doit rester séparé de la version utilisée au quotidien.
