# Transport HTTP et média d’Android

Depuis la racine du dépôt, ces commandes compilent les scénarios JVM. Ils utilisent des réponses en mémoire et ne demandent aucun identifiant.

```sh
classes=$(mktemp -d)
javac --release 8 -d "$classes" \
  ports/android/src/fr/estrasse/flux/HttpSource.java \
  ports/android/src/fr/estrasse/flux/MediaSource.java \
  ports/android/src/fr/estrasse/flux/SourceVault.java \
  ports/android/src/fr/estrasse/flux/VaultWrap.java \
  ports/android/src/fr/estrasse/flux/UpdatePackage.java \
  ports/android/src/fr/estrasse/flux/UpdateFailure.java \
  ports/android/tests/HttpSourceTest.java \
  ports/android/tests/HttpSourceImageTest.java \
  ports/android/tests/MediaSourceTest.java \
  ports/android/tests/SourceVaultTest.java \
  ports/android/tests/VaultWrapTest.java \
  ports/android/tests/UpdatePackageTest.java \
  ports/android/tests/UpdateFailureTest.java
java -ea -cp "$classes" fr.estrasse.flux.HttpSourceTest
java -ea -cp "$classes" fr.estrasse.flux.HttpSourceImageTest
java -ea -cp "$classes" fr.estrasse.flux.MediaSourceTest
java -ea -cp "$classes" fr.estrasse.flux.SourceVaultTest
java -ea -cp "$classes" fr.estrasse.flux.VaultWrapTest
java -ea -cp "$classes" fr.estrasse.flux.UpdatePackageTest
java -ea -cp "$classes" fr.estrasse.flux.UpdateFailureTest
```

`HttpSourceTest` couvre l’origine exacte de l’API du fournisseur, les redirections, les plages d’octets et la révocation. `HttpSourceImageTest` couvre le relais d’images : il ne demande qu’une image, refuse le reste et ce qui dépasse la taille fixée, et ne rejoint une adresse privée ou locale que si le fournisseur lui-même y vit. `MediaSourceTest` couvre les changements d’origine pour le média, les variantes HLS, les segments et les clés, les plages MP4 et les refus d’accès au réseau privé. `SourceVaultTest` couvre le coffre de la source mémorisée : elle revient telle quelle, rien de clair n’est écrit, un fichier truqué ou étranger ne rend rien, une source trop grande est refusée. `VaultWrapTest` couvre la clé du coffre scellée sous le stockage sécurisé de l’appareil (certaines builds d’Android 15 refusent l’AES direct, « CALLER_NONCE_PROHIBITED ») : le scellement rend la clé sous sa clé seule, un sceau touché ou ouvert sous une autre clé est refusé.

Pour le contrôle sur Android TV, ouvrir un MP4 depuis un serveur HTTPS dépourvu d’en-tête CORS, puis demander une position éloignée du début. Pour le direct, essayer une adresse HTTP autorisée qui redirige vers un manifeste HLS sur un CDN HTTPS, puis une adresse qui redirige vers un flux MPEG-TS brut. Vérifier la première image décodée et la progression de la lecture dans chaque cas. Fermer le lecteur et vérifier qu’une nouvelle demande sur l’ancienne URL virtuelle reçoit HTTP 403.

Le document local ouvre une session avec `window.prompt("flux-android-media-v1", JSON.stringify({action:"open", url, interactive}))`. Le résultat contient `ok`, `url` et `session`. Fournir une URL réelle ou l’URL virtuelle d’un fournisseur Xtream actif. Utiliser `interactive:false` pour les aperçus automatiques. Fermer la session avec le même nom de commande et `{action:"close", session}`.

## Un fournisseur en HTTP se joint comme dans tout lecteur IPTV

« cette erreur avec les adresses http fait chier, ça marche les autres app », puis « non il fait erreur 513 » (David, 2/12, son boîtier Android TV). Quatre choses distinguaient l’application des autres lecteurs, et ne le font plus :

