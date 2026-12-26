# Dock IPTV pour navigateur

Depuis le dossier de travail, ouvrir `outputs/parite/Dock-IPTV-Web.html` dans un navigateur moderne. Aucun serveur local n’est nécessaire. Dans **Réglages → Sources**, lancer **Catalogue local de démonstration** pour tester sans abonnement. La vidéo de démonstration est une mire muette.

## Ce que contient le fichier

Le code applicatif Rust compilé en WebAssembly pilote l’interface, le catalogue, les profils et le lecteur. Le fichier contient le HTML, le CSS historique, les icônes SVG, les fonds, les thèmes du dock, la mire, le module Wasm, les liaisons JavaScript générées par wasm-bindgen et leur appel de démarrage.

Le paquet complet contient aussi **deux bibliothèques JavaScript tierces conservées telles quelles**, hls.js 1.7.4 et mpegts.js 1.8.2. Elles proviennent du répertoire `web/vendor` de la version de référence b6b76be. L’assembleur vérifie leurs empreintes SHA-256 et incorpore les licences et mentions d’origine, consultables sous **Réglages → Diagnostic**. Aucun CDN n’est nécessaire. En l’absence du troisième argument de l’assembleur, seules les capacités multimédias natives du navigateur sont disponibles.

## Utilisation

- **Sources** accepte un fichier M3U/M3U8, du texte, un lien de liste ou un compte Xtream. Un lien `get.php` complet peut être collé dans le champ serveur Xtream. Le chargement gère l’annulation, la comparaison des mises à jour et les listes de chaînes, films et séries. Une disparition de plus de la moitié des titres demande confirmation.
- **Catalogue** propose les catégories, filtres de pays et de langues, la recherche sans accents, les critères de genre, durée, année, personne ou visionnage et les versions alternatives. La grille virtuelle prend en charge les deux axes. Les paramètres du dock permettent de modifier ordre, apparence, position et raccourcis.
- **Réglages → Dock → Style → Liquid Glass** sélectionne une barre transparente et des icônes sombres à pictogramme coloré. La loupe suit le pointeur et garde la touche visée en place. Elle fonctionne aussi au clavier. Le réglage normal atteint ×1,75 au centre, le réglage fort ×2. Désactiver l’agrandissement ou réduire les animations conserve la barre sans effet de loupe. Le style par défaut reste Verre.
- **Direct** ouvre la chaîne. Le bouton du guide donne accès au programme et aux replays disponibles. Les données proviennent du fournisseur ou d’un guide XMLTV explicite. L’aperçu TV muet se règle dans **Graphismes**. Il est désactivé par défaut et se ferme avant le démarrage du lecteur principal.
- **Films et séries** gère les fiches du fournisseur, corrections manuelles, bandes-annonces fournies, recherche manuelle par identifiant TMDB, saisons, suivi et enchaînement. La minuterie fonctionne en minutes ou en nombre d’épisodes. Les aperçus de la barre de lecture sont issus d’images déjà décodées et restent en mémoire durant la lecture.
- **Lecteur** permet de choisir moteur, volume, pistes disponibles, sous-titres, qualité HLS, format, vitesse et filtres d’image. Les seuils de démarrage, d’interruption et de reconnexion sont réglables. Le lecteur suit les images perdues, les blocages et l’écart entre l’horodatage des images affichées et l’horloge du média. Il peut suspendre le filtre, recaler ou rouvrir le flux. Le diagnostic exporté ne contient ni URL, ni nom de chaîne, ni identifiants.
- **Profils et bibliothèque** gère les favoris, dossiers, collections, règles automatiques, historique, reprises, masquage, mode sans spoilers, profils enfants et autorisations explicites. Le code parental est local. Une sauvegarde personnelle `dockiptv-personal-library` v1 s’importe après aperçu et choix explicite de la source à rattacher. Elle exclut les comptes, le code parental et les paramètres propres à l’appareil.

Les flèches et Entrée naviguent. Début, Fin et Page précédente ou suivante parcourent la grille. Échap revient en arrière. Ctrl ou Cmd + F ouvre la recherche. Dans le lecteur, Espace commande la pause, les flèches horizontales le saut, les verticales le volume, F le plein écran et M le son. Les affectations sont personnalisables sous **Télécommande**. Les fragments `#accueil`, `#direct`, `#films`, `#series`, `#recherche`, `#favoris`, `#reglages` et `#demo` permettent aussi la navigation.

## Données locales et limites

