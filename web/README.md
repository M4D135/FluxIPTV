# Dock Player pour navigateur 0.2.16 (19)

Avec les sources actuelles, « Vidéo ou M3U » ouvre un fichier vidéo autorisé par le navigateur. La lecture utilise une URL temporaire révoquée au changement de source. Un lien HTTP(S) direct utilise le lecteur réseau.

Depuis le dossier de travail, ouvrir `outputs/equal33/web/Dock-IPTV-Web.html` dans un navigateur moderne. Aucun serveur local n’est nécessaire. Dans **Réglages → Sources**, lancer **Catalogue local de démonstration** pour tester sans abonnement. La vidéo de démonstration est une mire muette.

## Ce que contient le fichier

Le code applicatif Rust compilé en WebAssembly pilote l’interface, le catalogue, les profils et le lecteur. Le fichier contient le HTML, le CSS historique, les icônes SVG, les fonds, les thèmes du dock, la mire, le module Wasm, les liaisons JavaScript générées par wasm-bindgen et leur appel de démarrage.

Le paquet complet contient aussi **deux bibliothèques JavaScript tierces conservées telles quelles**, hls.js 1.7.4 et mpegts.js 1.8.2. Elles proviennent du répertoire `web/vendor` de la version de référence b6b76be. L’assembleur vérifie leurs empreintes SHA-256 et incorpore les licences et mentions d’origine, consultables sous **Réglages → Diagnostic → Diagnostic de lecture**. Aucun CDN n’est nécessaire. En l’absence du troisième argument de l’assembleur, seules les capacités multimédias natives du navigateur sont disponibles.

## Utilisation