- **Elle se présentait comme un navigateur.** Les requêtes partent du WebView, dont l’identité (« Mozilla/5.0 … Chrome … ») était recopiée vers le fournisseur. Des fournisseurs refusent les navigateurs : un faux fournisseur qui leur répond HTTP 513 reproduit le message de la box. `HttpSource` ne transmet plus cet en-tête ; Android donne alors à la connexion l’identité de toute application (« Dalvik/2.1.0 (Linux; U; Android … ) »). `HttpSourceTest` et `MediaSourceTest` refusent qu’il parte.
- **Elle demandait un accord.** L’adresse HTTP que son utilisateur a tapée ou collée vaut accord : `authorize` rend le passage sans fenêtre, et un média en clair sur un hôte public se lit sans question, redirection vers un autre hôte comprise. Seul le réseau local, où une liste pourrait envoyer un lecteur, demande encore (`MediaAccess.allow`).
- **Elle ne lisait pas une liste M3U en HTTP.** La page la demande par le passage du fournisseur avec `Accept: application/x-flux-title-list` : `HttpSource` la rend telle qu’envoyée, sans la réécrire ni la plafonner comme le manifeste d’un flux, et ne transmet pas cette marque. Une session de lecture n’accepte jamais cette marque.
- **Elle ne donnait aucune image en clair.** Un logo de chaîne, une affiche ou une vignette servis en HTTP par un autre hôte — ou par un autre port du même fournisseur — restaient refusés par la page HTTPS de l’application : aucune image ne s’affichait sur la boîte de David (5/12). L’application relaye maintenant ces images, uniquement. La page (`web/catalogue.mjs`, `artworkURL`) leur donne le chemin réservé `/__flux-image/<adresse encodée>` de son passage autorisé ; `HttpSource` les demande en `Accept: image/*`, refuse toute réponse qui n’est pas une image, toute réponse au-dessus de 8 Mio, et toute adresse privée ou locale — sauf si le fournisseur lui-même vit sur un réseau local, qui est alors fiable. Aucun cookie ni identifiant de la page n’y part ; la même limite de 32 images à la fois et le même cache que pour les jaquettes s’y appliquent ; les bandes-annonces, qui sont des vidéos, n’y passent jamais. `HttpSourceImageTest` couvre ces refus côté application, `Tests/Web/catalogue.test.mjs` et `Tests/Web/android-http.test.mjs` le routage côté page, pour l’API Xtream comme pour une liste M3U.

Côté page (`web/sources.mjs`) : une adresse tapée avec `http://` est utilisée telle quelle, sans essai HTTPS préalable sur le port HTTP ; une adresse sans protocole est essayée en HTTPS (`reachesHTTPS`), puis en HTTP ; le lien `get.php` d’un compte s’ouvre par l’API du compte, puis comme liste si l’API ne répond pas.

## Le lecteur de l’appareil, sous la page

« son mais pas image, image pop et repart, bref canage sur android » (David, 2/12, son boîtier Android TV ; sur sa photo, la grande icône de lecture qu’Android dessine sur une vidéo qui n’a pas d’image). La page lisait chaînes et films elle-même, avec les décodeurs qu’un navigateur permet (hls.js et mpegts.js dans le WebView) ; les autres applications IPTV, sans souci sur le même boîtier, confient le flux au lecteur d’Android. L’application le fait aussi :

