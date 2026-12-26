# Dock IPTV pour navigateur

Le client se distribue comme un fichier HTML unique à ouvrir localement. Le Rust compilé en WebAssembly pilote le DOM et le lecteur vidéo HTML5. Le HTML et le CSS décrivent l’interface et la mire animée. Le JavaScript de liaison est généré par wasm-bindgen. Le gabarit contient un seul appel de démarrage.

## Utilisation

Ouvrir une liste M3U locale ou coller une adresse M3U publique ou signée. Une liste locale doit référencer des flux par adresse HTTP ou HTTPS absolue. La limite d’import est de 48 Mio. Les requêtes du navigateur vers les listes en ligne nécessitent des autorisations CORS adaptées. Un fichier M3U téléchargé manuellement peut aussi être ouvert directement.

Les flèches déplacent la sélection, Entrée active un bouton, Page précédente et Page suivante changent de page, / ouvre la recherche, F bascule le favori du titre en cours et Échap arrête la lecture. Seuls les identifiants opaques des favoris sont gardés dans le stockage local du navigateur si celui-ci le permet.

La mire fonctionne hors connexion. La lecture des flux requiert un accès à leur serveur et la prise en charge native du format par le navigateur, notamment pour HLS. Les listes Xtream au format M3U via get.php fonctionnent selon ces mêmes conditions. Cette interface n’expose pas les API Xtream, le guide et le replay du client natif.

## Construire depuis web/

La cible Rust wasm32-unknown-unknown, la commande base64 et le binaire wasm-bindgen 0.2.130 doivent être disponibles.

```sh
export CARGO_TARGET_DIR="$(cd .. && pwd)/build/cargo"
mkdir -p ../build/web
cargo build --locked --target wasm32-unknown-unknown --release -j 2
wasm-bindgen --target no-modules --no-typescript --out-dir ../build/web "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/dock_web.wasm"
rustc --edition 2021 pack.rs -o ../build/web/pack
../build/web/pack ../build/web ../build/web/Dock-IPTV-Rust-Web.html
```

Ouvrir le fichier généré dans un navigateur moderne, sans serveur. Le message « Lecteur prêt » confirme que le module embarqué a démarré.

Pour vérifier l’import avec un fichier en mémoire, les caractères spéciaux, la navigation, la recherche accentuée, les favoris et le retour à la mire, ajouter `--features smoke` à la commande Cargo. Utiliser un profil temporaire distinct, car l’autotest écrit un favori fictif. La page affiche « Autotest Web réussi » à la fin. Refaire la construction sans cette option pour la distribution.
