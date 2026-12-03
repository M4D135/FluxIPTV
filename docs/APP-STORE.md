# Vendre Dock IPTV sur Mac et Apple TV

Décision du 2 décembre 2026 pour la version 0.9.39 (81). Créer deux fiches App Store Connect, avec un prix de téléchargement pour chacune. Un client peut acheter l’édition de son choix. Les identifiants sont déjà distincts, ce qui correspond à ce modèle de vente. [Plateformes et achat universel](https://developer.apple.com/help/app-store-connect/create-an-app-record/add-platforms/) · [Prix d’une app](https://developer.apple.com/help/app-store-connect/manage-app-pricing/set-a-price/)

| Édition | Schéma Xcode | Identifiant du bundle | Destination d’archive |
|---|---|---|---|
| Mac | `FluxIPTV` | `com.m4d135.FluxIPTV` | `generic/platform=macOS` |
| Apple TV | `FluxIPTVTV` | `com.m4d135.FluxIPTV.tv` | `generic/platform=tvOS` |

## Construire les archives

Depuis la racine du dépôt, sur un Mac avec Xcode et les SDK des deux plateformes. Le Mac peut être construit indépendamment. Pour Apple TV, placer le framework reconstruit dans `build/AppStoreDecoder/VLCKit.xcframework` avant de lancer l’archive. La cible de vente lie et embarque ce framework local par Xcode. Ces commandes construisent les archives de contrôle sans signature de distribution.

```bash
FLUX_APP_STORE=1 python3 scripts/generate-xcodeproj.py --mac-tv-only
xcodebuild -project FluxIPTV-AppStore.xcodeproj -scheme FluxIPTV -configuration Release \
  -destination 'generic/platform=macOS' \
  -archivePath build/AppStore-Mac.xcarchive CODE_SIGNING_ALLOWED=NO archive
xcodebuild -project FluxIPTV-AppStore.xcodeproj -scheme FluxIPTVTV -configuration Release \
  -destination 'generic/platform=tvOS' \
  -archivePath build/AppStore-TV.xcarchive CODE_SIGNING_ALLOWED=NO archive
python3 scripts/check-app-store-archive.py build/AppStore-Mac.xcarchive build/AppStore-TV.xcarchive
```

Le projet généré sélectionne le canal App Store. La cible tvOS utilise le décodeur préparé depuis les sources épinglées. Le Mac conserve le bac à sable, le client réseau et la lecture des fichiers choisis. Le contrôle local inspecte le bundle, ses ressources, l’exécutable et le décodeur liés, les architectures, les versions et les mécanismes de mise à jour. Pour l’envoi, créer des archives de distribution dans Xcode, puis utiliser **Organizer › Distribute App › Validate App** avec les identifiants et profils du titulaire. Le serveur Apple effectue ses propres contrôles. [Soumettre avec les SDK demandés](https://developer.apple.com/app-store/submitting/)

## Reconstruire le décodeur de l’Apple TV

Le décodeur interne conserve les API de VLCKit. Le script de reconstruction récupère les révisions exactes du wrapper et de libVLC et utilise les règles de dépendances de cet arbre. Il applique les corrections de FLUX aux sources avant compilation. Prévoir un Mac avec le SDK tvOS, l’accès aux archives amont et un volume de travail pour les outils, les contributions et les objets natifs. Le chemin temporaire doit être vide et sans espaces pour les outils de build amont.

```bash
decoder_work=$(mktemp -d /tmp/flux-vlc-build.XXXXXX)
bash scripts/build-store-tv-decoder.sh "$decoder_work"
mkdir -p build/AppStoreDecoder
ditto "$decoder_work/artifacts/VLCKit.xcframework" build/AppStoreDecoder/VLCKit.xcframework
```

Le résultat attendu est un XCFramework tvOS arm64 pour appareil. Son reçu associe les sources, les patches, la version de Xcode et les empreintes des fichiers. Les sources de la tranche livrée, ses corrections et les notices de ses dépendances doivent rester disponibles pour la distribution commerciale. La CI de reconstruction utilise des permissions de lecture et conserve des artefacts de qualification. Le passage du contrôle binaire précède les essais physiques des images, du son et des sous-titres.

La reconstruction du 2 décembre a produit la tranche arm64 d’UUID `93633EEC-4A74-3EDD-939F-67D70B9B23C2` et son manifeste de confidentialité. Le contrôle binaire a vérifié la disparition des imports `fstatfs` et `statfs`. Le reçu de sources, la liste des symboles et les notices sont dans l’artefact `15601348317`. Le banc physique a confirmé les images et le son après échec sur les deux Apple TV, ainsi que l’affichage d’une piste de sous-titres ASS. La signature de distribution et la validation dans App Store Connect constituent les étapes suivantes. [Reconstruction et audit du SDK](https://github.com/M4D135/FluxIPTV/actions/runs/46869072710)

## Essayer la révision sur ses appareils

Sur un Mac de développement, récupérer la branche de livraison, générer le projet comme ci-dessus et ouvrir `FluxIPTV-AppStore.xcodeproj`. Dans Xcode, sélectionner `FluxIPTV` et **My Mac**, puis **Product › Run**. Pour la version tvOS complète avec le décodeur reconstruit, sélectionner `FluxIPTVTV`, une Apple TV appairée et l’équipe de développement, puis **Product › Run**. L’installation sous l’identifiant du produit met à jour la copie personnelle de cet identifiant. Le build 81 est inférieur au 82 déjà observé sur « Chambre ».

Pour qualifier le lecteur sans remplacer Dock IPTV sur une Apple TV, utiliser le banc indépendant. La première commande emploie la bibliothèque distribuée par VideoLAN. La seconde qualifie la reconstruction déposée dans `build/AppStoreDecoder`. Chaque commande imprime le chemin du projet temporaire à ouvrir dans Xcode.

```bash
python3 scripts/prepare-tvos-playback-smoke.py
python3 scripts/prepare-tvos-playback-smoke.py --store-decoder
```

Choisir le schéma `FluxPlaybackQualification`, régler l’équipe de développement, sélectionner « Chambre » ou « Séjour » et lancer **Product › Run**. Le banc affiche les étapes et journalise les mesures d’images et d’audio. Pour le parcours complet, la console doit aboutir à `PASS: playback resume and recovery (Apple AVPlayer + VLC)`. Son identifiant `com.m4d135.FluxIPTV.PlaybackQualification` permet de retirer uniquement le banc une fois l’essai terminé.

Pour vérifier aussi les glyphes rendus par le décodeur après changement de FreeType ou HarfBuzz, ajouter l’argument de lancement `--subtitle-capture` au schéma du banc. Au marqueur `CAPTURE SUBTITLE`, capturer l’écran de l’appareil avec la commande ci-dessous. L’image doit comporter « FLUX SUBTITLE 742 ». Le texte est une piste ASS distincte de la mire vidéo et de l’interface de l’app.

```bash
xcrun devicectl device capture screenshot --device 'Chambre' --destination /tmp/flux-chambre-subtitle.png
```

## Parcours pour App Review

À l’ouverture de Dock IPTV, sélectionner **Charger une liste** puis **URL M3U**. Coller l’adresse ci-dessous, choisir **Vérifier et ajouter**, ouvrir **Films**, sélectionner **FLUX Demo - Mire de mouvement** et lancer le film. La playlist est publique, sans identifiant et sans abonnement. La vidéo de 120 secondes est une mire animée silencieuse du dépôt. Le public et l’équipe de revue ont accès au même parcours.

```text
https://raw.githubusercontent.com/M4D135/FluxIPTV/9a7b26ca21603807d3db2843947c176b3329102f/docs/demo-review.m3u
```

Texte proposé pour le champ **Notes for Review** des deux fiches, à accompagner de cette adresse.

> Dock IPTV plays playlists and streams supplied by the user. To test it without an account, choose “Load a list”, select “M3U URL” and paste the demo URL above. Choose “Check and add”, open “Films” and play “FLUX Demo - Mire de mouvement”. The moving test pattern is intentionally silent. After 40 seconds, leave the player and reopen the film to try resume. The app supports HTTPS. Some user-supplied IPTV servers, including local devices, only offer HTTP for both the playlist or provider API and the media itself. Their host names are unknown in advance. This is the reason for the App Transport Security exception. The source form warns about sending credentials over HTTP. Privacy information is available in Settings under Library.

Réunir des captures de la version de vente sur chaque plateforme, avec des médias dont les droits sont documentés. Les captures d’un banc de diagnostic peuvent contenir des marqueurs de test ou des contenus tiers. Apple examine également la disponibilité des sources de démonstration et les droits des services et visuels présentés. [App Review Guidelines, notamment 2.1, 2.4.5, 5.1.1 et 5.2](https://developer.apple.com/app-store/review/guidelines/)

## Confidentialité, décodeur et chiffrement

- La politique se lit dans Réglages › Bibliothèque, même hors ligne. Utiliser son adresse publique dans les deux fiches. Le support est le suivi public du projet. Les déclarations App Privacy doivent couvrir les pratiques de l’app et de ses partenaires, notamment les portraits facultatifs de TVmaze, le lecteur officiel YouTube sur Mac et, depuis le 2 décembre, la recherche de bandes-annonces : le nom, l’année et le numéro public du film ouvert sont envoyés à Wikidata, ses titres à Internet Archive, l’identifiant d’une vidéo à YouTube (réglage « Chercher les bandes-annonces en ligne », activé par défaut, décrit dans la politique). Le manifeste livré dans le bundle de l’app décrit les usages déclarés par le projet. [Politique publique](https://github.com/M4D135/FluxIPTV/blob/work/fluxiptv-web/docs/CONFIDENTIALITE.md) · [Support](https://github.com/M4D135/FluxIPTV/issues) · [App Privacy Details](https://developer.apple.com/app-store/app-privacy-details/)
- Le Mac embarque le framework universel VLCKit 3.7.3 (`319ed2c0`, libVLC `79128878`). Le paquet mobile est épinglé à `7f98c70f` (libVLC `f7caf7922`). La LGPL 2.1 est incluse et Réglages › Diagnostic indique les attributions. Pour la vente dans les territoires retenus, conserver les sources correspondantes, les notices des composants et les justificatifs de droits applicables aux codecs et aux visuels. [Licence et distribution de la révision VideoLAN](https://github.com/videolan/vlckit/blob/7f98c70f9f0c11fbdf828220890bd6280361ae99/README.md#license)
- Sur tvOS, Apple demande un manifeste dans le bundle du SDK qui appelle une API à motif obligatoire. Le binaire VideoLAN épinglé importe notamment `mach_absolute_time`, `stat`, `fstatfs` et `NSUserDefaults`. Le paquet source n’apporte pas de manifeste. Le dSYM de la tranche arm64 identifie les deux appels à `fstatfs` dans `IsRemote(fd)` de libVLC. Ils lisent le drapeau `MNT_LOCAL` pour adapter la lecture à un volume réseau. La raison `E174.1` permet au code de FLUX de vérifier la place avant écriture du tampon dans `LiveTransportBuffer.swift`. Elle ne décrit pas le comportement du SDK. David a retenu la reconstruction interne en conservant VLC. La vente tvOS avec le binaire officiel identifié reste bloquée. Le framework interne embarque son manifeste et la recette produit une liste des appelants pour contrôler les motifs lors de chaque mise à jour des dépendances. Pour reprendre l’audit, examiner `nm -u` et symboliser les appels avec le dSYM dont l’UUID est identique à celui du Mach-O. Le contrôle d’archive reconnaît la tranche auditée par son UUID et signale le blocage, même si on lui ajoute simplement un fichier de manifeste. [Deux appels et implémentation dans libVLC](https://github.com/videolan/vlc/blob/f7caf7922478f6cb7f1654b813d0c462d3e86f4a/modules/access/file.c#L73) · [Motifs admis par Apple](https://developer.apple.com/documentation/bundleresources/app-privacy-configuration/nsprivacyaccessedapitypes/nsprivacyaccessedapitypereasons) [API à motif obligatoire](https://developer.apple.com/documentation/bundleresources/describing-use-of-required-reason-api) · [Exigences pour les SDK tiers](https://developer.apple.com/support/third-party-SDK-requirements/)
- Les binaires du décodeur contiennent notamment libssh2 et libgcrypt. Le titulaire doit répondre aux questions de chiffrement pour chaque édition et territoire, fournir les justificatifs demandés et reporter la réponse ou le code délivré par Apple si applicable. La configuration laisse la question ouverte. [Conformité à l’exportation](https://developer.apple.com/help/app-store-connect/manage-app-information/overview-of-export-compliance/) · [Documents relatifs au chiffrement](https://developer.apple.com/help/app-store-connect/reference/app-information/export-compliance-documentation-for-encryption/)

## Réglages du compte vendeur

Le titulaire active le contrat des applications payantes et complète les informations fiscales et bancaires. Pour chaque fiche, renseigner prix, territoires, classification d’âge, droits de contenu, support, politique de confidentialité et contact de revue. Vérifier la disponibilité du nom de chaque fiche et du couple version/build dans le compte avant signature. Pour l’Union européenne, renseigner le statut de professionnel et les coordonnées demandées s’il y a lieu. [Contrats payants](https://developer.apple.com/help/app-store-connect/manage-agreements/sign-and-update-agreements/) · [Statut de professionnel dans l’UE](https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-european-union-digital-services-act-trader-requirements/)
