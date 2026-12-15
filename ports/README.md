# Versions Windows, Linux et Android TV de Dock IPTV

Les trois applications embarquent le dossier `web/` de la révision compilée. L’accueil, le dock, les thèmes, les filtres et les fiches utilisent donc les mêmes fichiers. Le site, lui, ne sert plus que les téléchargements (`site/`) depuis la 0.9.73. Le programme démarre avec ses ressources locales. Les catalogues, flux, images du fournisseur et bandes-annonces distantes nécessitent une connexion.

## Windows et Linux

Depuis la racine, `node --test ports/desktop/main.test.cjs` vérifie hors ligne la navigation, le protocole local et le double lancement avec les API Electron simulées. Un deuxième lancement avec le même dossier de données ramène la fenêtre existante au premier plan.

Depuis `ports/desktop`, avec Node.js 24 et Python 3, exécuter `npm ci --ignore-scripts`, puis construire le paquet voulu.

```shell
npm run package -- win32 x64 out
python3 archive.py "out/Dock IPTV-win32-x64" out/downloads
npm run package -- linux x64 out
python3 archive.py "out/Dock IPTV-linux-x64" out/downloads
```

Le ZIP Windows contient l’exécutable et son moteur Chromium. Le DEB installe le lecteur dans `/opt/flux-iptv` et ajoute une entrée au menu. Le workflow **FLUX Windows et Linux** extrait le ZIP ou installe le DEB sur son système cible, ouvre l’application et vérifie le décodage d’une vidéo de démonstration.

## Android TV

Le build utilise un JDK 17, le SDK Android 35 et les Build Tools 35.0.0. Définir `JAVA_HOME` et `ANDROID_HOME`, puis lancer `bash ports/android/build.sh` depuis la racine du projet. Le fichier produit est `build/android/FLUX-Android-unsigned.apk`. Une installation et ses futures mises à jour doivent porter la même signature de diffusion. Les tests sur émulateur utilisent une signature distincte.

Sur le Mac de diffusion, avec les mêmes variables, signer vers un nouveau fichier.

```shell
bash ports/android/sign-macos.sh sign build/android/FLUX-Android-unsigned.apk build/android/FLUX-Android.apk
```

Le trousseau de session contient l’identité de diffusion sous le nom « FLUX IPTV – Signature Android ». Le script vérifie le certificat avec l’empreinte publique de `ports/android/release-cert.sha256` avant de signer, puis contrôle la signature de l’APK. Pour changer de Mac, restaurer le trousseau depuis une sauvegarde chiffrée. La commande `sign-macos.sh init` sert à la création initiale de l’identité et de son empreinte.

Le lecteur charge ses fichiers embarqués dans Android System WebView, toujours en mode télévision depuis la 0.9.73, même sur une box qui ne se déclare pas comme telle. Le sélecteur de documents ouvre les playlists locales. Pour un compte Xtream sans protocole, l’application essaie HTTPS puis HTTP. Saisir une adresse HTTP vaut autorisation pour cette origine. La lecture d’un média sur un autre hôte du réseau local peut demander une confirmation.

En mode automatique, le lecteur plein écran essaie VLC quand il est disponible, puis le lecteur Android et enfin celui de la page. Les [tests Android](android/tests/README.md) détaillent les essais JVM et les contrôles sur téléviseur.
