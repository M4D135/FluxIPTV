# Transport HTTP et média d’Android

Depuis la racine du dépôt, ces commandes compilent les trois scénarios JVM. Ils utilisent des réponses en mémoire et ne demandent aucun identifiant.

```sh
classes=$(mktemp -d)
javac --release 8 -d "$classes" \
  ports/android/src/fr/estrasse/flux/HttpSource.java \
  ports/android/src/fr/estrasse/flux/MediaSource.java \
  ports/android/src/fr/estrasse/flux/UpdatePackage.java \
  ports/android/tests/HttpSourceTest.java \
  ports/android/tests/MediaSourceTest.java \
  ports/android/tests/UpdatePackageTest.java
java -ea -cp "$classes" fr.estrasse.flux.HttpSourceTest
java -ea -cp "$classes" fr.estrasse.flux.MediaSourceTest
java -ea -cp "$classes" fr.estrasse.flux.UpdatePackageTest
```

`HttpSourceTest` couvre l’origine exacte de l’API du fournisseur, les redirections, les plages d’octets et la révocation. `MediaSourceTest` couvre les changements d’origine pour le média, les variantes HLS, les segments et les clés, les plages MP4 et les refus d’accès au réseau privé.

Pour le contrôle sur Android TV, ouvrir un MP4 depuis un serveur HTTPS dépourvu d’en-tête CORS, puis demander une position éloignée du début. Pour le direct, essayer une adresse HTTP autorisée qui redirige vers un manifeste HLS sur un CDN HTTPS, puis une adresse qui redirige vers un flux MPEG-TS brut. Vérifier la première image décodée et la progression de la lecture dans chaque cas. Fermer le lecteur et vérifier qu’une nouvelle demande sur l’ancienne URL virtuelle reçoit HTTP 403.

Le document local ouvre une session avec `window.prompt("flux-android-media-v1", JSON.stringify({action:"open", url, interactive}))`. Le résultat contient `ok`, `url` et `session`. Fournir une URL réelle ou l’URL virtuelle d’un fournisseur Xtream actif. Utiliser `interactive:false` pour les aperçus automatiques. Fermer la session avec le même nom de commande et `{action:"close", session}`.

## Un fournisseur en HTTP se joint comme dans tout lecteur IPTV

« cette erreur avec les adresses http fait chier, ça marche les autres app », puis « non il fait erreur 513 » (David, 2/12, son boîtier Android TV). Trois choses distinguaient l’application des autres lecteurs, et ne le font plus :

- **Elle se présentait comme un navigateur.** Les requêtes partent du WebView, dont l’identité (« Mozilla/5.0 … Chrome … ») était recopiée vers le fournisseur. Des fournisseurs refusent les navigateurs : un faux fournisseur qui leur répond HTTP 513 reproduit le message de la box. `HttpSource` ne transmet plus cet en-tête ; Android donne alors à la connexion l’identité de toute application (« Dalvik/2.1.0 (Linux; U; Android … ) »). `HttpSourceTest` et `MediaSourceTest` refusent qu’il parte.
- **Elle demandait un accord.** L’adresse HTTP que son utilisateur a tapée ou collée vaut accord : `authorize` rend le passage sans fenêtre, et un média en clair sur un hôte public se lit sans question, redirection vers un autre hôte comprise. Seul le réseau local, où une liste pourrait envoyer un lecteur, demande encore (`MediaAccess.allow`).
- **Elle ne lisait pas une liste M3U en HTTP.** La page la demande par le passage du fournisseur avec `Accept: application/x-flux-title-list` : `HttpSource` la rend telle qu’envoyée, sans la réécrire ni la plafonner comme le manifeste d’un flux, et ne transmet pas cette marque. Une session de lecture n’accepte jamais cette marque.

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

## Mise à jour directe

« quand on fait update, ça peut pas update direct sans m’envoyer sur le site pour dl ? direct update et restart autonome » (David, 2/12). `UpdatePackageTest` couvre ce que l’application accepte : une version nommée comme dans `version.json`, d’où découlent la seule adresse du paquet (`https://flux.estrasse.fr/telechargements/<version>/FLUX-Android.apk`) et celle de sa preuve (`.sha256`, écrite par `deploy/web/preparer-mise-a-jour.py`), puis une copie qui n’accepte que les octets que la preuve désigne.

La page demande la mise à jour par `window.prompt("flux-android-update-v1", JSON.stringify({action:"start", version, build}))`, puis suit `{action:"status"}` (`downloading`, `installing`, `confirming`, `failed`). `UpdateAccess` télécharge, vérifie l’empreinte, le nom du paquet et son numéro de build, puis le remet à l’installateur d’Android, qui refuse lui-même un paquet signé d’une autre clé. Android demande une fois à son propriétaire d’autoriser l’application à installer des paquets ; à partir d’Android 12, les mises à jour suivantes ne demandent plus rien. `UpdateReceiver` rouvre l’application une fois remplacée, là où Android le permet (jusqu’à Android 9 ; à partir d’Android 10 il peut refuser à une application sans écran de s’ouvrir seule).

Une édition destinée à un magasin se construit avec `FLUX_ANDROID_STORE=1 ports/android/build.sh` : le manifeste perd les deux permissions et le récepteur, `UpdateAccess.DIRECT` devient faux, et la page garde son lien.