L’import d’une liste est limité à 48 Mio. Les URL de flux doivent être absolues et utiliser HTTP ou HTTPS. Les appels à une API, au guide ou à une liste distante requièrent un serveur acceptant les requêtes du navigateur, y compris les règles CORS en contexte `file://`. Utiliser l’adresse finale pour ces requêtes, les redirections sont refusées. Les réglages visuels, profils et références de lecture restent dans le stockage local. Les quatre emplacements facultatifs pour les sources utilisent IndexedDB et une clé AES-GCM Web Crypto non exportable, avec une limite de 64 Mio par catalogue sérialisé. Toute personne ayant accès à ce profil du navigateur peut rouvrir une source mémorisée. Les politiques du navigateur, l’emplacement du fichier HTML et la navigation privée peuvent modifier la disponibilité de ce stockage.

Le navigateur et la machine déterminent les codecs, pistes, fenêtres de retour en arrière et possibilités de lecture automatique. Les filtres sont des traitements CSS et SVG. L’horloge du média ne mesure pas directement le signal sonore. Les essais ne prouvent pas la synchronisation sur un fournisseur réel ou un appareil Apple TV. Le client ne réimplémente pas les fonctions propres aux applications natives, les mises à jour de la plateforme ni toute la recherche externe de bandes-annonces, portraits et métadonnées de la version historique. Les contrôles et les traductions secondaires peuvent différer.

## Construire

Depuis `parite/web`, utiliser Rust avec la cible `wasm32-unknown-unknown`, wasm-bindgen CLI **0.2.130**, `base64` et `shasum`. Les commandes supposent les dépendances Cargo disponibles localement. Adapter `old` pour une autre copie de la référence.

```sh
export base="$(cd ../.. && pwd)"
export old="$base/nanolize-runs/dock/state/input/9def6735/dock"
export out="$base/outputs/parite"
export logs="$base/work/parite/web"
export CARGO_TARGET_DIR="$base/parite/build/cargo"
mkdir -p "$logs/build" "$out"
rustc --edition 2021 pack.rs -o "$logs/build/pack"

construire_dock_web() {
  destination="$1"
  shift
  cargo build --locked --offline --target wasm32-unknown-unknown --release -j 2 "$@" &&
  wasm-bindgen --target no-modules --no-typescript --out-dir "$logs/build" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/dock_web.wasm" &&
  "$logs/build/pack" "$logs/build" "$destination" "$old/web"
}

construire_dock_web "$out/Dock-IPTV-Web.html"
```

## Vérifier

Depuis le même terminal, avec un profil de navigateur temporaire réservé aux essais, la variante **smoke** crée uniquement des données fictives. Son résultat est indiqué par `data-check="pass"` sur le corps de la page. La distribution finale doit être reconstruite sans l’option.

```sh
cargo test --locked --offline --release --lib -j 2
cargo clippy --locked --offline --target wasm32-unknown-unknown --release \
  --all-features -j 2 --no-deps -- -D warnings
rustfmt --check --edition 2021 src/*.rs pack.rs
construire_dock_web "$logs/build/smoke.html" --features smoke
construire_dock_web "$out/Dock-IPTV-Web.html"
```

Le dossier de travail de cette évaluation conserve les scripts de pilotage Chrome hors du code applicatif, dans `work/parite/web/tools`. Ils nécessitent Chrome sur macOS, Node.js, Playwright Core et pngjs. Pour répéter ces essais dans ce dossier avec les variables précédentes, conserver aussi la sauvegarde fictive `work/parite/synthetic.json` et la référence originale. La réinstallation des dépendances de test peut nécessiter un accès au registre npm.

```sh
npm ci --prefix "$logs/tools" --ignore-scripts --no-audit --no-fund
for suite in smoke cancel flows playback viewport liquid reference after series after-series metrics
do
  node "$logs/tools/$suite.cjs" || break
done
```

Les scénarios bloquent les requêtes externes. Le test de lecture répond en mémoire aux URL de `test.invalid` avec un catalogue fictif et les vidéos de test locales. Le test de navigation vérifie une liste synthétique de 30 000 titres, son stockage, les profils et la navigation clavier. La comparaison d’images porte sur les écrans de démonstration à 1 440 × 900 pixels. L’ancienne application nécessite l’autorisation des imports de modules locaux dans le navigateur isolé. Le paquet Rust est ouvert directement, sans cette option. Les captures de lecture et du panneau de liste sont fournies à titre indicatif, hors mesure, car la vidéo de démonstration de la référence ne démarre pas dans cette configuration.
