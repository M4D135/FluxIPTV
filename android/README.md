# Dock IPTV pour Android TV

Cette cible expérimentale utilise le paquet distinct `fr.estrasse.flux.rust` et cible Android 8 ou plus récent. La logique applicative et la fabrication du paquet sont en Rust. Le manifeste et les ressources Android restent en XML et en formats multimédias. Le paquet utilise `android.app.NativeActivity`, le clavier de la télécommande et les vues du système par JNI. Il ne contient aucun DEX. Android fournit `VideoView` et son moteur `MediaPlayer`.

## Compilation

Depuis `rust/android`, utiliser un SDK avec la plateforme 35, les Build Tools 35 et le NDK r27d. `ANDROID_HOME` désigne le SDK et `ANDROID_NDK_HOME` le répertoire du NDK. Ajuster le nom du répertoire des Build Tools à la version installée. Les commandes suivantes correspondent à macOS.

```sh
export BUILD_TOOLS="$ANDROID_HOME/build-tools/35.0.0"
export NDK="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64"
mkdir -p ../build/android
export CARGO_TARGET_DIR="$(cd ../build && pwd)/cargo"
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo test --locked --lib
rustc --edition 2021 package.rs -o ../build/android/pack
../build/android/pack ../build/android/Dock-IPTV-Rust-Android-TV-non-signe.apk
```

Sous Linux, remplacer `darwin-x86_64` par `linux-x86_64`. Le programme `package.rs` appelle Cargo et les outils Android `aapt` et `zipalign`. Il compile les trois architectures, conserve le MP4 hors compression et vérifie l’alignement de l’APK. Le résultat est **non signé** et exige une signature Android avant installation. Aucun service local ni compte n’est nécessaire pour la démo.

## Utilisation

- Dans l’accueil, ouvrir la démo hors ligne ou saisir un lien M3U ou Xtream complet. La commande de collage lit le texte du presse-papiers uniquement sur demande. HTTPS est implicite si le protocole est absent. Les liens HTTP explicites restent acceptés pour les anciens fournisseurs et circulent en clair.
- Le clavier de l’écran se pilote avec les flèches et OK. La touche Lecture valide la saisie. L’adresse est masquée. Les commandes Maj, Effacer et Vider se trouvent sur la dernière ligne.
- Dans la liste, haut et bas changent de titre. Les touches de changement de chaîne parcourent une page à la fois. Gauche et droite changent de filtre. Menu ou rouge bascule le favori. Recherche ou jaune lance une recherche sans distinction d’accents. Retour donne aussi accès à la recherche et à l’actualisation depuis l’accueil.
- Info ou Guide ouvre les programmes d’une chaîne. L’application interroge le guide Xtream de la chaîne puis tente le guide XMLTV annoncé par la liste si nécessaire. Les émissions passées dont le fournisseur donne une adresse de replay sont lisibles. Les émissions à venir restent consultables.
- OK ouvre la série ou la vidéo et reprend la position enregistrée si elle est pertinente. La touche Lecture seule repart du début depuis le catalogue. Pendant la lecture, OK alterne lecture et pause. Gauche et droite sautent de 15 secondes sur une vidéo à la demande. Menu demande un nouveau positionnement au temps courant. Retour quitte la vidéo.
- L’import se déroule en arrière-plan. Un résultat n’est consommé qu’une fois. Retour détache le chargement en cours et ignore un éventuel résultat tardif. Un échec conserve le catalogue déjà ouvert. Revenir au premier plan ne relance aucun téléchargement.
- Les favoris et positions utilisent les identifiants opaques du catalogue et un fichier privé remplacé atomiquement. L’adresse du fournisseur et le catalogue ne sont pas sauvegardés. Après fermeture complète du processus, il faut rouvrir la source pour retrouver ses favoris et sa progression.

## Vérification et limites

Huit tests Rust sur hôte couvrent les résultats uniques, les chargements annulés ou défaillants, la navigation et les épisodes, la recherche M3U et les positions, le clavier, les tentatives de reprise bornées, les commandes de lecture et les créneaux du guide. L’APK de test a été compilé pour `arm64-v8a`, `armeabi-v7a` et `x86_64`. Les contrôles statiques vérifient son intégrité ZIP, l’entrée TV, le symbole `ANativeActivity_onCreate` et l’alignement 16 Kio des segments ELF. Aucun essai sur téléviseur ni émulateur n’a été réalisé.

La démo réutilise la mire vidéo H.264 de deux minutes du projet d’origine et ses icônes Android. Le direct et les épisodes simulés lisent la même mire silencieuse. Ils permettent de vérifier la navigation et la reprise. Un flux réel avec son reste nécessaire pour contrôler la synchronisation.

Le décodage, les codecs, les sous-titres et le comportement en erreur dépendent de la version Android et du matériel. La surveillance porte sur la progression signalée par le lecteur. Après 20 secondes de blocage elle tente au maximum deux réouvertures, sans recharger le catalogue. Un direct qui ne fournit aucune position tout en indiquant qu’il joue est laissé en lecture. Le lecteur ne mesure pas séparément les horloges audio et vidéo, ne fournit pas de moteur de secours ni de filtre d’amélioration d’image. Il n’y a pas encore de gestion de profils, de contrôle parental, d’interface tactile ou de sélection manuelle des pistes. La parité avec l’application historique reste à vérifier fonction par fonction.