- **Sources** accepte un fichier M3U/M3U8, du texte, un lien de liste ou un compte Xtream. Un lien `get.php` complet peut être collé dans le champ serveur Xtream. Le chargement gère l’annulation, la comparaison des mises à jour et les listes de chaînes, films et séries. Après un échec temporaire, les catégories sont redemandées une fois au bout de 500 ms, sauf refus HTTP 429 ou 521. En cas d’actualisation partielle d’un compte Xtream, les anciennes rubriques indisponibles restent affichées. Les autres sont remplacées. Un catalogue partiel mémorisé est redemandé à la prochaine ouverture, sauf en mode manuel. Une disparition de plus de la moitié des titres demande confirmation.
- **Accueil** présente des chaînes du profil, les reprises, une sélection quotidienne, les séries suivies, les collections et les dossiers automatiques en fonction des rubriques activées. En passant sur Recherche, on retrouve les six dernières recherches ayant mené à un titre. Ces termes restent sur ce navigateur, séparés par profil et exclus des sauvegardes. « Effacer l’historique » les supprime aussi.
- **Réglages** reprend les onze pages d’origine. Sur les petits écrans, faites défiler la rangée de rubriques horizontalement. Les flèches permettent de passer d’une rubrique à l’autre puis d’entrer dans son contenu. Pour une liste distante, la fréquence d’actualisation, la dernière date et la commande de mise à jour sont aussi accessibles depuis **Sources**. Les titres Vidéo, Réseau et Bibliothèque s’ouvrent pour afficher les commandes complémentaires. Les préférences des pistes du profil se trouvent sous Audio et sous-titres. Le code parental, l’import et l’export sont accessibles via Profils.
- **Catalogue** propose les catégories, filtres de pays et de langues, la recherche sans accents, les critères de genre, durée, année, personne ou visionnage et les versions alternatives. La grille virtuelle prend en charge les deux axes. Les paramètres du dock permettent de modifier ordre, apparence, position et raccourcis.
- **Organiser** se trouve à côté de **Catégories** dans les rubriques TV, Films et Séries des profils adultes. L’étoile épingle en haut. Les flèches déplacent une catégorie parmi ses voisines visibles du même groupe. **Terminé** referme l’éditeur. **Rétablir l’ordre initial** retire les épingles et les déplacements de cette rubrique, sans modifier le tri des titres ni les filtres. Les choix restent sur ce navigateur, séparés par source, rubrique et profil.
- **Pays et langues** affiche le nombre de titres disponibles dans chaque option. Cochez plusieurs lignes pour cumuler les résultats, puis fermez le menu avec la croix ou en cliquant à côté. La première ligne efface la sélection. Les choix prennent effet dès le clic. Le bouton apparaît quand la rubrique offre plusieurs options.
- Dans **Favoris**, un adulte ouvre **•••** près d’une liste personnelle pour la déplacer dans sa rubrique ou l’épingler au Dock. Le raccourci suit la liste après un renommage et affiche son contenu actuel. L’ordre des listes fait partie de la sauvegarde du profil. Les raccourcis restent propres à ce navigateur. Le Dock est toujours présent sur l’accueil. Pour le garder dans les autres rubriques, activez **Réglages → Dock → Afficher le dock sur les écrans**.
- **Réglages → Apparence** reprend le Studio du client Web d’origine. Fonds et Thème proposent un choix commun et une exception par écran. « Comme tous les écrans » supprime l’exception. Revenir au thème Verre s’effectue dans ce panneau. Les 20 thèmes, les 26 fonds, les huit couleurs de sélection et les dessins d’icônes proviennent de la référence. Le diaporama accepte des intervalles de 15 ou 30 secondes, 1, 5 ou 15 minutes. Il peut mélanger les fonds et effectuer un fondu. Le préréglage Fluide utilise une seule image légère.
- **Réglages → Dock** regroupe les emplacements, les cinq réglages de la loupe, les trois modes de sélection, l’ordre des icônes et les dossiers. La barre ajoutée dans une version intermédiaire du portage a été retirée. Les thèmes inconnus enregistrés dans les anciens profils reprennent Verre au démarrage. La case « Liquid Glass » de Graphismes est celle du client Web d’origine. Elle règle le flou des panneaux indépendamment du choix du thème.
- **Échelle du guide** permet de lire les bulletins courts. Dans la grille, cliquer sur la durée ou appuyer sur **+** pour passer de deux heures à une heure, puis vingt et quatre minutes. **−** élargit la plage et **0** rétablit les deux heures. Le guide conserve le créneau sélectionné, sans demander à nouveau les horaires. La légende affiche le titre complet quand la case est étroite.
- **Direct** ouvre la chaîne. La touche **G** dans la liste des chaînes, le bouton **Guide TV** de la recherche avancée ou le guide du lecteur ouvrent la grille. Les flèches parcourent les émissions et les touches Page précédente et Page suivante changent les neuf chaînes affichées. Les sept jours suivent l’heure locale, y compris les changements d’heure. Le choix d’une émission ouvre sa fiche. **Regarder la chaîne** lance le direct et **Revoir** apparaît pour les émissions terminées si la chaîne le permet. **Retour au guide** referme la fiche. Le repère cyan et les barres de progression suivent le direct chaque minute. Si deux créneaux se chevauchent sur une chaîne, une seule émission porte la mention En direct. La seconde occupe le temps restant après la fin de la première. Les flèches verticales suivent le créneau choisi sur la chaîne voisine. Les jours passés apparaissent si une émission de la page est disponible en replay. Un jour choisi manuellement reste affiché. La recherche par date et mots clés porte sur le guide XMLTV et les chaînes Xtream déjà consultées. Les mots peuvent figurer dans le nom de la chaîne, le titre et le résumé, sauf si le profil masque les résumés. Les données distantes expirent après une heure. Le guide XMLTV donne priorité au français ou à l’anglais selon la langue de l’interface. Les chaînes sans grille XMLTV peuvent recevoir le guide Xtream, avec au plus trois demandes simultanées dans la grille et un repli vers le guide court de 24 émissions. Pour TF1 et France 4 nationales uniquement, un guide vide permet de consulter deux autres qualités au maximum sur le même compte, avec le même fuseau et les autorisations du profil. Le flux et les droits de replay restent ceux de la chaîne choisie. Une réponse vide reste en cache 30 minutes dans la grille. Le lecteur met à jour les horaires aux changements d’émission et espace les relances après erreur de deux à trente minutes. Une erreur conserve le dernier horaire disponible. Un refus HTTP 429 suspend les autres demandes de la grille pendant 20 secondes puis jusqu’à 160 secondes en cas de refus répétés. Les données proviennent du fournisseur ou d’un guide XMLTV explicite. L’aperçu TV muet se règle dans **Graphismes**. Sur un profil neuf, il se déclenche au bout d’une seconde comme dans le client Web historique. Quand l’utilisateur valide la chaîne prévisualisée, le lecteur reprend l’élément vidéo, le décodeur et le tampon existants si la session est encore utilisable. Un changement de chaîne ou une erreur libère la session.
- **Différé du direct** devient disponible après 30 secondes continues réellement accessibles depuis le début de la chaîne. Le délai et la position reflètent la réserve locale. Un glissement conserve la cible pendant que le direct avance. Le bouton Revenir au direct ou la touche Fin relance la lecture au bord de la réserve. La touche Début rejoint le point le plus ancien. Le réglage de durée limite le retour, sans pouvoir obliger le navigateur ou le fournisseur à conserver les images. Changer de chaîne ou rouvrir le décodeur remet cette fenêtre à zéro.
- **Continuité** essaie le premier décodeur de chaque adresse avant le deuxième et adapte le délai à la présence de données. Le lecteur retient par profil les méthodes qui ont démarré avec une image, pour 500 chaînes et 500 catégories au plus, sous des identifiants hachés. Si une liste en direct se termine, il réessaie avec la méthode qui fonctionnait, sous réserve du réglage de reconnexion. Lors d’un blocage, un trou de 750 ms au plus peut être franchi quand le segment suivant est déjà disponible. Un recalage au cours du différé vise la position regardée. Le diagnostic comprend réserve utile, retard et nombre de coupures courtes franchies.
- **Graphismes** propose Automatique, Fluide, Équilibré et Qualité, avec réglages détaillés du flou et des animations. Le mode automatique sur ordinateur choisit Qualité. Sur navigateur de télévision, le choix dépend de la mémoire, des cœurs et d’une mesure locale de tri. Les mesures TV incomplètes conduisent à Fluide. La sélection du préréglage Fluide sur un téléviseur désactive l’aperçu.
- **Films et séries** gère les fiches du fournisseur, corrections manuelles, bandes-annonces fournies, recherche manuelle par identifiant TMDB, saisons, suivi et enchaînement. La minuterie fonctionne en minutes ou en nombre d’épisodes. Les aperçus de la barre de lecture sont issus d’images déjà décodées et restent en mémoire durant la lecture.
- **Lecteur** permet de choisir moteur, volume, pistes disponibles, sous-titres, qualité HLS, format, vitesse et filtres d’image. Les seuils de démarrage, d’interruption et de reconnexion sont réglables. Le lecteur suit les images perdues, les blocages et l’écart entre l’horodatage des images affichées et l’horloge du média. Il peut suspendre le filtre, recaler ou rouvrir le flux. Le diagnostic exporté ne contient ni URL, ni nom de chaîne, ni identifiants.
- **Autre version** s’affiche en cas d’échec si le catalogue contient d’autres versions autorisées du même titre. Le choix reste limité à la lecture en cours. Les versions déjà essayées, les rediffusions et les épisodes sont exclus. Un film reprend à la dernière position si les deux durées ont déjà été mesurées à une seconde près et que cette concordance est confirmée à l’ouverture du nouveau fichier. Si sa durée reste inconnue ou si le montage diffère, la lecture démarre au début.
- **Panne pendant un film**. En cas de coupure réseau reconnue, le lecteur retente le même décodeur à la position interrompue. Le délai progresse de 1 à 30 secondes selon le nombre de relances choisi dans Réseau. Une pause, une fin imminente, une erreur de décodage ou un refus explicite du serveur arrêtent la reconnexion automatique de la vidéo à la demande. Le navigateur ne communique pas toujours la nature de l’erreur.
- **Favoris du lecteur**. Un appui bref sur l’étoile ouvre les listes du titre. Un appui prolongé de 650 ms avec le pointeur ou la touche Entrée l’ajoute aux favoris. Répéter ce geste conserve le favori.
- **Langues du lecteur**. Le bouton Langues ouvre le choix direct des pistes audio et des sous-titres annoncés par le flux. Maj + L donne accès aux réglages détaillés. Le choix reste associé au titre même si les pistes changent d’ordre.
- **Lecture et plein écran**. Cliquer sur la vidéo pour la mettre en pause ou reprendre, double-cliquer pour changer de mode d’affichage. Maintenir les boutons de saut avec le pointeur ou la touche Entrée répète le saut jusqu’au relâchement. Le curseur annonce la position et la durée. Si une image récente manque, l’aperçu indique le temps visé. En direct, la barre de lecture différée affiche la réserve disponible et l’écart par rapport au direct. Quand les commandes sont masquées sur TV, la première flèche ou validation les fait réapparaître sur Pause.
- **Raccourcis du lecteur**. O ouvre les options et Maj + L ouvre les langues. Les touches + et − ajustent le volume de dix points. F, F11 ou Ctrl + Maj + F basculent en plein écran lorsque le navigateur l’autorise. Échap permet d’en sortir. Utiliser les touches J et L pour sauter dix secondes, K pour la pause et la lecture, 0 à 9 pour se placer de 0 à 90 % d’une vidéo à la demande. Sur le direct, C ouvre la recherche de chaîne. Taper un numéro ouvre aussi ce champ. Le numéro exact annoncé par le fournisseur est prioritaire sur les chiffres dans les noms de chaînes. Entrée ouvre le premier résultat et Flèche bas permet de le sélectionner. Les touches multimédias du système sont enregistrées via Media Session si le navigateur les prend en charge. La relance manuelle d’un film conserve la vitesse, la pause et la position. Échap depuis un épisode revient à la fiche, sur l’épisode concerné.
- **Diagnostic de lecture** indique le total, les pertes et leur pourcentage, y compris si un décodeur remet les compteurs à zéro. Le navigateur mesure les images traitées et perdues. Ce résultat ne permet pas de savoir si une scène correspond à la piste son.
- **Profils et bibliothèque** gère les favoris, dossiers, collections, règles automatiques, historique, reprises, masquage, mode sans spoilers, profils enfants et autorisations explicites. Dans **Mes listes**, un adulte peut réordonner les titres d’une collection, modifier un dossier intelligent et annuler sa dernière modification tant qu’il reste dans le même profil et qu’aucune nouvelle écriture ne l’a remplacée. Les séries suivies se vérifient une à une après chargement réussi du catalogue Xtream. Un badge affiche les nouveautés dans **Séries suivies**. Le code parental est local. Une sauvegarde personnelle `dockiptv-personal-library` v1 s’importe après aperçu et choix explicite de la source à rattacher. Elle conserve l’ordre dans les listes et les relations entre dossiers. Elle exclut les comptes, le code parental et les paramètres propres à l’appareil.