- **`NativePlayer`** tient un `VideoView` (le `MediaPlayer` d’Android) dans un cadre placé **sous** le WebView, dont le fond est transparent. La page commande par `window.prompt("flux-android-player-v1", JSON.stringify({action, …}))` : `open` (`url`, `position`, `autoplay`, `muted`), `play`, `pause`, `seek`, `mute`, `rate`, `select` (piste audio), `close`, et `state`, que la page demande quatre fois par seconde. Chaque réponse dit l’état (`preparing`, `playing`, `paused`, `ended`, `failed`), la position, la durée, `rendered` (première image), `seeking`, la taille de l’image.
- **La page** (`deviceSession`, `web/player.mjs`) fait répondre ce lecteur à la place de l’élément `<video id="player">` : `currentTime`, `duration`, `paused`, `ended`, `seeking`, `play()`, `pause()` et les événements (`play`, `pause`, `timeupdate`, `seeked`, `ended`…) sont ceux que lisent déjà les commandes, la reprise et la télécommande. Pendant la lecture, `html.device-video` rend la page transparente sous le lecteur : tout ce qui n’est pas un dialogue est masqué, le lecteur garde ses commandes.
- **Seul le lecteur plein écran** passe par là ; l’aperçu d’une chaîne et l’extrait d’un film, dans leur cadre, restent ceux de la page. Pour chaque titre, toutes ses adresses sont d’abord proposées au lecteur de l’appareil, puis aux lecteurs de la page, comme avant : ce que l’un refuse, les autres l’essaient.
- **Un fournisseur qui raccroche** ou une chaîne qui se fige (plus aucune avance pendant le délai d’ouverture des réglages) est redemandée, aussitôt puis après une pause, trois fois de suite au plus ; un film reprend où il s’est arrêté.
- **Le réseau local** garde sa règle : une liste ne peut pas y pointer le lecteur de l’appareil, sauf chez le fournisseur que l’utilisateur a tapé ; ailleurs le lecteur de la page prend la suite, qui demande l’accord.
- **La télécommande reste à la page.** Un `VideoView` demande la sélection à sa création et, jamais mis en page, la garde en cessant d’être sélectionnable : ajouté tel quel, il la retirait au WebView et les touches n’atteignaient plus les commandes du lecteur. `NativePlayer` la lui retire avant de l’ajouter, et son cadre refuse la sélection à ce qu’il contient.
- **Android ne dessine plus sa grande icône** sur une vidéo sans image (`getDefaultVideoPoster`).
- **Réglages → Vidéo → Lecteur vidéo** rend le lecteur de la page à qui le veut (« Lecteur de FLUX »), sans relancer l’application.

Limites connues : pas de retour en arrière dans le direct ni de sous-titres avec le lecteur de l’appareil ; Android réunit environ 200 ko d’un flux avant de le montrer (une à trois secondes à un débit réel) ; une chaîne `.ts` absente n’est déclarée illisible qu’au bout du délai d’ouverture (20 s par défaut), parce qu’Android redemande l’adresse huit fois avant de renoncer.

Rien de `NativePlayer` ne se teste hors d’Android. `Tests/Web/device-player.test.mjs` couvre le pilote de la page avec un faux lecteur. Sur un émulateur, un faux fournisseur en HTTP sur la boucle locale (hors dépôt) a servi un direct MPEG-TS continu à 2 Mbit/s, un direct HLS glissant, un fournisseur qui raccroche, une chaîne qui se fige, des adresses absentes, et un MP4 de dix minutes servi par plages : image sous les commandes, pause et reprise, chaîne suivante, déplacements et curseur, « Reprendre à », vitesse × 2, son coupé, fin d’un film, touche Accueil puis retour, et tout le parcours à la télécommande (OK, flèches, Retour) avec l’application forcée en mode téléviseur.

## VLC, sous la page

« Je veux comme tvos, il marche bien » (David, 3/12). L’Apple TV lit ses flux avec VLC ; l’application Android a maintenant le même moteur, à côté du lecteur d’Android.

