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

## Mise à jour directe

« quand on fait update, ça peut pas update direct sans m’envoyer sur le site pour dl ? direct update et restart autonome » (David, 2/12). `UpdatePackageTest` couvre ce que l’application accepte : une version nommée comme dans `version.json`, d’où découlent la seule adresse du paquet (`https://flux.estrasse.fr/telechargements/<version>/FLUX-Android.apk`) et celle de sa preuve (`.sha256`, écrite par `deploy/web/preparer-mise-a-jour.py`), puis une copie qui n’accepte que les octets que la preuve désigne.

La page demande la mise à jour par `window.prompt("flux-android-update-v1", JSON.stringify({action:"start", version, build}))`, puis suit `{action:"status"}` (`downloading`, `installing`, `confirming`, `failed`). `UpdateAccess` télécharge, vérifie l’empreinte, le nom du paquet et son numéro de build, puis le remet à l’installateur d’Android, qui refuse lui-même un paquet signé d’une autre clé. Android demande une fois à son propriétaire d’autoriser l’application à installer des paquets ; à partir d’Android 12, les mises à jour suivantes ne demandent plus rien. `UpdateReceiver` rouvre l’application une fois remplacée, là où Android le permet (jusqu’à Android 9 ; à partir d’Android 10 il peut refuser à une application sans écran de s’ouvrir seule).

Une édition destinée à un magasin se construit avec `FLUX_ANDROID_STORE=1 ports/android/build.sh` : le manifeste perd les deux permissions et le récepteur, `UpdateAccess.DIRECT` devient faux, et la page garde son lien.
