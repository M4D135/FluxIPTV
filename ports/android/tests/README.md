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

Le document local ouvre une session avec `window.prompt("flux-android-media-v1", JSON.stringify({action:"open", url, interactive}))`. Le résultat contient `ok`, `url` et `session`. Fournir une URL réelle ou l’URL virtuelle d’un fournisseur Xtream actif. Utiliser `interactive:false` pour les aperçus automatiques. Fermer la session avec le même nom de commande et `{action:"close", session}`. Les demandes d’autorisation de lecture en clair sont limitées à la session média.

## Mise à jour directe

« quand on fait update, ça peut pas update direct sans m’envoyer sur le site pour dl ? direct update et restart autonome » (David, 2/12). `UpdatePackageTest` couvre ce que l’application accepte : une version nommée comme dans `version.json`, d’où découlent la seule adresse du paquet (`https://flux.estrasse.fr/telechargements/<version>/FLUX-Android.apk`) et celle de sa preuve (`.sha256`, écrite par `deploy/web/preparer-mise-a-jour.py`), puis une copie qui n’accepte que les octets que la preuve désigne.

La page demande la mise à jour par `window.prompt("flux-android-update-v1", JSON.stringify({action:"start", version, build}))`, puis suit `{action:"status"}` (`downloading`, `installing`, `confirming`, `failed`). `UpdateAccess` télécharge, vérifie l’empreinte, le nom du paquet et son numéro de build, puis le remet à l’installateur d’Android, qui refuse lui-même un paquet signé d’une autre clé. Android demande une fois à son propriétaire d’autoriser l’application à installer des paquets ; à partir d’Android 12, les mises à jour suivantes ne demandent plus rien. `UpdateReceiver` rouvre l’application une fois remplacée, là où Android le permet (jusqu’à Android 9 ; à partir d’Android 10 il peut refuser à une application sans écran de s’ouvrir seule).

Une édition destinée à un magasin se construit avec `FLUX_ANDROID_STORE=1 ports/android/build.sh` : le manifeste perd les deux permissions et le récepteur, `UpdateAccess.DIRECT` devient faux, et la page garde son lien.