- **`VlcPlayer`** tient un `MediaPlayer` de libVLC et deux surfaces (l’image, et les sous-titres par-dessus) dans le même cadre que le lecteur d’Android, **sous** le WebView. `NativePlayer` garde la commande de la page et la règle du réseau local, et confie le flux à l’un ou à l’autre selon le champ `engine` de `open` (`"vlc"` ou `"device"`). Ses réponses ont la même forme ; `engines` y dit les lecteurs que ce paquet a pour le processeur de l’appareil, et `subtitles` les sous-titres du flux (`select` prend `kind: "subtitles"`, `track: -1` pour les retirer).
- **Réglages → Vidéo → Moteur de lecture** : « Automatique » (VLC, puis le lecteur de l’appareil, puis celui de FLUX, chacun pour toutes les adresses du titre), « VLC », « Lecteur de l’appareil », « Lecteur de FLUX ». Le choix se lit à chaque titre.
- **Un seul flux à la fois chez le fournisseur.** La fin d’un flux attend son réseau sur un fil à part ; le suivant ne s’ouvre qu’une fois le précédent lâché, pour un fournisseur qui compte ses connexions.
- **Les polices.** Au premier lancement après une installation, libVLC lit toutes les polices de l’appareil, ce qui prend des secondes : la page le demande au démarrage (`warm`), hors du fil qui dessine.
- **Quitter l’application** rend le flux à son fournisseur ; un film est redemandé où il en était, une chaîne où elle en est. Un titre ouvert sans lecture automatique n’est pas demandé au fournisseur avant « Lecture ».
- **La même identité qu’ailleurs** : l’agent HTTP qu’Android donne à l’application, comme pour la liste.
- **Un VLC qui fait tomber l’application est mis de côté**, comme sur le Mac. Une bibliothèque native qui s’arrête ne peut pas le dire : `VlcPlayer` écrit avant (`starting`, `playing`, dans ses préférences) ce qu’il s’apprête à faire, et l’efface quand l’application y a survécu. Deux fois de suite sans effacement, VLC n’est plus proposé (`engines` ne le nomme plus, `guarded` le dit) et le lecteur de l’appareil lit à sa place ; Réglages → Diagnostic l’annonce, avec « Effacer le marqueur de récupération » (`trust`). Une autre version de l’application repart de zéro.

### La bibliothèque, sans code GPL

libVLC est sous LGPL, mais la bibliothèque que VideoLAN publie pour Android est construite avec des parties GPL (navigation des disques, Lua), et plusieurs modules de VLC sont eux-mêmes sous GPL : une application qui les lie devrait être distribuée sous GPL. FLUX reconstruit donc la bibliothèque :

- `scripts/build-android-decoder.sh`, dans l’image de construction de VideoLAN (`.github/workflows/android-decoder.yml`, runners hébergés) : libvlcjni et VLC 3.0 aux commits épinglés, les correctifs Android de VideoLAN, la configuration « LGPL » de sa propre recette (`--license l` : contribs sans code GPL, comme pour l’Apple TV), Lua désactivé, et la liste noire des modules complétée par `scripts/android-decoder-licences.py modules` (ceux qui déclarent la GPL ou compilent un fichier à en-tête GPL).
- Après la construction, `android-decoder-licences.py verify` relit la liste des modules liés et, par les fichiers de dépendances de make, chaque source et chaque en-tête compilés dans la bibliothèque : un seul fichier GPL la refuse. Le reçu (`source-receipt.txt`) porte les commits, les empreintes, la licence de FFmpeg, les contribs installées et `audit=passed`.
- Côté Java, la classe `RendererDiscoverer` de VideoLAN porte un en-tête GPL : elle quitte l’archive, et `ports/android/libvlc/` fournit les deux méthodes que la bibliothèque native lui demande.
- `scripts/prepare-android-decoder.sh` installe dans `build/AndroidDecoder` les trois fichiers nommés par `ports/android/decoder.lock` (empreintes SHA-256), et refuse une bibliothèque sans `audit=passed`. `ports/android/build.sh` la met dans le paquet avec ses notices (`assets/licences/`), et Réglages → Diagnostic le dit.

Ce qui manque à cette bibliothèque par rapport à celle de VideoLAN : les menus de DVD, les scripts Lua, et une cinquantaine de modules sous GPL, dont le désentrelacement logiciel (son algorithme yadif porte un en-tête GPL), les mixages mono, Dolby Surround et casque, la rotation libre et les sorties RTP.