Les flèches et Entrée naviguent. Début, Fin et Page précédente ou suivante parcourent la grille. Échap revient en arrière. Ctrl ou Cmd + F ouvre la recherche. Dans le lecteur, Espace commande la pause, les flèches horizontales le saut, les verticales le volume, F le plein écran et M le son. Sur un navigateur identifié comme téléviseur, le passage par un champ de texte à la télécommande maintient le clavier fermé. OK active la saisie et permet de quitter le champ. Les appuis répétés sur OK sont ignorés. Les affectations sont personnalisables sous **Télécommande**. Les fragments `#accueil`, `#direct`, `#films`, `#series`, `#recherche`, `#favoris`, `#reglages` et `#demo` permettent aussi la navigation.

## Fonctions complémentaires

- **Apparence** propose le français, l’anglais et la langue système, dans l’ordre des préférences du navigateur. Les deux options de recherche externe des fiches et bandes-annonces sont indépendantes et désactivées par défaut. Un adulte peut les activer et renseigner une clé TMDB pour la session. Le client efface cette clé lors du changement de profil. Les requêtes utilisent les titres, années, identifiants publics et noms de personnes nécessaires à la recherche.
- **Fiches** conserve les informations du fournisseur et complète les champs disponibles avec les résultats de Wikimédia, TVmaze ou TMDB. La recherche de bande-annonce peut aussi consulter KinoCheck, iTunes Store et Internet Archive. Les contrôles de titre, d’année et d’identifiant précèdent le choix de la version. Les commandes Précédente et Suivante parcourent les résultats. Échap revient à la fiche. Une bande-annonce ne crée aucune entrée d’historique.
- **Bibliothèque** propose la recherche facultative des logos manquants de chaînes visibles, par nom et pays, dans tv-logo/tv-logos sur GitHub. Les 300 dernières images en échec sont retenues en mémoire sous forme d’empreintes. Pour le texte de l’interface, le navigateur choisit le noir ou le blanc selon la luminance du fond. La mesure utilise cinq points par caractère sur les images accessibles et tient compte des couleurs des panneaux transparents. Les zones opaques de couleur unie partagent un même calcul. Le flou et les reflets restent approximatifs. Les vidéos, les images dont la lecture est bloquée et les navigateurs sans CSS Custom Highlight utilisent les protections de contraste de l’interface. Les champs natifs et les modes de contraste forcé conservent leurs couleurs propres.
- **Catalogue** mémorise le tri, la sélection multiple de pays ou langues et le titre ouvert par profil, source et rubrique. Les favoris restent accessibles indépendamment du filtre géographique. Le genre fourni dans M3U ou Xtream est disponible dès le premier chargement, avant la consultation de la fiche. Une fiche qui ne précise aucun genre conserve celui du catalogue. Les profils de touches sont indépendants et une réaffectation conflictuelle demande confirmation. Le lecteur mémorise localement les pistes choisies par titre ou série sous forme d’empreintes. Une piste absente laisse les préférences générales s’appliquer.
- **Import** offre une association explicite au catalogue courant et à chacun des quatre emplacements mémorisés. Les doublons sont refusés avant mutation. Les références à des sources non rattachées restent séparées, y compris si plusieurs identifiants locaux sont identiques aux alias d’origine.
- **Diagnostic** compare manuellement la version du client à [la version publiée](https://flux.estrasse.fr/version.json). Le [manifeste embarqué](version.json) identifie le canal Rust, la version et le numéro de compilation. Les anciens manifestes sans ce canal sont ignorés. Sur le site officiel, une fenêtre propose « Actualiser » ou « Plus tard ». Le fichier local propose le téléchargement manuel depuis la page officielle. L’application ne consulte pas le manifeste au lancement.
- **Réserve HLS** tient compte des coupures du flux sur les dix dernières minutes à l’ouverture du décodeur. Chaque paire d’interruptions augmente la réserve choisie. Le supplément en direct atteint 4, puis 12 et 24 secondes. Pour un film, il est de 4, puis 10 et 18 secondes. Le plafond de 120 secondes s’applique aussi lors des reconnexions. Ces valeurs sont des consignes données à hls.js. Le fournisseur et les capacités du navigateur déterminent la quantité de vidéo effectivement reçue. Le suivi en mémoire est limité à 256 interruptions et contient uniquement une empreinte et un horaire par événement.

## Données locales et limites

L’import d’une liste est limité à 48 Mio. Les URL de flux doivent être absolues et utiliser HTTP ou HTTPS. Les appels à une API, au guide ou à une liste distante requièrent un serveur acceptant les requêtes du navigateur, y compris les règles CORS en contexte `file://`. Utiliser l’adresse finale pour ces requêtes, les redirections sont refusées. Les réglages visuels, profils et références de lecture restent dans le stockage local. Les quatre emplacements facultatifs pour les sources utilisent IndexedDB et une clé AES-GCM Web Crypto non exportable, avec une limite de 64 Mio par catalogue sérialisé. Toute personne ayant accès à ce profil du navigateur peut rouvrir une source mémorisée. Les politiques du navigateur, l’emplacement du fichier HTML et la navigation privée peuvent modifier la disponibilité de ce stockage.

Le navigateur et la machine déterminent les codecs, pistes, fenêtres de retour en arrière et possibilités de lecture automatique. Les filtres sont des traitements CSS et SVG. L’horloge du média ne mesure pas directement le signal sonore. Les essais ne prouvent pas la synchronisation sur un fournisseur réel ou un appareil Apple TV. Les fonctions d’installation et de gestion du système propres aux applications natives restent hors du client navigateur. Le lecteur YouTube embarqué peut être refusé depuis un fichier local. Un lien vers la page officielle reste alors accessible. Les services de complément peuvent être indisponibles, limités par CORS ou ne trouver aucun résultat suffisamment fiable. Des messages secondaires et les données de démonstration peuvent rester en français.

## Construire

Depuis `parite/web`, utiliser Rust avec la cible `wasm32-unknown-unknown`, wasm-bindgen-cli-support **0.2.130**, `base64` et `shasum`. Les commandes supposent les dépendances Cargo disponibles localement. Adapter `old` pour une autre copie de la référence.

```sh
export base="$(cd ../.. && pwd)"
export old="$base/nanolize-runs/dock/state/input/9def6735/dock"
export out="$base/outputs/equal33/web"
export logs="$base/work/rust13/web"
export CARGO_TARGET_DIR="$base/parite/build/cargo"
mkdir -p "$base/parite/build/web" "$logs" "$out"
test -e "$logs/build" || ln -s "$base/parite/build/web" "$logs/build"
rustc --edition 2021 pack.rs -o "$logs/build/pack"
cargo build --locked --offline --manifest-path "$logs/bindings/Cargo.toml" --profile webtool -j 2

construire_dock_web() {
  destination="$1"
  shift
  cargo build --locked --offline --target wasm32-unknown-unknown --profile webdist --config 'profile.webdist.inherits="release"' -j 2 "$@" &&
  "$CARGO_TARGET_DIR/webtool/web-bindings" \
    "$CARGO_TARGET_DIR/wasm32-unknown-unknown/webdist/dock_web.wasm" "$logs/build" &&
  "$logs/build/pack" "$logs/build" "$destination" "$old/web"
}

construire_dock_web "$out/Dock-IPTV-Web.html"
```

## Vérifier

Le scénario de cette version se lance depuis la racine du dossier de travail avec `bash work/equal33/web/check.sh sidebar`. Il contrôle le fichier autonome dans des profils Chrome temporaires en français et en anglais, sans accès réseau. Les essais couvrent les épingles, l’ordre, la recherche de catégories, les choix multiples, le rechargement, les listes et les rangées visibles avec le Dock permanent. Ils produisent les captures et `Web-Tests.json` dans `outputs/equal33/web`.

Depuis le même terminal, avec un profil de navigateur temporaire réservé aux essais, la variante **smoke** crée uniquement des données fictives. Son résultat est indiqué par `data-check="pass"` sur le corps de la page. La distribution finale doit être reconstruite sans l’option.

```sh
cargo test --locked --offline --profile webdist --config 'profile.webdist.inherits="release"' --lib -j 2
cargo clippy --locked --offline --target wasm32-unknown-unknown --profile webdist --config 'profile.webdist.inherits="release"' \
  --all-features -j 2 --no-deps -- -D warnings
rustfmt --check --edition 2021 src/*.rs src/player/*.rs pack.rs
construire_dock_web "$logs/build/smoke.html" --features smoke
construire_dock_web "$out/Dock-IPTV-Web.html"
```

Le dossier de travail de cette évaluation conserve les scripts de pilotage Chrome hors du code applicatif, dans `work/rust13/web/tools`. Ils nécessitent Chrome sur macOS, Node.js, Playwright Core et pngjs. Pour répéter ces essais dans ce dossier avec les variables précédentes, conserver aussi la sauvegarde fictive `work/parite/synthetic.json`, la mire locale de `parite/desktop/assets`, les mires `tvos-scenes.mov` et `tvos-scenes-hd.mov` et la référence originale. La migration lit le fichier Web 0.2.3 dans `outputs/finalisation/` lorsqu’il est présent. La commande ci-dessous le reconstruit à partir de la révision 3ff3f5a s’il manque. La réinstallation des dépendances de test peut nécessiter un accès au registre npm.

```sh
cp "$logs/tools"/package*.json "$logs/build/"
npm ci --prefix "$logs/build" --ignore-scripts --no-audit --no-fund
export NODE_PATH="$logs/build/node_modules"
export d="$logs" b="$base/parite/build/web"
if ! test -s "$base/outputs/finalisation/Dock-IPTV-Web.html"; then
  bash "$d/rebuild-migration.sh"
fi
mkdir -p "$d/essais"
export prior="$base/outputs/finitions"
cp "$base/work/finitions/web/geometry-check.json" "$d/essais/old-geometry.json"
python3 "$d/refs.py"
node "$logs/tools/series-runner.cjs" smoke reference reference-studio reference-home ref-settings series \
  after studio after-series after-home settings metrics boxes flows cancel viewport \
  catalogue recovery reserve transport guide-scale epg epg-timeout epg-local variants degraded xtream-errors profiles follow dock dock-glass commands cadence cadence-hd direct route refusal \
  graphics playback migration tv remote regions language resources discovery tracks preview interop \
  geometry ink performance preferences player-match
cp "$logs/pixel-metrics.json" "$out/Web-comparaison.json"
cp "$logs/geometry-390-player.png" "$out/Web-Lecteur-390.png"
```

Les scénarios bloquent les requêtes externes. Le lanceur séquentiel réutilise un navigateur à la fois avec un contexte vierge pour chaque scénario. Les journaux détaillés sont placés dans `$logs`. Pour répéter un seul scénario, transmettre son nom au lanceur. Le test de lecture répond en mémoire aux URL de `test.invalid` avec un catalogue fictif et les vidéos de test locales. Le test de navigation vérifie une liste synthétique de 30 000 titres, son stockage, les profils et la navigation clavier. La comparaison d’images porte sur 28 écrans de démonstration à 1 440 × 900 pixels. Le navigateur fixe la même heure pour les deux versions pendant les captures de comparaison. Aucune zone de l’image n’est exclue. Le pied de page conserve la version réelle du moteur Rust. Le scénario de migration utilise une instance 0.2.3 isolée et un profil de démonstration créé pendant le test. L’ancienne application nécessite l’autorisation des imports de modules locaux dans le navigateur isolé. Le paquet Rust est ouvert directement, sans cette option. Les captures de lecture et du panneau de liste en fichier local sont hors mesure, car la vidéo de démonstration de la référence ne démarre pas dans cette configuration. Le scénario supplémentaire `player-match` intercepte localement les ressources de cette référence dans Chrome et lui fournit la mire du client Rust. Il vérifie une pause des deux lecteurs à 20 secondes puis mesure les écrans de lecture et de liste séparément.

Le scénario `resources` intercepte le manifeste et la page du site dans le navigateur. Il vérifie le canal Rust, la compatibilité des versions, les liens locaux et les deux actions de la fenêtre de mise à jour. Le scénario `reserve` fournit deux chaînes HLS locales, termine deux fois le premier flux, change de chaîne puis revient au premier flux pour mesurer les paramètres des décodeurs.

Le scénario `recovery` injecte une erreur réseau puis une erreur de décodage pendant la lecture de la mire locale. Il vérifie la position après reconnexion, le choix d’une autre version, l’exclusion des versions déjà essayées et la conservation de la préférence du catalogue. Le scénario `catalogue` contrôle la recherche par genre dans un M3U importé et la saisie directe du numéro de chaîne. Le scénario `tracks` vérifie les commandes audio et sous-titres ainsi que leur persistance par titre. Le scénario `transport` vérifie les clics, les appuis prolongés, les favoris, l’annulation du déplacement du curseur, la vignette sur saut, le volume, les raccourcis et le réveil sur téléviseur simulé. Le scénario `guide-scale` suit une météo de deux minutes dans une grille de 1 440 puis 390 pixels de large et vérifie le placement de la sélection, la lisibilité et l’absence de requête supplémentaire.

Le test `degraded` simule une coupure puis un rétablissement des rubriques. Le scénario `epg-local` vérifie le changement de langue, la reprise après une erreur XMLTV et l’horloge de Katmandou. Les scénarios `epg` et `epg-timeout` vérifient la grille XMLTV compressée et Xtream sur onze chaînes, le changement d’heure à Paris, la lecture différée et le retour au direct, le délai de réponse, les replis et le cache. Le scénario `variants` simule une chaîne SD dont seule une version UHD fournit le guide et vérifie que les requêtes de direct et de replay continuent de viser la SD. Il vérifie également l’arrêt sur HTTP 429 et les jours d’archives. Les scénarios `profiles` et `follow` vérifient les collections, la validation des critères, les filtres multilingues et les alertes sur les épisodes apparus depuis la précédente actualisation.

Les [30 comparaisons illustrées](../../outputs/rust13/Web-Controles.md) comprennent les 28 vues générales et les deux états de lecture sur mire. L’[analyse des écarts](../../outputs/rust13/Web-Ecarts.md) mesure les deux versions Rust successives face aux 30 références immuables de `outputs/finitions/Comparaison.json`. Les fichiers nouvellement produits par le client historique sont enregistrés séparément dans `work/rust13/web/essais` pour contrôler la reproductibilité. Le second contrôle impose un rendu logiciel sRGB aux deux clients avec les mêmes animations et sans exclure de pixels.

Pour rejouer ce second contrôle dans le dossier du banc, une fois le lanceur précédent terminé, conserver les résultats des lots 0.2.11 et 0.2.12 dans `outputs/ecarts` et `outputs/finitions`.

```sh
export d="$logs" b="$base/parite/build/web" prior="$base/outputs/finitions"
python3 "$d/geometry.py"
node "$d/repeats.cjs" > "$d/repeatability.log"
node "$d/welcome-repeat.cjs" > "$d/welcome-repeat.log"
bash "$d/software.sh"
python3 "$d/visual.py"
```

### Correspondance des vérifications historiques

Les tests Rust dans `src/discovery_tests.rs` couvrent des comportements issus de `trailers`, `fiche-facts` et `fiches`. Le module commun `../core/src/discovery.rs` fournit les règles de sélection. Les modules `src/logos.rs`, `src/release.rs`, `src/ink.rs` et `src/tests.rs` testent notamment les conventions historiques des logos, les versions, les seuils de luminosité, les profils de télécommande, les langues et les associations de sources.

Les scripts Chrome externes au client adaptent des parcours de `Tests/Web`. Le scénario `geometry` reprend la mesure des rangées et simule quinze commandes simultanées. Le scénario `ink` vérifie les plages de caractères dans le registre CSS sur deux fonds inversés. Le scénario `performance` utilise une liste de 30 000 fiches Xtream et vérifie aussi la réponse tardive et la permutation de la liste à l’actualisation. Le scénario `interop` passe les sauvegardes par le validateur JavaScript d’origine. Ces essais ne représentent pas une exécution intégrale des anciens tests sur le nouveau moteur. Ils n’utilisent ni abonnement, ni appareil de salon, ni service externe réel.

Le scénario `dock-glass` choisit Verre, Couleurs, puis Sans fond dans le Studio. Il mesure le fond et le flou calculés par le navigateur en mode Qualité et enregistre chaque écran. Le scénario `dock` teste entre autres la navigation parent-enfant, le refus des cycles, l’ordre des raccourcis après restauration, l’isolation des profils et le débordement de l’éventail. Le scénario `commands` vérifie les huit commandes Media Session, les raccourcis du lecteur et la reprise d’épisode après export et import. Le scénario `cadence` relève les compteurs de Chrome sur des intervalles de dix secondes avec un lecteur vidéo seul, le lecteur Dock au repos, ses commandes en mouvement et le filtre Cinéma. Les journaux précisent aussi la charge machine. Les deux mires sont muettes.

Les 44 fichiers historiques de tests unitaires peuvent être rejoués tels quels sur la référence dans des processus Node séparés. Leurs simulations de navigateur, notamment de langue, modifient des objets globaux. Les résultats servent de comparaison avec les tests Rust et les parcours du navigateur.

```sh
(
  cd "$old" || exit 1
  mkdir -p "$logs/build/tmp"
  for test_file in Tests/Web/*.test.mjs
  do
    TMPDIR="$logs/build/tmp" node --permission --allow-fs-read="$old/*" \
      --allow-fs-read="$logs/build/tmp/*" --allow-fs-write="$logs/build/tmp/*" \
      --test --test-isolation=none --test-concurrency=1 "$test_file" || exit 1
  done
)
```
