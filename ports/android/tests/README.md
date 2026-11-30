# Transport HTTP et média d’Android

Depuis la racine du dépôt, ces commandes compilent les deux scénarios JVM. Ils utilisent des réponses en mémoire et ne demandent aucun identifiant.

```sh
classes=$(mktemp -d)
javac --release 8 -d "$classes" \
  ports/android/src/fr/estrasse/flux/HttpSource.java \
  ports/android/src/fr/estrasse/flux/MediaSource.java \
  ports/android/tests/HttpSourceTest.java \
  ports/android/tests/MediaSourceTest.java
java -ea -cp "$classes" fr.estrasse.flux.HttpSourceTest
java -ea -cp "$classes" fr.estrasse.flux.MediaSourceTest
```

`HttpSourceTest` couvre l’origine exacte de l’API du fournisseur, les redirections, les plages d’octets et la révocation. `MediaSourceTest` couvre les changements d’origine pour le média, les variantes HLS, les segments et les clés, les plages MP4 et les refus d’accès au réseau privé.

Pour le contrôle sur Android TV, ouvrir un MP4 depuis un serveur HTTPS dépourvu d’en-tête CORS, puis demander une position éloignée du début. Pour le direct, essayer une adresse HTTP autorisée qui redirige vers un manifeste HLS sur un CDN HTTPS, puis une adresse qui redirige vers un flux MPEG-TS brut. Vérifier la première image décodée et la progression de la lecture dans chaque cas. Fermer le lecteur et vérifier qu’une nouvelle demande sur l’ancienne URL virtuelle reçoit HTTP 403.

Le document local ouvre une session avec `window.prompt("flux-android-media-v1", JSON.stringify({action:"open", url, interactive}))`. Le résultat contient `ok`, `url` et `session`. Fournir une URL réelle ou l’URL virtuelle d’un fournisseur Xtream actif. Utiliser `interactive:false` pour les aperçus automatiques. Fermer la session avec le même nom de commande et `{action:"close", session}`. Les demandes d’autorisation de lecture en clair sont limitées à la session média.