Le test JVM `VideoOutputTest` simule une disparition de la sortie vidéo après la première image. Une pause, une attente réseau ou un changement de résolution bref doivent laisser la lecture se poursuivre. Après douze secondes de lecture sans sortie vidéo, la page essaie le lecteur suivant. Avec le SDK et les classes libVLC déjà présents, depuis la racine après la compilation ci-dessus, lancer les tests de plateforme sans charger les bibliothèques natives.

```sh
sdk="$ANDROID_HOME/platforms/android-35/android.jar"
vlc=build/AndroidDecoder/libvlc-classes.jar
javac --release 8 -cp "$sdk:$vlc" -d "$classes" ports/android/src/fr/estrasse/flux/*.java ports/android/libvlc/org/videolan/libvlc/*.java ports/android/tests/platform/*.java
for t in ports/android/tests/platform/*Test.java; do
  java -ea -cp "$classes:$sdk:$vlc" fr.estrasse.flux.$(basename "$t" .java)
done
```

`Tests/Web/device-player.test.mjs` couvre l’ordre des lecteurs, les pistes et les sous-titres avec un faux lecteur. Sur un émulateur arm64 (Android 15), avec le faux fournisseur de la boucle locale : direct HLS et MPEG-TS (image en deux secondes, décodage matériel), changement de chaîne, film (durée, déplacement, pause, vitesse, fin, relance, reprise), chaîne absente (dite en deux secondes), fournisseur qui raccroche, image figée, sortie et retour dans l’application. **La bibliothèque 32 bits (armeabi-v7a), celle des boîtiers Android TV courants, ne s’exécute sur aucun émulateur d’un Mac Apple Silicon** : elle n’est éprouvée que par sa construction et son contrôle.

## Mise à jour directe

Avec le SDK 35 déjà présent, le test JVM supplémentaire passe par le téléchargement de `UpdateAccess`. Les réponses HTTPS sont en mémoire, sans appareil ni accès au réseau. Il couvre la coupure, la reprise, une plage erronée, un paquet déjà complet et une redirection refusée.

```sh
sdk="$ANDROID_HOME/platforms/android-35/android.jar"
src=ports/android/src/fr/estrasse/flux
javac --release 8 -cp "$sdk:$classes" -d "$classes" "$src"/UpdateAccess.java "$src"/UpdateReceiver.java ports/android/tests/platform/UpdateAccessTest.java
java -ea -cp "$sdk:$classes" fr.estrasse.flux.UpdateAccessTest
```

« quand on fait update, ça peut pas update direct sans m’envoyer sur le site pour dl ? direct update et restart autonome » (David, 2/12). `UpdatePackageTest` couvre ce que l’application accepte : une version nommée comme dans `version.json`, d’où découlent la seule adresse du paquet (`https://flux.estrasse.fr/telechargements/<version>/FLUX-Android.apk`) et celle de sa preuve (`.sha256`, écrite par `deploy/web/preparer-mise-a-jour.py`), puis une copie qui n’accepte que les octets que la preuve désigne.

La page demande la mise à jour par `window.prompt("flux-android-update-v1", JSON.stringify({action:"start", version, build}))`, puis suit `{action:"status"}` (`downloading`, `installing`, `confirming`, `failed`). `UpdateAccess` télécharge, vérifie l’empreinte, le nom du paquet et son numéro de build, puis le remet à l’installateur d’Android, qui refuse lui-même un paquet signé d’une autre clé. Android demande une fois à son propriétaire d’autoriser l’application à installer des paquets ; à partir d’Android 12, les mises à jour suivantes ne demandent plus rien. `UpdateReceiver` rouvre l’application une fois remplacée, là où Android le permet (jusqu’à Android 9 ; à partir d’Android 10 il peut refuser à une application sans écran de s’ouvrir seule).

Une édition destinée à un magasin se construit avec `FLUX_ANDROID_STORE=1 ports/android/build.sh` : le manifeste perd les deux permissions et le récepteur, `UpdateAccess.DIRECT` devient faux, et la page garde son lien.
