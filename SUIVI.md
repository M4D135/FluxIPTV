# Suivi du travail — Dock IPTV (anciennement FLUX IPTV)

## 21 décembre · 0.9.92 (136) — Connexion Xtream et HTTP 521

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 3 h 39 (Paris) depuis `579b5e02`.
L’erreur indique si le compte a pu être vérifié avant l’échec du catalogue et signale
la redirection observée. Le diagnostic utilise des libellés fixes et ne reprend aucune
adresse ni donnée du compte. Dans Réglages → Sources sur Windows, une actualisation réussie
affiche le protocole et la redirection éventuelle. Une liste ouverte depuis le stockage local
ne suffit pas à valider la connexion.

En cas de 521 sur les catégories, Windows, Linux et Android épargnent au serveur les relances
automatiques observées après l’échec du catalogue. Sur macOS et Apple TV, le client Xtream
évite de redemander les sections ayant répondu 521. La cause de la réponse sur l’ASUS reste à
identifier. Les essais utilisent exclusivement des réponses simulées pour cette erreur.

Les [tests Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50715134311) sur `24d8a3dc`
couvrent la connexion directe, la redirection, la réponse après validation du compte et le zapping.
Le code de `25ceac23` est identique, seul le déclenchement du test change sur la branche de validation.
Les 301 tests JavaScript, les 80 tests Python et les deux tests Java du relais HTTP passent.
Sur 725 tests Swift, deux ont été ignorés et aucun n’a échoué. Les cinq téléchargements ont
été contrôlés par SHA-256. Les modules Windows 0.9.91 et 0.9.92 acceptent l’annonce signée.
L’IPA Apple TV reste à signer.

## 21 décembre · 0.9.91 (135) — Zapping sur Windows et erreur HTTP 521

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 3 h 23 (Paris) depuis `31e568e4`.
Sur Windows, le direct s’arrête dès que le lecteur reçoit une 521. Le code reste visible
et l’utilisateur peut relancer la chaîne ou en choisir une autre. Le chargeur HLS respecte
aussi la désactivation de la reconnexion et le réglage de zéro tentative.

En changeant de chaîne pendant la lecture, la 0.9.90 demandait quatre fois la même liste HLS
en sept secondes sur une erreur 521 simulée. La 0.9.91 la demande une seule fois.
Les [tests Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50713551514) sur `ea992f9a`
utilisent le code de `54526550` avec le déclenchement du test activé sur la branche de validation.
Sous Windows, le test ouvre le direct, passe à la deuxième chaîne, contrôle le code affiché
et le nombre de demandes puis vérifie la reprise vidéo. Les essais locaux avec le ZIP Windows
couvrent aussi une 521 en cours de lecture et le redémarrage avec et sans catalogue conservé.
Une 521 reçue à la connexion au compte reste une réponse du serveur, de cause indéterminée.

Les 300 tests JavaScript et les 80 tests Python passent. Sur 724 tests Swift, deux ont été ignorés,
aucun n’a échoué. Les cinq téléchargements ont été vérifiés intégralement par SHA-256. Les annonces
Mac et Windows sont signées. Les modules Windows 0.9.90 et 0.9.91 acceptent l’annonce publiée.
Le paquet Apple TV est fourni sans signature.

## 21 décembre · 0.9.90 (134) — Redirections de l’API Xtream

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 2 h 04 (Paris) depuis `39b5937f`.
Sur Windows et Linux, le chargement du compte suit un déplacement de l’API sur le même serveur
et le passage de HTTP à HTTPS sur le même hôte aux ports habituels. Si le serveur ou le port
change, une confirmation affiche les deux origines. « Annuler » est sélectionné par défaut.
Le refus interrompt la demande. Les boucles, les changements de paramètres, les pages étrangères
à l’API et les retours de HTTPS vers HTTP restent bloqués.

L’adresse validée est utilisée pour le catalogue et les adresses de lecture construites par Dock IPTV.
Les [tests Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50704624389) sur `1d4b3d57`
couvrent une redirection refusée, un déplacement accepté sur le même serveur et une fiche de film.
Essais Electron avec les modules extraits des deux paquets et des serveurs simulés. Le changement de
serveur a été testé en cas de refus et d’accord, ainsi que la réouverture de la liste. Aucun compte réel
utilisé. La destination exacte de la redirection du fournisseur reste à vérifier sur l’appareil.

Les 298 tests JavaScript et les 80 tests Python passent. Sur 724 tests Swift, deux ont été ignorés,
aucun n’a échoué. Les cinq téléchargements ont été vérifiés intégralement par SHA-256. Les annonces
Mac et Windows sont signées. Les modules Windows 0.9.89 et 0.9.90 acceptent l’annonce publiée.
L’IPA Apple TV reste à signer.

## 21 décembre · 0.9.89 (133) — Diagnostic de la connexion Xtream

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 1 h 52 (Paris) depuis `7577dc3d`.
Sur Windows et Linux, le message précise si la connexion échoue au contrôle du compte ou au
chargement du catalogue. Un code entre crochets distingue notamment un nom introuvable, une
coupure, un refus de connexion, un proxy et une redirection refusée. Seuls des libellés prédéfinis
passent au formulaire et à la reprise de la source. Une réponse HTTP du fournisseur garde son
statut. Le diagnostic ne relance pas la requête et n’affiche ni adresse ni identifiants.

Le [contrôle Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50703394736) sur
`bf8a8270` vérifie la redirection, la connexion HTTP et la fiche d’un film. Essais Electron avec les
modules des deux paquets et un fournisseur simulé. Après fermeture et réouverture sans catalogue
local, l’erreur DNS simulée apparaît et la source reste enregistrée. Le code à relever sur
l’appareil concerné reste inconnu.

Les 294 tests JavaScript et les 80 tests Python passent. Sur 724 tests Swift, deux ont été ignorés,
aucun n’a échoué. Les cinq téléchargements ont été vérifiés intégralement par SHA-256. Les annonces
Mac et Windows sont signées. Les modules Windows 0.9.88 et 0.9.89 acceptent l’annonce publiée.
L’IPA Apple TV reste à signer.

## 21 décembre · 0.9.88 (132) — Connexion Xtream sous Windows et Linux

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 1 h 36 (Paris) depuis `cc907287`.
Sur Windows et Linux, le client réseau de l’application interroge directement l’API Xtream
en HTTP ou HTTPS. Le catalogue et les fiches peuvent ainsi se charger même quand le fournisseur
n’autorise pas les requêtes du navigateur. Les refus d’accès du fournisseur restent signalés.

Les [essais Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50701503509) sur
`aa31fcf5` ont validé la connexion à un fournisseur HTTP de test sans en-tête CORS. Windows
a conservé la liste M3U, les favoris, les réglages et la position après redémarrage.
En local, les essais Electron sur le code extrait des paquets couvrent aussi le retour du
catalogue Xtream après relance et un refus HTTP 403. Aucun compte réel utilisé.

Les 292 tests JavaScript et les 80 tests Python passent. Sur 724 tests Swift, deux ont été
ignorés et aucun n’a échoué. Les cinq téléchargements ont été vérifiés intégralement par
SHA-256. Les annonces Mac et Windows sont signées. Les modules Windows de la 0.9.87 et de
la 0.9.88 acceptent l’annonce publiée. L’IPA Apple TV reste à signer.

## 21 décembre · 0.9.87 (131) — Contraste du catalogue, lettre par lettre

Publiée sur [flux.estrasse.fr](https://flux.estrasse.fr/) à 0 h 37 (Paris) depuis `87b61c4c`.
Sur le bandeau des films et séries, la couleur de chaque lettre suit la luminosité de la jaquette
derrière elle, même à l’intérieur d’un mot. Le menu, les commandes et le dock restent sur un fond
assombri. Dans les réglages, « Automatique » reprend la valeur enregistrée de « Aucun ». Lorsqu’un
fournisseur autorise l’affichage de l’image mais bloque la lecture de ses pixels, le navigateur
conserve le texte blanc sur un fond plus sombre.

Le [contrôle Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50695429463) a réussi
sur `af78bfbc`. Les essais locaux couvrent les fonds blanc, vert vif, bleu pâle, noir et bicolore,
dans les deux sens. Les 288 tests web et les 80 tests des scripts passent. Les 724 tests Swift
comptent deux tests ignorés et aucun échec. Cinq captures ciblées sur Mac incluent le bandeau des
épisodes. Les compilations de distribution macOS et tvOS ont réussi.

Les cinq fichiers servis ont été retéléchargés intégralement et vérifiés par SHA-256. Les annonces
Mac et Windows sont signées. Les modules Windows 0.9.86 et 0.9.87 valident la mise à jour. Le Mac
universel conserve son certificat, et l’APK Android porte le certificat attendu. L’IPA tvOS reste
à signer. Aucune installation sur les appareils de David.

Après publication, le [test Mac](https://github.com/M4D135/FluxIPTV/actions/runs/50695429475)
a validé le contraste puis échoué sur le repli de la colonne TV. Même résultat en local sur
`af78bfbc`. Depuis « Toutes les chaînes », il faut monter par les pays et le guide avant de
rejoindre l’en-tête. Le scénario corrigé ajoute la pression sur Haut manquante. Trois passages
sur Mac vérifient le repli et le retour à la première chaîne. Aucun changement dans les paquets.

## 20 décembre · 0.9.86 (130) — Vignettes du lecteur et mémorisation sous Windows

La version `7d1b0173` est en ligne depuis 22 h 38 (Paris) sur flux.estrasse.fr.
Les cinq téléchargements ont été relus intégralement et leurs empreintes SHA-256 correspondent.
Le Mac universel porte le même certificat que la version précédente. Les annonces Mac et Windows
sont signées. Le module de mise à jour Windows est identique à celui de la 0.9.85.
L’IPA tvOS est à signer. Aucune installation sur les appareils de David.

Mac et Apple TV partagent le bandeau des épisodes. Windows reprend les vignettes de la fiche en bas
de l’image avec les saisons, la progression et les épisodes vus. Les chaînes gardent le volet latéral.
Sous Windows, la case de mémorisation était décochée dans les options repliées. Elle est maintenant
visible et cochée par défaut. Il faut ajouter une fois les listes qui n’avaient jamais été enregistrées.

Le [contrôle Windows et Linux](https://github.com/M4D135/FluxIPTV/actions/runs/50683075524) a réussi
sur `69643a10`, avec redémarrage du programme Windows, catalogue M3U, favoris, préférences et position.
Les essais locaux couvrent aussi le lien M3U et Xtream hors ligne, l’import temporaire, la reprise d’une
liste de la 0.9.85 et trois parcours du lecteur Mac. Les builds de distribution macOS et tvOS ont réussi.
Après publication, le test de la fiche attend le remplacement des cartes à la fermeture du lecteur
avant de naviguer. Trois passages locaux consécutifs ont réussi.

## 19 décembre · 0.9.85 (129) — Publiée : des touches à symbole partout, la bande-annonce de Windows

David, 19/12 : « go tout terminer », puis pour les Apple TV « Oui, écran éteint seulement » et « go osef pete tout ».
Publiée le 19 décembre 2026 à 11 h 53 (Paris) sur flux.estrasse.fr depuis `c7c11965` (main et `work/claude-0985`) :
cinq paquets, leurs empreintes et `SHA256SUMS` conformes en ligne (`verifier.sh` : 5 sur 5, APK retéléchargé identique,
annonce Mac en 0.9.85, six fichiers du site identiques au dépôt), annonces Mac et Windows signées. Essai GitHub Windows
et Linux 50478109906 réussi sur `ce81d4f4` ; 284 essais web. `DockUpdate.exe` repris de la 0.9.82 (source inchangée,
arbre `6b19c82c` ; Go absent du Mac).

Apple TV : Dock IPTV tournait en arrière-plan sur Chambre et Séjour (l'état de l'écran ne se lit pas) ; fermé à
distance sur le mot de David, puis 0.9.85 (129) installée par-dessus la 0.9.81 (125), données gardées, application non
relancée. Profil local jusqu'au 22 décembre 2026 à 12 h 01.

Contenu : les lots 1 à 3 ci-dessous. **Pas vérifié** : une bande-annonce jouée jusqu'au bout sur un vrai PC, un vrai
téléviseur Android, la 0.9.85 ouverte sur les Apple TV.

## 19 décembre · 0.9.85 (129) — Lot 3 : des touches à symbole sur Mac et Apple TV (`FluxIPTVMac/`)

La règle du lot 2 (David, 19/12 : « juste des logos et symbole faciles a comprendre pour eviter les crop de texte dans
les boutons »), pour le Mac et l'Apple TV. Commit local, rien de poussé ni de publié.

- **Une touche d'action porte son seul symbole** ; son nom est lu par VoiceOver, est la bulle d'aide du Mac (`.help`)
  et, sur l'Apple TV, s'écrit sous la touche choisie pendant 2,5 s, au-dessus de tout l'écran (`signName`, `signNames()`
  posé sur l'écran, chaque feuille et chaque couverture ; `FluxSign` pour les touches simples). Fiche, guide, sources
  des réglages, dock et réserve, fenêtres et formulaires (Fermer, Annuler, Enregistrer, Réaffecter, Vérifier et
  ajouter), panneau de chargement, recherche, colonne (Actualiser, Défilement, Dossier dans le dock…).
- **Réglages, accueil, formulaire de source** : le symbole dans la touche, le nom à côté, qui passe à la ligne
  (`DeskKeyStyle` dessine l'icône du `Label` dans la touche et son titre à côté ; chaque `.deskKey()` a reçu un
  symbole). Aussi « Charger une liste » de l'accueil, « Ma bibliothèque », « Mettre à jour maintenant », « Guide des
  programmes » (Apple TV).
- **Fiche** : ▶ carré ; d'une série, « S1 · E2 » écrit à côté ; sans bande-annonce, « Pas de bande-annonce » à côté de
  la touche grise ; « Retour au catalogue » devient ‹.
- **Lecteur** : plus de nom sous les touches rondes du Mac ; l'Apple TV n'écrit que celui de la touche choisie ; les
  secondes du saut dans la flèche (`gobackward.15`…, de 5 à 90 s) ; « Retour » et « Programmes » en symboles.
- **Guide** : « Maintenant », « Réessayer », la recherche et les touches d'une émission en symboles ; les jours restent
  écrits ; les résultats de recherche gardent leur cadre (`deskKey(framed:)`).
- **Le texte reste** : onglets, catégories, pays, filtres, lignes de la colonne et des menus, valeurs des réglages,
  panneaux personnels, menus contextuels, tuiles d'actions d'un titre, « Ouvrir dans VLC externe » (Mac, lecture en
  échec).

Contrôles : banc du Mac sans fenêtre (`FLUX_CATALOG_UI_BACKGROUND`, 17 écrans) réussi et comparé à
`releve-0985/lot3/avant/` ; l'essai de la fiche est adapté (▶ est carré : 40 points au moins au lieu de 100). Apple TV :
compilation et banc du simulateur (7 écrans, simulateur temporaire supprimé, `releve-0985/lot3/tv-apres/`) réussis ;
tailles minimales du focus adaptées (▶ 64 × 64, Annuler du chargement, « Charger une liste »). Bulle du nom vérifiée
dans le simulateur sur la fiche d'un film et d'une série (durée allongée le temps de l'essai, puis remise à 2,5 s,
`releve-0985/lot3/tv-bulle.png`). Les captures du Mac (`cacheDisplay`) ne savent pas dessiner le verre du système :
les textes posés dessus y sortent noirs sur noir, comme déjà en 0.9.84 (essai : `releve-0985/lot3/essai-verre-capture.png`) ;
David confirme qu'ils sont blancs dans l'application. Avec `FLUX_UI_EFFECTS=material`, les réglages sortent lisibles
(`releve-0985/lot3/reglages-lisibles.png`). **Pas vérifié** : un vrai Apple TV.

## 19 décembre · 0.9.85 (129) — Lot 2 : des touches à symbole, sans texte coupé (`web/`)

David, 19/12 : « n'ecris rien dans les boutons … juste des logos et symbole faciles a comprendre pour eviter les crop
de texte dans les boutons ». Windows, Linux et Android TV (le même `web/`). Commit local, rien de poussé ni de publié.

- **Une touche d'action porte son seul symbole** (`namedButton`) ; son nom est son `title` et son `aria-label`. La souris
  montre le nom ; au clavier ou à la télécommande, une bulle l'écrit sous la touche choisie pendant 2,5 s
  (`showKeyNames`, `:focus-visible`, dans la fenêtre ouverte, jamais hors de l'écran). Fiches, lecteur, guide, fenêtres
  de choix, mises à jour, réserve, sources.
- **Le texte reste quand il est le contenu** : catégories, saisons, jours, pistes, profils, épisodes, valeurs des
  réglages, lignes de menu, studio d'apparence, « Guide TV » de la colonne, noms du dock.
- **Réglages, accueil, formulaire de source** : le symbole dans la touche, le nom écrit à côté, qui passe à la ligne
  entre deux mots (`captionedKey`, un clic sur le nom presse la touche).
- **Fiche d'une série** : « S1 · E1 » écrit à côté de ▶ ; **reprise** : l'heure à côté de ▶. **Bande-annonce** : ▶ dans
  un cadre, ■ pendant la lecture ; l'état (« Pas de bande-annonce », chargement) écrit à côté de la touche.
- **Lecteur** : plus de légende sous les icônes rondes ; les secondes du saut sont écrites dans la flèche.
- Nouveaux symboles Linux/Android TV (texte, lecture encadrée, arrêt, points, cases, crayon, recommencer, marche, pile,
  pause, muet, sauts) ; Windows gagne « arrêt ». Tuiles de thème de Windows : nom et description entiers.

Contrôles : 284 essais web ; captures de tous les écrans de Windows en 1280 × 720 et en 900 × 600 comparées à
`releve-0985/avant/`, avec un relevé automatique : aucune touche sans nom, aucune touche sans symbole, aucun texte coupé
dans une touche ; bulle vérifiée au clavier ; Linux et Android TV comparés à la 0.9.84 (`releve-0985/apres/lot2/`).
**Pas changé** : les « … » des cartes du catalogue (ligne des genres, résumé) et des noms longs sous les icônes du dock,
comme avant. Essai GitHub `ports-desktop.yml` (run 50473294521, après l’adaptation de l’essai de la télécommande qui
lisait le texte de « Réaffecter ») : applications Windows et Linux construites, installées et vérifiées. **Pas vérifié** :
un vrai téléviseur.

## 19 décembre · 0.9.85 (129) — Lot 1 : la bande-annonce de Windows

David, 19/12, photo de son PC HP : « version windows bug bande annonces », puis « go ameliorer ». Commit local, rien de
poussé ni de publié.

- **Le rectangle blanc** venait d’une vidéo Dailymotion : la politique de l’application n’autorise que YouTube, le
  cadre restait vide et cachait la jaquette. Dailymotion est retiré (son lecteur répond 403 à toute application sans
  compte chez lui) ; une adresse Dailymotion gardée sur un appareil est ignorée. Textes et politiques de
  confidentialité mis à jour.
- **YouTube sous Windows et Linux** : la page `flux://app` n’a pas d’adresse web et YouTube y répond « erreur 153 ».
  L’application sert désormais sur 127.0.0.1, port libre, une seule page qui tient le lecteur et relaie ses messages
  (`ports/desktop/trailer-page.cjs`) ; la fiche demande son adresse à `flux://app/-/trailer-page`. Android TV et le
  web gardent le cadre direct. Chromium demande une permission avant qu’une page hors réseau atteigne 127.0.0.1
  (« Local Network Access ») : `loopback-network` est accordée, rien d’autre.
- **La jaquette reste** tant que la vidéo ne joue pas vraiment : le lecteur attend, transparent, et ne se montre qu’à
  l’état 1 de YouTube ou à la première image d’un fichier. Échec : source suivante, sinon jaquette et « Bande-annonce
  indisponible. ». Fin de la vidéo : retour à la jaquette.

Contrôles : 284 essais web ; Chrome 159 sans fenêtre : page `file://` → page intermédiaire → YouTube joue, messages
dans les deux sens ; une page publique est refusée par Chromium (`ERR_BLOCKED_BY_LOCAL_NETWORK_ACCESS_CHECKS`), d’où la
permission. Banc `bande-annonce.mjs` : lancement automatique, à la main, YouTube refusé (fichier iTunes à la place),
tout refusé, rien trouvé (`releve-0985/apres/lot1/`). Essai GitHub du 19/12 (run 50473294521), dans les vraies
applications Windows et Linux : la page intermédiaire se charge à son adresse et YouTube y répond (`onReady`, état -1),
sans l’erreur 153. **Pas vérifié** : une bande-annonce qui joue jusqu’au bout sur un vrai PC.

## 18 décembre · 0.9.84 (128) — Les réglages du Mac sous Windows, et les défauts connus

David, 18/12 : « oui, ajoute les réglages du Mac qui manquent à Windows et corrige tout partout », puis « ok » pour pousser et publier.
Publiée le 18 décembre 2026 au soir sur flux.estrasse.fr : cinq paquets et leurs empreintes conformes, annonces Windows et
Mac signées. Essai GitHub Windows et Linux 50392497821 réussi sur `239f170c`. Rien d’installé sur les Apple TV.

Ajouté à Windows, d’après les vues du Mac :

- **Apparence** : studio en plein écran (fonds, thèmes, diaporama réglé sur l’horloge comme sur le Mac, ordre des images),
  couleurs de chaque écran, image du titre et son voile, portée du thème, jaquettes affichées ou non.
- **Dock** : sous-dossiers sur quatre niveaux, 26 icônes, bibliothèques automatiques, listes de favoris en dossiers,
  « Retirer des récents du dock ».
- **Sources** : plusieurs sources gardées ; une seule sert, les autres attendent avec leur liste. Celle dont le
  fournisseur est en panne reste dans la page et ne se perd plus quand on en choisit une autre.
- **Bibliothèque** : réserve de jaquettes et de résumés sur le disque, préparée quand l’ordinateur est libre.
- **Télécommande** : plan des zones de l’écran, télécommande dessinée (noire ou aluminium) à côté de l’image.
- **Réseau, Audio, Diagnostic** : mêmes choix que sur le Mac, huit dernières lectures, « Essayer … » une autre version
  quand celle qui joue échoue, licences, politique de confidentialité propre à Windows (**texte à relire par David**).

Défauts corrigés :

- « À chaque démarrage » actualise enfin la liste (Windows, Linux, Android TV).
- Une sauvegarde rendait un dossier à l’icône « Étoile » sous forme de section.
- Mac et Apple TV : le voile « Léger » se disait par défaut alors que c’est « Aucun » ; les infobulles des dossiers du
  dock restaient en français dans l’interface anglaise.
- Anglais : près de quarante textes sans traduction, dont dix fonds dessinés et dix-sept icônes de dossier.

Contrôles : 284 essais web, neuf bancs navigateur, mesures du Mac (`parity.mjs`), Linux et Android TV identiques à la
0.9.83 sur 36 écrans, applications Mac et Apple TV compilées. Le nouveau passage de `smoke.mjs` (studio, confidentialité,
liens, images gardées) réussit dans la vraie application sous Windows. Reste un essai sur un vrai PC, à la main.
Saisons et épisodes ne se gardent toujours pas dans le dock hors du Mac et de l’Apple TV.

## 18 décembre · 0.9.83 (127) — Windows reprend le dessin du Mac

David, 18/12 : « la version windows est horrible, elle devait etre 100% pixel perfect comme la version macosx ! »

- Tous les écrans de Windows sont redessinés d'après les captures et les mesures de l'application Mac : accueil,
  catalogues (jaquettes, grandes, larges, liste), chaînes, fiches, favoris, recherche, guide, lecteur, réglages,
  réglages du lecteur et fenêtres. Le point du Mac devient `--mac` en CSS : tout suit la taille de la fenêtre.
- `web/windows.css` porte l'apparence, `windows-symbols.mjs` les pictogrammes redessinés, `windows-look.mjs` le fond
  d'un titre fondu dans sa couleur, `windows-settings.mjs` et `windows-guide.mjs` les deux écrans dont la structure
  change. `boot.js` ne les charge que sous Windows.
- Police Inter 4.1 (licence OFL, accord de David) : San Francisco et SF Symbols ne sortent pas des appareils Apple.
- La jaquette survolée montre l'étoile et « … », comme sur le Mac. Un clic droit ouvre « Favoris, listes et dock »,
  qui mène à l'affichage du catalogue. Dans le guide, la flèche gauche depuis une chaîne rend la main à la colonne.
- La politique de contenu d'Electron refuse un `style` écrit dans le balisage : les tailles des pictogrammes se posent
  par le script. Un banc sans cette politique ne le voit pas.

Le dock (David, le même jour : « le dock n'a rien a voir aussi ») est réécrit sur les mesures de `FluxDock` :

- Loupe autour du pointeur qui garde l'icône sous la souris, ressorts, halo, nom au-dessus des miniatures, traits entre
  les groupes, barre qui déborde rangée dans « Autres », quatre positions et les 19 thèmes, dont les images en pixels.
- Les dossiers et les listes s'ouvrent en éventail au-dessus de leur icône, le fond s'assombrit. Un clic droit donne le
  menu du Mac : ouvrir, icône du dossier (26 dessins), gérer, retirer, position, thème, agrandissement, sélection.
- Une icône se déplace en la glissant. Au clavier : flèches, Début, Fin, Entrée, Échap.
- `windows-dock.mjs` dessine, `windows-loupe.mjs` calcule (sans page, essayé par `Tests/Web/windows-dock.test.mjs`),
  `windows-pixels.mjs` peint les thèmes en pixels. `dock-sections.mjs` leur passe la main sous Windows seulement.
- L'accueil centre ses rangées basses comme SwiftUI, et l'écran de bienvenue est celui du Mac.

Linux et Android TV : 36 écrans comparés à la 0.9.82, identiques. Le paquet Android n'emporte ni la feuille de style
ni la police de Windows. Mac et Apple TV ne changent pas.
Essais : `ports/desktop/parity.mjs` garde les mesures prises sur le Mac (moins d'un point d'écart) et suit le nouveau
trajet au clavier ; 262 essais web et neuf bancs navigateur. `library-browser.mjs` attend que le dock soit
redessiné : il appuyait deux millisecondes avant, et échouait au hasard, 0.9.82 comprise.

Publiée le 18/12/2026 vers 20 h 53 depuis `825418da` : cinq paquets conformes, annonces Windows et Mac signées, essai GitHub
50375173136 réussi sous Windows et Linux. `DockUpdate.exe` est celui de la 0.9.82 (`ports/desktop/update` n'a pas
changé, Go absent du Mac). Rien n'est installé sur les Apple TV.

Les réglages du Mac encore absents de Windows arrivent avec la 0.9.84.

## 18 décembre · 0.9.82 (126) — Lancement, fiche d’épisode et barre de lecture sur Android TV

David, 18/12 : « sur android au lancement? pendant 10s on a ça, ensuite ça va », avec une photo de
l’accueil qui disait « Séries · 0 séries ». La liste gardée s’ouvre en une seconde, puis son catalogue
(versions réunies, profil appliqué) se prépare. L’accueil comptait ce catalogue avant qu’il existe.

- L’accueil compte la liste elle-même en attendant. Si le profil cache des titres, il dit
  « Chargement du catalogue… ».
- Une pièce ouverte entre-temps dit qu’elle charge, au lieu de « Aucun titre ». Elle garde son pays et sa
  catégorie, que la liste vide effaçait, et donne la télécommande à ses titres. Elle s’ouvre dès l’appui
  sur OK : la préparation repassait devant elle (`scheduler.yield`).
- « Actualiser » et l’actualisation en silence laissent l’ancien catalogue à l’écran jusqu’au nouveau.
- Préparation : 597 → 340 ms dans Node sur 165 000 titres, mêmes identités sur 10 millions d’éléments
  comparés. Dans Chrome ralenti six fois, l’accueil donne le bon compte à 1,2 s au lieu de 5,4 à 8,7 s.

David, 18/12, deux photos : « carnage sur android, diag de lecture inutile ».

- Barre de lecture : centrée depuis le milieu de l’écran, elle n’en recevait que la moitié et cassait ses
  noms (« Langue / s »). Elle prend la place de ses touches, jusqu’à 96 % de l’écran ; quinze touches à la
  fois tiennent sur 960 × 540. Les signes écrits (pause, ±15 s) sont agrandis, et la touche choisie ne
  porte plus que son anneau, sans le cadre des anciens moteurs.
- « Diagnostic de lecture » quitte la barre. Il reste dans Réglages › Diagnostic, après la lecture.
- Fiche d’un épisode : les touches passent à la ligne au lieu de se serrer (« r S1 », « Dans les fav »,
  « Marqu / er / comm / e vu ») et ont toutes la même taille.
- `sheet-geometry-browser-smoke.mjs` mesure aussi les noms coupés, les mots cassés et la barre du lecteur, avec
  la feuille de style des anciens moteurs : 18 échecs sur 27 mesures sur la 0.9.81, aucun ensuite.
- Windows : cadres de la fiche et du lecteur identiques à ceux de la 0.9.81, à trois tailles d’écran.

Le changement est dans `web/` : il concerne Android TV, Windows et Linux. Mac et Apple TV ne changent pas.
Essais : `Tests/Web/catalog-identity-equivalence.test.mjs`, `Tests/Web/catalogue-launch-browser-smoke.mjs`.
Publiée le 18/12 à 16 h 29 depuis `de85f692`, après un essai GitHub réussi sous Windows et Linux. `DockUpdate.exe` est
celui de la 0.9.81, dont la source n’a pas changé : Go n’est pas installé sur le Mac.
Pas encore essayé sur un vrai boîtier. `library-browser.mjs` échoue par intermittence à l’ouverture d’un dossier
du dock : 2 fois sur 20 sur la 0.9.81 comme ici.

« À chaque démarrage » n’actualisait jamais la liste : corrigé dans la 0.9.84.

## 16 décembre · 0.9.79 (123) — Colonne TV et catégories du fournisseur

Sur Apple TV et Mac, un bouton doré ouvre le guide au-dessus du filtre des
catégories. Il reste visible quand on fait défiler les chaînes. « Chaînes
récentes » tient sur une ligne.

Les listes automatiques des derniers films et des dernières séries ajoutés
sont retirées des colonnes, du dock et de ses réglages. Le lecteur ne parcourt
plus les catalogues en arrière-plan pour les remplir. Les catégories du
fournisseur, les listes personnelles, l’historique, les reprises et les
suggestions de l’accueil restent disponibles.

## 16 décembre · 0.9.78 (122) — Favoris et catalogues

Sur Apple TV et Mac, « Derniers films ajoutés » et « Dernières séries ajoutées »
restent dans leurs catalogues et dans le dock si on les y a placés. Favoris conserve
les listes personnelles, y compris les homonymes, les derniers titres regardés
et les reprises. Ouvrir un dossier de nouveautés du dock mène à son catalogue.

Dans TV, Films et Séries, la colonne passe des listes aux catégories sans le bouton
« Gérer les listes ». La création et la gestion des listes restent dans Favoris.
La même simplification s’applique à l’interface web et à ses versions embarquées.

## 15 décembre, soirée · 0.9.77 (121) — qualité du plein écran

Sur une Apple TV 4K réglée en 1080p, un flux HLS proposant seulement 720p et 2160p
restait en 720p. Le plafond de l’écran écartait la meilleure variante. Dans le même
essai, laisser le plafond à zéro donnait aussi du 720p. Le lecteur Apple reçoit désormais
la capacité du décodeur à chaque ouverture et chaque transfert de vignette. Le choix
du débit reste adaptatif et une limite choisie manuellement est conservée.

Sur simulateur tvOS, des images décodées ont confirmé le passage du 720p au 1080p
avec le profil HD et au 2160p avec le profil 4K sur affichage 1080p. Le même lecteur et
le même élément ont servi avant et après la bascule. Avec 2 Mbit/s imposés, les deux
flux sont restés en 720p. [Procédure de reproduction](docs/CI.md).

La rubrique Diagnostic distingue la vidéo mesurée de l’affichage actuel de tvOS.
La photo de la Chambre ne donne pas les variantes réellement proposées par le fournisseur.

## 15 décembre au soir · 0.9.76 (120) sur les deux Apple TV

À 20 h 31, installation de la version tvOS signée depuis `7db9c360` sur Chambre et Séjour.
Les deux appareils indiquaient 0.9.75 (119) avant et 0.9.76 (120) après. L’application était
fermée sur les deux appareils et l’est restée. Le profil couvre les deux Apple TV jusqu’au
22 décembre 2026 à 12 h 01, heure de Paris. À l’installation, le site proposait encore la 0.9.75 (119).

Le guide conserve le créneau entre les chaînes. Lecture/Pause fait passer de la grille
aux jours avec le dessin interactif habituel au même endroit. Le maintien de 0,7 s commande
le pointeur hors lecture. Le dock accepte le déplacement des icônes avec OK maintenu.
Retour annule le déplacement et restitue la sélection.

Les sept parcours ciblés ont réussi en une série sur simulateur tvOS, dont le retour
depuis les favoris, le dock vertical, les touches réaffectées et le guide de 24 665 chaînes.
Sur Mac, 720 tests Swift ont réussi et deux tests facultatifs ont été ignorés. Les 80 tests
des scripts ont réussi. La branche locale `codex/reprise-tvos-0976` ajoute des tests, les
libellés anglais générés et la documentation. Les sources de l’application tvOS restent
identiques à `7db9c360`. La 0.9.76 (120) reprend ensuite ce code pour les cinq paquets de distribution.
Le numéro de version est désormais inscrit dans les projets Xcode et le manifeste Android.
La validation locale de la distribution couvre également 246 tests web et 7 tests Android.

## 15 décembre, après-midi · 0.9.75 (119), publiée — retour au code éprouvé de la 0.9.73

David, 15/12 vers 15 h : « ok » (pousser, publier la 0.9.75, l'installer sur Chambre et Séjour sans la lancer).

**Pourquoi.** La 0.9.74 (117), publiée à 10 h 30 depuis `a410654c` par une autre session, réunissait l'instantané
des dix lots Codex pris vers 10 h, avant toute relecture, et 25 commits d'une autre session. Les relectures croisées
(Codex jusqu'à sa coupure à 14 h 01, puis le Spark ; chaque remarque vérifiée dans le code) y ont trouvé :
- deux P0 dans le cœur Swift : `781b9d1d` (deux épisodes pouvaient recevoir la même identité, et l'historique de l'un
  effaçait celui de l'autre) et `cfac5e76` (reprises importées sans durée connue) ;
- des P1 dans la lecture (différé perdu quand la piste vidéo change, émission terminée relue sans fin), la navigation
  (Menu pendant le décompte de l'épisode suivant, OK dans les réglages du lecteur) et la bibliothèque (préférences
  plus écrites au-delà de 768 Kio : un favori pouvait désigner un autre film).

**Ce que garde la 0.9.75.**
- Mac et Apple TV : le code de la 0.9.73, plus 28 lignes. Elles relisent les préférences que la 0.9.74 a pu
  compresser (`LZFSE1`, navigation et versions) et les gardent compressées quand elles changent ; en clair, le profil
  pourrait dépasser 1 Mio, la limite au-delà de laquelle tvOS arrête l'appli.
- Cœur Swift : 31 des 33 commits Codex (sans `781b9d1d` ni `1afc32c7`), 6 des 8 commits de l'autre session (sans
  `cfac5e76` ni `5f8aeaa2`).
- Android TV, Windows, Linux : le code web de la 0.9.73, plus l'ouverture du direct (relue deux fois) ; deux
  correctifs HLS d'Android (`ab83817a`, `e7d41b7b`).
- Site : `site.css` (pages de téléchargement lisibles sur les vieux téléviseurs). Scripts et CI de la 0.9.74.
- Retirés : les 22 fichiers d'essai web des lots (ils visaient le code retiré ; 61 de leurs 62 essais échouaient).
- Les lots restent sur leurs branches `codex/<lot>`, pour être repris un par un, relus et essayés sur appareil.

**Vérifié** sur la branche `work/claude-0975`, avant publication :
- compilations macOS et tvOS (dossier neuf) ;
- `swift test` : 719 essais, 0 échec ;
- `check-state-declarations` ; projet Xcode régénéré identique ;
- essais web 246/246 ; 9 bancs Chrome ;
- sauvegardes Apple ↔ web dans les deux sens ;
- essais Java Android 7/7.

Le Spark a relu ce que la 0.9.74 écrit sur les appareils (Swift et web) : tout se relit en 0.9.75.

**Publiée** vers 15 h 35 depuis `e73f7a01` (paquets construits sur ce Mac) :
- paquets déposés : 11 fichiers, empreintes contrôlées sur le serveur ;
- site en ligne : `releases/e73f7a01…` ;
- `verifier.sh` conforme : `version.json` 0.9.75 (119), `/tv` vers l'APK 0.9.75, 5 paquets sur 5 (taille et
  empreinte), `SHA256SUMS`, annonce Mac, 6 fichiers du site sur 6.

Porte de premier démarrage de l'Apple TV, Application Support verrouillé : OK. Mac signé du même certificat que les
versions publiées ; APK signé du certificat de `release-cert.sha256`.

**Après publication.** `e1471168` découpe en trois parties l'heure d'image du direct (`TransportTables.swift:61`).
Les compilateurs de la CI (Xcode 26.3, Swift sous Linux) renonçaient à typer l'expression : c'est pour cela que la CI
Apple et les essais du cœur de la 0.9.74 avaient échoué. Le calcul est inchangé (2 000 002 entrées au hasard, aucun
écart ; 719 essais).

**Apple TV** : 0.9.75 construite pour les deux. À 15 h 40, aucune n'était libre :
- Chambre : appli fermée, mais écran allumé ;
- Séjour : appli en arrière-plan.

Un guetteur installe la 0.9.75 dès que l'appareil est libre (appli fermée, écran éteint), seulement par-dessus la
0.9.74 (117), et sans jamais lancer l'appli.

**Reste.**
- Web : une correction, un masquage ou une autorisation faits sous la 0.9.74 sur un titre dont le fournisseur a
  réattribué le numéro ne sont plus retrouvés (références `revision-` et `grant:` de `71c76857`).
- Défauts anciens relevés par les relectures, à reprendre un par un :
  - une liste de sources illisible est remplacée par une liste vide ;
  - un guide vide remplace un guide valable ;
  - un instantané d'historique en retard peut être écrit ;
  - sur le web, deux fenêtres peuvent réécrire `LOCAL_KEY` l'une sur l'autre ;
  - `3f3edf91` (apple-vues).
- Le plafond de 768 Kio à l'import d'un profil n'est plus là (comme en 0.9.73).
- La branche tvOS `codex/guide-tv-zones` part de la 0.9.74 : à reprendre sur ce code.
- **Ne jamais réinstaller la 0.9.73 seule sur une Apple TV qui a eu la 0.9.74** : elle lirait les préférences
  compressées comme vides, puis les écraserait.

## 15 décembre, matin · 0.9.73 (116), installée sur « Chambre », non publiée — plus d'iPhone, de LG ni d'application dans le navigateur

David, 15/12 : « version lg ne fait plus vire la c inutile faut le store, iphone aussi, on garde macosx, appletv,
androidtv, windows, linux / web, iphone , lg, android, vire ça pas la peine / web juste le site de telechargement ça
ira ». Enregistré en local seulement : ni poussé, ni publié.

**Retiré.**
- iPhone et iPad : la cible, son schéma, l'icône, les essais tactiles et le code propre à iOS du code commun. Le Mac et
  l'Apple TV gardent tout le reste, à l'identique.
- LG : le portage webOS, sa page et son paquet.
- Android : plus de version pour téléphone. L'application est toujours en mode télévision, même sur une box qui ne se
  déclare pas comme telle.
- Le site n'héberge plus l'application. Il ne sert plus que les téléchargements (macOS, Apple TV, Android TV, Windows,
  Linux), et ce que les applications installées lisent : `version.json`, l'annonce Sparkle du Mac, `/tv`,
  `/mises-a-jour/`. `/lg` et `/iphone` renvoient à l'accueil. Le site sort désormais de `site/`, avec une CSP stricte.
  Sa mise en ligne attend le go de David.
- Publication : cinq paquets au lieu de six, onze fichiers déposés. Scripts mis à jour, anciennes versions dans
  `publication/anciens/avant-0973/`.

**Corrigé au passage** (deux bancs du navigateur échouaient depuis le 12/12, sur le web comme sur Android TV).
- Après « Actualiser » dans les Réglages, ou une relecture de la liste en arrière-plan, la télécommande tombait sur la
  page (Windows, Linux) ou sautait en tête des Réglages (Android TV). Elle reste sur sa touche.
- Une recherche effacée repassait sur toute la liste pour ne rien trier : la grille restait vide un moment et l'appui
  suivant se perdait. Elle revient tout de suite.
- Relecture Codex en lecture seule (`revue-0972/rapports/codex-05-plateformes.md`) : quatre constats, trois corrigés
  (la télécommande revient aussi sur « Mettre à jour maintenant » et sur l'axe du catalogue, jamais par-dessus un
  choix fait entre-temps). Le quatrième existait avant : Retour depuis l'accueil peut rouvrir l'écran où la liste a
  été chargée au premier lancement. Son remède rendait un banc instable ; à reprendre seul.

**Vérifié.** Mac et Apple TV compilés ; cœur : 679 essais ; web : 246 essais et huit bancs du navigateur (web,
Android TV, anciens moteurs Android TV) ; APK construit, essais Java ; projets Xcode régénérés (normal et App Store) ;
premier démarrage de l'Apple TV au simulateur.

**Installation.** Sur « Chambre » le 15/12 à 8 h 07, par-dessus la 0.9.72 (115), sans la lancer, écran éteint. « Séjour »
reste en 0.9.69 (112) : l'appli y tourne en arrière-plan, écran éteint ; rien n'a été fermé.

## 15 décembre, matin · 0.9.72 (115), installée sur « Chambre », non publiée — regroupement de la colonne, noms sous les jaquettes

David, 15/12 : cinq photos des réglages du film d'iPlayTV (mode d'affichage, filtre, groupe, tri des groupes, tri des
éléments). Idées reprises à la manière de Dock IPTV, rien de copié. Enregistré en local seulement : ni poussé, ni publié.

**Regroupement de la colonne** (films et séries ; Réglages › Bibliothèque, et « Affichage » d'une jaquette maintenue)
- Catégories du fournisseur (comme avant), première lettre, année de sortie, genre, note, date d'ajout. Un titre sans
  l'information attend dans un groupe à part, en dernier (« Année inconnue », « Genre inconnu », « Sans note »…).
- Lettre : sans le libellé de langue ni l'article (« FR - Les Misérables » sous M, « L'Odyssée » sous O), un autre
  alphabet sous « # », les chiffres sous « 0–9 ».
- Les chaînes gardent leurs catégories. « Ordre des catégories » : A à Z, ou l'ordre de la liste du fournisseur.
- Lu une fois par liste, loin de l'écran (deux octets par titre) ; chaque résultat est gardé. Sans groupe choisi, la
  grille s'affiche aussitôt ; la colonne garde l'ancien contenu jusqu'au nouveau.

**Ordre des titres** : année de sortie et mieux notés en plus. **Noms sous les jaquettes** : affichés ou masqués
(masqués sur la télévision et le Mac, affichés sur l'iPhone) ; les rangées restent entières, la jaquette agrandie monte
au lieu de couvrir le nom.

**Relecture.** Codex en lecture seule, trois rapports puis un contrôle : 26 constats, presque tous retenus et corrigés
(groupe lié à sa façon de regrouper, note sur cinq doublée, guillemets et articles, recherche sans regroupement…).
Choix et constats écartés : `~/Projects/FluxIPTV-travail/revue-0972/decisions.md`.

**Vérifié.**
- Cœur : 679 essais (2 ignorés, sans réseau). Mac, iPhone et Apple TV compilés.
- Apple TV simulée, en deux moitiés : 116 des 135 parcours passés, aucun raté ; 19 mesures ne tournent que sur un banc. Deux nouveaux parcours : la colonne par année depuis le panneau d'une
  jaquette maintenue, jusqu'à « Terminé », puis le retour aux catégories ; les noms affichés depuis le panneau, rangées
  entières, deux rangées plus bas.
- Écrans du Mac (fenêtre hors de l'écran) : colonne par année et par lettre, noms sous les jaquettes, bas d'Apparence.

**Pas fait.** La page web n'a pas de regroupement (applications natives seulement). Les films des listes Xtream ont
souvent un genre vide : beaucoup tomberont dans « Genre inconnu ».

**Installation.** Sur « Chambre » le 15/12 à 6 h 59, par-dessus la 0.9.71 (114), sans la lancer, écran éteint. « Séjour »
reste en 0.9.69 (112) : l'appli y tourne en arrière-plan, écran éteint ; rien n'a été fermé.

## 15 décembre, nuit · 0.9.71 (114), installée sur « Chambre », non publiée — réserve sur l'appareil, rien de rechargé pour rien, présentations du catalogue

David, 14/12 : les idées tirées d'iPlayTV (« il enregistre les chaînes, films, séries etc., intéressant peut-être les
jaquettes et histoire afin de mettre en cache permanent »), puis « optimise encore un max la fluidité et evite le
gaspillage de ressource, met en cache au max, evite de recharger pour rien […] on doit être comme une liseuse ».
Enregistré en local seulement : ni poussé, ni publié.

**Réserve sur l'appareil**
- Jaquettes, résumés et saisons sont gardés sur l'appareil : un seul fichier SQLite scellé par le compte, au lieu de
  300 fichiers JSON en clair. Les jaquettes s'affichent sans réseau ; les plus anciennes partent quand la place choisie
  est pleine.
- La réserve se remplit quand rien ne joue et que la télécommande se repose, et s'arrête quand le fournisseur refuse.
  Ce qui n'est plus dans la liste s'en va. Réglages › Bibliothèque : place, profondeur, avancement, pause, vider.

**Comme une liseuse : rien de rechargé pour rien**
- La liste gardée s'ouvre tout de suite, quel que soit son âge ; le fournisseur est interrogé derrière elle, une fois,
  jamais pendant une vidéo. Écrite à plat, elle pèse 8,7 Mo au lieu de 42 pour 91 758 titres et se relit en 60 ms au
  lieu de 440 à 740 ; l'index entier se fait en 200 ms au lieu de 800 à 940.
- Au repos, rien ne tourne : le guide a son propre état, la position d'un film s'écrit une fois par minute hors du fil
  principal, un film en pause ne réveille le lecteur que toutes les cinq secondes, l'aperçu VLC laisse la télévision se
  mettre en veille, les préférences s'écrivent au plus toutes les dix secondes.
- Ne sont plus redemandés à chaque lancement : les programmes (gardés avec leur date), les images absentes (un jour, une
  semaine, un mois), les portraits des acteurs (soixante jours), les saisons d'une série. Le dossier des jaquettes est
  compté une fois par semaine ; favoris, dock et historique sont décodés une fois. Logos à 256 points sur un appareil
  modeste.
- Accueil et catalogue restent en place sous une fiche ou une vidéo : le retour ne refait plus les étagères.
- Direct : rien n'est écrit sur la mémoire flash tant que la mémoire vive suffit (32 Mo).
- Bande-annonce YouTube : une seule connexion, réponses lues par blocs, le script du lecteur (2 Mo) seulement s'il sert.
- Télécommande : un appui ne parcourt plus toute la grille (24 665 chaînes, 58 093 films). Au simulateur, sur ce Mac :
  retour d'une chaîne 236 → 71 ms, d'une série 178 → 84 ms, ouverture d'un titre de l'accueil 280 → 100 ms, retour à
  l'accueil 97 → 50 ms, un pas dans la colonne 23 → 18 ms.
- Réglages observés un par un : écrire un réglage ne redessine plus tous les écrans. La langue est observée de même.

**Présentations du catalogue** (idée d'iPlayTV, sans rien copier) : mosaïque, grandes jaquettes, cartes larges, liste,
et trois espacements, dans Réglages › Apparence et dans « Affichage ». L'appui long sur une jaquette ouvre : lire ou
reprendre, fiche, marquer vu, guide, suivre la série, masquer, affichage.

**Relecture.** Onze vagues de relecture par Codex en lecture seule, chaque constat retenu cherché dans le code puis
corrigé, avec un essai et une contre-épreuve quand c'était possible. Surtout le profil enfant : un titre autorisé est
reconnu par ce que ses listes en ont dit (nom, année, numéro TMDB) ; une autre année ou un autre numéro sous son numéro
est un autre titre, fermé jusqu'à une nouvelle autorisation ; ses clés suivent le titre comme pour un adulte. Ce qui a
été écarté, et pourquoi : `~/Projects/FluxIPTV-travail/revue-0971/decisions.md`.

**Vérifié.**
- Parcours à la télécommande sur Apple TV simulée, en deux moitiés : 113 des 133 parcours passés, 19 mesures qui ne
  tournent que sur un banc. Un raté, le choix des derniers titres du dock : un appui donné pendant l'ouverture des
  réglages restait dans la colonne. Le parcours attend désormais sa page : passé cinq fois seul.
- Nouveau parcours : la langue choisie (English, puis Français) réécrit la colonne et la page, à la télécommande. Passé
  deux fois. Après un changement de langue, le cadre suit la télécommande et la sélection agit, mais l'accessibilité
  (VoiceOver) n'apprend où est le cadre qu'à la sélection suivante. Cause non cherchée.
- Toutes les portes : 658 essais du cœur (2 ignorés, sans réseau), 246 essais de la page web, JVM, Android, Mac, iPhone
  et Apple TV compilés, premier démarrage sur Apple TV neuve. Chargement d'une liste : passé.
- Écrans du Mac (fenêtre hors de l'écran) : 115 captures, 23 vérifications passées. La marche jusqu'au bas d'Apparence
  comptait 23 flèches ; il en faut 25 depuis les deux rangées de présentation : corrigé dans le test. L'écran du Mac
  dormait : les défilements animés restent figés dans les captures. Vérifié sans animation que la page descend jusqu'au
  dernier bouton.

**Installation.** Sur « Chambre » le 15/12 à 5 h 09, par-dessus la 0.9.70 (113), sans la lancer, écran éteint. « Séjour » garde
la 0.9.69 (112) : l'appli y tournait, écran éteint, et rien n'a été fermé.

**Non vérifié.**
- Rien de ce lot n'a tourné sur une vraie Apple TV, ni avec le fournisseur de David. Les mesures viennent du simulateur
  sur ce Mac : la fluidité sur « Chambre » (Apple TV HD) reste à juger sur place.
- Les écrans de l'iPhone ne sont pas couverts par les parcours.
- La réserve, réglée par défaut sur « Mes titres », demande au fournisseur quelques centaines de fiches au repos, une
  fois.

## 14 décembre, soir · 0.9.70 (113), installée sur « Chambre », non publiée — lecteur Apple sans image, derniers vus et dossiers en grand, bibliothèques automatiques

David, 14/12 : « le apple integré pour lelecteur vidéo ne marche pas, il sort que le son », puis quatre demandes à
16 h 17. Enregistré en local seulement : ni poussé, ni publié.

**Accueil et dock**
- « quand on survole les derniers regardé serie film ou tv on affiche en grand la liste des derniers vus » : pointer un
  titre regardé en dernier montre les derniers vus, la sorte pointée d'abord, et non plus la catégorie. « quand on survole
  un dossier dans le dock on doit voir son contenu en grand aussi » : fait, avec les dossiers qu'il contient. « Autres »
  montre ce qu'il cache. Le retour d'un film ouvert là ramène sur sa jaquette.
- Réglages › Dock › « Derniers titres regardés » : aucun, 3, 5, 8 ou 12. Au-delà de 3, les icônes rapetissent avant que
  rien n'aille dans « Autres ».
- Bibliothèques automatiques (Réglages › Dock) : dernières chaînes, derniers films, dernières séries, films et séries à
  reprendre, derniers films et dernières séries ajoutés. Chacune est masquée, dans les listes, ou aussi dans le dock, avec
  5 à 30 titres. Aucune trace écrite d'une demande plus ancienne n'a été retrouvée : ce choix est le mien.
- Maintenir OK sur un dossier du dock ouvrait les réglages, puis son éventail par-dessus au relâchement : corrigé.

**Lecteur**
- « guide tv le bouton je le verrai bien dans la barre a coté liste des chaines » : touche « Guide TV » à côté de
  « Chaînes ». Le guide ouvert sur l'image ne laisse plus voir le nom de la chaîne derrière son titre.
- « zapper en glissant c danger […] faut un glissage plus long » : il faut un long glissement franc. Réglages ›
  Télécommande › Changer de chaîne : jamais, long ou petit glissement. Les appuis sur les flèches changent toujours.

**Lecteur d'Apple : plus de son sans image**
- Cause, mesurée au banc : ce lecteur ne montre pas l'HEVC d'une chaîne (le HLS d'un serveur Xtream est en MPEG-TS), ni
  un film MP4 dont l'HEVC est étiqueté « hev1 ». Il en joue pourtant le son, 4 à 8 s pour une chaîne, une quinzaine pour
  un film, avant que VLC prenne la suite. La 0.9.69 (`cb7655b`) avait rendu ce cas plus fréquent.
- Avec « Apple AVPlayer » choisi dans Réglages › Vidéo, VLC ne prenait jamais la suite d'une chaîne. Un arrêt brutal de
  l'app pendant VLC avait le même effet sur tout, jusqu'à ce qu'on efface le marqueur.
- Maintenant : son et image arrivent ensemble ; sans image, VLC prend la suite au bout d'une seconde environ, et la
  chaîne s'ouvre directement avec lui les fois suivantes. Le moteur choisi passe en premier, jamais seul. Une chaîne dont
  le nom dit HEVC, UHD ou 4K s'ouvre avec VLC. Deux chaînes en HEVC n'envoient plus toute leur catégorie à VLC.
- Réglages › Diagnostic : « Pas d'image ? Essayer avec VLC », et l'inverse.

**Saccades : savoir d'où elles viennent**
- Réglages › Diagnostic dit en clair si l'image a attendu le serveur, si l'appareil perd des images ou si l'écran n'est
  pas à la bonne cadence, avec la marche à suivre, et garde les dernières lectures, sans titre ni adresse.
- Apple TV : l'écran prend aussi la cadence d'un film ou d'un épisode lu par VLC (24, 25, 30), si « Adapter au contenu »
  est activé dans les réglages de l'Apple TV.

**Page web.** Mêmes étagères au-dessus du dock et même réglage. Les bibliothèques automatiques n'y sont pas.

**Vérifié.**
- 94 parcours de télécommande au simulateur Apple TV, tous passés, dont 20 écrits ou repris pour ces demandes.
- 576 essais du cœur (2 ignorés, sans réseau), 246 essais de la page web, et la page ouverte dans un vrai Chrome, sans
  erreur.
- Écrans du Mac : 108 images et les contrôles au clavier, fenêtre en arrière-plan. Mac, iPhone et Apple TV compilés.
- Porte du premier démarrage sur Apple TV neuve, et chargement d'une liste : passés.
- Relu par le Spark en quatre fois. Chaque remarque a été cherchée dans le code : aucune n'est un vrai défaut de cette
  version, deux petites protections partent dans la suivante.
- Les bancs de coupure du direct de la 0.9.69 n'ont pas été rejoués ; ce qui recolle les connexions n'a pas changé.

**Installation.** « Chambre » le 14/12 à 17 h 49, écran éteint, sans être lancée. « Séjour » garde la 0.9.69 (112) :
Dock IPTV y est encore ouvert, et il faut le fermer avant d'installer.

**Non vérifié.**
- Rien de ce lot n'a tourné sur une vraie Apple TV, ni avec le fournisseur de David. Le codec de la chaîne qui n'avait que
  le son chez lui n'est pas connu : seul le journal de « Chambre » montre que le lecteur d'Apple y a échoué le 14/12 à 12 h 45.
- Le long glissement : un simulateur ne sait pas glisser. La mesure est essayée au calcul, pas au doigt.
- iPhone et iPad : compilés, le lecteur n'a pas été regardé à l'écran.

**Ce qui attend David.**
1. Essayer le long glissement sur la vraie télécommande, et dire s'il est trop dur ou encore trop facile.
2. Rouvrir une chaîne ou un film qui n'avait que le son. S'il manque encore l'image : Réglages › Diagnostic, « Pas
   d'image ? Essayer avec VLC », et dire ce qu'affiche cette page.
3. Réglages de l'Apple TV : « Adapter au contenu », fréquence d'images.
4. Nouvelle installation après le 17/12 à 13 h 27 : le profil gratuit expire alors.
5. Son accord avant tout envoi vers GitHub ou toute publication.

## 14 décembre · 0.9.69 (112), installée sur les deux Apple TV, non publiée — chaînes sans coupure visible, films qui reprennent aussitôt, relecture générale

David, 13/12 : « le flux bugg en tv, optimise la fluidité à fond, … surtout sur l'apple tv chambre, le flux est saccadé
sur toutes les chaines. ça fige accroche etc ». Enregistré en local seulement : ni poussé, ni publié. Installée sur
« Chambre » et « Séjour » le 14/12 vers 11 h 22, écrans éteints, sans être lancée (« go pour chambre et sejour,
illimité de go »).

**Chaînes**
- Cause reproduite au banc, probable chez David et non prouvée chez lui : le serveur d'une chaîne ferme sa connexion de
  temps en temps, ou la laisse muette. L'image restait alors figée une vingtaine de secondes avant que la chaîne ne se
  rouvre.
- Le lecteur local redemande maintenant la chaîne lui-même et recolle les deux connexions au paquet près
  (`LiveSplice`, `TransportTables`) : le décodeur n'en sait rien. Quand le serveur renvoie d'autres octets, la dernière
  image est reprise à son début et les compteurs de paquets se suivent.
- Une connexion muette n'est quittée que lorsque la réserve est presque finie.
- Après deux coupures, la chaîne s'ouvre avec plus d'avance (3 s, puis 5 s, puis 8 s sur Apple TV).
- AVPlayer garde 12 à 24 s d'avance au lieu de 1 à 3 s ; une chaîne entrelacée montre ses 50 images par seconde avec VLC.
- Une image vraiment arrêtée dit « La suite se fait attendre… ». Plus rien n'arrive : la chaîne se relance, puis
  l'application dit que son serveur est en panne.

**Films et épisodes**
- Un film coupé se relance en 1,5 s au même endroit, au lieu de 20 s. Un film lent à s'ouvrir avec VLC n'est plus
  abandonné au bout de 12 s.
- La barre avance même quand l'horloge de VLC 4 reste bloquée après une avance faite en pause.
- Un film refusé par le serveur est annoncé en 3 à 9 s au lieu de 21 en lecture automatique ; avec VLC choisi seul, il
  peut encore en falloir 20, car VLC 4 se bloque parfois en fermant la connexion.
- Un appel ou Siri met en pause, puis la vidéo repart seule ; un casque retiré la laisse en pause. Avant, la pause du
  système passait pour une panne et la lecture se relançait au bout de 20 s. iPhone et iPad : le film garde son son quand
  le téléphone est en silencieux.

**Le reste** (détail dans les messages de `b0d5eeb`, `cb7655b`, `03a271c`, `1dfebde`, `e576a7d`)
- Mode Fluide sans fondu ; fiches, accueil, guide, atelier, listes M3U, sauvegarde, profils enfants, plein écran du Mac.
- Guide : un fournisseur qui refuse (HTTP 429) est redemandé de moins en moins souvent.
- Web : la télécommande garde toujours une place à l'écran, quelle que soit la façon dont une touche disparaît.
- Cinq relectures par le Spark : chaque remarque contrôlée dans le code, quatre retenues.

**Vérifié.**
- 544 tests du cœur, 242 tests web, essai d'actualisation des listes ; Mac, iOS et tvOS compilent.
- Banc des coupures, sans serveur ni adresse réelle. Secondes d'image figée, dix situations d'une minute sur Mac :
  aucune pour une chaîne calme, coupée, renumérotée, muette ou en boucle ; 1,8 pour des trous de 2 s ; 3,0 quand le
  serveur refuse 5 s ; 3,5 quand il n'accepte qu'une place ; 4,7 quand il ne renvoie rien de déjà vu ; 7,2 pour des
  trous de 5 s. Avant : 43 à 51 s sur 62. Le simulateur Apple TV donne les mêmes ordres de grandeur.
- Films au simulateur Apple TV : fin, retour, pause, 8 avances en une seconde, changement de lecteur, reprise, 7
  changements rapides, adresse morte, appel ou Siri, avec VLC et avec le lecteur d'Apple.
- Films sur Mac, code final : 18 étapes sur 18, avec VLC et avec le lecteur d'Apple.
- Écrans du lecteur sur Mac regardés un par un (barre, langues, réglages, liste des chaînes, mot d'attente) ; deux
  parcours tactiles réussis au simulateur iPhone 17.
- 13 parcours Apple TV du lecteur, des chaînes, des films et du guide, réussis sur le code installé ; premier démarrage,
  Application Support verrouillé, correct.
- Web : touches au hasard, 4 séries de 300 (LG et Android TV) : aucune place perdue, aucune erreur.

**Non vérifié.**
- Rien de ce lot n'a tourné sur une vraie Apple TV, ni avec le fournisseur de David : c'est l'essai qui compte.
- iPhone et iPad : l'appel, le casque et le retour sur l'app, relus seulement ; le lecteur n'a pas été regardé à l'écran.
- Aucun appareil Android ou LG.

**Ce qui attend David.**
1. Regarder une chaîne sur « Chambre » et dire si elle se fige encore, et si « La suite se fait attendre… » apparaît.
2. Réglages de l'Apple TV : « Adapter au contenu » pour la fréquence d'images, sinon une chaîne à 50 images par seconde
   saccade sur un écran à 60.
3. Nouvelle installation le 17/12 après 13 h 27 : le profil gratuit expire alors.
4. Son accord avant tout envoi vers GitHub ou toute publication.

## 13 décembre, soir · après la 0.9.68 (111), non publié — guide, touche Accueil, retour d'une fiche

Enregistré en local seulement : ni poussé, ni publié. La 0.9.68 (111) est installée sur « Séjour », sans ces corrections ;
« Chambre » reste en 0.9.67 (110), son écran étant allumé.

- Guide, Apple TV : des programmes qui arrivent ne reprennent plus la main une fois que la télécommande a bougé, et
  Haut/Bas gardent la colonne des programmes en passant par une chaîne qui n'en a pas. Les arrivées sont groupées par 100 ms.
- Touche Accueil : elle mène à l'accueil depuis une fiche et depuis le guide (Mac et Apple TV).
- Retour d'une fiche : un dessin de l'écran en moins.
- Réglages des touches : « Échanger » n'est plus proposé pour Menu quand l'autre action n'est pas Retour.
- Parcours de test : le bandeau « Centre de contrôle » de tvOS, affiché après l'allumage du simulateur, prenait l'appui
  sur Menu. Son texte défile et sa lecture le manquait ; le test regarde maintenant sa zone.

**Vérifié.** 502 tests du cœur (2 ignorés) ; Mac, iOS et tvOS compilent ; simulateur Apple TV : 11 parcours demandés,
9 réussis, 1 ignoré, 1 raté à cause du bandeau, réussi ensuite avec le test corrigé.
**Non vérifié.** Sur une vraie Apple TV, et le guide avec un fournisseur lent.

## 13 décembre, 18 h 50 · 0.9.67 (110) publiée et installée sur les deux Apple TV — l'Apple TV s'ouvre de nouveau, jaquette en grand, dock sans liste, code parental à 4 chiffres sur le web

David, 13/12 : « go » pour la publier, puis, pour l'installation, « ferme tout sur les apple tv séjour et chambre, on
s'en fout nique tout ». Publiée depuis `820a39f` ; `work/claude-0964` et `main` y sont poussées, `main` en avance rapide
depuis `560ee6e`.

**Ce que la version apporte** (le détail est dans l'entrée suivante)
- Apple TV : la 0.9.66 ne s'ouvrait plus (« la bibliothèque personnelle ne peut pas être ouverte »). La bibliothèque va
  dans les préférences, compressée et bornée ; la clé TMDB va au Trousseau.
- Fiches d'un film et d'une série, Apple TV et Mac : la jaquette prend toute la hauteur libre, du niveau de Retour
  jusqu'à ce qui est dessous, et se tient en son milieu.
- Apple TV, sans liste : le dock garde la télécommande sur la section choisie.
- Web : le code parental accepte 4 à 12 chiffres, comme les clients Apple.
- CI Apple : patience sur les machines lentes de GitHub, diagnostics non bloquants, une relance.

**Vérifié.**
- Portes : web 231/231, jvm, android, swift (502 tests du cœur, 2 ignorés) ; mac, tvos, ios et `demarrage` refaites sur
  le code final (`d32d9be`). Le premier démarrage, Application Support verrouillé, ouvre l'accueil et n'écrit rien dans
  ce dossier.
- Simulateur Apple TV : les 16 parcours du dock et des fiches passent, dont les trois neufs. Captures des fiches de film
  et de série regardées sur Apple TV et sur Mac.
- Six paquets construits depuis `820a39f`, déposés et vérifiés par `verifier.sh` :
  - six sur six conformes (taille et empreinte), `SHA256SUMS` identique, APK téléchargé en entier identique ;
  - 61 fichiers du site identiques au dépôt, `version.json` à 0.9.67 (110) ;
  - le Mac est signé du même certificat que les versions publiées, l'APK du certificat de `release-cert.sha256` ;
  - l'annonce Sparkle donne la 0.9.67.
- Apple TV, le 13/12 vers 18 h 45 : la 110 est installée sur « Chambre » et « Séjour », sans être lancée ; aucun
  processus de l'appli après l'installation, écrans restés éteints.
  - Au séjour, la 0.9.66 tournait en arrière-plan : fermée à distance (`fermer.py`), sur les mots de David cités plus
    haut, pour cette fois.
  - Profil de signature gratuit des deux constructions : échéance le 17/12/2026 à 13 h 27.

**Pas vérifié.**
- Le premier démarrage sur une vraie Apple TV : l'appli n'y a pas été ouverte. C'est l'essai qui compte pour la panne de
  la 0.9.66.
- Au simulateur Apple TV, la saisie du code parental et de la clé TMDB : le clavier du simulateur piloté refuse la
  saisie. Les règles sont couvertes par les tests du cœur et la relecture.
- La CI Apple de `main` sur `820a39f` : elle démarre avec ce push. Avant lui, les ratés de `560ee6e` changeaient de place
  d'un passage à l'autre ; seule la bande-annonce de la fiche film y échouait deux fois, et elle passe au simulateur.
- La fiche web garde sa jaquette de taille fixe.

**Ce qui attend David.**
1. Ouvrir la 0.9.67 sur une Apple TV : elle doit arriver à l'accueil avec ses sources ; dire si un message s'affiche.
2. Pour les fiches enrichies : saisir la clé TMDB une fois sur chaque Apple TV. Elle n'y était jamais gardée ; elle
   l'est maintenant.
3. Avant le 17/12 à 13 h 27 : une nouvelle installation, le profil gratuit durant sept jours.
4. Dire s'il veut aussi la jaquette en grand sur la fiche web (LG, Android, navigateur).

## 13 décembre · après la 0.9.66 — code parental unifié, PR #1 fusionnée, main à jour (non publié)

David, 13/12 : « 1 ok je ferai, 2 osef mais et 4, 3 go tout terminer fusionner améliorer ».
- **Code parental : 4 à 12 chiffres partout** (`8c14cf8`). Le web exigeait 6, les clients Apple 4. La règle, le message,
  l'anglais et l'étiquette du champ suivent ; un test web neuf le prouve. Portes web 231/231.
- **PR [#1](https://github.com/M4D135/FluxIPTV/pull/1) fusionnée** : sa base était `work/claude-0964`, que la publication
  de la 0.9.66 a poussée avec tout son contenu.
- **`main` rattrape la branche publiée.** Elle avait 475 commits de retard et un seul à elle (`0576810`, qui garde les
  compilations Apple hors des artefacts d'un dépôt public), fusionné ici sans conflit. `main` avance ensuite sans
  réécriture.
- Non publié : le code parental à 4 chiffres côté web partira avec la prochaine version.
- **CI Apple de `main` (`b61eb8d`) : trois tests d'interface rouges**, sans code natif changé depuis le dernier vert
  (`c452575`). Une relance en a fait échouer un autre (le message qui prend la télécommande, jamais rouge en 40 passages) :
  les machines macOS de GitHub sont lentes, les ratés changent de place. Les trois premiers sont corrigés à la cause :
  - Mac, guide TV : à l'ouverture, la demande de sélection sur le programme en cours peut précéder la case que la grille
    paresseuse bâtit une image plus tard ; SwiftUI la perd et donne la sélection au bouton Retour (« focus none → close »).
    Le Mac la redemande pendant quelques images, comme l'Apple TV, tant que la sélection est nulle part ou sur Retour,
    qu'aucune touche n'a demandé ailleurs et qu'aucune demande plus récente n'est venue. Non reproduit ici (six passages
    du guide, ancien et nouveau code, processeur chargé) ; le nouveau code passe ses quatre passages.
  - Apple TV, bulle du mode (Lecture/Pause maintenu, et depuis les réglages) : la bulle reste deux secondes ; le test
    attendait d'abord son compteur, avec une attente XCTest qui en prend une, puis cherchait une bulle déjà partie. Il
    regarde la bulle d'abord.
  - Apple TV, film en lecture : l'attente XCTest a expiré au bout de 25 s quand la sonde disait déjà
    « seconds=29|advancing=1 ». Le test lit la sonde lui-même, jusqu'à 40 s.
  - Les trois parcours passent au simulateur Apple TV.
- **CI Apple tenue sur des machines lentes.** Depuis le 29/11, elle tourne sur les machines Intel de GitHub (aucune
  machine Apple Silicon n'était attribuée), où le simulateur Apple TV est très lent ; un passage du 13/12 y a mis
  11 minutes pour un seul parcours.
  - 44 délais fixes des parcours tvOS suivent la patience (3 sur la CI), comme le font déjà l'app et les autres
    attentes. Restent fixes : la condition d'un `if`, l'absence surveillée pendant quatre secondes, et le « avant le
    zéro » du compte à rebours.
  - La bulle de mode reste d'autant plus longtemps dans la version de test seulement.
  - Un diagnostic que GitHub ne peut pas stocker (ETIMEDOUT) ne fait plus échouer une tâche.
  - Une première tentative en échec relance une fois ses tâches en échec, sur d'autres machines
    (`apple-relance.yml`) ; un second échec reste rouge.
  - Cinq parcours passent en local à la patience 3. L'audit des autres ratés du jour (message, bande-annonce,
    dock, bannière, capture qui expire) est préparé pour Antigravity, sur une branche à part.
- **Apple TV : la 0.9.66 ne s'ouvre plus.** David, 13/12 : « sur apple tv il demarre meme plus, la bibliotheque
  personnell ne peut pas etre ouverte ». Elle n'affiche que cette phrase.
  - Cause : la bibliothèque personnelle s'écrivait dans Application Support, que tvOS refuse sur l'appareil. Elle tient
    la liste des profils, la copie d'avant migration, les références d'œuvres et le verrou parental. Le simulateur
    accepte ce dossier, et les bancs comme les tests d'interface rangent la bibliothèque dans un dossier temporaire :
    aucun ne passait par ce chemin.
  - D'après le code, la 0.9.66 s'arrête à sa première écriture, avant la migration. Les sources, favoris et historique
    de la 0.9.65 restent intacts dans les préférences des Apple TV.
  - Sur tvOS, la bibliothèque va dans un domaine des préférences à elle (`….tv.personal-library`), le seul rangement
    durable que tvOS donne à une app. Ses règles ne changent pas : un document cassé est refusé sans être remplacé, la
    copie d'avant migration n'est prise qu'une fois, les références restent par profil, le verrou garde son délai. Les
    données lourdes de chaque profil étaient déjà dans les préférences ; ce domaine ne garde que ce qui y tenait déjà
    en 0.9.65. Mac et iPhone ne changent pas.
  - tvOS arrête net une app qui écrit plus de 1 Mio dans un même domaine de préférences. Au simulateur, deux valeurs de
    600 Kio dans un domaine arrêtent le programme ; 900 Kio dans chacun de deux domaines passent. La bibliothèque
    compresse donc ce qu'elle y range : 1 215 Kio de références deviennent 105 Kio, et 1 000 entrées d'historique,
    8 Kio. Elle refuse aussi, avant tvOS, toute écriture qui porterait son domaine au-delà de 768 Kio : l'erreur dit la
    place prise, et ce qui était rangé reste.
  - Ce qu'une source a vu de son catalogue (la liste de tous ses titres) va dans Caches sur tvOS, avec les catalogues.
    Une purge n'y fait oublier que les nouveautés depuis la dernière lecture.
  - La clé TMDB allait elle aussi dans Application Support : sur Apple TV elle n'était jamais gardée. Elle va au
    Trousseau, comme les codes des sources.
  - L'écran d'erreur donne maintenant la cause technique sous la phrase.
  - Vérifié :
    - deux tests du cœur neufs : la bibliothèque dans les préférences (mêmes règles, aucun fichier écrit), puis la
      compression et le refus d'une écriture trop grosse ; 502 tests du cœur ;
    - au simulateur Apple TV, Application Support verrouillé comme sur l'appareil, la 0.9.66 affiche l'erreur ; la
      version corrigée ouvre l'accueil et n'écrit rien dans ce dossier.
    - `scripts/test-tvos-first-start.sh`, neuf, rejoue ce premier démarrage. Il démarre l'app de production dans un
      simulateur temporaire, Application Support verrouillé. L'app doit rester ouverte, garder sa bibliothèque dans ses
      préférences et ne rien écrire dans ce dossier. Il échoue sur la 0.9.66 et passe sur le correctif.
  - Reste l'essai sur une vraie Apple TV, que David fera après l'installation de la prochaine version.
  - Leçon : un banc qui détourne un rangement ne prouve rien pour ce rangement. Le premier démarrage passe désormais ce
    contrôle avant chaque publication (porte `demarrage` des portes locales).
- **Apple TV, sans liste : le dock garde la télécommande sur la section choisie.** Vu au simulateur le 13/12 : sans
  liste, Films ou Séries choisis dans le dock rendaient le surlignage à l'icône d'avant, et un second OK rouvrait la
  section quittée. Le changement de section nommait la section quittée (`home()`) ; seul un catalogue reprenait ensuite
  la télécommande. Quand aucun ne la prend (pas de liste, liste en échec, compte refusé), elle reste sur l'icône choisie.
  Parcours neuf `testWithoutAListTheSectionChosenInTheDockKeepsTheRemote` : il échoue sur l'ancien code et passe sur le
  nouveau.
- **Fiches : la jaquette en grand, au milieu de sa place.** David, 13/12 : « la jaquette en mode detail pourquoi si
  basse ? centre la bien », puis, après une première correction qui la réduisait : « sans la réduire, il fallait juste
  la centrer, et dans chaque vue, film serie etc, il faut bien centrer la jaquette et la monter au maximum ».
  - Avant : la jaquette commençait sous la rangée de Retour, vide à droite, et se posait en bas de sa place, 39 à 42
    points sous son milieu ; elle n'en prenait que 87 à 93 % de la hauteur.
  - Maintenant, sur la fiche d'un film (avec ou sans distribution) et sur celle d'une série, sa place va du haut de la
    fiche, à hauteur de Retour, jusqu'à ce qui est dessous : la ligne des touches, la distribution ou les saisons. Elle
    en prend toute la hauteur et se tient en son milieu. Apple TV et Mac.
  - Hauteurs mesurées à l'écran 1080p, perspective comprise : film sans distribution 873 → 951 points ; avec
    distribution 648 → 727 ; série 528 → 614. Le milieu de la jaquette tombe au point près sur celui de sa place.
  - La première correction (jaquette réduite à 648 points) est remplacée.
  - La fiche web garde une jaquette de taille fixe ; elle ne change pas dans cette version.
  - Parcours neufs `testTheCaseOfAFilmFillsItsRoomAndStandsInItsMiddle` (les deux fiches de film) et
    `testTheCaseOfASeriesFillsItsRoomAndStandsInItsMiddle` : ils échouent sur l'ancien code et passent sur le nouveau.
- Vérifié au simulateur Apple TV :
  - avant ces deux finitions : 95 parcours de la télécommande passent, 11 sont sautés (mesures, vraie Apple TV) ; aucun
    échec, et 37 captures sur 37 ;
  - après : les 16 parcours du dock et des fiches passent, dont les trois neufs ; captures des fiches de film et de
    série refaites et regardées.

## 12 décembre, 22 h 15 · 0.9.66 (109) publiée et installée sur les deux Apple TV — bibliothèque personnelle, profils et contrôle parental, versions des titres, dossiers intelligents, replay du guide, lecteur

David, 12/12 au soir : « reprend le projet dock iptv », puis un go à chaque étape : relire la PR de Codex, passer le banc
sur « Chambre », en faire la 0.9.66, la publier. Codex a écrit le chantier (entrée suivante, PR brouillon
[#1](https://github.com/M4D135/FluxIPTV/pull/1), `c452575`). Claude l'a relu, mesuré, avancé sur `work/claude-0964` sans
réécriture, puis publié depuis `c92ffec`.

**Ce que la version apporte**
- **Les 24 points du chantier de Codex** (F01 à F24), suivis dans [la matrice](docs/QUALIFICATION-EVOLUTION-MAC.md) et décrits
  aux utilisateurs dans [le guide français et anglais](docs/BIBLIOTHEQUE-ET-LECTURE.md) :
  - versions d'un même titre, dossiers intelligents, recherche aux filtres combinés, tri naturel ;
  - replay depuis le guide, reconnexion et secours de lecture, pistes, minuterie, diagnostic, vignettes de position ;
  - profils locaux, contrôle parental, collections, corrections locales, masquage, suivis, sauvegarde ;
  - le verre du thème sur le guide, la barre du direct, la liste des chaînes et les cartes d'épisodes ; le cadre suit
    la télécommande.

**Vérifié.**
- Portes `tout` sur la 109 (`2782e70`) : web 230/230, jvm, android, swift 500 tests (2 ignorés), mac, tvos et ios OK.
- Relecture de Claude :
  - le code parental est dérivé par PBKDF2 (210 000 tours) et comparé en temps constant, avec une attente croissante après
    les échecs ;
  - une sauvegarde refuse les adresses, mots de passe et jetons ;
  - YouTubeKit reste hors du projet App Store, comme dans la 0.9.65.
- Banc de fluidité sur « Chambre » (Apple TV HD, tvOS 26.6.1), six passes en Fluide et en Qualité, médiane du pire
  intervalle :

  | Phase | 0.9.65, banc du 11/12 | 0.9.66, ce soir |
  |---|---|---|
  | Grille | 160 ms | 181 ms |
  | Ouverture d'une fiche | 616 ms | 658 ms |
  | Vidéo | 738 ms | 639 ms |
  | Retour | 681 ms | 702 ms |
  | Mémoire | 83–85 Mo | 84–87 Mo |

  - Pas le même soir : le test de Codex appelle `PlaybackController.restoreHistoryEntries`, absent de la 0.9.65, qui ne
    se construit donc pas avec lui.
  - Résultats : `~/Projects/FluxIPTV-travail/banc/resultats/pr1-20261212-214511-c`.
- Six paquets construits depuis `c92ffec`, à quelques centaines de Ko de ceux de la 0.9.65 (Mac +1,2 Mo), déposés et
  vérifiés par `verifier.sh` :
  - six paquets sur six conformes (taille et empreinte), `SHA256SUMS` identique, APK téléchargé en entier identique ;
  - 61 fichiers du site identiques au dépôt, `version.json` à 0.9.66 (109) ;
  - le Mac est signé du même certificat que les versions publiées, l'APK du certificat de `release-cert.sha256` ;
  - l'annonce Sparkle donne la 0.9.66.
- Apple TV, le 12/12 vers 22 h 20, sur le go de David : la 109 est installée sur « Chambre » et « Séjour », sans être
  lancée ; aucun processus de l'appli après l'installation.
  - Au séjour, l'appli tournait en arrière-plan : David a dit « go sur sejour », elle a été fermée à distance
    (`fermer.py`).
  - À la chambre, l'écran était allumé : David a dit « chambre pas de limite » (`appletv.py install … --ecran-allume`).
  - Profil de signature gratuit des deux constructions : échéance le 17/12/2026 à 13 h 27.

**Pas vérifié.**
- Les Apple TV réelles, avec les points que la matrice laisse ouverts (F24) : télécommande, zapping, HDR, son,
  cadence, VoiceOver. La 0.9.66 y est installée mais n'y a pas encore été ouverte.
- Le code parental accepte 4 à 12 chiffres côté Apple, 6 à 12 côté web : à unifier.

**Ce qui attend David.**
1. Sur une Apple TV, ouvrir la 0.9.66 et essayer les nouveautés : profils, versions d'un titre, replay du guide.
2. La règle du code parental : 4 ou 6 chiffres au moins.
3. La PR brouillon #1 : son travail est maintenant publié ; la fermer ou la garder pour la suite du chantier.

## 12 décembre · Branche de qualification du Dock, des profils et du lecteur

La branche `work/dock-evolution-mac-20261212` reprend la passation `f922f81`. Le guide, la barre du direct, la liste des chaînes, les fenêtres de réglages et les cartes d’épisodes partagent le matériau du thème. Le cadre suit la télécommande, y compris quand une autre vignette représente l’épisode en lecture. Neuf parcours XCUIRemote ont réussi sur le simulateur tvOS 27.2. Un autre parcours crée un dossier avec la télécommande, relance l’application et vérifie que le dossier se vide lorsque son dernier film est marqué comme vu. Le test du cadre vérifie les pixels de deux vignettes après un déplacement. La sélection de 24 parcours du banc de navigation a ensuite réussi en un passage sur tvOS 27.2, avec les confirmations en verre et les jeux de titres distincts pour les grands catalogues.

Le guide Mac affiche les horaires et le résumé en clair sur le verre. Le correctif `2848f65` conserve aussi la première flèche après la sortie du détail d’un programme. Le clavier sur Mac Intel et la télécommande sur le simulateur tvOS 27.2 ont validé ce retour.

Les cinq paquets Apple ont été reconstruits depuis `2b32707`, qui fiabilise aussi les flèches successives du guide sur Mac. Les ports web de validation utilisent `424eda3`. Sur chacun des simulateurs tvOS 26.5 Intel et 27.2 Apple Silicon, les 95 méthodes de navigation exécutées de `9746be8` passent du premier coup. Les 11 méthodes optionnelles sont détaillées dans la matrice. Sur le lecteur Mac Intel en fenêtre active, les huit retours du guide ont reçu exactement une flèche chacun avec `c199950`. Dans le lecteur web, le triangle indique la lecture et le cadre suit une flèche même après effacement de la barre. Sur le simulateur tvOS, les deux tests de marquage remettent leur saison synthétique à zéro avant leur propre scénario (`0b16798`).

Le parcours intégral sur Mac Intel a produit 95 captures pour 92 scènes sur le binaire de `2b32707`. Le banc de reprise `ead0873` réutilise la même sonde audio pendant les transitions de fenêtre. La matrice décrit la reproduction et le contrôle sur média réel.

Le bandeau du direct de `22c6ccc` a également passé sur tvOS 26.5 Intel et 27.2 Apple Silicon le chargement du guide pendant la lecture du même média. L’offre de fin d’épisode, le retour au Dock et l’éventail Mac ont leurs scénarios de télécommande ou de clavier dans la matrice.

Les 24 points, leurs entrées dans le produit, les preuves, les mesures et la qualification résiduelle sont suivis dans [la matrice du chantier](docs/QUALIFICATION-EVOLUTION-MAC.md). Les commandes destinées aux utilisateurs sont décrites dans [le guide français et anglais](docs/BIBLIOTHEQUE-ET-LECTURE.md). Le canal de validation est la [PR brouillon](https://github.com/M4D135/FluxIPTV/pull/1). Chambre et Séjour étaient toujours sur la version publiée 0.9.65 (108) lors du contrôle de leur état.

## 12 décembre, 4 h 05 · 0.9.65 (108) publiée et installée sur les deux Apple TV — fluidité des machines faibles, lots Apple A à F, bandes-annonces YouTube dans la fiche de l'Apple TV

David, 11/12 : « Avec A–F, relus ». Le 12/12 : « les bandes annonce ne marchent plus, avant avant youtube cr integré
et marchait mais now c mort », puis « je ne veux pas ouvrir d'appli mais incruster la video youtube comme on fesait au
debut », confié au Spark « après ses lots ». Le Spark a écrit, Claude a relu, corrigé, fusionné (branche
`work/claude-0964`) et publié.

**Ce que la version apporte**
- **Tout ce que dit l'entrée du 11/12 ci-dessous** : la fluidité des machines faibles (lot P, P1 à P8), les deux demandes R2
  et R3, les lots Apple A à F.
- **Tris « A à Z » et « les plus récents » tenables sur l'Apple TV HD** (Spark, C2 `9de5681`).
  - Le tri compare les noms déjà pliés, octet contre octet. Au simulateur, avec 120 000 films, il passe de 1,067 s à
    0,023 s, et la mémoire de +47,3 Mo à +2,0 Mo.
  - Le tri cède la télécommande et s'arrête quand il est annulé.
  - Un écart, le même que sur la page : « Film 10 » passe avant « Film 2 ».
- **Fiche préchauffée sur l'Apple TV HD** (Spark, P8-fin `87f013b`).
  - Une fois par lancement, quand la télécommande s'est tue 1,5 s, deux fiches cachées sont montées puis démontées.
  - Au banc de « Chambre » le 11/12, l'ouverture d'une fiche est passée de 907 à 616 ms.
  - Seulement sur les machines modestes. La piste AnyView est retirée.
- **Bandes-annonces YouTube incrustées dans la fiche de l'Apple TV** (Spark, lot YT `70536ac` ; relu et corrigé par Claude,
  `ee587ee` et `b81519b`).
  - Le paquet local YouTubeKit revient, dans la cible Apple TV seulement et jamais dans l'édition App Store.
  - La vidéo est résolue sur l'appareil, en 8 s au plus, puis lue dans la fiche par le lecteur du système. Aucune appli
    ne s'ouvre, aucune adresse n'est écrite.
  - Corrigé à la relecture : le lot donnait au lecteur une variante 720 sans son, qui ne démarrait pas. Le master est
    maintenant donné entier, avec son son.
  - Une demande de connexion passagère de YouTube, environ une fois sur sept, est reposée une fois.
  - L'édition App Store de la télévision compile de nouveau.

**Vérifié.**
- Portes `tout` sur la 108 : web 190/190, jvm, android, swift 462 tests (2 ignorés), mac, tvos et ios OK.
- Au simulateur tvOS, en une passe, cinq flux verts :
  - les bandes-annonces du film et de la série ;
  - le film sans bande-annonce ;
  - le film « YouTube seulement », qui propose maintenant la sienne ;
  - la fiche qui tient la télécommande et la rend.
- Sur le Mac, `scripts/test-native-youtube.sh --live` passe par le resolver de production : Avengers Endgame et
  Interstellar sont lus, avec une piste vidéo et une piste audio.
- Six paquets construits depuis `1b0d48e`, puis déposés et vérifiés par `verifier.sh` : six paquets sur six conformes
  (taille et empreinte), `SHA256SUMS` identique, APK téléchargé en entier identique, 49 fichiers du site identiques
  au dépôt, `version.json` à 0.9.65 (108).
  - Le Mac est signé du même certificat que les versions publiées.
  - L'APK est signé du certificat de `release-cert.sha256`.
  - L'annonce Sparkle donne la 0.9.65.
- Apple TV, le 12/12 vers 9 h 55, sur le go de David : la 108 est installée sur « Chambre » et « Séjour », sans être
  lancée ; aucun processus de l'appli après l'installation.
  - Au séjour, l'appli tournait en arrière-plan : David a demandé de la fermer à distance (`fermer.py`).
  - À la chambre, l'appli était fermée mais l'écran allumé : David a dit d'installer quand même
    (`appletv.py install … --ecran-allume`).

**Pas vérifié.**
- Les Apple TV réelles : la lecture YouTube dans la fiche n'y a pas encore été vue.
- Les autres points de l'entrée du 11/12 : appareils réels, Java de `fbc5224`, défaut du sélecteur de pays, filtres ES
  et IT.

**Ce qui attend David.**
1. Sur une Apple TV, ouvrir la fiche d'un film dont la bande-annonce vient de YouTube.
2. Le banc P8 sur « Chambre », s'il le veut.

## 11 décembre · 0.9.64, la suite du chantier — en cours, non publiée

Depuis la publication et l'installation de la 0.9.64 (106) (`dac060e`, entrée
du 10/12 20 h 50 ci-dessous) : le travail de la mission 0.9.64
(`claude-qa/release-0.9.64/spark/MISSION.md`, mise à jour de David le 10/12 à
22 h 45 — « ameliore la fluidité sur les machines faibles ») et des lots Apple
qui suivent. Trente-six commits depuis la publication. **Rien n'a été publié** :
ils attendent David. Le détail, lot par lot, est au rapport
`claude-qa/release-0.9.64/spark/RAPPORT.md`.

**Ce qui est fait** — un commit par sujet.
- *Fluidité des machines faibles (lot P)* : un catalogue de la taille de celui
  de David, 165 000 titres, fabriqué de bout en bout (P1) ; le coût par touche
  du cœur rendu constant — la recherche ne rescanne plus tout le catalogue
  (P2, `804b454`) ; le travail de fond cède la place à la télécommande — repos
  de vingt secondes, priorité basse, `installCatalog` de 56 ms à 0,002 ms par
  installation (P3, `9935f7e`) ; les corps de tuiles ne recalculent plus ce
  qu'ils savent déjà (P4, `5b87b1a`) ; Fluide ne laisse plus tourner ce qu'il
  a promis d'arrêter (P5, `19b1b27`) ; banc au simulateur avec la grande liste
  et série alternée avant/après — pas de changement mesurable au simulateur,
  les écarts tiennent dans le bruit (P6, `414f9e7`, `b7fba5f`, `28b93c3`) ;
  mesuré — à six fois de bridage rien ne dépasse 100 ms par touche, la
  condition de correction n'est pas déclenchée (P7) ; les deux pauses de David
  derrière deux interrupteurs éteints par défaut (P8, `c006b91`, `faced4b`).
- *Les deux demandes de David entre les lots* : le Diagnostic atteignable à la
  télécommande jusqu'à sa dernière ligne (R2, `a115b65`) ; un épisode de série
  au téléviseur se regarde avec le bandeau du bas (R3, `03d919d`).
- *Les lots Apple A à F* : l'indicateur de zone ferme la ligne de la recherche
  pour les quatre positions du dock (`0955779`) ; le bulletin « centre de
  contrôle » du simulateur se garde le premier Menu de la session — le banc
  avait tort, l'application est innocente (`af1825a`) ; le tri « les plus
  récents » côté Apple (`9da41bf`) ; les saisons portent leur propre affiche
  (`71d552f`) ; la fiche est redessinée quand arrivent les infos du
  fournisseur, lié à l'id du titre affiché (`3b846a3`) ; les nouveautés Apple
  de la 0.9.61 au banc tvOS — compte à rebours de l'épisode suivant, encart des
  épisodes précédents, « Marquer comme vu » — avec un défaut vu corrigé, les
  cartes de fin d'épisode ne pouvaient pas répondre à OK sur une télévision
  (`c1a87fa`) ; la fiche série Apple avec sa bande-annonce et le test XCUI des
  deux langues de l'app (`e8f192d`) ; la couverture du verre relue écran par
  écran et complétée en Qualité seulement (`7d398a9`) ; les favoris entiers
  sous un filtre de langue, prouvés au simulateur (`306705b`).

**Vérifié.** Les portes à chaque commit : web 190/190, swift 461 tests (2
ignorés), tvOS construction Release ; jvm, android, mac et ios INDISPONIBLE
(outils supprimés par le nettoyage du disque du 10/12). Au banc tvOS : les
flux des lots F1 à F4 verts, avec leurs captures
(`claude-qa/release-0.9.64/captures/`). Banc de fluidité rejoué le 11/12
(Fluide et Qualité, ×1 et ×6 sans GPU, liste de 165 000 titres, Chrome sans
tête, profil `android-tv` ; `claude-qa/perf-0.9.62/resultats/l9-*.json`) :
**rien n'a ralenti** contre la fin de la 0.9.62 — en Fluide ×6 sans GPU, 33 à
95 ms maximum par touche, dans la variabilité de la 0.9.62 elle-même (93 puis
35 pour `films-droite` entre deux de ses runs), et `tv-bas` (47 → 33) comme
`series-bas` (57 → 34) ont diminué ; la Qualité n'a pas de référence de la
0.9.62 (tous ses runs étaient en Fluide), notée ici.

**Pas vérifié.** Les appareils réels — tout a été fait au simulateur et à
Chrome sans tête (l'Apple TV HD « Chambre » de David et les boîtes Android
anciennes restent la preuve finale) ; le Java de `fbc5224` (porte jvm
INDISPONIBLE) ; le défaut préexistant du Menu/clavier du sélecteur de pays
(`testCountrySearchFiltersAndRestoresSelection`, ajouté le 02/12, jamais vert
dans aucun banc enregistré) — documenté avec ses deux passes de preuve, non
corrigé ; les filtres de langue ES et IT et la sélection multiple pas joués au
banc ; le verre du lot F3 n'a pas de capture dédiée (son chemin Qualité est
celui même de deskNotice et du panneau de réglages, capturés).

**Ce qui attend David.** (1) Rejouer les deux pauses du lot P8 sur son Apple TV
HD, avec son accord. (2) Valider sur ses appareils les nouveautés vues au banc :
compte à rebours de l'épisode suivant, encart des épisodes précédents, « Marquer
comme vu », bande-annonce de la fiche série, verre en Qualité, favoris sous un
filtre de langue. (3) Dire si le verre du lot F3 doit rester « en Qualité
seulement » (l'interprétation retenue) ou couvrir aussi Équilibré. (4) Dire si
le défaut du sélecteur de pays (Menu/clavier) mérite un lot de suite. (5)
Autoriser la publication de ces trente-six commits — rien ne se publie sans son
accord.

## 10 décembre, 20 h 50 · 0.9.64 (106) publiée et installée sur les deux Apple TV — infos du fournisseur et lecture côté Apple, logos des chaînes, fiches sans clé

David, 10/12 : « go tout terminer », puis « go terminer comme tu peux », puis « utilise chatgpt pour economiser tes
tokens ». Le travail a été partagé : le Spark sur la page (mission `claude-qa/release-0.9.64/spark/MISSION.md`), Claude
sur Apple dans une copie de travail à part (branche `work/claude-0964`), fusionnées pour cette sortie.

**Ce que la version apporte**
- **Logos des chaînes** (Spark, `f6e7196`, `cfaa2dc`) : une chaîne sans image du fournisseur prend le logo public
  tv-logo/tv-logos, calculé sur l'appareil depuis son nom et son pays, sur la page comme sur Apple ; 39 chaînes connues
  sur 44 trouvées, aucun faux logo.
- **Fiches sans clé** (Spark, `a26ce6b`) : à l'ouverture d'une fiche, ce que le fournisseur ne donne pas est complété par
  Wikipédia et TVmaze — titre ou identifiant IMDb seulement, sans cookie ni référent, échec silencieux, cache de 300
  fiches ; « Compléter les fiches avec des sources extérieures » dans les réglages le coupe.
- **Ce que le fournisseur dit de plus, côté Apple** (`b74b876`, `a11d55b`) : numéro de la chaîne et « ⟲ 7 j » de
  rattrapage sur les tuiles ; sur la fiche, image et son du flux (« 4K », « Dolby Vision », « Dolby Digital Plus Atmos »,
  « 5.1 »), pays, jour de sortie ; nom propre d'une saison et son résumé ; « Abonnement jusqu'au … · Écrans en même
  temps : N » dans Réglages › Sources. Mêmes règles de lecture que la page, mêmes cas de test.
- **Lecture côté Apple** (`b47bb81`) : le cache grandit quand un flux coupe à répétition (deux coupures en dix minutes,
  un cran ; dix minutes sans coupure, retour au réglage), pour AVPlayer et VLC. Sur Apple TV, quand tvOS a « Adapter au
  contenu » activé, l'écran prend la plage dynamique et la cadence du film ou de l'épisode lu par le lecteur Apple ;
  jamais pour une chaîne ; « Adapter l'écran au film » dans Réglages › Lecture le coupe.
- **Constat 6 de l'audit 0.9.61** (`6e252f9`) : sur Mac, l'offre des épisodes précédents n'est plus sautée après un
  « épisode suivant » sans suite. Pas de test : l'état vit dans la vue.
- **Bancs** : celui du chargement de liste lisait la liste gardée à son ancien emplacement (`8cf0f58`) ; nouveau banc
  navigateur des favoris sous un filtre de langue (`4690666`), qui échoue sur le code d'avant la 0.9.63.

**Publication** depuis `11ce5d7` (`dac060e` version, `11ce5d7` annonce Mac signée), faite depuis la copie de travail de
Claude sans arrêter le Spark : `version.json` 0.9.64/106 ; `/tv` mène à l'APK 0.9.64 ; six paquets conformes en
production (taille et empreinte, 6 sur 6), `SHA256SUMS` identique, APK retéléchargé en entier identique, 48 fichiers du
site identiques au dépôt ; `/apk` → `/tv` et la page d'aide des adresses inconnues toujours en place. Certificat de l'APK
conforme à `ports/android/release-cert.sha256`, contenu de l'APK identique à l'arbre. Retour arrière possible : la
version précédente du site (`releases/2ed4320…`) et les paquets 0.9.63 restent sur le serveur.

**Vérifié** : portes web 178/178, JVM, Android, Swift (442 tests, 1 ignoré), Mac et tvOS (constructions de publication),
iOS ; bancs navigateur list-loading, continuous-grid, remote, sheet-geometry, favoris ; `test-list-refresh.sh` (chargement
de liste, favoris sous un filtre de pays). Au simulateur Apple TV : fiche d'un film avec « 18 mars 2026 · France · 4K ·
Dolby Vision · HEVC · Dolby Digital Plus Atmos · 5.1 », chaînes avec numéro et rattrapage, « Saison 12 — La dernière
tournée · Épisode 15 », abonnement dans Réglages › Sources. Dans un navigateur (profils web et Android TV) : séries
filtrées sur « Français », neuf au catalogue, « Favoris 3 » avec les trois séries espagnoles gardées — le défaut du
10/12 est vu corrigé.

**Parcours Apple TV complet sur `2ba4a1d`** (les 83 flux de `TVRemoteNavigationTests`) : 80 passent, 3 échouent.
- `testDockPositionsGiveTheCatalogueItsFullHeight` et `testFocusedCatalogueSearchRespectsTheTopInset` : l'indicateur des
  zones finit 4 points après le panneau (1880 contre 1876). **Déjà là en 0.9.63** : rejoués sur `90eac65`, ils échouent
  à l'identique. Corrigé depuis par `09557793` (0.9.64).
- `testAChannelOfTheHomeScreenPlaysAndComesHome` (une chaîne de l'accueil joue, Menu revient à l'accueil) : passe seul
  sur `90eac65` comme sur `2ba4a1d`, machine au calme ; échoue pendant le parcours complet et quand le Mac compile en
  même temps (la chaîne d'essai n'ouvre pas : « Lecture impossible avec les moteurs disponibles »). Sensible à la charge,
  cause non trouvée.
- Un commit de Claude (`f72fa5f`, fiche redessinée à l'arrivée des infos du fournisseur) a été retiré (`2ba4a1d`) : cet
  échec était apparu avec lui, puis s'est reproduit sans lui ; l'état qu'il gardait n'était de toute façon pas lié au
  titre affiché.

**Pas vérifié** : rien de la lecture (cache qui grandit, écran de l'Apple TV) ne se voit au simulateur ; le code du Spark
(logos, fiches sans clé) n'a été relu que sur ce qu'il envoie à l'extérieur ; ChatGPT, demandé par David pour la
relecture, était verrouillé par une autre session Claude et n'a pas pu servir.

**Apple TV** : état avant (20 h 45) `Chambre | processus FLUX : [] | installée : [('Dock IPTV', '0.9.63', '105')]` et
`Séjour | processus FLUX : [] | installée : [('Dock IPTV', '0.9.63', '105')]`, les deux écrans éteints (`backlightState`
« off », relu juste avant chaque installation). Application de production construite pour chaque appareil
(`FluxIPTVTV.app com.m4d135.FluxIPTV.tv 0.9.64 106`), installée par-dessus (données gardées), jamais lancée. État après
(20 h 47) : `Chambre | processus FLUX : [] | installée : [('Dock IPTV', '0.9.64', '106')]` et `Séjour | processus FLUX :
[] | installée : [('Dock IPTV', '0.9.64', '106')]`. Le profil de signature gratuit vaut toujours jusqu'au 17/12/2026 à
13 h 27.

**À valider par David sur ses Apple TV**
1. Un film ou un épisode en HDR ou Dolby Vision lu par le lecteur Apple (mp4, m4v, mov, HLS), avec « Adapter au
   contenu » activé dans Réglages › Vidéo et audio de tvOS : la télé doit passer en HDR ou Dolby Vision au début du film
   et revenir à son réglage une seconde et demie après l'arrêt. Deux épisodes enchaînés ne doivent pas faire clignoter
   l'écran entre eux.
2. Si l'écran reste noir ou clignote : Réglages › Lecture › « Adapter l'écran au film » sur Non, et le dire.
3. Une chaîne qui coupe souvent : après deux coupures en dix minutes elle doit rouvrir un peu plus lentement et tenir
   mieux.
4. Fiche d'un film de sa liste : les pastilles d'image et de son n'apparaissent que si son fournisseur les donne.

**Incident** : le disque du Mac (460 Go) était plein à 3 Go près ; le premier parcours Apple TV complet l'a saturé vers
18 h : parcours invalide, et les relances du Spark ont échoué pendant environ 50 minutes. Libéré : le simulateur
temporaire du banc, les restes de compilation de la 0.9.63 et les caches `derived-*`, `head-derived` et `desktop` des
sorties 0.9.57 à 0.9.59 (produits de compilation seulement). Le résultat d'un parcours complet pèse 3,5 Go.

**Reste, pour une 0.9.65** : la suite de la mission du Spark, en cours (bandes-annonces sans clé `249622b` et `829d93b`
déjà commités, nom et résumé des saisons sur la page, constats 1, 3, 7, 8, 9 et 10 de l'audit) ; les deux échecs de
géométrie ci-dessus ; côté Apple, le tri « les plus récents », l'affiche des saisons, la relecture du verre en Qualité,
le parcours des nouveautés 0.9.61 au simulateur.

## 10 décembre, 15 h 40 · 0.9.63 (105) publiée et installée sur les deux Apple TV — les favoris sous un filtre de langue

David, 10/12, photos de sa télé à l'appui : « gros souci favoris zero dans serie-favoris et dans menu favoris full.
present sur accueil par contre par ex et taggé favoris sur la jaquette. » Puis : « go go go tout terminer ».

**La cause** : le filtre de langue du catalogue (« Français » sur ses séries) s'appliquait aussi au compte et au contenu
des listes de favoris ; ses trois séries favorites sont espagnoles, donc « Séries › Favoris » et l'écran Favoris disaient
zéro, alors que l'accueil et l'étoile des jaquettes ne passent pas par ce filtre. Même défaut sur la page (Android, LG,
bureau, web).

**La correction** (`f8bbdf3`) : une liste de favoris, une section du dock et « À reprendre » montrent tout ce qu'elles
gardent, quelles que soient les langues ou les pays filtrés ; le filtre ne trie plus que le catalogue
(`favoriteCount` et `updateResults` dans `IPTVLibrary.swift`, `listCount` dans `web/app.mjs`). `CatalogCountsSmoke`
rejoue le cas : un favori hors des pays gardés est compté et affiché.

**Publication** depuis `2ed4320` (`0bafc2f` version, `2ed4320` annonce Mac signée) : `version.json` 0.9.63/105 ; `/tv`
mène à l'APK 0.9.63 ; six paquets conformes en production (taille et empreinte, 6 sur 6), `SHA256SUMS` identique, APK
retéléchargé en entier identique, 46 fichiers du site identiques au dépôt ; `/apk` → `/tv` et la page d'aide des adresses
inconnues toujours en place. Certificat de l'APK conforme à `ports/android/release-cert.sha256`. Retour arrière possible :
la version précédente du site (`releases/8a414e1…`) et les paquets 0.9.62 restent sur le serveur.

**Vérifié** : portes web 159/159, JVM, Swift (424 tests, 1 ignoré) sur l'arbre 0.9.63 ; Mac, tvOS, iOS et Android sur
`f8bbdf3` (seul le numéro de version a changé ensuite), Mac, tvOS et Android reconstruits pour les paquets.
**Pas vérifié** : la correction n'a pas été vue à l'écran, ni au simulateur, ni sur les appareils de David.

**Apple TV** : état avant (15 h 36) `Chambre | processus FLUX : [] | installée : [('Dock IPTV', '0.9.62', '104')]` et
`Séjour | processus FLUX : [] | installée : [('Dock IPTV', '0.9.62', '104')]`, les deux écrans éteints (`backlightState`
« off », relu juste avant chaque installation). Application de production construite pour chaque appareil
(`FluxIPTVTV.app com.m4d135.FluxIPTV.tv 0.9.63 105`), installée par-dessus (données gardées, sorties 0), jamais lancée.
État après (15 h 38) : `Chambre | processus FLUX : [] | installée : [('Dock IPTV', '0.9.63', '105')]` et `Séjour |
processus FLUX : [] | installée : [('Dock IPTV', '0.9.63', '105')]`. Le profil de signature gratuit vaut jusqu'au
17/12/2026 à 13 h 27 : passé cette heure, l'application ne démarre plus tant qu'elle n'est pas réinstallée.

**Suite** : ce que la 0.9.62 a laissé (sources sans clé, logos des chaînes, parité des fiches et de la lecture côté Apple,
constats 1, 3 et 6 à 10 de l'audit, banc du chargement de liste, parcours au simulateur) part en mission Spark :
`claude-qa/release-0.9.64/spark/MISSION.md`. Rien de cette suite n'est publié.

## 10 décembre, 13 h 26 · 0.9.62 (104) installée sur les deux Apple TV, jamais lancées

David, 10/12 : « go installe r sur appletv ». État avant (13 h 24) : `Chambre | processus FLUX : [] | installée :
[('Dock IPTV', '0.9.60', '102')]` et `Séjour | processus FLUX : ['FluxIPTVTV'] | installée : [('Dock IPTV', '0.9.60',
'102')]` ; les deux écrans éteints (`backlightState` « off ») : sur Séjour l'application restait ouverte en arrière-plan,
télévision éteinte. Pour chaque appareil, application de production construite pour l'appareil (`FluxIPTVTV.app
com.m4d135.FluxIPTV.tv 0.9.62 104`) puis installée par-dessus (données gardées, sortie 0), jamais lancée. État après
(13 h 26) : `Chambre | processus FLUX : [] | installée : [('Dock IPTV', '0.9.62', '104')]` et `Séjour | processus
FLUX : [] | installée : [('Dock IPTV', '0.9.62', '104')]`. Aucun identifiant d'appareil ni d'équipe affiché ni laissé.

**Profil de signature renouvelé** : le profil gratuit repris par la première installation expirait le 11/12 à 0 h 59
(l'application n'aurait plus démarré). Mis de côté, Xcode en a refait un, valable jusqu'au **17/12/2026 à 13 h 27** ;
l'application a été reconstruite et réinstallée avec lui sur Chambre puis Séjour (13 h 27, sorties 0, même état après).

## 10 décembre, 13 h 25 · 0.9.62 (104) publiée — portes vertes, six paquets déposés et vérifiés, site publié, branche poussée

David, 10/12 : « prend les meilleures décisions et termine ce projet ».

**Publication** depuis `8a414e1` : `version.json` 0.9.62/104 ; `/tv` mène à l'APK 0.9.62 ; six paquets conformes en
production (taille et empreinte, 6 sur 6), `SHA256SUMS` identique, APK retéléchargé en entier identique, annonce Mac
signée, 46 fichiers du site identiques au dépôt ; la page d'aide des adresses inconnues et `/apk` → `/tv` sont en
place. Paquets : Android 59,8 Mo (77,3 en 0.9.61), Mac 66,0 Mo (71,0), Apple TV 37,6 Mo (42,2), Windows 184,9 Mo,
Linux 150,3 Mo. Branche `work/fluxiptv-web` et étiquette `langues-33-20261210` poussées sur l'origine.

**Vérifié avant de publier** : toutes les portes (web 159, JVM, Android, Swift 424, Mac, tvOS, iOS) ; bancs navigateur
(grille de 30 037 titres, télécommande sur web, Android TV, webOS et webOS ancien, géométrie des fiches) ; simulateur
tvOS (neuf parcours : réglages de langue, fiches film et série, bande-annonce d'un film, accueil, bienvenue ; captures) ;
l'APK signé installé par-dessus une 0.9.41 sur l'émulateur Android 15, lancé, formulaire de liste ouvert ; en
production, la démonstration ouvre Films et lit une chaîne sans erreur. Le banc navigateur du chargement de liste
échoue sur « the list is kept », comme avant cette version (`e7121d9`) : non corrigé.

**Décisions prises** : fonds triés par David (Palmarès à l'accueil, neuf fonds retirés) ; Cinemeta non utilisé (pas de
conditions publiées pour d'autres applications) ; pas de paquet Android par architecture ni de fonds HEIC dans cette
version ; la branche reste sur l'origine, où David veut les langues gardées de côté.

**Pas fait** : rien installé ni lancé sur les Apple TV, le Mac ou la box de David ; aucune bande-annonce ni flux réel
essayé ; sources sans clé nouvelles (Dailymotion, Wikipédia, TVmaze pour les épisodes), repli des logos de chaînes,
affiches et résumés par TMDB, reprise des flux côté Apple, constats 3 et 6 à 10 de l'audit de la 0.9.61.

### Le contenu de la 0.9.62, lot par lot

**0.9.61 (103), publiée le 9/12** : jaquettes revenues sur Android (une liste gardée avant le relais d'images
est relue une fois), enchaînement des épisodes (compte à rebours de 10 s, « Enchaîner les épisodes »), liste
des épisodes dans le lecteur, épisodes vus et non vus, proposition des épisodes précédents. Sur Apple, ces
nouveautés compilent mais n'ont pas été vues tourner.

**Sur la branche** (David, 10/12 : « go à fond améliorer ce soft », puis « go bosser
solo alors et termine tout le boulot ») — journal complet : `claude-qa/release-0.9.62/spark/RAPPORT.md` :
- `e7121d9` Android dit pourquoi une mise à jour est refusée et vérifie la place ; le site répond une page
  d'aide à une adresse inconnue (configuration validée, pas appliquée sur le serveur).
- `f024653` Interface en français et en anglais seulement ; les 31 autres langues gardées dans `archives/`.
- `e635f02` Préréglages Automatique, Fluide, Équilibré, Qualité sur la page ; Fluide vraiment léger ; moteur
  allégé (peinture par touche divisée par 3,4 dans Films et 4,1 sur l'accueil en Fluide).
- `532145f` Paquet Android de 75,2 à 63,5 Mo sans retirer de fond (versions 1920 pour les télés, fichiers du
  site hors des paquets) ; le tri des fonds attend David (`claude-qa/release-0.9.62/fonds/planche.html`).
- `66038f1` Bande-annonce de la série, clé TMDB dans les réglages de la page, ce que le fournisseur donne
  enfin lu (numéro et rattrapage des chaînes, date d'ajout, note, image et son du flux, abonnement).
- `882bf48` Reprise espacée des chaînes qui coupent, tampon qui s'adapte, meilleure piste son, son
  numérique vers l'ampli (Android, coupé par défaut).
- `30d1ebe` Verre liquide partout en Qualité, Android TV compris.
- Restes : marque « vu » par erreur qui ne détruit plus la place reprise (page et Apple), badge d'épisode
  sans numéro, seconde mise à jour Android pendant un téléchargement.

**Vérifié** : portes web, JVM, Android, Swift, Mac, tvOS, iOS ; banc de fluidité (catalogue factice de
50 000 titres) ; écrans de la page dans Chrome. **Pas vérifié** : rien sur les appareils de David, aucune
bande-annonce réelle, aucun flux réel ; les fiches Apple modifiées n'ont pas été vues au simulateur.

- `df78dbb` Fonds triés par David ; `011954e` grille relue à chaque image ; `cf7f679` la touche de bande-annonce d'une
  série seulement quand il y en a une (défaut vu au simulateur tvOS) ; `1fbea86` 0.9.62 (104) partout.

## 7 décembre, 13 h 32 · 0.9.60 (102) installée sur les deux Apple TV, jamais lancées

**Chambre et Séjour sont en 0.9.60 (102).** État avant (vers 13 h 31) : `Chambre | processus
FLUX : [] | installée : [('Dock IPTV', '0.9.59', '101')]`, idem Séjour. Pour chaque appareil,
écran éteint (`backlightState` « off ») revérifié juste avant, application de production
construite pour l'appareil (`FluxIPTVTV.app com.m4d135.FluxIPTV.tv 0.9.60 102`), puis
installée par-dessus (données gardées, sortie 0) ; l'application n'a jamais été lancée
(`processus FLUX : []` avant et après). État après (vers 13 h 32) : `Chambre | processus
FLUX : [] | installée : [('Dock IPTV', '0.9.60', '102')]` et `Séjour | processus FLUX : [] |
installée : [('Dock IPTV', '0.9.60', '102')]`. Sorties exactes au rapport
(`release-0.9.60/spark/RAPPORT.md`). Aucun identifiant d'appareil ni d'équipe affiché ni
laissé. Mission 0.9.60 close.

## 7 décembre, 13 h 27 · 0.9.60 (102) publiée — six portes raccourcies vertes, six paquets déposés et vérifiés, site publié

**Six portes** (TESTS RACCOURCIS, une seule passe) : `swift test` complet 421 tests, 0 échec
(1 saut, le live par design) ; `node --test` web complet 128/128 (banc géométrie navigateur
écarté — aucune fiche n'a changé de mise en page) ; JVM Android, 6 classes OK ; compilations
iOS et tvOS BUILD SUCCEEDED ; banc Mac `fr`, seulement les écrans touchés (panneau de
chargement, Réglages ×2, fiche film avec sa clé bande-annonce — cinq captures, sortie 0) ;
simulateur tvOS, seulement 3 parcours (chargement de la liste, Réglages, fiche film — les
trois passés). Aucune porte rouge.

**Bump** — commit `bfcbeae` : `web/version.json` 0.9.60/102, liens de téléchargements (15),
projets Xcode et générateur, manifeste Android (102/0.9.60), webOS, bureau, document CI,
redirection Android du Caddyfile. Web après bump : 128/128.

**Paquets** — `mac.sh` : Mac **0.9.60 102**, signature vérifiée, appcast Sparkle régénéré
(commit `f66d5be`, sum `70905613` octets) ; `paquets.sh android` : APK **certificat
`346b9f4537a1f60884852b273d44dc303cea8e5f4d13d016ac91c0980a40d074` = empreinte attendue** ;
`paquets.sh lg` et `bureau` ; `paquets.sh tv` : IPA **0.9.60 102**. `preparer-mise-a-jour.py`
complet : 6 `.sha256` + SHA256SUMS — **13 fichiers**.

**Déposé** — `deposer.sh` : empreintes vérifiées sur le serveur (`sha256sum --strict`, tout
« Réussi »), 13 fichiers placés sous verrou dans `telechargements/0.9.60`.

**Publié** — `publier.sh` : arbre web de `f66d5be` + Caddyfile déposés, `current` →
`releases/f66d5be9c31e8a65b9de42073395c46a543e17fd`, vhost appliqué.

**Vérifié** — `verifier.sh` clair : `version.json` `{"version":"0.9.60","build":102}` ; `/tv`
→ `/telechargements/0.9.60/FLUX-Android.apk` ; **6 paquets sur 6 conformes** (taille et
empreinte), 0 écart ; SHA256SUMS identique ; APK téléchargé en entier identique ; annonce Mac
à 3 mentions de 0.9.60 ; **72 fichiers du site identiques au dépôt, 0 écart**.

## 7 décembre, 12 h 55 · 0.9.60 (102) en cours — Bandes-annonces : clé The Movie Database dans les réglages ; 20 titres mesurés, 16/20 sur Apple TV, 17/20 sur les autres appareils

« On ne trouve jamais les bandes-annonces, c'est relou » (David, 7/12). IMDb n'a pas d'API
gratuite et lire ses pages est interdit par leurs conditions — c'est The Movie Database (TMDB)
qui est prévue à la place : une clé gratuite que David crée lui-même, saisie dans Réglages ›
Fiches et jaquettes, gardée en privé à côté des identifiants (jamais dans le dépôt ni dans un
journal, jamais montrée en entier), et la source reste éteinte tant qu'aucune clé n'est
enregistrée. Quand la clé est là et que le fournisseur a donné le numéro du film, les
bandes-annonces enregistrées sous ce numéro sont demandées : des vidéos YouTube jouées dans la
fiche (aucun flux n'est extrait), dans la langue de l'application d'abord, puis dans celle du
film, jamais une troisième langue.

Mesuré sur 20 titres récents et anciens, français et étrangers, avec les requêtes espacées pour
respecter les limites d'Apple (jamais plus de 15 par minute) : Apple TV (magasin iTunes et
Internet Archive seulement) a trouvé une bande-annonce pour 16 films sur 20, les autres
appareils (avec YouTube) pour 17 sur 20. La recherche de films du magasin **répond** — les zéro
résultat d'avant venaient de rafales de requêtes (« Rate limit has been exceeded », constat du
7/12 à 9 h) ; l'application, elle, ne rafale jamais : chaque film n'est demandé qu'une fois
(une bande-annonce trouvée est gardée un mois, une non trouvée redemandée après trois jours).
Restes à vide : *Joker* (2019), *Le Roi Lion* (2019), *Le Comte de Monte-Cristo* (2024) —
rien nulle part ; *F1* (2025) — YouTube seul, rien sur Apple TV. Journal complet :
`release-0.9.60/spark/mesures-chantier-4.log`.

## 7 décembre, 12 h 27 · 0.9.60 (102) — Plus de tampon pour la fluidité : guide réchauffé, fiches voisines préchargées, 300 fiches gardées

« Plus de tampon pour la fluidité (mesurer d'abord) » (David, 7/12). Après l'installation
d'une liste, les chaînes les plus ouvertes sont réchauffées (Favoris, dernières vues, 2
premières rangées TV — environ 200, au plus 4 requêtes à la fois, toutes lâchées dès qu'une
vidéo démarre) ; une fois le repos de la sélection passé (300 ms), les ±3 fiches voisines de
l'ordre affiché sont préchargées ; le cache mémoire garde 300 fiches en LRU et les fiches
sont gardées sur le disque avec la liste — une fiche vue hier s'ouvre du disque. Jaquettes
vérifiées, pas ajoutées : le préchargement ±2 rangées à l'apparition y était déjà, et le
cache d'images avait déjà été agrandi après mesure. Mesuré avant/après sur un parcours tvOS
(défilement Films + ouverture d'une fiche) : tout dans les variations propres (0,3 à 1,8 %) —
le tampon ne coûte rien, et son mécanisme est testé au cœur.

## 7 décembre, 11 h 50 · 0.9.60 (102) en cours — Pourquoi c'est rapide : six requêtes JSON pour la liste, le reste à l'écran

Pourquoi c'est rapide : en Xtream, Dock IPTV ne fait que 6 requêtes JSON (3 listes + 3
catégories) ; les fiches (`get_vod_info`), les épisodes (`get_series_info`) et le guide
(`get_short_epg`, chaîne par chaîne) ne sont demandés qu'à l'écran. D'autres lecteurs
téléchargent tout le XMLTV (souvent des dizaines à centaines de Mo) et toutes les fiches au
rafraîchissement — d'où leurs 2 minutes. Rien ne manque ; le coût est payé plus tard, à
l'ouverture d'une fiche ou d'un guide.

## 7 décembre, 11 h 43 · 0.9.60 (102) — La liste se met à jour à la fréquence choisie

« la liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque
demarage, on doit pouvoir choisir ça et ça doit fonctionner » (David, 7/12). On choisit
« À chaque démarrage », « 1 jour », « 3 jours » ou « Manuelle » dans les réglages. La mise à
jour se fait en silence derrière la liste, jamais pendant une vidéo (file d'attente), et
elle est vérifiée au lancement, au retour au premier plan et toutes les heures ; « Dernière
mise à jour : … » et « Mettre à jour maintenant » apparaissent dans les réglages. Une liste
gardée d'un build précédent est relue une fois tant que le format n'a pas changé. Même
chemin sur Mac, Apple TV, iPhone, iPad, web et Android.

## 7 décembre, 10 h 25 · 0.9.60 (102) — Le guide est toujours lu ; le panneau de chargement n'a plus qu'« Annuler »

« la case a cocher au chargement de la liste des programe et la desactivation de celui ci
c inutile » (David, 7/12) : plus de case ni de réglage — le guide est toujours lu, à la
demande par chaîne pour Xtream sans XMLTV manuel et en XMLTV complet sinon. Le panneau de
chargement n'a plus qu'un contrôle, « Annuler » : les flèches restent sur le panneau,
Retour rend la liste d'avant telle qu'elle était, et OK rend la charge aussi.

## 7 décembre, 8 h 45 · 0.9.59 (101) — Séjour installée à son tour : les deux Apple TV en 0.9.59, jamais lancées

**Séjour est en 0.9.59 (101).** `FluxIPTVTV` restait présent en arrière-plan, écran éteint à
chaque relevé de 7 h 53 à 8 h 38 (dix relevés, toutes les 5 minutes). Sur le « go » de David
(« terminer à fond tout », 7/12 vers 8 h 40), construite pour l'appareil (`chambre-perso.py app`,
0.9.59 101), écran éteint revérifié à 8 h 43, puis installée par-dessus (données gardées, exit 0) ;
l'application n'a pas été lancée. État après : `Chambre | processus FLUX : [] | installée :
[('Dock IPTV', '0.9.59', '101')]` et `Séjour | processus FLUX : [] | installée : [('Dock IPTV',
'0.9.59', '101')]`. Mission 0.9.59 close. Aucun identifiant d'appareil ni d'équipe affiché.

## 7 décembre, 4 h 25 · 0.9.59 (101) — Installée sur Chambre sans jamais être lancée ; Séjour laissé pour plus tard (en usage)

**Chambre est en 0.9.59 (101).** Écran éteint vérifié avant l'installation (`backlightState`
« off »), installée à 4 h 00 (données gardées), l'application n'a jamais été lancée
(`processus FLUX : []` avant et après). **Séjour laissé pour plus tard** : `FluxIPTVTV` était en
usage pendant toute la fenêtre de surveillance de 20 minutes (3 h 53 à 4 h 15, huit relevés) —
on ne coupe pas l'utilisation en cours ; il reste en 0.9.58 (100) et s'installera dès qu'il sera
libre, même marche, jamais lancée. Sorties d'état exactes au rapport
(`release-0.9.59/spark/RAPPORT.md`). Aucun identifiant d'appareil ni d'équipe affiché ni laissé
dans un journal.

## 7 décembre, 3 h 55 · 0.9.59 (101) — Les six portes vertes, publiée sur le site, six paquets déposés

**La 0.9.59 (101) est publiée.** Les cinq demandes de David du 6 décembre sont tenues (branche
`work/fluxiptv-web`, depuis `ec34e03`) :

- **Bandeau TV en Liquid Glass** (`6fef58d`) : le bandeau de la télévision prend le verre sur
  tvOS et Mac, sondes de capture à l'appui.
- **Aperçu TV avec repli VLCKit** (`fc8009e`) : quand AVPlayer échoue, l'aperçu bascule tout
  seul sur VLCKit.
- **Bandes-annonces incrustées partout** (`ca2abac`) : zéro ouverture externe, flux directs
  iTunes, la voix d'origine en dernier recours seulement.
- **Dock en quatre positions** (`5312f04`) : haut, bas, gauche, droite ; les formes compactes
  « corner » et « aboveColumn » sont retirées.
- **Éventail d'un dossier du dock vers les Favoris** (`f5f56a3`) : « Voir dans Favoris » remplace
  « Gérer le dossier » ; le dossier s'ouvre parmi les Favoris, sur le détail de tout ce qu'il
  garde à toute profondeur, jamais dans les Réglages.

Sont aussi tenus les correctifs trouvés en chemin : le premier Échap avalé pendant la lecture
(le Mac rend la télécommande aux commandes du lecteur à l'ouverture, `c3ffef5`), Échap dans la
recherche Mac qui laissait le clavier mort (la fenêtre garde les touches, `6df5cff`), le banc
guide TV (`f1ede3e`) et le test tvOS de l'éventail (`dc0b9a9` : Menu est le Retour que connaît
XCUIRemote, et le retour suit le motif du bureau en deux appuis).

**Les six portes sont vertes.** Cœur Swift : 415 tests, 1 ignoré, 0 échec. Web : 124/124,
géométrie des fiches 12/12, tv-compat à jour. JVM Android : 6/6. iOS, macOS et tvOS : BUILD
SUCCEEDED, 0 erreur. Bancs Mac fr, en et de : rc=0, 156 captures chacun. Banc tvOS (simulateur
`BF7E76D1`) : 11/11 parcours passés, les 5 catalogues hérités passés (sleeves aux relances —
flake d'état à froid du simulateur), l'éventail passé, le guide 24 665 chaînes dans le seuil de
12 s, et les 7 mesures sans recul d'instructions > 5 % — six mieux, la longue liste TV à
+1,2 %. Détails au rapport (`release-0.9.59/spark/RAPPORT.md`).

**Le site est publié depuis le commit `db45ca4`.** Les six paquets (Mac, Windows, Linux,
Android, LG, Apple TV) sont déposés dans `telechargements/0.9.59`, empreintes vérifiées sur le
serveur ; `verifier.sh` est clair : `version.json` à 0.9.59 (101), `/tv` renvoie vers l'APK
0.9.59, 6 paquets sur 6 conformes (taille et empreinte), SHA256SUMS identique, APK téléchargé
en entier identique, annonce Mac à 3 mentions, 71 fichiers du site identiques au dépôt sans
écart, certificat de l'APK `346b9f45…0d074` comme attendu. La branche `work/fluxiptv-web` est
poussée (`ec34e03..db45ca4`). L'installation sur les Apple TV (Chambre puis Séjour) suit,
consignée au rapport.

## 6 décembre, 16 h 20 · 0.9.58 (100) — Mesure physique « après » faite sur l'Apple TV Chambre, comparatif consigné

**La séance unique « après » de la 0.9.58 (100) a été faite sur l'appareil réel** (accord
explicite de David, 6/12 à 16 h 00, « go » ; Chambre seulement, jamais le Séjour).
16 h 08–16 h 12, code 0, 1 échantillon, même protocole que la référence 0.9.57 (5/12,
17 h 57). Écran `off` vérifié avant le lancement, `off` de nouveau après la séance ; bundle
de qualification `…PacingQualification` désinstallé (revérifié : `com.m4d135.FluxIPTV.tv`
seul sur l'appareil) ; l'application de David n'a jamais été lancée (`processus FLUX : []`).
Le comparatif est consigné dans `fluidite/mesures.md` (§1 « Après ») : repos et stabilisé
parfaits des deux côtés (0 raté, pire image 20,0 ms), pics de mémoire identiques ; les écarts
de la grille, de la fiche, de la lecture et du retour sont dans la bande de variabilité d'une
course physique unique — ni gain ni recul mesuré sur l'appareil, la porte structurelle reste
les instructions au simulateur. Identifiant d'appareil et équipe de signature trouvés en clair
dans deux journaux de séance ont été masqués sur place (rescann : 0 restant). Observation :
processus `FluxIPTVTV` sur le Séjour à 16 h 13 — lancement hors de notre séance (Chambre
seule), le Séjour n'a pas été touché, noté au rapport.

## 6 décembre, 15 h 40 · 0.9.58 (100) — Installée sur les deux Apple TV, sans jamais être lancée

**Les deux Apple TV de David sont en 0.9.58 (100).** Le Séjour a été installée à 15 h 14
(écran éteint vérifié avant, données gardées) ; la Chambre a attendu de 15 h 12 à 15 h 37 —
règle : écran allumé = quelqu'un regarde, on n'installe pas — puis a été installée à 15 h 38,
écran éteint revérifié juste avant. Les deux `appletv-etat.py` après installation : processus
FLUX vides, l'application n'a jamais été lancée, aucune 0.9.57 n'est restée sur un appareil.
Détails et sorties au rapport (`release-0.9.58/spark/RAPPORT.md`, entrées du Spark de
15 h 15 et 15 h 40).

**Synthèse des correctifs de la 0.9.58 (100) — photos de David du 5 décembre et fluidité :**

- **Liste oubliée sous Android (priorité absolue)** : coffre natif chiffré (`SourceVault`, clé scellée via Keystore Android quand l'appareil refuse l'AES-GCM direct), distinction « aucune liste » / « stockage illisible » avec bouton « Réessayer », reprise différée si une boîte de dialogue est ouverte, catalogue gardé isolé dans `flux.kept-list` (64 Mio max) avec `navigator.storage.persist()`, diagnostic sans identifiant dans Réglages (`81f6de9`, `b4e7756`, `9667c05`). Validé sur émulateur Android 15 (mise à jour depuis 0.9.57, arrêt forcé + relance, effacement de l'IndexedDB seule).
- **Images et aperçus sous Android TV** : relais natif d'images (`/__flux-image/…`, `GET`/`HEAD` seuls, `image/*` plafonné à 8 Mio, aucun cookie/identifiant, blocage des adresses privées sauf fournisseur LAN) pour les logos, affiches et vignettes en `http://` servis par une autre origine que l'API ; repli propre sans cadre vide quand une image échoue (`002ec2a`, validé sur émulateur Android 15 TV).
- **Filtre Pays et langues (web et Android)** : table statique `web/locale-names.mjs` indépendante des données `Intl` de la WebView (257 régions, parité 151/151 avec `LiveCountry.detectCode(in:)`), redemande des catégories si elles échouent et refus de garder en cache une liste dont tous les groupes sont vides (`9d52d94`).
- **Boutons coupés et fiche film web alignée sur le Mac** : rangée d'actions rétractable sans débordement (`3a14d3e`, test géométrique 12/12 en 960×540, 1280×720 et 1920×1080) ; fiche film reprise sur celle du Mac (`8d47346` : titre sur une ligne réduit jusqu'à 60 % puis « … », ordre fixe Lire · Favoris · Description complète · Bande-annonce dès l'ouverture sans bouton ✕ ni pastille sur l'affiche, synopsis tronqué avec « … »).
- **Fautes de saisie « http// » et limite LG** : normalisation identique web et Mac des fautes de protocole (`http//`, `http:/`, `http;//`, espaces) et explication claire sur le site et dans `applications.html` pour les téléviseurs LG webOS (`3cfbd64`).
- **Fluidité et 5 tests tvOS hérités** : correction des 5 tests tvOS hérités de la 0.9.56/0.9.57 (`e2d47ae`, `8ad903e`, `040ad4d`) et recolage différé sur repos stabilisé pour les chaînes (`34dc858` : −18,4 % à −33,7 % d'instructions sur les catalogues films, +2,9 % sur la longue liste TV, 13/13 passés).

## 6 décembre, 15 h 10 · 0.9.58 (100) — Publiée sur le site, six paquets déposés, vérification claire

**La 0.9.58 (100) est publiée.** Les six paquets (Mac, Windows, Linux, Android, LG, Apple TV)
sont déposés dans `telechargements/0.9.58` sur le serveur, empreintes vérisées sur place ; le
site est publié depuis le commit `0c886b3`. `verifier.sh` est clair : `version.json` à
0.9.58 (100), `/tv` renvoie vers l’APK 0.9.58, 6 paquets sur 6 conformes (taille et
empreinte), SHA256SUMS identique, APK téléchargé en entier identique, annonce Mac à 3
mentions, 71 fichiers du site identiques au dépôt sans écart, serveur sur
`releases/0c886b37`. La branche `work/fluxiptv-web` est poussée (`339db0e..0c886b3`).
L’installation sur les Apple TV (Chambre puis Séjour) suit, consignée au rapport.

## 6 décembre, 14 h 55 · 0.9.58 (100) — Les six portes passent : TV 11/11 sur l’appareil sain, prêt à publier

**Toutes les portes de la 0.9.58 sont vertes.** Cœur Swift : 409 tests, 1 ignoré, 0 échec.
Web : 120/120. JVM Android : 6/6. iOS : BUILD SUCCEEDED, 0 erreur. Bancs Mac fr, en et de :
`fini 0`, 156 PNG chacun, textes d’interface identiques (TELEVISION / FERNSEHEN,
Q Filter categories / Q Kategorien filtern). Télévision : les 11 parcours, 11/11 PASS.

**Le thème flottant est capté fidèlement, et sa cause est trouvée.** Le verre teinté de la
tuile sélectionnée (`glassEffect(.regular.tint(...).interactive())`) vide toute la passe
`cacheDisplay` : la capture de vue revient 99,8 % transparente, alors que le rendu dessine
bien le verre (sonde, 6841 couleurs). Le banc se replie donc sur la propre fenêtre du
processus (`CGWindowListCreateImage`, sans permission) : la capture flottante est fidèle à
la référence 0.9.57 — 6841 couleurs contre 6842, mêmes trois premières, même OCR. Le repli
`ImageRenderer` est révoqué : son résultat est menteur (59 % de `#ffcc00`, absent de
l’écran). Commit `a73a97e` ; avant lui dans la matinée, la capture autonome (`08d6ec4`) et
la garde de zone (`a1bfb4c`).

**Le simulateur du banc TV était malade.** « Dock mini » (`D0DBA152`, créé le 5 décembre à
14 h 47) échoue en déterministe sur `testMenuRetracesTheScreensLikeTheBackOfABrowser` :
`live-channel-fixture-live-16` ne revient jamais après l’aller-retour film. Bissection
arbre par arbre (`git archive`) : tous les arbres échouent, y compris `339db0e`, le code
publié en 0.9.57 et vert le 5 décembre à 12 h 47. Conteneur d’appli frais : sans effet. La
course verte du 5 décembre tournait sur `480EA87A`, depuis supprimé. Sur « Apple TV 4K
(4th generation) » (`BF7E76D1`), tous les mêmes arbres passent, compris la tête : le
`sim.txt` du banc pointe désormais sur `BF7E76D1`, « Dock mini » est documenté et éteint.
Différence de géométrie : `live-0` à y=169,0 sur « Dock mini », 167,5 sur les deux autres.

**Un flakes, consigné.** La première course de la tête sur `BF7E76D1` a échoué une fois sur
le handoff `desk-back` (ligne 639) ; elle a passé à la relance, puis 11/11 sur la série
complète (`parcours-143715`).

**Version passée à 0.9.58 (100).** `web/version.json`, les deux projets Xcode régénérés,
`AndroidManifest.xml`, les packages desktop, l’`appinfo.json` webOS, `web/applications.html`,
le Caddyfile (`/tv`), `docs/CI.md`. Les paquets et la publication suivent dans la séance.

## 6 décembre, 10 h 50 · 0.9.58 (100) — Porte de performance tvOS : le recolage des chaînes attend le repos stabilisé

**Ce qui est fait.** Le recul bloquant de la longue liste TV (instructions +7,7 % avec
`040ad4d`, au-dessus de la porte de 5 %) est levé : sur la liste des chaînes, un repos coupé
n'est recollé qu'après un battement de quiet de 400 ms sans aucun move plus récent ; sur les
pages de films et de séries, le recolage immédiat est conservé (c'est son gain, −18 à −34 %).
Mesures simulateur tvOS 27.2, même protocole (banc standard, dock visible, trois passes,
`TEST_RUNNER_FLUX_UI_MEASURE=1`), dossiers parcours-103146 et 103709, tableau complet dans
`release-0.9.58/fluidite/mesures.md` (§ « Après 2 ») :

- longue liste TV : instructions **19 125 Mio (+2,9 % contre l'avant, sous la porte ; −6,7 %
  contre `040ad4d`)**, moteur silencieux rendu à sa course (screen 140→0, démontages 47→0) ;
- gros catalogue films : **6 242 Mio (−18,4 %)**, manches 288 — le gain `040ad4d`, intact ;
- sélection sur films : **3 472 Mio (−33,7 %)** ;
- les cinq hérités et les huit parcours mesurés : **13/13 PASSÉS**, le correctif de `040ad4d`
  tient (le repos coupé entre deux manches reste recollé — le banc des manches attend 0,9 s, le
  battement n'en dure que 0,4).

**Connu, pas corrigé.**

- La marche de la longue liste TV dépasse encore l'avant de 0.9.57 de +2,9 % en instructions
  (en contrepartie, le recolage en pleine marche qui coûtait +7,7 % a disparu) : le reste est
  l'assujettissement du contrôle de repos à chaque move directionnel. Sous la porte de 5 %,
  accepté en l'état.
- Les relevés de CPU du 6/12 ne se comparent pas à ceux du 5/12 : les tests au repos lisent
  +4 à +33 % au-dessus des deux courses du 5/12 sans toucher au code mesuré (état de la
  machine). En appliquant ce facteur, la longue liste (2,66-2,95 s sur trois courses) entre dans
  la bande attendue (2,76-3,12 s). Une course `040ad4d` le même jour trancherait ; elle n'a pas
  été faite. Les images ratées et la pire image (banc physique) ne sont pas mesurables : l'accord
  du 5/12 est échu, plus aucune séance.
- Un battement uniforme (toutes listes) avait été essuyé et écarté : il levait le recul des
  chaînes mais rendait la marche films à sa course d'avant (instructions +6 à +15 %) — parcours
  100418, 101310, 101735.

## 6 décembre, 9 h 46 · 0.9.58 (100) — Android TV : décodage hors fil principal et verre aplat automatiquement

**Ce qui est fait.** Mesures dans la WebView de l'émulateur Android 15 (débogage distant, même protocole avant/après : défilement de 23 400 px dans les 24 665 chaînes, cinq transitions d'écran, dock après rechargement) :

- défilement : 15,4 puis 14,7 images/s (image moyenne 65-68 ms, ~115 frames au-dessus de 50 ms) → **24,2 et 25,4 images/s** (39-41 ms, 21-28 frames longues) ;
- zoom du dock : 44,6 images/s, pire image 83 ms → **60,5 images/s, pire image 17 ms** ;
- transitions d'écran à chaud et prêt du dock inchangés (0-6 ms ; 1 304 → 1 279 ms).

**Les deux allègements.**

- Toutes les images web sont décodées hors du fil principal (`decoding="async"` dans le helper d'image, toutes plateformes) : un profil pendant le défilement montre ~700 images par passe, décodées sur le fil principal — c'est ce qui porte le défilement. Attribution honnête : le test d'injection (flou coupé seul) ne changeait rien au défilement de l'émulateur.
- Sous Android TV seulement, le verre des docks, pastilles et fiches est aplat automatiquement (les 23 `backdrop-filter` coupés) : l'aspect ne peut pas rester identique là-bas, c'est dit ici. Sur l'émulateur le flou ne coûtait rien au défilement mais au zoom du dock ; les boîtiers réels à GPU faible sont visés, leur gain n'est pas mesurable ici.

**Ce qui a été écarté en mesurant.** Containment des tuiles et coupure de leurs transitions d'opacité (aucun gain : 13,8-14,2 images/s) ; la grille est déjà virtualisée (24 tuiles montées pour 24 665 chaînes), les tuiles n'ont ni ombre ni flou, le relais d'images sert du 128×128. Le plafond de l'émulateur est la rastérisation logicielle, pas l'application.

## 5 décembre, 14 h 50 · 0.9.57 (99) — Installée aussi sur l'Apple TV Séjour

La 0.9.57 (99) a été installée sans lancement sur l'Apple TV Séjour (même binaire Release que la Chambre), vérifiée par `appletv-etat.py` (`processus FLUX : []`), avant le démarrage des travaux de la 0.9.58.

## 5 décembre, 13 h · 0.9.57 (99) — le guide TV depuis TV, recherche et retour, Apparence unifiée, 33 langues

**Ses mots** : « alors le guide, déjà il ne marche pas, momentanément indispo », puis « le guide
aussi faut le faire remarcher » ; « refaire l'interface globale proprement… l'ouvrir depuis tv et pas
l'accueil » ; à propos de la recherche et de « Précédent » ; « partie langue aussi c mal foutu sur
appletv » ; « fais un menu uni et pratique » ; « ajoute des langues pour ne pas discriminer…
traduction fidele en partant de la version anglaise ».

**Ce qui est fait.**

- **Le guide vit dans TV** : il s'ouvre depuis TV, pas depuis l'accueil, et l'interface globale est
  refaite proprement (`OnDemandChannelGuide`, `ProgrammeGuideView`) ; pour une source à la demande le
  guide de la chaîne est demandé à l'affichage, et « Programme non communiqué » ne dit qu'une chaîne
  que son fournisseur ne le communique pas.
- **Recherche et retour** : champs de recherche et « Précédent »/retour qui remonte écran par écran
  sans boucler dans les coins (`NavigationHistory`, web `navigation-history`).
- **Apparence unifiée** : un menu uni et pratique — plus de section Studio en double ; langue,
  sélection, thème, fonds, couleurs et fiches détaillées au même endroit.
- **33 langues** : les langues de l'App Store plus « Langue de l'appareil », traduction fidèle en
  partant de la version anglaise, relue par ChatGPT. **Les textes de l'interface suivent la langue** :
  44 édits câblent des littéraux français jusqu'alors codés en dur (guide, recherche, panneau de
  chargement, favoris, titres de zone, en-têtes de type) par `InterfaceLanguage.text` ; le banc de
  captures en anglais ne liste plus aucun oubli d'interface.
- **Web et Android** : recherche et retour.
- **Version 0.9.57 (99)**.

**Vérifié** : 406 tests du cœur (1 laissé de côté comme avant), 108 tests web, build web-tv, 192
fichiers Swift sans déclaration invalide. Banc visuel du catalogue Mac en français et en anglais :
« fini 0 », 156 captures chacun, sans échec ; contrôle anglais (`francais-restants`) : 15 textes
listés, tous données de démonstration, endonymes ou faux positifs « Films »/« FILMS » — aucun oubli
d'interface. Apple TV : construction, onze parcours à la télécommande sur le simulateur, aucun échec
(499,9 s) ; accueil et réglages Apparence capturés en en/de/he/hi — en et de lus OCR, he/hi au sens
de lecture droite à gauche vérifié dans le code (pas de reconnaissance hébreu/devanagari dans cette
session). iPhone compilé. Captures gardées pour David : trois en anglais, trois en allemand (accueil,
guide, réglages Apparence).

**Pas vérifié** : rien sur ses appareils ni avec son fournisseur ; le guide remarché n'a jamais été
essayé avec son fournisseur, à essayer sur l'Apple TV Chambre après installation ; traductions relues
par ChatGPT mais non relues par des natifs ; appuis très rapides vers le bas dans Apparence sur Apple
TV : une fois la sélection a fini dans la colonne, pas reproduit pas à pas ; les littéraux d'interface
hors captures (dialogues de préréglages, pages de réglages non capturées, AddSourceSheet, labels
d'accessibilité DeskCues, message construit IPTVLibrary 1291, `DeskZone.title` côté tvOS…) ne sont
pas câblés — listés pour la 0.9.58 dans le rapport de livraison.

Les cinq tests du catalogue hérités de la 0.9.56 restent rouges (section ci-dessous) : ils échouent
à l'identique sur HEAD `99f4331`, ce ne sont pas des régressions de la 0.9.57 ; leur correction est
en tête de la 0.9.58 (David, 5/12 8 h 05).

**Publication et installation, le 5 décembre à 13 h 30.** Les six paquets (Mac, Windows, Linux,
Android, Apple TV, LG) sont déposés sur le site dans `telechargements/0.9.57`, l'arbre web est
déployé, l'annonce Mac (appcast Sparkle) en place ; le contrôle en production répond juste : version
0.9.57/99, six paquets conformes en taille et en empreinte, SHA256SUMS identique, soixante-dix
fichiers du site identiques au dépôt. La version est installée par-dessus la 0.9.56 sur l'Apple TV
Chambre (données gardées), l'application n'a pas été lancée ; l'Apple TV Séjour n'a pas été touchée.
Les commits, ce suivi compris, sont poussés sur `work/fluxiptv-web`.

## 5 décembre, 9 h · 0.9.57 (99) en cours — « Connu, pas corrigé » : cinq tests du catalogue Apple TV, hérités de la 0.9.56

Pendant les portes de la 0.9.57, la suite remote (`TVRemoteNavigationTests`, jouée comme en CI par
`scripts/test-tvos-catalog-ui.sh`) a montré sept échecs. Rejoués sur une copie propre de HEAD
`99f4331` (le code publié de la 0.9.56, `git archive`, même banc, même simulateur) : **cinq échouent
à l'identique, deux passent**. Ces cinq ne sont donc pas des régressions de la 0.9.57 ; ils ont été
écrits le 2/12 (21ce2f6) et le 4/12 (b283721), après le dernier succès de CI, et n'ont jamais été
verts nulle part. Ils restent à corriger, **en tête de la 0.9.58** ; la publication de la 0.9.57 n'est
pas bloquée par eux (décision de David, 5/12 8 h 05). Détail complet et causes dans le rapport de
la livraison (`work/claude-qa/release-0.9.57/spark/RAPPORT.md`, sections « Expérience HEAD et
décision » et « Connu, pas corrigé »).

1. **Le film garde le catalogue sous sa fiche** (`testFilmPreservesTheCatalogueUnderItsFicheAndAfterPlayback`) :
   à la fermeture de la fiche, le défilement revient 25 pt court (616 au lieu de 641). Cause établie :
   `reveal()` plafonne au cadre élargi par le bleed (683) au lieu de la place de repos (658) ; le
   correctif changerait le défilement déjà publié, il se fait en 0.9.58, avec son propre bail.
2. **Chaque rangée de jaquettes tient entière où que la télécommande s'arrête**
   (`testEveryRowOfSleevesStandsWholeWhereverTheRemoteStops`) : après deux « bas », une rangée reste
   coupée dans le cadre. Cause pas établie.
3. **Un Haut tenu montre le dock caché sans perdre la recherche**
   (`testHeldDirectionRevealsHiddenDockWithoutLosingSearch`) : après le relâchement, le focus ne
   revient pas à la jaquette. Cause pas établie.
4. **Les catalogues horizontaux traversent les anciennes pages dans les deux sens**
   (`testHorizontalCataloguesCrossFormerPagesInBothDirections`) : en traversée, une carte n'est
   jamais matérialisée (la liste paresseuse n'atteint pas la bande visée). Cause pas établie.
5. **Le catalogue de films vertical traverse ses anciennes pages dans les deux sens**
   (`testVerticalFilmCatalogueCrossesFormerPagesInBothDirections`) : même blocage, plus profond selon
   l'environnement. Cause pas établie.

Les deux autres échecs de la suite (`testAChannelOfTheHomeScreenPlaysAndComesHome`,
`testMenuRetracesTheScreensLikeTheBackOfABrowser`) passent en banc sur HEAD comme sur 0.9.57 : ils
viennent de l'environnement du script de captures (42 scénarios joués avant la suite sur le même
simulateur), pas de l'application. Les onze parcours de la porte de la mission (banc télécommande)
sont verts sur le code 0.9.57.

## 4 décembre, 4 h 43 · 0.9.56 (98) — les étapes du chargement de la liste, le guide à cocher, l’accueil tenu

**Ses mots** : « case a cocher pendant load de liste, charger guide des programmes qui fait raccourci avec l'option dans reglages. si on coche on restart la synchro du coup pour cherger la liste avec ou sans guide et beneficier si c sans , du chargement rapide, si on desactive pensant chargement guide pas la peine du coup. je veux voir les etapes, logo tv film serie guide et status de chacun en live pendant loading liste. aussi si on charge liste on reste fond accueil et pas d'acces a la barre pensant refresh liste ».

**Ce qui est fait.**

- **Le panneau** (`ListLoadingView`, `web/list-loading.mjs`), au milieu du fond de l’accueil : « Chargement de la liste… », quatre étapes avec leur icône — TV, Films, Séries, Guide — et l’état de chacune en direct (« En attente », « Chargement… », le nombre et une coche, « Indisponible », « Sans guide »), une barre d’avancement aux couleurs du thème, la case « Charger le guide des programmes », la touche « Annuler ». Le même sur Mac, Apple TV, iPhone, iPad, Android et le web.
- **La case est le réglage** Sources → « Guide des programmes », même valeur dans les deux endroits. **La synchronisation ne repart pas de zéro** : le guide est la dernière étape, la case agit donc sur-le-champ sans rien redemander au fournisseur. Cochée, le guide suit les séries ; décochée avant, il n’est pas demandé ; décochée pendant, sa lecture s’arrête et la liste s’ouvre. C’est l’écart avec ses mots, qui lui est dit.
- **Le guide n’est demandé qu’une fois la liste là**, comme dernière étape de chaque synchronisation (première ouverture, liste due au lancement, changement de source, « Actualiser », formulaire d’ajout). Une liste gardée sur l’appareil s’ouvre sans panneau et sans attendre.
- **L’accueil est tenu** pendant une synchronisation : ni dock, ni étagère, ni colonne, ni pastille de guide, ni raccourcis ; aucune touche ne mène ailleurs. À la fin, on revient à l’endroit d’où l’on venait (« Actualiser » rend la main à sa touche). Un film ou une chaîne en cours n’est jamais recouvert.
- **« Annuler » (ou Retour)** rend la liste d’avant et sa date. Sur une toute première liste, sans rien derrière, Menu quitte l’application Apple TV comme avant.
- **Sur le web et Android**, l’étape Guide dit « À la demande » : le guide y est lu chaîne par chaîne quand on la regarde, jamais en entier. Le lire en entier serait un autre travail.
- **iPhone et iPad** : aucun écran n’y montre de programme ; le guide y est donc éteint par défaut (`guideEnabledDefault`), la case l’allume.
- **Liste gardée** : le fichier porte le numéro de construction (`<id>.<build>.flux`) ; la première ouverture après une mise à jour redemande la liste au fournisseur, comme avant.
- À côté : dans les Réglages de l’Apple TV, Haut atteint « Actualiser » ; après un message, la sélection revient où elle était.
- **Android, un défaut ancien trouvé en l’essayant** : l’application n’ouvrait que 32 connexions à la fois vers un fournisseur, jaquettes comprises. « Actualiser », pressé pendant qu’un écran de jaquettes lentes se chargeait, était refusé par l’application elle-même (HTTP 503 interne) et annoncé « Impossible de mettre à jour le catalogue », sans que le fournisseur ait été demandé ; le guide d’une chaîne pouvait l’être aussi. Les images ont maintenant leurs 32 connexions, le reste les siennes (`HttpSource`, `HttpSourceTest` ; le nouveau test tombe sur l’ancien code).

**Vérifié** : 390 tests du cœur (1 laissé de côté comme avant), 102 tests web, les trois tests JVM d’Android. Dix-sept parcours à la télécommande sur le simulateur Apple TV, dont trois nouveaux (le panneau garde la télécommande, « Actualiser » rend la main à sa touche, le formulaire d’une source), aucun échec. Banc visuel du catalogue Mac, les vingt thèmes du panneau compris, sans échec. Reprise de lecture (hors plein écran), aperçu TV, aperçu de bande-annonce, pont YouTube. iPhone compilé. Dans un vrai navigateur, quatre variantes (web, Android TV, LG, LG ancienne). Émulateur Android 15 en mode téléviseur avec un faux fournisseur de 24 665 chaînes, 58 093 films et 9 000 séries : étapes en direct, aucun dock, aucune touche ne sort du panneau, case décochée puis recochée, « Annuler », Retour, fin. Vingt remarques de relecture croisée : dix-huit corrigées, deux écartées.

**Publication, le 4 décembre à 4 h 43.** Mac et Apple TV construits depuis `41b5425`, les autres paquets et le site depuis `4c6dd1b`. Contrôle de production : version 0.9.56 (98), paquets conformes 6 sur 6, APK relu en entier identique, 38 fichiers du site identiques au dépôt, `/tv` vers l’APK 0.9.56. **Apple TV Chambre** mise à jour à 4 h 44 (écran éteint vérifié avant, rien lancé, version relue : 0.9.56, 98). **Séjour** mise à jour à 7 h 44 sur son « go » (écran éteint vérifié avant, rien lancé, version relue : 0.9.56, 98).

**Pas vérifié** : rien sur ses appareils ni avec son fournisseur ; un vrai guide de fournisseur (souvent des dizaines de mégaoctets) ne l’a été qu’avec des fichiers d’essai ; l’application mise en arrière-plan pendant un chargement ; une synchronisation lancée sous le lecteur en plein écran ; l’iPhone, regardé en portrait seulement.

## 4 décembre, 0 h 56 · 0.9.55 (97) — « Dock IPTV », nouvel accueil, sélection rouge, chaînes lentes, vraies bandes-annonces, fluidité Apple TV

**Ses mots** (3 décembre au soir, cinq photos de son Apple TV) : « et maj les appletv » ; « cadre rouge pour la chaine selectionnée, on voit mal » ; « certaines chaines tv sont très longues a arriver , ecran noir pendant 1 min puis image. oubalors ecran noir infini.... fr|max ppv, fr|ligue1+ pour exemple, pas normal ! » ; « les filtres favoris etc jusqu'à categories, differente couleur pour pas confindre titre de section, fonctions filtres et les categories de chaines » ; « favoris pas en jaune on confond avec ce qui est selectionné, que l'etoile […] les elements selectionné on va faire le faire en rouge en fait, ou choix de la couleur du cadre des elements selectionné dans le menu options » ; « extrait du film tu demarres le ffilm c nase, on avait dit band annonce youtube fallback autre site de bande annonce, et bande annonce dans la langue du logiciel si possible ou l'originale sinon » ; « et travaille a fond sur la fluidité de la version tvos » ; « pourquoi cettenmarge en bas de tableau des jaquette là ? ». Puis : « renomme notre appication "DockIPTV" / "ou Dock IPTV" mieux avec espace » et « page d'accueil fais mieux que ça ».

**Le nom** : « Dock IPTV » partout où il se lit (icône, barre, titres, mises à jour, paquets, pages du site, bandeaux Apple TV et Android TV). Ne changent pas, pour que chaque appareil se mette à jour par-dessus l’ancienne sans rien perdre : identifiants d’application, paquet Android `fr.estrasse.flux`, clés de signature, trousseau, réglages, adresse `flux.estrasse.fr`, dépôt GitHub, noms des fichiers `FLUX-*`, `FluxIPTV.app` sur le disque du Mac (Finder et Dock affichent « Dock IPTV », `InfoPlist.xcstrings`).

**La sélection** : cadre rouge par défaut sur tous les éléments sélectionnés ; Réglages → Apparence → couleur de la sélection, huit teintes (`SelectionColor`, `SelectionInk`, `--selection` sur le web). Les favoris n’ont plus de bouton jaune : l’étoile seule l’est. La colonne de gauche a trois couleurs : titre de section (ambre, avec un filet), filtres et fonctions (turquoise, sur fond), catégories (blanc).

**Les chaînes lentes ou noires** (`LiveOpening`, `web/live-opening.mjs`) : le temps donné à un lien muet est court quand un autre reste ; la forme qui a donné une image est retenue par chaîne, par catégorie et par source, et essayée d’abord la fois suivante ; l’attente est dite à l’écran au bout de 6 s ; une chaîne qui n’envoie que du son, rien, ou qui refuse le dit. Banc Mac, avant → après : lien qui attend 47,4 → 13,8 s ; refus HTTP 403 63,1 → 9,8 s ; HEVC sans image « noir sans fin » → 5,9 s, puis 1,0 s la fois suivante ; chaîne muette : plus de 75 s sans un mot → message à 6 s, fin à 39 s. Sur Android (émulateur, faux fournisseur) : lien muet puis bon lien 9,8 s, 1,6 s à la chaîne suivante de la catégorie ; chaîne muette sur tous ses liens, plus d’une minute → 31 s (un lien qui n’a pas envoyé un octet n’est plus redemandé par les autres lecteurs). Contrepartie : un serveur qui met 14 s à répondre à chaque connexion passe de 15 à 34 s la première fois.

**Les bandes-annonces** : la fiche ne démarre plus le film. Ordre : lien direct du fournisseur, bande-annonce YouTube du fournisseur, Wikidata (P1651) et Internet Archive par titre et année, dans la langue du logiciel puis l’originale (`TrailerLookup`, `FilmIdentity`, `TrailerSpeech`, `web/trailers.mjs`). YouTube par son lecteur officiel, dans l’application, sans renvoi ; il n’existe pas sur Apple TV (pas de navigateur) : là, seuls le lien direct et Internet Archive jouent. Essai réel : 16 films sur 20 trouvés en 1 à 4 s, presque tous en anglais. Écartés : Dailymotion (refuse sans Player ID partenaire), aperçus d’Apple (conditions). La seule vraie source de bandes-annonces françaises serait TMDB, avec une clé gratuite au nom de David.

**L’accueil** : entre le titre et le dock, une étagère de ce que l’icône ouvre (chaînes récentes ou favorites, programmes en cours, films et séries à reprendre, derniers ajouts, favoris, réglages). Haut entre dans l’étagère, la fiche de la tuile prend la place du titre ; Retour revient à la tuile quittée ; un film entamé demande où commencer. L’image « Palmarès » reste celle par défaut.

**La fluidité Apple TV** : un déplacement dans un catalogue de 58 093 films coûtait 35,8 milliards d’instructions pour vingt pas, 9,9 maintenant (6,4 → 4,4 s) ; longue liste 18,9 → 17,8. Mesuré sur simulateur en Release, pas sur ses Apple TV.

**La marge en bas du tableau** : les rangées ne tombaient pas juste dans la hauteur, le reste s’accumulait en bas. Les rangées sont entières, avec le même espace en haut et en bas, sur toutes les versions (`CatalogRowRest`, `web/continuous-grid.mjs`).

**Android** : la bibliothèque VLC est prête avant ses polices (un fil à part), le garde-fou se lève après quinze secondes d’image.

**Correction d’une affirmation** : j’avais écrit à David « Aucun module GPL » pour les décodeurs Apple. C’est faux : les binaires officiels de VLCKit (Mac 3.7.3, mobile) et la reconstruction interne tvOS portent une dizaine de modules GPL (`dolby_surround_decoder`, `mono`, `rotate`, `sap`, `stream_out_cycle`, `stream_out_rtp`, `syslog`, `file_logger`, `dummy` de contrôle, `vod_rtsp` sur Mac, et `deinterlace` par yadif). Rien n’est changé côté Apple : à David de décider.

**Vérifié** : 380 tests du cœur, 95 tests web. Banc visuel du catalogue Mac complet sans échec (205 captures) ; quatorze parcours à la télécommande sur le simulateur Apple TV (treize d’un trait, `testAMoveOfTheRemoteRebuildsOnlyWhatItConcerns` à 18 pour 17 admis pendant que le banc Mac occupait la machine, 15 une fois seule) ; reprise de lecture (AVPlayer et VLC), aperçu TV, aperçu de bande-annonce, pont YouTube. L’étape « plein écran » de la reprise n’a pas été jouée : le Mac était verrouillé, aucune fenêtre n’y reçoit le clavier (`FLUX_RESUME_SKIP_FULL_SCREEN`). Émulateur Android 15 en mode téléviseur, faux fournisseur local : mise à jour signée 0.9.54 → 0.9.55 par-dessus, nom « Dock IPTV », accueil, étagère, grilles TV et films (58 093 titres), cadre rouge, chaîne normale, muette, retenue, absente, bande-annonce réelle dans la fiche. iOS compile.

**Publication, le 4 décembre à 0 h 56.** Les six paquets (recettes dans `work/claude-qa/release-0.9.55/`, hors dépôt) et le site depuis `50d2dde` ; contrôle de production : version 0.9.55 (97), paquets conformes 6 sur 6, APK relu en entier identique, 37 fichiers du site identiques au dépôt. **Apple TV Chambre (0.9.51) et Séjour (0.9.39) mises à jour vers 1 h** : écrans éteints vérifiés avant, rien lancé, version relue sur chacune (« Dock IPTV », 0.9.55, 97). « et maj les appletv », au pluriel, a été lu comme l’accord pour Séjour aussi. Profil de signature gratuit renouvelé : **prochaine échéance le 11 décembre 2026 à 0 h 59** (heure de Paris) ; passé ce moment l’application ne s’ouvre plus sur les Apple TV avant une nouvelle installation.

**Pas vérifié** : rien d’essayé sur ses Apple TV (installée, pas lancée), son Mac, son iPhone ni son boîtier ; aucune de ses chaînes (« MAX PPV », « Ligue 1+ ») — son fournisseur n’est jamais interrogé d’ici ; la bibliothèque VLC 32 bits ; la fiche sur un iPhone (compilée, pas regardée).

## 3 décembre, 19 h 30 · 0.9.54 (96) — VLC sur Android, comme sur l’Apple TV, reconstruit sans code GPL

**Ses mots** : « y'a des souci de licence pour vlc ? », puis, après ma réponse : « Je veux comme tvos , il marche bien go ».

**La licence, et une erreur de ma part.** libVLC est sous LGPL : on peut l’embarquer dans une application qui n’est pas libre. Mais plusieurs modules de VLC sont sous GPL, et VideoLAN écrit qu’une application qui les lie doit être distribuée sous GPL. La bibliothèque que VideoLAN publie pour Android est construite dans ce mode (navigation des disques, Lua). J’avais d’abord répondu que les décodeurs Apple de FLUX ne contenaient « aucun module GPL » : je n’avais cherché que les modules connus (DVD, a52, x264). En relisant la licence que chaque module déclare, j’en trouve une dizaine dans les binaires officiels de VLCKit (Mac 3.7.3, paquet mobile) comme dans la reconstruction tvOS : `dolby_surround_decoder`, `mono`, `rotate`, `sap`, `stream_out_cycle`, `stream_out_rtp`, `syslog`, `file_logger`, l’interface `dummy`, `vod_rtsp` sur Mac, et `deinterlace` par son algorithme yadif. Ce sont les paquets que VideoLAN distribue lui-même sous LGPL ; **rien n’est changé côté Apple dans cette version**, c’est une décision à prendre.

**Ce qui est fait pour Android** (`d3ae7a8`) :

- **le moteur** : `VlcPlayer`, sous la page, à côté du lecteur d’Android. Réglages → Vidéo → **Moteur de lecture** : « Automatique » (VLC, puis le lecteur de l’appareil, puis celui de FLUX), « VLC », « Lecteur de l’appareil », « Lecteur de FLUX ». VLC donne les langues et les sous-titres du flux. Il dit s’il a montré une image : un flux dont le son court sans image — sa panne d’origine — passe au lecteur suivant. Un flux ne s’ouvre qu’une fois le précédent rendu à son fournisseur. Quitter l’application rend le flux ; un film reprend où il en était ;
- **la bibliothèque, sans code GPL** : `scripts/build-android-decoder.sh` dans l’image de construction de VideoLAN, sur les runners hébergés (`.github/workflows/android-decoder.yml`, 17 minutes par processeur) : libvlcjni `0c32e70` et VLC 3.0 `84177b22` avec les correctifs Android de VideoLAN, sa configuration LGPL (`--license l`, celle de la recette Apple), sans Lua, sans les 56 modules de VLC sous GPL (`scripts/android-decoder-licences.py`). Le contrôle final relit par les fichiers de dépendances de make chaque source et chaque en-tête compilés : 252 modules et 1 771 fichiers pour arm64, 255 et 1 794 pour armeabi-v7a, aucun sous GPL ; FFmpeg « LGPL version 2.1 or later » ; 206 notices de composants dans le paquet ;
- la classe Java `RendererDiscoverer` de VideoLAN porte un en-tête GPL : elle quitte l’archive, `ports/android/libvlc/` fournit les deux méthodes que la bibliothèque demande ;
- `ports/android/decoder.lock` nomme les trois fichiers du décodeur et leurs empreintes ; ils sont déposés sur le site (`telechargements/decodeur-android-0c32e70-84177b2/`) et `scripts/prepare-android-decoder.sh` les installe, en refusant une bibliothèque que le contrôle n’a pas acceptée ;
- Réglages → Diagnostic dit la licence de libVLC et où est son code.
- **un garde-fou** (`4ae748e`), parce que la bibliothèque de son boîtier n’a pas pu être exécutée ici : si VLC fait tomber l’application deux fois de suite, au démarrage ou en lecture, l’application s’en passe d’elle-même et le lecteur de l’appareil lit à sa place ; Réglages → Diagnostic le dit, avec « Effacer le marqueur de récupération » pour le réessayer, comme sur le Mac.

**Ce que cette bibliothèque n’a pas** : les menus de DVD, Lua, le désentrelacement logiciel (yadif), les mixages mono, Dolby Surround et casque, la rotation libre, les sorties RTP.

**Le paquet Android passe de 32 à 75 Mo** (deux processeurs : armeabi-v7a, celui des boîtiers Android TV, et arm64-v8a).

**Vérifié** : 68 tests web (4 nouveaux : ordre des lecteurs, moteur choisi, son sans image, langues et sous-titres), les trois tests JVM. Sur l’émulateur arm64 (Android 15) avec le faux fournisseur de la boucle locale, d’abord avec la bibliothèque reconstruite puis avec **l’APK publié lui-même** : direct HLS et MPEG-TS (image en deux secondes, décodage matériel, « libvlc revision ec811b0 »), commandes de la page par-dessus l’image, pause, chaîne suivante, film depuis sa fiche (durée, déplacement, vitesse, fin, relance, reprise), ouverture sans lecture automatique, chaîne absente (dite en deux secondes, vingt avec le lecteur d’Android), fournisseur qui raccroche, image figée, sortie et retour. Le garde-fou : deux arrêts brutaux de l’application en pleine lecture, VLC écarté à la relance et flux lu par le lecteur de l’appareil, carte de Diagnostic, bouton, VLC de retour ; une lecture finie proprement ne laisse rien. Contrôle statique des bibliothèques 32 bits : format ARM, dépendances du système seulement, points d’entrée présents.

**Pas vérifié** : la bibliothèque 32 bits **ne s’exécute sur aucun émulateur de ce Mac** (les puces Apple n’ont pas d’ARM 32 bits) : celle de son boîtier n’est éprouvée que par sa construction et son contrôle ; s’il ne charge pas, « Automatique » passe au lecteur de l’appareil. Le son (les flux d’essai n’en ont pas), le choix d’une langue ou d’un sous-titre sur un vrai flux. Rien sur son boîtier ni sur une Apple TV.

## 3 décembre, 6 h 59 · 0.9.53 (95) — plus de flèches « film précédent / suivant » sur la fiche, sur aucune version

**Ses mots**, en réponse à mes trois questions de la 0.9.52 : « 1. j'ai pas maj, pas grav on verra. 2 vire . 3 c'etait la 39 avec lecteur integré qui plantait faudra voir... ».

- **1.** Son boîtier n’a pas été mis à jour : la lecture instable qu’il décrivait (saccades, écran blanc au logo de lecture, films qui ne démarrent pas) était celle de la **0.9.39**, le lecteur de la page. Aucune des versions à lecteur de l’appareil (0.9.49 et suivantes) n’a encore tourné chez lui. Rien à corriger sur ce retour-là ; son essai reste à venir.
- **2.** « vire » : les flèches de film voisin quittent la fiche partout.
- **3.** Le moteur VLC pour Android : pas d’accord de téléchargement (« faudra voir »). Rien n’est téléchargé.

**Ce qui est fait** (`3e1d488`). Il avait fait retirer ces flèches le 1ᵉʳ et le 2 décembre (« pas de film suivant precedent… ça fait des boutons supplementaire a gerer c pas pratique telecommande ») ; `21ce2f6` les avait ôtées du Mac et de l’Apple TV, mais elles restaient ailleurs :

- **web et Android** : plus de flèches aux bords de la fiche d’un film, ni dans son en-tête sur un petit écran (`filmSheet`, `web/app.mjs` ; styles `.film-neighbours`, `.prev-film`, `.next-film` retirés, avec la marge qui leur faisait place) ;
- **iPhone et iPad** : plus de touches « Film précédent » / « Film suivant » en bas de la fiche, ni de passage au film voisin par les flèches ou les touches précédent/suivant (`MediaDetailPresentation`) ; `ContentView` ne tourne plus les fiches (`adjacentHeldFilm`, `turnHeldFilm` retirés).

Toutes les versions sont maintenant celle du Mac, la référence, qui n’en a pas. Les touches « Précédente » / « Suivante » du lecteur (changer de chaîne) ne sont pas concernées.

**Vérifié** : 64 tests web, 332 tests du cœur ; types vérifiés pour tvOS, macOS et iOS (le code retiré n’existait que pour iOS : les applications Mac et Apple TV ne changent pas, leurs bancs, qui affirment déjà l’absence de ces flèches, n’ont pas été rejoués). Dans un navigateur, fiche d’un film du catalogue de démonstration : aucune flèche en taille téléviseur (960 × 540) ni en taille téléphone (390 × 844) ; « Retour au catalogue », « Voir le film », « Favoris », « Extrait du film » restent, la sélection s’ouvre sur « Voir le film ».

**Les six paquets et la publication, le 3 décembre à 6 h 59.** Mêmes recettes (`work/claude-qa/release-0.9.53/`, hors dépôt) : Mac et Apple TV depuis `cc9ed35`, Android, Windows, Linux et LG depuis `89344a8` ; version 0.9.53 (95) relue dans chacun, dossier web du paquet Android identique au dépôt et sans plus aucune mention des flèches, certificat de l’APK égal à `ports/android/release-cert.sha256`. Treize fichiers déposés et contrôlés sur le serveur, branche poussée (`4dee9c0`), site publié. En production : `version.json` dit 0.9.53 (95), `/tv` renvoie vers l’APK de la 0.9.53, les six paquets ont la taille et l’empreinte des fichiers construits, `SHA256SUMS` est identique, l’annonce Mac nomme la 0.9.53, 33 fichiers du site sont identiques au dépôt.

**Pas vérifié** : la fiche sur un iPhone ou un iPad (ni simulateur ni appareil : le retrait est compilé, pas regardé) ; rien sur son boîtier. L’Apple TV Chambre reste en 0.9.51 : rien de cette version ne la concerne.

## 3 décembre, 1 h 55 · 0.9.52 (94) — guide de la chaîne regardée et jaquettes sur Android et le web ; son retour sur la lecture Android TV

**Ses mots** (vers 1 h 40, depuis son téléphone) : « c pas stable lantv sur android , ça saccade et ecran blanc avec logo lecture des fois etc / ca rame en fait le flux ca fait tout saccader et coupe avec ecran boanc logo lecture / apres chargement playlist aussi le temps que ca affiche les jaquette c vide , film hs aussi logo blanc demarre mm pas / avant ca marchait putain c le coup su lecteur incorporé qu'on a fait receme t ? c pareil sur appletv ? / windows linux lg oublie pour le moment focus maxosx appletv androidtv / oui / oui / les precedent suivant quand on est sur une jaquette garde les sur tout versions, toujours toutes les versions les memes identique a la version reference macosx ». Les deux « oui » répondent à mes questions de la 0.9.51 : construire le guide pour Android et le web, installer la 0.9.51 sur l’Apple TV Chambre.

**La lecture Android TV : quelle version montre-t-il ?** L’« écran blanc avec le logo de lecture » est l’affiche qu’Android dessine sur la vidéo *de la page* quand elle n’a pas d’image (`getDefaultVideoPoster` : une icône noire sur fond gris). Depuis la 0.9.49 l’application rend une affiche transparente et lit par le lecteur de l’appareil : cet écran ne devrait plus pouvoir apparaître. S’il le voit encore, son boîtier est très probablement resté sur une version antérieure. Le site ne garde pas de journal d’accès : je n’ai aucun moyen de le vérifier d’ici, la question lui est posée (numéro en bas de la colonne des réglages).

**« C’est le coup du lecteur incorporé ? »** L’historique le confirme : jusqu’au 30 novembre la page confiait le flux à Android (`<video src>`) ; `c8dc313` (30/11, 21 h 53, « Rétablir la lecture Android TV ») a fait passer d’abord les flux par les lecteurs embarqués dans la page (hls.js, mpegts.js), pour joindre les fournisseurs en HTTP. C’est ce chemin qui saccade et retombe sur l’affiche blanche sur son boîtier ; la 0.9.49 rend le flux au lecteur d’Android. L’Apple TV et le Mac ne sont pas concernés (lecteurs natifs).

**Ce qui est fait dans cette version** (`5aa2852`, `653d4ec`) :

- **guide, Android et web** : sous le nom de la chaîne, le lecteur dit ce qu’elle montre (titre, heures) et ce qui suit. Demandé au fournisseur (`get_short_epg`, comptes Xtream et liens `get.php`) quand la chaîne est regardée, jamais avec la liste ; rien n’est demandé quand le guide est désactivé (Réglages → Sources → « Guide des programmes », même carte que sur Apple). Une liste M3U sans compte n’a pas de guide ;
- **jaquettes** : le nom d’un titre tient la place de sa jaquette tant qu’elle n’est pas arrivée, et reste si elle n’arrive pas (la tuile était vide) ; sur Android, une jaquette du fournisseur déjà vue reste dans la mémoire de la page — elle était redemandée à chaque retour à l’écran (`Cache-Control: no-store` sur toutes les réponses du passage ; les images sont maintenant gardées en mémoire, jamais sur disque) ;
- **mise à jour** : une version écartée est proposée de nouveau à chaque ouverture de l’application (un Retour égaré fermait la proposition pour douze heures) ;
- l’en-tête du lecteur garde la forme de ses touches quand le nom d’un programme est long ; aucun flou n’est calculé sur les commandes posées sur l’image du lecteur de l’appareil.

**Apple TV Chambre** : la 0.9.51 (93) y est installée par-dessus l’application en place (`chambre-perso.py app` puis `install`, sortie 0). Je ne l’ai pas lancée.

**Windows, Linux, LG** : laissés de côté à sa demande (ni essais ni réglages) ; leurs paquets restent fabriqués mécaniquement à chaque version, pour que le site et les mises à jour restent cohérents.

**Flèches « film précédent / suivant » de la fiche** : il les avait fait retirer le 1ᵉʳ et le 2 décembre (« pas de film suivant precedent… ça fait des boutons supplementaire a gerer c pas pratique telecommande ») ; `21ce2f6` les a retirées du Mac et de l’Apple TV, elles sont restées sur le web, Android et l’iPhone. Sa phrase de cette nuit se lit dans les deux sens : question posée, rien de changé.

**Vérifié** : 64 tests web (2 nouveaux, `Tests/Web/guide.test.mjs`), les trois tests Java du passage Android (le cas des images ajouté). Dans un navigateur, avec le faux fournisseur : le programme en cours et le suivant sous le nom de la chaîne ; guide désactivé → ligne absente et aucune demande. Sur l’émulateur, application d’essai en mode téléviseur : le guide dans le lecteur de l’appareil ; les noms des films à la place des jaquettes pendant leur chargement (1,5 s chacune), puis les images ; retour sur l’écran des films : images là en 0,6 s, aucune nouvelle demande au fournisseur. Processeur de la page ralenti huit fois, liste de sa taille : liste gardée ouverte en 3,4 s, écran des films en 0,75 s, des chaînes en 0,35 s — le vide venait des images, pas du traitement.

**Les six paquets et la publication, le 3 décembre à 1 h 55.** Mêmes recettes (`work/claude-qa/release-0.9.52/`, hors dépôt) : Mac et Apple TV depuis `f085f0b`, Android, Windows, Linux et LG depuis `bbf78b4` ; version 0.9.52 (94) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`. Treize fichiers déposés et contrôlés sur le serveur, branche poussée (`29ee779`), site publié. En production : `version.json` dit 0.9.52 (94), `/tv` renvoie vers l’APK de la 0.9.52, les six paquets ont la taille et l’empreinte des fichiers construits, `SHA256SUMS` est identique, l’annonce Mac nomme la 0.9.52, 33 fichiers du site sont identiques au dépôt. Le paquet Android publié, installé neuf sur l’émulateur : une chaîne s’y lit par le lecteur de l’appareil, avec son programme et le suivant sous son nom.

**Pas vérifié** : rien sur son boîtier ; la version qu’il y fait tourner n’est pas connue.

## 3 décembre, 1 h 30 · 0.9.51 (93) — la liste gardée et le guide activable dans les applications Apple

**Ses mots** (2/12) : « mise a jour playlist on doit pouvoir choisir frequence, 1j 3j manuel. guide des programme aussi on active ou pas car ça fait charger longtemps la playlist si on active donc si pas actif et maj sans lui, a l'activation maj playlist pour recup guide sinon sindesactive on charge pas le guidz ». La 0.9.50 a fait la fréquence pour le web et Android ; celle-ci la fait pour l’Apple TV, le Mac, l’iPhone et l’iPad, avec le guide.

**Ce qui est fait** (`62872f6`) :

- **la liste d’une source reste sur l’appareil** (`CatalogStore`, un fichier par source dans les caches de l’application, scellé en AES-GCM par une clé dérivée de ce qui ouvre la source : rien de ses adresses n’est lisible sans ses identifiants) ; `selectSource` l’ouvre sans rien demander au fournisseur, et ne le relit que si la liste a dépassé le délai choisi ; « Actualiser » le relit toujours (`selectSource(_:refresh:)`) ; un fournisseur qui ne répond pas laisse la liste gardée en place, et le dit avec sa date ; une liste dont une partie a manqué, ou gardée par un autre build, n’est pas reprise ; une source supprimée emporte sa liste ;
- **Réglages → Sources → « Mise à jour de la liste »** : « 1 jour » (par défaut), « 3 jours », « Manuelle », la date de la dernière lecture, et **« Guide des programmes » Oui/Non** — mêmes mots et mêmes valeurs que la version web (`fluxiptv.list.refresh`) ; une source « fichier », qui n’a pas de fournisseur à relire, ne montre que le guide ;
- **le guide désactivé n’est jamais demandé au fournisseur** (`IPTVLibrary.guideEnabled`, en tête de `loadGuide`) et ce qui en avait été lu est lâché ; réactivé, il est relu pour l’écran qui l’attendait ; le lecteur et l’écran du guide disent « Guide des programmes désactivé » au lieu de « non communiqué » ;
- trois textes ajoutés au catalogue, en huit langues ; `scripts/test-catalog-store.sh` (nouveau) et `scripts/test-programme-guide-store.sh` (réparé : il ne compilait plus depuis que `TitleFacts` appelle `MediaLanguage`).

**Vu en essayant la 0.9.49 à la télécommande, et corrigé ici** (`7ffa493`, version web : Android TV, LG) : l’en-tête du lecteur (Retour, titre, heure) restait affiché pendant toute la lecture, parce que la sélection s’y trouvait, et le plateau de commandes ne s’effaçait plus une fois qu’on y était passé. Sur un téléviseur, les commandes s’effacent maintenant entièrement après quelques secondes, où que soit la télécommande ; la première pression (OK ou une flèche) les ramène sans rien faire d’autre ; et le lecteur s’ouvre avec la télécommande sur « Pause », là où OK est attendu, plutôt que sur « Retour ». La touche Retour ferme toujours le lecteur. Relevé par l’inspecteur du WebView sur l’application d’essai en mode téléviseur : ouverture sur « Pause », commandes effacées à 7 s (en-tête et plateau), OK les ramène, OK met en pause, OK relance, Haut ramène puis monte sur « Retour », effacement de nouveau, Retour rend la sélection à la chaîne.

**Ce qu’il faut savoir du guide.** Dans les applications Apple, le guide (XMLTV) n’a jamais fait partie du chargement de la liste : il est lu à part, quand une chaîne est regardée ou quand l’écran du guide s’ouvre, et gardé six heures. L’interrupteur coupe cette lecture ; il est sur « Oui » par défaut, pour ne rien retirer à qui s’en sert. La version web et Android n’a pas de guide du tout : rien à y activer.

**Vérifié** : `scripts/test-catalog-store.sh` (aller-retour, fichier illisible sans la clé — ni hôte, ni identifiant, ni titre en clair —, autre source, autre build, fichier tronqué, suppression, et les trois fréquences aux heures limites) ; types vérifiés pour tvOS, macOS et iOS ; 332 tests du cœur. **Application Mac d’essai isolée** (identifiant de banc, bac à sable à part, source factice vers le faux fournisseur — jamais la source de David) : premier lancement, 7 demandes au fournisseur et fichier gardé ; second lancement, aucune demande ; avec une liste de sa taille (24 665 chaînes, 58 093 films, 9 000 séries : 26,7 Mo scellés), second lancement sans aucune demande, 1,5 s de processeur ; avec le code final (0.9.51) : la liste gardée par le build précédent est relue une fois (7 demandes), puis plus aucune demande, y compris en « Manuelle » avec le fournisseur en panne. Banc Apple TV complet : 80 parcours, 9 ignorés, 70 passés, 1 échec — `testAFilmRecognizesAndRemovesItsDockSectionFavorite`, le parcours instable déjà noté, repassé seul ensuite ; la carte capturée sur Apple TV par un nouveau scénario (`settings-list`, `settings-sources-list.png` : fréquence, guide, rien ne se chevauche ; la note du bas de page passe sous le bord de la fenêtre, la page défile) et la page d’une source fichier (`settings-sources.png`, le guide seul). Banc Mac complet : sortie 0.

**Les six paquets et la publication, le 3 décembre à 1 h 30.** Mêmes recettes (`work/claude-qa/release-0.9.51/`, hors dépôt) : Mac et Apple TV depuis `b22ba2f`, Android, Windows, Linux et LG depuis `9932296` ; version 0.9.51 (93) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`. Treize fichiers déposés et contrôlés sur le serveur, branche poussée (`f7b48be`), site publié. En production : `version.json` dit 0.9.51 (93), `/tv` renvoie vers l’APK de la 0.9.51, les six paquets ont la taille et l’empreinte des fichiers construits, `SHA256SUMS` est identique, l’annonce Mac nomme la 0.9.51, 33 fichiers du site sont identiques au dépôt. Le paquet Android publié, installé neuf sur l’émulateur : une chaîne s’y lit par le lecteur de l’appareil, et au second lancement la liste s’ouvre sans aucune demande au fournisseur.

**Pas vérifié** : sur une Apple TV (la durée de relecture d’une grande liste gardée sur l’Apple TV HD reste à mesurer) ; le cas « liste trop ancienne → relue » sur l’application d’essai (la date est dans le fichier scellé ; la règle est couverte par le test du magasin) ; l’interrupteur du guide en lecture réelle.

## 3 décembre, 0 h 19 · 0.9.50 (92) — la liste gardée sur l’appareil, relue tous les 1 ou 3 jours, ou à la demande (web, Android)

**Ses mots** (2/12, avec la demande de la 0.9.49) : « mise a jour playlist on doit pouvoir choisir frequence, 1j 3j manuel ».

**Ce qui se passait.** L’application relisait toute la liste chez le fournisseur à chacune de ses ouvertures : aucune fréquence à choisir tant que rien n’était gardé.

**Ce qui est fait** (`bc9aa4c`), pour la version web et l’application Android (Windows et Linux ont le même code) :

- la liste d’une source enregistrée reste sur l’appareil (`saveCatalogue`, `savedCatalogue`, `web/saved-source.mjs`), chiffrée comme la source, parce que ses adresses portent les identifiants du compte ; la source s’ouvre avec elle sans rien demander au fournisseur (`openPlaylist(…, kept)`, `loadXtream(…, kept)`) ;
- **Réglages → Sources → « Mise à jour de la liste »** : « 1 jour » (par défaut), « 3 jours », « Manuelle », avec la date de la dernière lecture chez le fournisseur ; à l’ouverture, la liste n’est relue que si elle a dépassé ce délai ; « Actualiser » la relit toujours ;
- un fournisseur qui ne répond pas laisse la liste gardée en place, et un avis le dit avec sa date ;
- un compte Xtream ouvert avec sa liste gardée demande encore la fiche d’un film et les épisodes d’une série quand on les ouvre ;
- ne sont pas gardées : une liste dont une partie a manqué (elle est redemandée la fois suivante), une liste lue par une autre version de l’application ; sur Android, une liste gardée ne sert qu’avec le passage par lequel ses adresses ont été données ;
- huit textes ajoutés au catalogue, en huit langues.

**Vérifié** : 62 tests web (5 nouveaux, `Tests/Web/kept-list.test.mjs` : la liste gardée ne laisse rien lire de ses adresses dans le stockage, un compte s’ouvre sans demande au fournisseur, « Actualiser » relit). Dans un navigateur, avec le faux fournisseur : rechargement sans aucune demande au fournisseur ; liste de 2 jours gardée avec « 3 jours », relue avec « 1 jour » ; liste de 5 jours gardée avec « Manuelle » ; fournisseur en panne → liste gardée et avis « La liste n’a pas pu être mise à jour : … FLUX montre celle du 28 nov. » ; « Actualiser » → date du jour ; fiche d’un film et épisodes demandés à l’ouverture seulement ; déconnexion → plus rien de gardé. Sur l’émulateur Android, application d’essai, liste de la taille de la sienne (24 665 chaînes, 58 093 films, 9 000 séries, 23,6 Mo une fois chiffrée) : relancée, l’application la rouvre en 2 s sans une seule demande au fournisseur ; une chaîne s’y lit, la fiche d’un film s’ouvre.

**Les six paquets et la publication, le 3 décembre à 0 h 19.** Mêmes recettes (`work/claude-qa/release-0.9.50/`, hors dépôt) : Mac et Apple TV depuis `2902a02`, Android, Windows, Linux et LG depuis `bb517a8` ; version 0.9.50 (92) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`. Treize fichiers déposés et contrôlés sur le serveur, branche poussée (`eebd3b5`), site publié. En production : `version.json` dit 0.9.50 (92), `/tv` renvoie vers l’APK de la 0.9.50, les six paquets ont la taille et l’empreinte des fichiers construits, `SHA256SUMS` est identique, l’annonce Mac nomme la 0.9.50, 33 fichiers du site sont identiques au dépôt.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.49 publiée, avec la grande liste d’essai, se met à jour en 0.9.50 (Réglages → Diagnostic → « Rechercher une mise à jour… », la proposition du lancement ayant été écartée par mon premier essai) ; au premier lancement de la 0.9.50 la liste est relue une fois chez le fournisseur (7 demandes), au second elle est ouverte en 4 s sans aucune demande ; Réglages → Sources montre « Mise à jour de la liste », la fréquence « 1 jour » et la date de lecture.

**Pas fait dans cette version** : le même réglage dans les applications Apple (leur liste est encore relue à chaque ouverture) ; le guide des programmes activable — il n’existe que dans les applications Apple, la version web et Android n’a pas de guide.

**Pas vérifié** : sur le boîtier de David, ni la durée d’ouverture d’une liste gardée sur un vrai boîtier.

## 3 décembre, 0 h 00 · 0.9.49 (91) — chaînes et films lus par le lecteur d’Android

**Ses mots**, avec une photo de son téléviseur (une grande icône de lecture, noire sur fond clair, à la place de l’image) : « son mais pas image, image pop et repart, bref canage sur android. aussi, mise a jour playlist on doit pouvoir choisir frequence, 1j 3j manuel. guide des programme aussi on active ou pas car ça fait charger longtemps la playlist si on active donc si pas actif et maj sans lui, a l'activation maj playlist pour recup guide sinon sindesactive on charge pas le guidz ».

Cette version répond à la première phrase, la lecture. La fréquence de mise à jour de la liste et le guide des programmes sont le travail qui suit (voir « Ce qui reste »).

**La cause, telle que je la comprends** (pas reproduite : l’émulateur montre l’image). Sur Android, la page lisait les flux elle-même, avec les décodeurs d’un navigateur (hls.js et mpegts.js dans le WebView). Les autres applications IPTV, qui marchent sur le même boîtier, confient le flux au lecteur de l’appareil. La grande icône de sa photo est l’affiche qu’Android dessine sur une vidéo qui n’a pas d’image ; elle revenait à chaque nouvel essai du lecteur de la page.

**Ce qui est fait** (`4d6ab61`) :

- chaînes, films et épisodes sont lus par **le lecteur d’Android** (`NativePlayer`, un `VideoView` placé sous le WebView au fond transparent) ; la page garde ses commandes par-dessus et reste transparente là où est l’image (`html.device-video`) ;
- l’élément vidéo de la page répond par ce lecteur (`deviceSession`, `web/player.mjs`) : pause, déplacements, curseur, « Reprendre à », vitesse, son, piste audio, fin du film et marque « vu » passent par les mêmes commandes qu’avant ;
- chaque adresse d’un titre est d’abord proposée au lecteur de l’appareil, puis aux lecteurs de la page : ce que l’un refuse, les autres l’essaient ;
- un fournisseur qui raccroche, ou une chaîne qui se fige, est redemandée (aussitôt, puis après une pause, trois fois de suite au plus) ; un film reprend où il s’est arrêté ;
- Android ne dessine plus sa grande icône de lecture sur une vidéo sans image ;
- **Réglages → Vidéo → Lecteur vidéo** rend le lecteur de la page (« Lecteur de FLUX ») à qui le veut, sans relancer l’application ; quatre textes ajoutés au catalogue, en huit langues ;
- une liste ne peut pas pointer le lecteur de l’appareil vers le réseau local, sauf chez le fournisseur tapé par l’utilisateur (la règle du lecteur de la page est gardée).

**Trouvé en l’essayant à la télécommande** : un `VideoView` demande la sélection dès sa création et la gardait, ajouté sous la page ; le WebView la perdait et les touches n’atteignaient plus les commandes du lecteur. Corrigé avant publication (`NativePlayer` la lui retire, son cadre la refuse à ce qu’il contient) ; relevé par l’inspecteur du WebView sur l’APK d’essai : sélection sur « Retour » à l’ouverture, bas → « Chaînes », droite → « Pause », OK met en pause puis relance, Retour rend la sélection à la chaîne d’où l’on venait.

**Vérifié** : 57 tests web (dont 7 nouveaux, `Tests/Web/device-player.test.mjs`, avec un faux lecteur) ; ressources pour anciens téléviseurs reconstruites. Sur l’émulateur Android (API 35), avec un faux fournisseur HTTP sur la boucle locale, application d’essai signée d’une clé jetable : direct HLS glissant et direct MPEG-TS continu à 2 Mbit/s (image sous les commandes, commandes qui se masquent, pause, reprise, chaîne suivante, Retour) ; fournisseur qui raccroche après douze secondes (« Chargement… », puis l’image revient) ; chaîne figée (redemandée après le délai d’ouverture) ; adresses absentes (« Lecture impossible. HLS — HTTP 404 · MPEG-TS — HTTP 404 ») ; film MP4 de dix minutes servi par plages (durée 10:00, + 15 s quatre fois → 1:04, curseur au milieu → 5:01, « Reprendre à 5:04 », vitesse × 2 : huit secondes de film en quatre, son coupé puis rendu) ; film de six secondes (fin, relecture) ; touche Accueil puis retour dans l’application (film en pause à sa place, il repart) ; écran tenu allumé pendant la lecture ; tout le parcours à la télécommande, application forcée en mode téléviseur.

**Limites connues du lecteur de l’appareil** : pas de retour en arrière dans le direct, pas de sous-titres ; Android réunit environ 200 ko d’un flux avant de le montrer (trois secondes sur l’émulateur pour une chaîne `.ts`) ; une chaîne `.ts` absente n’est dite illisible qu’au bout du délai d’ouverture (20 s par défaut), parce qu’Android redemande huit fois l’adresse avant de renoncer — le lecteur de la page le disait en une seconde ; le flux d’essai n’a pas de piste audio, le son n’a donc été vérifié que par l’état du lecteur (coupé, rendu).

**Les six paquets et la publication, le 3 décembre à 0 h 00.** Mêmes recettes (`work/claude-qa/release-0.9.49/`, hors dépôt, avec cette fois `mac.sh` et `verifier.sh`) : Mac et Apple TV depuis `1312d5d`, Android, Windows, Linux et LG depuis `c730e63` ; version 0.9.49 (91) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`. Treize fichiers déposés et contrôlés sur le serveur, branche poussée (`cf08b8a`), site publié. En production : `version.json` dit 0.9.49 (91), `/tv` renvoie vers l’APK de la 0.9.49, les six paquets ont la taille et l’empreinte des fichiers construits, l’APK téléchargé en entier a la même empreinte, `SHA256SUMS` est identique, l’annonce Mac nomme la 0.9.49, 33 fichiers du site sont identiques au dépôt.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.48 publiée, installée neuve avec la source d’essai, propose « FLUX 0.9.49 (91) » à son lancement ; Android demande une fois d’autoriser FLUX à installer des applications (première installation), la seconde pression installe ; la 0.9.49 rouvre la liste, et une chaîne s’y lit par le lecteur d’Android (un `VideoView` sous la page, requêtes du lecteur vues par le faux fournisseur), pause comprise.

**Pas vérifié** : rien sur le boîtier de David, ni avec un vrai fournisseur. C’est son essai qui dira si l’image arrive.

**Vu en passant, pas changé** : à la télécommande, l’en-tête du lecteur (Retour, titre, heure) reste affiché pendant la lecture parce que la sélection s’y trouve (`.hide-controls .player-head:focus-within`) ; c’était déjà le cas avec le lecteur de la page.

**Ce qui reste de sa demande** : la fréquence de mise à jour de la liste (1 jour, 3 jours, manuelle), qui demande de garder la liste sur l’appareil — commencé pour le web et Android, pas publié ; le guide des programmes activable — il n’existe que dans les applications Apple, la version web et Android n’en a pas encore.

## 2 décembre, 22 h 55 · 0.9.48 (90) — un bouton coupé sur la fiche d’un film

**Ses mots**, avec une photo de la fiche d’un film sur son boîtier : « bouyon couoé ». La rangée montre « Voir le film », « Favoris », « Bande-annonce », puis « Rester sur la f… », coupé au bord de la colonne, pendant le décompte de l’extrait (« 3 s » sous la jaquette).

**La cause.** La rangée des touches de la fiche (`#details .film-actions`) tenait sur une ligne sans retour et défilait de côté : la quatrième touche, écrite en toutes lettres, dépassait de la colonne du texte (42 % de la fiche). « Revoir la jaquette », pendant la bande-annonce, l’aurait été de même.

**Ce qui est fait** (`62c7bfa`) :

- « Rester sur la fiche » et « Revoir la jaquette » sont des touches à pictogramme seul (✕ et une image, pictogramme ajouté à `web/desktop.mjs`), comme dans les applications Apple (`trailer-cancel`, `trailer-back`) ; leur nom reste leur étiquette pour un lecteur d’écran et leur infobulle ;
- la rangée ne coupe plus rien : ce qui ne tient pas sur la ligne passe dessous (`flex-wrap`, plus de défilement de côté) ;
- le décompte de l’extrait automatique passe de trois à cinq secondes, comme sur l’Apple TV depuis sa demande du matin (« mets pas 3s extrait film serie, plutot 5s »), que la fiche web n’avait pas suivie.

**Vérifié** dans un navigateur à la taille d’un téléviseur (960 × 540, `?platform=androidtv#demo`, catalogue de démonstration) : pendant le décompte, « Voir le film », « Favoris », « Extrait du film » et ✕ tiennent sur la ligne ; pendant l’extrait, « Pause », le son et l’image de la jaquette aussi (dernière touche à 337 px d’une colonne qui finit à 405) ; à 1 440 × 900 hors mode télévision, la rangée tient de même. Suite web : 50 essais. Pas de nouvel essai : la fiche n’a pas de banc web.

**Les six paquets et la publication, le 2 décembre à 22 h 55.** Mêmes recettes (`work/claude-qa/release-0.9.48/`, hors dépôt) : Mac et Apple TV depuis `c3f40df`, Android, Windows, Linux et LG depuis `6199008` ; version 0.9.48 (90) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`, treize fichiers, `SHA256SUMS` vérifié. Branche poussée (`97b39b9..9a621b0`), paquets déposés et contrôlés sur le serveur, site publié depuis `9a621b0`. Relevé en production : `version.json` dit 0.9.48 (90) ; `/tv` renvoie vers `telechargements/0.9.48/FLUX-Android.apk` ; six paquets à la taille et à l’empreinte des fichiers locaux ; `SHA256SUMS` et flux du Mac identiques au dépôt ; seize fichiers du site identiques au dépôt. Les APK des 0.9.46, 0.9.47 et 0.9.48 ont la même taille au octet près et des empreintes différentes : la signature aligne le paquet, le contenu a été comparé fichier par fichier.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.46 publiée propose la 0.9.48 et s’y met à jour d’une seule pression, sans question d’Android (l’autorisation avait été donnée à la mise à jour précédente) ; dans la 0.9.48, la fiche d’un film du faux fournisseur montre « Voir le film », « Favoris », « Extrait du film » et ✕ pendant le décompte, l’extrait démarre seul au bout de cinq secondes, et la rangée montre alors « Pause », le son et l’image de la jaquette. Captures dans `work/claude-qa/android/essai-0948/` (hors dépôt).

**Pas vérifié** : la fiche sur le boîtier de David, ni le cas exact de sa photo, « Bande-annonce » (un film dont la bande-annonce est trouvée), que ni le catalogue de démonstration ni le faux fournisseur ne donnent.

## 2 décembre, 22 h 45 · 0.9.47 (89) — le filtre au-dessus des pays dans les applications Apple aussi

**Ses mots**, à la question laissée par la 0.9.46 (les applications Apple gardaient l’ordre pays, puis filtre) : « fais pareilnpartout », « toutes versions ».

**Ce qui est fait** (`03d164a`). Dans `FluxIPTVMac/ContentView.swift`, les deux colonnes qui empilaient le bouton des pays et le champ « Filtrer les catégories » le font dans l’ordre de la colonne web : l’en-tête, le filtre, les pays, puis la liste.

- `scopeSidebar`, la colonne du bureau : Apple TV et Mac ;
- `liveSidebar`, la colonne classique.

Les dispositions étroites (iPhone, bandeau horizontal des catégories) n’empilent pas les deux : le filtre y vit dans le panneau des catégories, rien n’y change. L’ordre logique de la télécommande (`deskSidebarIDs` : pays, toutes les chaînes, …) ne nommait pas le champ et ne change pas ; sur Apple TV le moteur de focus suit la géométrie : la liste et les pays se touchent, et depuis l’en-tête on passe par le filtre avant les pays — une pression de plus de ce côté, une de moins de l’autre. Le champ de l’Apple TV n’ouvre toujours son clavier que sur Sélection.

Deux parcours de télécommande disaient l’ancien ordre et suivent le nouveau : `testFailedSourceReconnectHighlightFollowsRemoteFocus` (de Retour, Bas mène au filtre puis aux pays) et `testContinuousChannelsKeepTheirColumnAfterSidebarChanges` (des pays, Haut mène au filtre puis à Accueil).

**Validation** (arbre `03d164a`, d’avant le relèvement de version) :

- types vérifiés sur Apple TV, Mac et iPhone ;
- cinq parcours de la colonne joués seuls au simulateur Apple TV, passés : les deux ci-dessus, `testCountryChangeReopenAndMenuPreservesSelection`, `testCountrySearchFiltersAndRestoresSelection`, `testRestoredChannelCanLoseAndRegainRemoteFocus` ;
- **banc Apple TV complet** : 80 parcours, 9 ignorés, 69 passés, 2 échecs, tous deux passés rejoués seuls — `testAFilmRecognizesAndRemovesItsDockSectionFavorite`, le point ouvert connu, et `testAxisToggleKeepsCompactPreviewAndSelectedTitle`, joué pendant que le banc du Mac chargeait la machine (les deux bancs avaient été lancés ensemble : ne pas le refaire) ;
- **banc Mac** (captures en arrière-plan) : sortie 0 ;
- captures relues : colonne de l’Apple TV (`restored-02-focus-away-on-pays`) et colonne du Mac (`catalog-tv.png`), filtre au-dessus des pays, rien ne se chevauche.

Le code web et le code Java n’ont pas changé depuis la 0.9.46.

**Les six paquets et la publication, le 2 décembre à 22 h 45.** Mêmes recettes (`work/claude-qa/release-0.9.47/`, hors dépôt) : Mac et Apple TV depuis `4325363`, Android, Windows, Linux et LG depuis `4c0e103` ; version 0.9.47 (89) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`, `codesign` du Mac vérifié, treize fichiers, `SHA256SUMS` vérifié. Branche poussée (`2239aff..8368cc4`), paquets déposés et contrôlés sur le serveur, site publié depuis `8368cc4`. Relevé en production : `version.json` dit 0.9.47 (89) ; `/tv` renvoie vers `telechargements/0.9.47/FLUX-Android.apk` ; six paquets à la taille et à l’empreinte des fichiers locaux ; `SHA256SUMS` et flux du Mac identiques au dépôt ; seize fichiers du site identiques au dépôt.

**Pas fait.** La mise à jour directe d’Android n’a pas été rejouée pour ce numéro (le paquet Android ne diffère de la 0.9.46 que par sa version). L’Apple TV de la chambre garde sa version précédente : FLUX y tournait au moment de la publication, l’application de la 0.9.47 est construite pour elle et attend l’accord de David pour la remplacer.

## 2 décembre, 21 h 50 · 0.9.46 (88) — le filtre au-dessus des pays, et le clavier d’Android seulement sur OK

**Ses mots**, avec une photo de la colonne de la télévision sur son boîtier (sa liste s’y charge : 2 371 chaînes sous « France (FR) ») : « filtre aubdessus de langue carnau defilement sur android ca ouvre le clavier sinon ». Dans la colonne, le bouton des pays était suivi du champ « Filtrer les catégories », puis de la liste : monter depuis la liste passait par le champ, et Android sort son clavier dès qu’un champ de texte a le focus.

**Ce qui est fait** (`a70ab8e`) :

- **l’ordre demandé** : le champ « Filtrer les catégories » est au-dessus du bouton des pays (`web/app.mjs`). La télécommande va de la liste aux pays et retour sans traverser un champ. Vaut pour toutes les éditions web (site, Android, Windows, Linux, LG). **Les applications Apple gardent leur ordre** (pays, puis filtre, dans `scopeSidebar`) : leur champ n’ouvre pas de clavier au passage ; les aligner reste à décider.
- **la cause** : sur Android TV, un champ de texte que la télécommande ne fait que traverser ne fait plus sortir le clavier (`web/tv-keyboard.mjs`, posé quand la page est ouverte en `?platform=androidtv`). Le champ est tenu (`inputmode="none"`) tant que OK n’y est pas pressé ; OK le rend à son clavier (celui de son genre : la touche « rechercher » sous un champ de recherche) ; la touche de validation du clavier le range et laisse le focus sur le champ ; Retour le range aussi, et OK le rouvre du premier coup (la page le sait à sa hauteur retrouvée) ; quitter le champ le range. Un champ où son écran vient de poser le focus (le nom d’une nouvelle liste) est saisi tout de suite ; un formulaire garde son OK, qui l’envoie ; le formulaire d’une source, qui faisait déjà ainsi, garde ses règles. Tous les champs de texte de l’application en profitent, la recherche des titres comprise.

**Preuves, sur l’émulateur Android en mode télévision** (deux paquets d’essai où ce mode est forcé, écran en paysage, touches de télécommande par `adb`, clavier lu dans `dumpsys input_method`) :

| Touches | Code publié (0.9.45) | Code corrigé |
|---|---|---|
| de la grille : Gauche, puis Haut | sur le champ, **clavier sorti** | sur les pays, pas de clavier |
| Haut encore | — | sur le champ, **pas de clavier** |
| OK | — | clavier sorti, touche « rechercher » |
| saisie, touche de validation du clavier | — | clavier rangé, focus resté sur le champ, texte gardé |
| OK, Retour, OK | — | sorti, rangé, sorti du premier coup |
| Retour, Bas, Bas | — | pays, puis liste, sans clavier |

`Tests/Web/tv-keyboard.test.mjs` (5 essais : passage, OK, validation, Retour, pointeur, champ ouvert par son écran, formulaire, ce qui n’est pas à lui) ; suite web : 50 essais.

**Vu au passage, non touché** : depuis la grille, Haut mène au bouton de disposition (« Vertical ») plutôt qu’au champ de recherche des titres, qu’on rejoint ensuite par Gauche. Le mode télévision n’a pas été essayé sur un vrai boîtier ni avec le clavier d’Android TV, seulement avec celui de l’émulateur.

**Les six paquets et la publication, le 2 décembre vers 21 h 55.** Mêmes recettes (`work/claude-qa/release-0.9.46/`, hors dépôt) : Mac et Apple TV depuis `c1bc708`, Android, Windows, Linux et LG depuis `6db1db3` ; version 0.9.46 (88) relue dans chacun, dossier web du paquet Android identique au dépôt (`tv-keyboard.mjs` compris), certificat de l’APK égal à `ports/android/release-cert.sha256`, treize fichiers, `SHA256SUMS` vérifié. Branche poussée (`bb18777..cd1ca92`), paquets déposés et contrôlés sur le serveur, site publié depuis `cd1ca92`. Relevé en production : `version.json` dit 0.9.46 (88) ; `/tv` renvoie vers `telechargements/0.9.46/FLUX-Android.apk` ; six paquets à la taille et à l’empreinte des fichiers locaux ; `SHA256SUMS` et flux du Mac identiques au dépôt ; seize fichiers du site identiques au dépôt.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.45 publiée propose la 0.9.46, pose la question d’Android, dit ensuite « La mise à jour n’est pas installée. Si Android vient de vous demander… pressez de nouveau « Mettre à jour ». », et s’installe à la seconde pression (build 88) ; dans la 0.9.46 ainsi arrivée, la colonne de la télévision montre le filtre au-dessus des pays. Captures dans `work/claude-qa/android/essai-0946/` (hors dépôt).

## 2 décembre, 21 h 30 · 0.9.45 (87) — « Autoriser la lecture sur cet hôte ? » : un boîtier resté en arrière

**Ses mots**, avec une photo de son téléviseur : « c quoi cette merde a la lecture ??? ». La photo montre la fenêtre d’Android « Autoriser la lecture sur cet hôte ? », un hôte de son fournisseur en `http://` et la phrase « Ce média demande une connexion HTTP sans chiffrement. » L’hôte n’est recopié nulle part.

**Ce que la photo établit.**

- **Le boîtier n’avait pas la 0.9.44.** Cette phrase est dans les paquets publiés des 0.9.42 et 0.9.43, et plus dans celui de la 0.9.44 (cherchée dans les trois `classes.dex` : 1, 1, 0). C’est la question que la 0.9.44 a retirée.
- **Son fournisseur renvoie chaque flux vers un autre hôte, en clair** : le cas qui ne se jouait pas sur l’émulateur.
- **Le 513 n’était pas, ou pas seulement, l’identité de navigateur** : sur cette version ancienne, qui s’annonce encore « Mozilla … Chrome », sa liste s’est chargée et une chaîne s’est lancée. La section 0.9.44 donnait cette cause pour probable et non prouvée ; elle reste inconnue. Les autres écarts retirés par la 0.9.44 restent ceux qu’il a dénoncés (le détour, les questions).

**Le cas rejoué avec les paquets publiés.** Le faux fournisseur renvoie maintenant ses chaînes (302) vers un autre hôte public en clair, `http://flux.estrasse.fr/assets/direct-0.ts`, que le site renvoie à son tour en HTTPS (`flux=ailleurs`) :

| Paquet publié | La même chaîne |
|---|---|
| 0.9.43 | « Autoriser la lecture sur cet hôte ? — http://flux.estrasse.fr — Ce média demande une connexion HTTP sans chiffrement. » : la fenêtre de la photo, mot pour mot |
| 0.9.44 | lue, image à l’écran, aucune question ; la requête reçue par le fournisseur porte l’identité « Dalvik/2.1.0 … » |

**Pourquoi le boîtier était resté en arrière.** FLUX ne cherchait une version qu’au chargement de sa page (`web/app.mjs`), et un téléviseur laisse ses applications ouvertes : revenir dans FLUX ne redémarre rien. De plus une version n’était proposée qu’une fois (`lastOfferedRelease`) : remise à « Plus tard », ou la fenêtre refermée, elle ne revenait que par Réglages › Diagnostic › « Rechercher une mise à jour… ».

**Le correctif** (`fa09a64`) :

- la version du site est redemandée quand FLUX revient au premier plan (`visibilitychange`), au plus tous les quarts d’heure, et tout de suite après un essai sans réseau ; la fenêtre attend toujours qu’un lecteur ou une autre fenêtre se ferme ;
- une version remise à plus tard est proposée de nouveau douze heures après (`offeredLately`) ;
- après la question d’Android du premier passage, la fenêtre dit : « La mise à jour n’est pas installée. Si Android vient de vous demander d’autoriser FLUX à installer des applications, pressez de nouveau « Mettre à jour ». » (huit langues), au lieu de « La mise à jour n’a pas pu être installée. »

**Preuves.** Paquet d’essai au code corrigé sous le numéro 0.9.43 (85), pour que le site ait une version à lui proposer, sur l’émulateur :

1. démarrage sans réseau : accueil, aucune fenêtre ; retour à l’écran d’Android, réseau rétabli, retour dans FLUX **sans le redémarrer** : « Mise à jour disponible — FLUX 0.9.44 (86) » ;
2. « Plus tard », sortie, retour : pas de nouvelle fenêtre ;
3. première mise à jour : « Mettre à jour », question d’Android, autorisation donnée, retour : le nouveau message, le focus sur « Mettre à jour ».

`Tests/Web/platform-update.test.mjs` : 7 essais (les douze heures, le message après une question) ; suite web : 45 essais.

**Ce que cela ne change pas ce soir.** Le boîtier de David porte encore l’ancienne logique tant qu’il n’a pas pris une version : il la prend par Réglages › Diagnostic › « Rechercher une mise à jour… », ou en rouvrant FLUX après l’avoir arrêté. À partir de la 0.9.45, les suivantes se proposent d’elles-mêmes.

**Les six paquets et la publication, le 2 décembre vers 21 h 35.** Mêmes recettes (`work/claude-qa/release-0.9.45/`, hors dépôt) : Mac et Apple TV depuis `472b42a`, Android, Windows, Linux et LG depuis `f01c3c4` ; version 0.9.45 (87) relue dans chacun, dossier web du paquet Android identique au dépôt, certificat de l’APK égal à `ports/android/release-cert.sha256`, treize fichiers, `SHA256SUMS` vérifié. Branche poussée (`454de3f..5120a70`), paquets déposés et contrôlés sur le serveur, site publié depuis `5120a70`. Relevé en production : `version.json` dit 0.9.45 (87) ; `/tv` renvoie vers `telechargements/0.9.45/FLUX-Android.apk` ; six paquets à la taille et à l’empreinte des fichiers locaux ; `SHA256SUMS` et flux du Mac identiques au dépôt ; seize fichiers du site identiques au dépôt.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.44 publiée propose la 0.9.45 à son démarrage et s’y met à jour (build 87) ; dans cette 0.9.45, face au faux fournisseur qui refuse les navigateurs et renvoie ses chaînes vers un autre hôte en clair : la liste se charge d’une pression, la chaîne se lit, aucune question. Captures dans `work/claude-qa/android/essai-renvoi/` et `essai-0945/` (hors dépôt).

## 2 décembre, 21 h 15 · 0.9.44 (86) — un fournisseur en HTTP, sur Android, comme dans les autres lecteurs

**Ses mots**, après la 0.9.43 et la capture de son parcours (« HTTPS indisponible… Essayer directement en HTTP », puis la question d’Android) : « non laisse, et aussi cette erreur avec les adresses http fait chier ça marche les autres app , sur android fait chier la commentu vois sur la derniere capture », « non il fait erreur 513 », « en m3u cette adresse est ok aussi ». « non laisse » : le compte rendu en cours ; la relance automatique d’Android et l’entrée WandaVision de son dock restent en l’état.

**Le 513 n’est pas un code de FLUX.** C’est le statut que son fournisseur a répondu à `player_api.php`, que la page rapporte tel quel (« Le fournisseur a renvoyé une erreur HTTP 513. »). Son fournisseur n’a pas été interrogé d’ici (ni ses identifiants ni son adresse ne sont utilisés) : la cause est établie par lecture du code et par reproduction, pas chez lui.

**Ce qui distinguait FLUX des autres lecteurs, sur Android** (`ports/android/src/fr/estrasse/flux/`) :

1. **Il se présentait comme un navigateur.** Les requêtes partent du WebView, et `HttpSource` recopiait son en-tête `User-Agent` vers le fournisseur : « Mozilla/5.0 (Linux; Android … wv) … Chrome/… ». Les applications Apple, qui chargent sa liste, s’annoncent comme des applications ; les autres lecteurs Android aussi. Des fournisseurs refusent les navigateurs.
2. **Il tentait d’abord du HTTPS sur le port HTTP** (`probeXtreamHTTPS`) : une poignée de main TLS envoyée à un port qui parle HTTP, que le fournisseur reçoit comme une requête illisible, juste avant la vraie.
3. **Il posait des questions** : le détour « HTTPS est indisponible… Essayer directement en HTTP », puis la fenêtre « Autoriser cette source HTTP ? », puis, à la lecture, « Autoriser la lecture sur cet hôte ? » à chaque flux redirigé vers un autre hôte en clair.
4. **Il ne lisait pas une liste M3U en HTTP** : seul un compte passait par le transport de l’application.

**Le correctif** (`4903042`) :

- l’identité du WebView n’est plus recopiée : Android donne à la connexion celle de toute application (« Dalvik/2.1.0 (Linux; U; Android …) »), pour le catalogue comme pour les flux ;
- une adresse tapée ou collée avec `http://` est utilisée telle quelle : plus d’essai HTTPS, plus de détour, plus de fenêtre (`authorize` rend le passage sans question) ; un média en clair sur un hôte public se lit sans question, redirection comprise ; seul le réseau local, où une liste pourrait envoyer un lecteur, demande encore ;
- une adresse sans protocole est essayée en HTTPS (`reachesHTTPS`, 6 s au plus), puis en HTTP, d’elle-même ;
- une liste M3U en HTTP est lue par l’application : la page la demande par le passage du fournisseur avec `Accept: application/x-flux-title-list`, et `HttpSource` la rend entière, sans la réécrire ni la plafonner à 2 Mio comme le manifeste d’un flux ; ses titres gardent les adresses de leur fournisseur ;
- le lien `get.php` d’un compte s’ouvre par l’API du compte et, si elle ne répond pas (hors refus des identifiants), comme la liste qu’il est aussi ; un refus de liste dit maintenant son statut (« … (HTTP 513) ») ;
- les deux textes de l’ancien détour quittent le catalogue des traductions (1 260 clés).

**Preuves.** Émulateur Android 15, 2 cœurs et 2 Go comme un boîtier, faux fournisseur Xtream en HTTP sur la boucle locale du Mac (`work/claude-qa/android/faux-fournisseur.py`, hors dépôt, aucun identifiant réel), réglé pour répondre **513 à qui se dit navigateur** :

| Essai | Résultat |
|---|---|
| 0.9.43 publiée, adresse `get.php` collée, « Essayer directement en HTTP », accord d’Android | « Le fournisseur a renvoyé une erreur HTTP 513. » — le message de la box ; le journal du fournisseur montre « Mozilla/5.0 (Linux; Android 15; … wv) … Chrome/124 » |
| version corrigée, même adresse dans « URL M3U » | une pression sur « Vérifier et ajouter » : liste chargée, aucune question ; journal : « Dalvik/2.1.0 (Linux; U; Android 15; …) » |
| lecture d’une chaîne, puis relance de l’application | flux MPEG-TS servi à la même identité, image à l’écran ; à la relance la source revient seule, sans question |
| onglet « Xtream Codes », `http://…` saisi | liste chargée directement, aucune requête TLS reçue par le fournisseur |
| onglet « Xtream Codes », adresse sans protocole | deux poignées de main TLS refusées, puis HTTP : liste chargée |
| liste M3U en HTTP qui n’est pas un lien de compte | liste chargée par l’application, une chaîne de cette liste lue |
| lien de compte, API en panne (HTTP 500) | repli sur la liste `get.php` : liste chargée |
| liste de la taille de la sienne par l’API (24 665 chaînes, 58 093 films, 9 000 séries) | barre de chargement, accueil en moins de 10 s, écran Télévision et lecture ; moteur de rendu à 340–390 Mo |
| la même en liste M3U (14,5 Mo, au-delà de l’ancien plafond de 2 Mio) | chargée : 24 665 chaînes |

Essais : `HttpSourceTest` et `MediaSourceTest` refusent qu’une identité de navigateur parte et exigent qu’une liste de titres de plus de 3 Mio revienne intacte, une lecture n’en recevant jamais ; `Tests/Web/android-http.test.mjs` (5 essais) ; suite web : 43 essais.

**Ce qui n’est pas établi.** Que le 513 de son fournisseur tienne à l’identité de navigateur : c’est la seule différence d’en-tête avec les lecteurs qui marchent, et elle reproduit son message, mais la preuve est sur son boîtier. La redirection d’un flux vers un autre hôte public ne se joue pas sur l’émulateur (tout y est réseau local) : elle est couverte par `MediaSourceTest` et par la lecture de `MediaAccess.allow`. Limites laissées : un fournisseur en HTTPS est encore joint par la page elle-même, donc en navigateur ; les logos en HTTP d’une liste M3U ne s’affichent pas ; le réseau local demande son accord à chaque lecture.

**Hors Android**, le formulaire a été rejoué dans un navigateur depuis l’arbre publié (page en HTTP, comme l’édition de bureau, faux fournisseur local) : le lien `get.php` ouvre la liste par l’API, et par la liste elle-même quand l’API répond 500. Sur le site, en HTTPS, un fournisseur HTTP reste hors d’atteinte de la page : rien n’y change.

**Les six paquets**, par les recettes de la 0.9.43 (`work/claude-qa/release-0.9.44/`, hors dépôt) : Mac et Apple TV depuis `a49222c`, Android, Windows, Linux et LG depuis `85758d6`. Relus : version 0.9.44 (86) dans chacun ; dossier web du paquet Android identique au dépôt, son code ne contient plus la fenêtre « Autoriser cette source HTTP ? » ; correctif présent dans l’archive applicative de Windows et de Linux, identique entre les deux ; certificat de l’APK égal à `ports/android/release-cert.sha256` ; `codesign` du Mac vérifié, archive et flux signés par Sparkle ; treize fichiers, `SHA256SUMS` vérifié.

**Publication, le 2 décembre vers 21 h 15.** Branche poussée (`af61add..c8c3903`), paquets déposés dans `telechargements/0.9.44/` et contrôlés sur le serveur, site publié depuis `c8c3903`. Relevé en production : `version.json` dit 0.9.44 (86) ; `/tv` renvoie vers `telechargements/0.9.44/FLUX-Android.apk` ; les six paquets ont la taille et l’empreinte des fichiers locaux ; `SHA256SUMS` et le flux du Mac sont ceux du dépôt ; seize fichiers du site identiques au dépôt ; contrôle hébergé « FLUX Windows et Linux » réussi sur `c8c3903`.

**Avec les paquets publiés**, sur l’émulateur : la 0.9.43 publiée propose la 0.9.44 à l’ouverture, la télécharge et, l’autorisation d’Android donnée, s’installe à la seconde pression (0.9.44, build 86, même signature). Dans cette 0.9.44, face au faux fournisseur qui répond 513 aux navigateurs : l’adresse `get.php` collée dans « URL M3U », une pression, la liste est là ; une chaîne se lit ; toutes les requêtes reçues portent l’identité « Dalvik/2.1.0 … ». Captures dans `work/claude-qa/android/essai-0944/` (hors dépôt).

Idée notée, non faite : le transport demande les réponses sans compression (`Accept-Encoding: identity`) ; laisser Android négocier gzip pour le catalogue diviserait par plusieurs le volume d’une grande liste.

## 2 décembre, 20 h 45 · 0.9.43 (85) — l’adresse d’un fournisseur collée dans « URL M3U », sur Android

**Le signalement.** Une photo du boîtier Android TV de David (Xiaomi TV Box, 0.9.42) : fenêtre « Charger une liste », onglet « URL M3U », l’adresse de sa liste telle que son fournisseur la donne — `http://…/get.php?username=…&password=…&type=m3u_plus&output=ts` — et l’erreur « Playlist inaccessible. Pour une source HTTP, ouvrez Flux via WireGuard ou importez le fichier M3U. » La photo montre ses identifiants : ils ne sont recopiés nulle part.

**La cause.** Défaut ancien (il est dans la 0.9.39), pas une régression de la fusion. Dans l’application Android la page est servie en HTTPS (`appassets.androidplatform.net`) et l’onglet « URL M3U » lit l’adresse par `fetch` : une adresse `http://` y est refusée par le navigateur. Seul l’onglet « Xtream Codes » passe par le transport HTTP natif (`flux-android-http-v1`, accord demandé par Android), et ce transport ne conviendrait pas à la liste M3U : il plafonne les listes à 2 Mio (`HttpSource.MAX_PLAYLIST`), quand la liste complète d’un fournisseur en pèse des dizaines. Le conseil du message (WireGuard) ne menait nulle part sur un boîtier.

**Le correctif** (`7e9db3d`). `xtreamAccountFromLink` (`web/sources.mjs`) reconnaît l’adresse de liste d’un fournisseur Xtream — `…/get.php?username=…&password=…`, en HTTP ou en HTTPS, avec ou sans sous-dossier — et l’ouvre comme le compte qu’elle désigne : serveur = l’adresse jusqu’à `get.php`, identifiant et mot de passe = ceux de l’adresse, format TV = celui de `output` (`ts`, `mpegts` → MPEG-TS d’abord ; `m3u8`, `hls` → HLS d’abord ; sinon le choix du formulaire — l’autre format reste l’adresse de repli de chaque chaîne). La suite est le chemin de l’onglet « Xtream Codes », inchangé : essai en HTTPS, puis « Essayer directement en HTTP » et la question d’Android « Autoriser cette source HTTP ? ». Vaut sur toutes les éditions web (site, Android, Windows, Linux, LG) ; les applications Apple ne sont pas touchées. Une adresse qui n’a pas cette forme (autre fichier, identifiants dans la partie `user:pass@`, mot de passe absent) reste une URL M3U. Pour une URL M3U en HTTP qui échoue, Android dit maintenant : « Pour un fournisseur en HTTP, utilisez l’onglet Xtream Codes ou importez le fichier M3U. »

**La preuve avant publication.** Émulateur Android 15, faux fournisseur Xtream en HTTP sur la boucle locale du Mac (aucun identifiant réel) : l’adresse `get.php` collée dans « URL M3U » → « HTTPS indisponible… Essayer directement en HTTP » → question d’Android → liste chargée (les 12 chaînes du faux fournisseur comptées à l’accueil) → source retrouvée à la relance. `Tests/Web/xtream-link.test.mjs` (2 essais) ; suite web : 38 essais.

**Les six paquets**, refaits par les recettes de la 0.9.42 (`work/claude-qa/release-0.9.43/`, hors dépôt) : Mac et Apple TV depuis `0e85bc4`, Android, Windows, Linux et LG depuis `4e24f1c` (le même arbre, plus le flux du Mac). Relus un par un : version 0.9.43 (85) dans chacun ; `sources.mjs` du paquet Android identique au dépôt, octet pour octet, comme tout son dossier web ; correctif présent dans l’archive applicative de Windows et de Linux, identique entre les deux ; certificat de l’APK égal à `ports/android/release-cert.sha256` ; `codesign` du Mac vérifié, archive et flux signés par Sparkle ; treize fichiers, `SHA256SUMS` vérifié. Le code natif d’Apple n’a pas changé depuis la 0.9.42 : pas de nouveau passage des bancs Apple TV et Mac.

**Publication, le 2 décembre vers 20 h 45.** Branche poussée (`e4f1b28..19f0788`), treize fichiers déposés dans `telechargements/0.9.43/` et contrôlés sur le serveur par `sha256sum`, site publié depuis `19f0788` par `deploy/web/publier.sh`. Relevé ensuite en production : `version.json` dit 0.9.43 (85) ; `/tv` renvoie vers `telechargements/0.9.43/FLUX-Android.apk` ; les six paquets ont la taille et l’empreinte des fichiers locaux ; `SHA256SUMS` et le flux du Mac sont ceux du dépôt, et l’adresse que ce flux annonce (`mises-a-jour/0.9.43/FLUX-macOS.zip`) renvoie à l’archive déposée ; seize fichiers du site comparés au dépôt, tous identiques ; contrôle hébergé « FLUX Windows et Linux » réussi sur `19f0788`.

**La mise à jour directe d’Android, pour la première fois en vrai.** Émulateur Android 15, la 0.9.42 **publiée** installée à neuf (signée de la clé de publication), le site en 0.9.43 :

1. à l’ouverture, la fenêtre « Mise à jour disponible — FLUX 0.9.43 (85) » se montre d’elle-même ;
2. « Mettre à jour » → « Téléchargement de la mise à jour… 32 % » : le paquet vient de `telechargements/0.9.43/`, son empreinte de `FLUX-Android.apk.sha256` ;
3. Android pose la question du premier passage (l’appareil « n’est pas autorisé à installer des applications inconnues de cette source », bouton Paramètres) ; l’autorisation donnée et le retour fait, la fenêtre dit « La mise à jour n’a pas pu être installée. », le focus sur « Mettre à jour » ;
4. la seconde pression installe sans autre question ; l’application se ferme et ne se rouvre pas seule (Android 10 et suivants), l’appareil porte la 0.9.43 (85).

À améliorer : juste après l’autorisation, le message devrait dire de presser de nouveau « Mettre à jour », ou la reprise se faire seule.

**Le correctif dans le paquet publié.** Dans cette 0.9.43 arrivée par la mise à jour : l’adresse `get.php` du faux fournisseur collée dans « URL M3U » → « HTTPS indisponible… » et « Essayer directement en HTTP » → question d’Android → accueil « 12 chaînes », écran Télévision et ses douze chaînes → la première se lit en MPEG-TS (une seule demande `…/101.ts` chez le faux fournisseur, sans repli ; l’image avance d’une capture à l’autre) → source retrouvée à la relance. Captures dans `work/claude-qa/android/essai-0943/` (hors dépôt).

Reste à voir en vrai : le boîtier de David avec son fournisseur, dont les réponses, les redirections et les flux ne sont pas ceux du faux ; le transport natif laisse 30 s à chaque réponse (`HttpSource`), ce qui peut manquer un soir où le fournisseur traîne. Petit défaut relevé, non corrigé : à l’accueil web, « en direct » n’est pas traduit hors du français (« 12 channels en direct »).

## 2 décembre au soir · 0.9.42 (84) — fusion, mise à jour directe d’Android, publication

« ensuite, maj la version android push deploy tout », puis « go tout fusionner tout terminer tout commit push deploy » et « oui tout go » (David). Le relais du matin excluait toute publication : ces mots la demandent.

**Le numéro.** 0.9.40 (82) et 0.9.41 (83) ont servi à des paquets d’essai du 1ᵉʳ décembre, jamais publiés ; un appareil qui en porte un doit pouvoir monter : la version publiée est la 0.9.42 (84).

**Ce qu’elle apporte au site, qui servait la 0.9.39 (81).** Les 57 commits de cette branche depuis `5c71371` : grilles continues et profils de télécommande, accueil Palmarès, reprise du lecteur, guide TV plein écran, puis le travail du 2 décembre décrit plus bas — fluidité du catalogue sur l’Apple TV HD, bandes-annonces cherchées ailleurs, fiche des séries, témoin de zone, mire des marges, jaquette imprimée, ouverture sur l’accueil avec sa barre, noms d’épisodes, fusion des deux lignes, mise à jour directe d’Android.

**Les six paquets.** Le Mac et l’Apple TV sont construits depuis `f1994a0`, après les deux correctifs de l’ouverture sur le premier titre ; Android, Windows, Linux et LG depuis `6ed8243`, d’avant ces correctifs, qui ne touchent que le code natif : leur arbre web est celui du site, à la copie du flux du Mac près, qu’aucun d’eux ne lit. Une première archive du Mac et une première Apple TV, d’avant les correctifs, ont été déposées puis remplacées sur le serveur avant toute annonce par le site.

| Paquet | Comment | Contrôlé |
|---|---|---|
| `FLUX-macOS.zip` | Release universelle (arm64, x86_64), signée de l’identité de développement des versions précédentes, non notariée ; archive signée par Sparkle, flux `web/mac-appcast.xml` signé | version 0.9.42 (84), `codesign --verify --deep --strict` |
| `FLUX-Android.apk` | `ports/android/build.sh` puis `sign-macos.sh`, clé de publication du trousseau | empreinte du certificat égale à `ports/android/release-cert.sha256` ; installé et ouvert sur l’émulateur Android 15 ; installé **par-dessus la 0.9.39 publiée** (81 → 84) |
| `FLUX-Windows-x64.zip`, `flux-iptv_0.9.42_amd64.deb` | `ports/desktop/package.mjs` (Electron 45.5.0) puis `archive.py`, depuis le Mac | contenu et version relus ; non lancés ici, le contrôle hébergé « FLUX Windows et Linux » les reconstruit et les ouvre à chaque envoi |
| `FLUX-tvOS-non-signe.ipa` | Release tvOS sans signature, `Payload/FluxIPTVTV.app` | identifiant et version relus |
| `FLUX-LG-webOS.ipk` | l’outil d’origine (`ares-package`) n’est plus sur le Mac : paquet refait à la main dans la forme exacte du précédent, disséqué (archive `ar`, `control.tar.gz`, `data.tar.gz`, mêmes champs, même `Installed-Size`) | structure relue ; **pas essayé sur un téléviseur LG** |

Chaque paquet a son `.sha256` et tous sont dans `SHA256SUMS` (`deploy/web/preparer-mise-a-jour.py`).

**Validation de l’arbre publié.**

- **Banc Apple TV complet** sur l’arbre fusionné (`7a3c673`) : 80 parcours, 9 ignorés, 68 passés, 3 échecs, tous trois repassés ensuite sur l’arbre final :
  - `testMenuRetracesTheScreensLikeTheBackOfABrowser` — défaut réel de la reprise du premier titre (Menu ne retrouvait plus le titre quitté), corrigé dans `f1994a0` ;
  - `testTheSearchIsAScreenOfItsOwn` — pas un défaut de l’application : le banc pressait Bas 0,44 s après Droite, avant la pause que les bandes des bords attendent (`DeskEdges`) ; il passait le matin parce que le focus mettait 0,66 s à se voir. Le parcours marque maintenant cette pause. Reste vrai, et ancien : depuis l’unique film d’une recherche, à gauche du dock, un Bas pressé dans la demi-seconde va au pied de la colonne et non au dock ;
  - `testAFilmRecognizesAndRemovesItsDockSectionFavorite` — le point ouvert plus bas (Menu juste après avoir décoché une section du dock), qui échoue en tête de banc et passe rejoué.
- Les deux nouveaux parcours passent (`testFilmsAndSeriesOpenOnTheirFirstTitle`, `testLeftForTheTelevisionTheApplicationComesBackOnItsHomeScreen`).
- **Banc Mac** (captures en arrière-plan) sur l’arbre final : sortie 0. **Cœur** : 332 essais, 1 ignoré, 0 échec. **Web** : 36 essais.
- **Chambre, avec la liste de David, version finale** : ouverture sur l’accueil, barre au milieu de l’écran ; la liste arrive en 24 s quand on reste sur l’accueil ; Films, ouvert pendant qu’elle charge, se montre 13,5 s plus tard sur son premier titre, en haut à gauche, deux rangées entières.

Entre 20 h 03 et 20 h 15, deux passages sur Chambre ont attendu la liste plus de deux minutes et demie, le téléviseur passant à son économiseur d’écran. Le passage suivant, sur l’accueil sans rien ouvrir, puis un dernier, identique aux deux lents, ont retrouvé 24 s et 13,5 s : le fournisseur, pas l’application. Huit lancements de l’application de David ont été faits dans la soirée, chacun relisant toute sa liste chez son fournisseur : à ne pas répéter sans besoin.

**Publication, le 2 décembre vers 20 h 25.** Branche poussée (`21ce2f6..418e584`), paquets déposés dans `telechargements/0.9.42/` et contrôlés sur le serveur par `sha256sum`, site publié depuis `418e584` par `deploy/web/publier.sh`. Relevé ensuite en production : `version.json` dit 0.9.42 (84) ; `/tv` renvoie vers `telechargements/0.9.42/FLUX-Android.apk` ; les six paquets ont la taille et l’empreinte des fichiers construits, `SHA256SUMS` est identique ; le flux du Mac servi est celui du dépôt et l’archive qu’il annonce se télécharge ; quatorze fichiers du site comparés à ceux du dépôt, aucun écart. Les applications de banc ont été retirées de Chambre, qui garde la 0.9.42 avec la liste et les réglages de David.

Reste à voir en vrai : la mise à jour proposée par une 0.9.39 installée (Mac par Sparkle, Android et bureau par leur fenêtre), et le paquet LG sur un téléviseur.

**La version web fusionnée** a été ouverte dans un navigateur depuis l’arbre publié : accueil, dock, aucune erreur de console ; la fenêtre « Charger une liste » montre la barre de l’ouverture pendant la lecture d’une adresse, puis rend son formulaire avec le message d’erreur attendu.

**Android.** La 0.9.39 ne sait pas se mettre à jour seule : elle propose encore le lien du site. À partir de la 0.9.42, la fenêtre propose « Mettre à jour » ; ce chemin ne servira pour de vrai qu’à la version suivante.

## 2 décembre · Reprise par Claude Code — fluidité mesurée et corrigée sur Chambre

Le relais du 2 décembre (`MASTER-PROMPT-FLUX-IPTV-CLAUDE-CODE-2026-12-02.md`, sur le Bureau du Mac) demandait de mesurer d’abord le candidat sur l’Apple TV HD de la chambre, à 50 Hz et en qualité graphique maximale. **Le candidat du relais ne supprimait pas les pauses** : ses trois passages donnent 545 à 624 ms au pire pendant les déplacements, 1 264 à 1 408 ms à l’ouverture de la fiche et 1 203 à 1 371 ms au retour, comme la référence. Deux causes ont ensuite été trouvées sur l’appareil, corrigées et remesurées.

### Demandes de David pendant la reprise (ses mots)

- « vire ce cadre sur le tableau jaquette film series tv, direct le jaquette c ok » → le liseré du panneau actif n’est plus dessiné autour du tableau des jaquettes et des vignettes de chaînes (`zoneFrame`, zone `.content`) ; il reste sur la colonne et sur la ligne du haut, qui n’ont pas d’autre repère.
- « mets pas 3s extrait film serie, plutot 5s » → `TrailerPreviewController.countdownDuration` vaut 5 s, et le décompte réel le suit (il était écrit en dur à 3 s).
- « ensuite fais moi un gros travail d’amélioration moteur fluidité performances (gui et decodage etc), features, et surtout graphique » → lots en cours, voir « Suite » ci-dessous.
- « pas possible d’avoir en mode tv une possibilité multi ecran genre 2, 3, 4 chaines en même temps ? pour le foot c pratique » puis « ok abandonne si il faut plusieurs connexions je crois que j’ai qu’un ecran autorisé » → **multi-écran écarté** : chaque chaîne affichée est une connexion chez le fournisseur, et FLUX lit déjà cette limite dans la réponse du compte Xtream (`max_connections`). À reprendre seulement pour un abonnement qui en autorise plusieurs.
- « et que les bandes annonces, si pas sur youtube, trouve ailleurs et si ailleurs c mieux que youtube prend le en main », « aussi faut penser internationnal pour les bande annonces et menus etc », « si la bande annonce youtube est hs il fallback » → lot « Bandes-annonces » en cours (`Sources/FluxIPTVCore/TrailerSearch.swift`).

### Comment les pauses ont été attribuées

`xctrace` ne suit pas cette Apple TV HD : l’enregistrement de tous les processus perd l’appareil après 1,2 s (`final2-trace-1.trace`), et l’attache par nom ou par PID ne trouve pas le processus. La sonde du banc (`Tests/Native/TVDisplayPerformance.swift`) relève donc elle-même ce qu’il faut :

- chaque intervalle de plus de deux rafraîchissements est gardé avec sa place dans la phase et **le temps processeur du fil principal** pendant cet intervalle (`hitches`) : une pause sans processeur serait une attente, pas du calcul. Sur Chambre les pauses sont du calcul (1 457 ms de processeur pour 1 460 ms à l’ouverture de la fiche) ;
- avec `TEST_RUNNER_FLUX_UI_PERFORMANCE_STACKS=1`, un second fil lit **la pile du fil principal** toutes les 4 ms tant que le rappel d’affichage est en retard de plus de 25 ms (`TVMainThreadSampler` : suspension, registres, chaîne des cadres, aucune allocation entre la suspension et la reprise). Les adresses sont nommées sur le Mac par `work/perf-qa/stacks.py` (dSYM du banc et symboles de l’appareil que garde Xcode) ;
- les compteurs du banc (`FluxProbe`) sont joints à chaque phase : reconstructions de l’écran, de la bande du haut, des jaquettes, et désormais la façon dont chaque déplacement a été traité (`move-native`, `move-quiet`, `move-unmounted`…).

Ce que les piles montrent, et qui vaut pour toute mesure par XCUIRemote : **XCTest active l’accessibilité**, et SwiftUI entretient alors son arbre d’accessibilité à chaque mise à jour. Environ 40 % du calcul d’un déplacement simple lui est dû dans le banc ; un spectateur sans VoiceOver ne le paie pas. Les durées mesurées par le banc sont donc un majorant de ce que David voit.

### Causes corrigées

1. **`ViewThatFits` de la ligne du haut du catalogue.** Pour choisir entre ses trois dispositions, `ViewThatFits` reconstruit celles qu’il n’affiche pas à chaque passe de mise en page, et chacune contient le champ de recherche : un `UITextField` complet était créé puis jeté (police, texte d’invite, attributs). Un tiers à la moitié des piles des déplacements coûteux, de l’ouverture de la fiche, de l’entrée en lecture et du retour passaient par là. `DeskTopBandChooser` choisit désormais la disposition d’après des largeurs mesurées une fois (le nom par deux copies cachées, les touches là où elles sont) et ne construit rien pour choisir. Les trois dispositions et leurs seuils sont ceux de `ViewThatFits` ; dans la disposition sur deux lignes, les touches gardent entre elles l’écart de la ligne simple (14 au lieu de 10).
2. **Le registre des jaquettes montées.** `handleCatalogMove` laisse un déplacement au moteur de focus quand la jaquette voisine existe à l’écran. Ce registre était un ensemble, tenu par `onAppear` et `onDisappear`. Au lancement la grille passe de cinq à sept colonnes : la cellule qui reprend un titre apparaît avant que celle qu’elle remplace disparaisse, et l’ensemble perdait le titre avec la cellule partie. Tracé sur Chambre : 5 jaquettes connues sur 21 à l’écran, et **8 déplacements sur 10 repris par l’application**, chacun payant un défilement programmé et une reconstruction de l’écran. `FluxMountedTargets` compte les cellules par titre et n’est plus un état observé : plus aucune reconstruction de l’écran pendant les dix déplacements du banc (14 à 16 auparavant), tous laissés au système.

### Mesures sur Chambre (Apple TV HD, tvOS 26.6.1, Release -O, effets maximum, 50 Hz)

Série alternée référence, version corrigée, trois fois (`work/perf-qa/alternate-base2-fit3.log`), même sonde dans les deux, état thermique nominal. Médianes des trois passages :

| Phase | Pire intervalle | Temps total en pause | Rafraîchissements manqués |
|---|---:|---:|---:|
| Dix déplacements | 559 → **220 ms** | 3 663 → **1 835 ms** | 180 → 83 |
| Ouverture de la fiche | 1 000 → **826 ms** | 1 460 → 1 143 ms | 70 → 56 |
| Entrée en lecture | 908 → **675 ms** | 1 776 → 1 880 ms | 91 → 87 |
| Retour (deux appuis sur Menu) | 1 290 → **552 ms** | 2 346 → 1 845 ms | 114 → 89 |
| Au repos avant et après | 20 ms | 0 | 0 |

Pic mémoire échantillonné inchangé (76,6 Mio). Manifestes des sources : référence `bf357eb8…`, version corrigée `fit3` `a0f6fc8a…` (`work/perf-qa/*-sources.sha256`).

**Ce qui reste, mesuré.** Un déplacement laissé au système coûte encore 105 à 145 ms de calcul au fil principal dans le banc, dont environ 40 % d’accessibilité. L’ouverture de la fiche reste à 826 ms : 28 % de ce temps est l’instanciation des types génériques de la fiche, payée une fois par lancement, le reste sa construction par SwiftUI. L’entrée en lecture et le retour reconstruisent la fiche et le lecteur. Ce sont les cibles du lot « moteur » suivant.

### Lecteur et fiches : demandes du 2 décembre, suite

- « pourquoi les elements du coin droite ne sont pas bien dans le coin ? et pourquoi mettre l’heure ? on s’en branle en fait de l’heure » → l’heure est retirée de l’en-tête du lecteur, et sa dernière touche se tient au coin, à la marge de Retour. Le témoin de zone ne s’affiche plus sur le lecteur, même sur ses réglages. L’heure du bandeau d’une chaîne, à côté des horaires de son programme, et celle de l’accueil sont restées.
- « les reglages langue sous titres etc faut les garder une fois setté, ça evite d’avoir a les remettre ou reconfigurer a chaque episode de serie par exemple, pareil film » → `TrackMemory` (cœur) garde le son et les sous-titres choisis, par ce qui les nomme : la langue d’abord (« Français », « eng », « AC3 5.1 FR »), puis le genre de piste (malentendants, commentaire). Le titre suivant reçoit la piste qui y répond le mieux, une fois pour le son puis une fois pour les sous-titres, avec AVPlayer comme avec VLC ; ce que le spectateur change ensuite à la main n’est jamais défait. Une série garde son propre son (une série en version originale ne change pas les films). Les sous-titres sont gardés par langue du son qui joue : des sous-titres mis sous une langue étrangère ne reviennent pas sous sa propre langue. Rien n’est forcé quand le titre n’a pas de piste qui réponde. Le direct n’est pas concerné.
- **Dock sous une fiche.** Le dock reste en place sous une fiche pour que rien ne bouge à sa fermeture, mais une fiche qui laisse voir son décor le laissait voir aussi, en transparence au pied de l’écran des séries. Il s’efface avec l’ouverture de la fiche et revient avec sa fermeture.
- **Jaquette soulevée au bord.** Le candidat du relais recentrait la jaquette soulevée dans le cadre du catalogue : au-dessus d’un dock en bas, elle était décalée de 5 points sans raison, et `testThemedCatalogueRaisesMovieAndChannelOverNeighbours` échouait (vérifié sur l’arbre du relais seul). Elle n’est plus retenue qu’aux vraies marges du téléviseur (`liftCentre`), ce que vérifie toujours le parcours des positions du dock.
- **Banc Mac, épisode en pause.** Le scénario `player-episode-paused` du relais affichait la fiche de la série au lieu du lecteur (l’initialisation de banc d’une série écrasait la page du lecteur) et échouait donc sur « le témoin apparaît sur la vidéo ». Il montre maintenant le lecteur en pause et réussit.
- « la colonne de droite avec aperçu on se sert que du haut en fait, on peut pas revoir cette interface series ? propose des délires à faire » puis « go A alors on va voir » → trois maquettes proposées ; **concept A retenu** : saisons en onglets, épisodes en rail. Fait, voir « Écran des séries, témoin de zone et collisions » plus bas. Reste en option l’épisode suivant automatique.

### Bandes-annonces : repli, autres sources, langue (demandes du 2 décembre)

- **Décompte de 5 s.** La fiche attend cinq secondes avant de jouer d’elle-même la bande-annonce ou l’extrait. Le décompte affiché et le délai réel lisent la même constante.
- **Une vidéo YouTube hors service ne bloque plus.** Quand la source désigne une vidéo YouTube, FLUX demande à l’adresse publique oEmbed de YouTube si elle existe encore (200 : en ligne ; 400, 401, 403, 404 : privée, retirée ou inconnue ; toute autre réponse ne dit rien et la vidéo est gardée). Une vidéo disparue est écartée d’emblée, au lieu d’attendre quinze secondes un lecteur qui ne répondra pas.
- **Chercher ailleurs.** Quand la source ne donne pas de flux lisible par l’appareil, FLUX cherche la bande-annonce du film dans la collection de bandes-annonces d’Internet Archive, dont les fichiers H.264 se lisent nativement, Apple TV comprise. Le film est reconnu par son nom entier, suivi seulement du vocabulaire d’une bande-annonce, et par son année : « Dune » n’est pas « Dune: Part Two », une vidéo au sujet du film n’est pas sa bande-annonce. Une mauvaise bande-annonce est pire qu’aucune. Essai réel du 2 décembre sur treize films connus (`FLUX_LIVE_TRAILERS=1 swift test --filter TrailerLiveTests`) : neuf trouvés et bien appariés, quatre sans réponse sûre (dont *Amélie Poulain*, absent de la collection).
- **Ordre de préférence** (`TrailerPlan`). Un flux natif du fournisseur d’abord. Sur Mac, iPhone et iPad, la vidéo YouTube du fournisseur tant qu’elle est en ligne, sauf si la bande-annonce trouvée ailleurs est dans la langue de l’interface. Sur Apple TV, qui ne lit pas YouTube dans l’application, la bande-annonce trouvée ailleurs. Puis l’extrait du film lui-même. Une bande-annonce trouvée qui ne se lit pas cède la place à l’extrait.
- **Langue.** La recherche préfère la langue de l’interface, puis les autres langues de l’appareil, puis l’anglais. La collection d’Internet Archive est surtout en anglais : pour un film sans bande-annonce française, c’est la version originale qui est proposée, et l’extrait reste le dernier recours.
- **Vie privée.** Le nom et l’année du film vont à archive.org, l’identifiant de la vidéo à youtube.com, rien d’autre. « Chercher les bandes-annonces en ligne » se coupe dans Réglages › Apparence ; la politique (`docs/CONFIDENTIALITE.md`) le décrit. Les réponses sont gardées dans les caches de l’appareil (400 films, un mois). Les bancs ne posent jamais ces questions.
- **Limites connues.** Les séries ne sont pas cherchées (la collection contient des bandes-annonces de films). Sur Mac, les bandes-annonces françaises d’éditeurs vérifiés existent sur Dailymotion (API publique essayée le 2 décembre) mais ne se lisent que par son lecteur web : un lecteur intégré reste à écrire. L’API iTunes Search ne renvoie plus aucun film.

### Menus : ce qui n’était pas traduit

Les noms et les valeurs des réglages dessinés par le bureau (`DeskChoice`, `DeskToggle`) étaient affichés tels qu’écrits, en français, quelle que soit la langue choisie. Ils passent désormais par le catalogue de traductions, comme les autres touches. Quarante-trois libellés manquaient au catalogue et y sont en huit langues : options du pointeur (formes, tailles, vitesses, couleurs), délais d’aperçu, assombrissement, thèmes, et les nouveaux textes des bandes-annonces. Restent hors catalogue les noms propres (VHS, DVD, VLC, FLUX). L’allemand et l’italien ne font pas partie des huit langues.

### Écran des séries, témoin de zone et collisions (demandes du 2 décembre, fin d’après-midi)

Demandes de David, dans ses mots, sur les captures du simulateur :

- « pochette petite sur ta capture améliore cette interface c pas terrible là, faut que ça soit pratique aussi a gerer a la telecommande » (sur le premier jet du concept A) ;
- « collision avec l’indicateur de zone et aussi si on a qu’une zone tu peux le virer l’indicateur c inutile » (sur l’ancienne fiche série, où le témoin mordait sur le panneau de droite) ;
- « verifie partout sur les interface qu’on ait aucune collision de quoique ce soit que tout soit rangé parfaitement bien à sa place ».

**Fiche d’une série** (`seriesSheet`, `FluxIPTVMac/MediaDetailPresentation.swift`). Elle reprend la grammaire de la fiche d’un film : « Retour au catalogue » et le genre en haut, le titre, les faits, les actions et l’épisode choisi à gauche, **la pochette à droite, aussi haute que la place le permet** (environ 365 × 525 points sur un téléviseur, contre 167 × 243 au premier jet). Dessous, les saisons en une ligne d’onglets, avec leur nombre d’épisodes en pastille (« 3/16 » quand la saison est entamée, une coche quand elle est vue), et les épisodes de la saison en rail : image, numéro, nom, durée, avancement sur l’image, coche des épisodes vus. Les deux lignes vont jusqu’aux bords de l’écran, comme les rayons d’un téléviseur. La grande image de l’épisode du premier jet est retirée : agrandie à 800 points, l’image que donne un fournisseur aurait été floue, et elle disputait la place à la pochette.

À la télécommande :

- la fiche s’ouvre sur l’épisode à poursuivre, et OK le lance : celui qu’on regardait, ou celui qui suit le dernier vu en entier (`ViewingHistory.episodeToResume`, testé dans `ViewingHistoryTests`) ; la touche dit « Reprendre S2 · E3 » quand l’épisode est entamé. Lecture/Pause le lance depuis n’importe où dans la fiche ;
- Bas mène aux saisons, sur celle en cours, puis aux épisodes, sur celui choisi ; Gauche et Droite suivent une ligne, et parcourir les saisons montre aussitôt les épisodes de chacune ; OK sur une saison entre dans ses épisodes ; Haut depuis les saisons revient à « Voir », quelle que soit la touche au-dessus de l’onglet quitté (le haut de la fiche est une seule zone pour le moteur de focus : au premier jet, Haut depuis un onglet placé sous l’image ne menait nulle part) ;
- l’onglet et l’épisode sous la télécommande s’éclairent eux-mêmes. La mise en avant native de tvOS faisait grossir l’onglet par-dessus ses voisins et rognait le nom de l’épisode au contour de son image : l’onglet devient blanc sans grandir, l’image de l’épisode monte de 6 % depuis son pied, moins que l’écart entre deux épisodes.

Les libellés « Voir S%lld · E%lld » et « Reprendre S%lld · E%lld » n’étaient pas au catalogue de traductions : ils y sont en huit langues.

**Témoin de zone** (`DeskMiniMap`). Il ne s’affiche plus sur un écran qui n’a qu’une partie : accueil, fiche d’un film ou d’une série, guide des programmes, réglages du lecteur. Sur l’accueil il cachait l’heure. Là où il reste, il ne flotte plus dans le coin de l’écran : dans un catalogue il ferme la rangée de la recherche, à la hauteur de ses touches et au bord du panneau qu’elle surmonte (il se tenait 11 points plus haut et dépassait ce bord de 7) ; dans les réglages il ferme l’en-tête de la page (il était à cheval sur le bord de la fenêtre). Seul un dock placé en haut de l’écran lui laisse encore le coin, dans sa propre rangée. Comme il fait partie de la rangée de la recherche, il reste à sa place avec le catalogue derrière la fiche d’un film ou le panneau des favoris : rien ne bouge à leur ouverture ni à leur fermeture. La marge qui lui était réservée dans le lecteur et dans le guide est rendue à leurs touches.

**Collisions relevées en passant en revue les 42 écrans du banc Apple TV et 48 du banc Mac**, et corrigées :

- **Vignette de chaîne sélectionnée.** Elle grandissait d’un neuvième par-dessus ses voisines et couvrait la première lettre de leur nom (« anorama 2 », « RISME: GRAND ÉCRAN… ») ; au bord du tableau, sa plaque franchissait le cadre. Elle grandit de 8 % (`Desk.liveSelectionScale`), les noms se tiennent en retrait de ce qu’elle gagne (`LiveTVChannelTile.captionInset`) et le tableau garde 18 points à ses côtés. Les jaquettes des films et des séries, qui ne portent pas de texte hors de leur image, gardent leur neuvième.
- **Liste de zapping du lecteur.** La ligne sous la télécommande, agrandie par tvOS, était coupée par le bord du panneau, son numéro avec ; la ligne du pied était coupée en son milieu contre les touches. La liste garde à ses côtés ce que la ligne gagne et ne montre que des lignes entières.
- **Réglages › Télécommande.** « Détecter une touche » et « Réinitialiser ce profil » n’avaient pas de fond : leurs noms se lisaient comme une seule ligne. Ce sont deux touches.
- **Studio d’apparence.** La dernière ligne des descriptions de la rangée passée au-dessus restait visible sous l’aperçu du thème : elle s’estompe.

Restent tels quels, vus et jugés voulus : la jaquette sélectionnée qui recouvre le bord de ses voisines (elles ne portent pas de texte), les noms tronqués sous les icônes du dock, les rangées de la fin d’une liste de réglages coupées par le bord de leur fenêtre, et les néons des fonds dessinés qui passent derrière un titre.

### Lot graphique : jaquette imprimée des titres sans image

Un titre sans image affichait une carte noire avec un petit symbole et son nom brut. Sa jaquette est maintenant **imprimée d’après son nom** (`SleevePrint`, `FluxIPTVMac/CatalogSleeveArtwork.swift`) : une encre parmi huit, que le même nom redonne toujours, le symbole de son genre en filigrane, son titre sans préfixe de langue ni année entre parenthèses, et son année (`TitleFacts.printed` et `TitleFacts.ink`, testés dans `TitleFactsTests`). Deux dégradés et deux textes, rien de plus à dessiner sur une Apple TV HD. Elle ne remplace pas l’attente d’une image qui existe : une couleur qui céderait la place à l’affiche une seconde plus tard ferait clignoter le tableau.

### Marges de l’écran : une mire, comme dans les jeux

« ca mord encore en bord d’ecran, faudrait pouvoir choisir dans option les marges ou carrement la mire par exemple comme dans les jeux » (David, 2/12 au soir, avec une photo de la Bravia de la chambre : l’image y est rognée sur les quatre bords, la colonne et la ligne du haut touchent le bord, le témoin du coin est coupé).

Beaucoup de téléviseurs montrent un peu moins que l’image qu’ils reçoivent, et de combien dépend de chacun : les marges du bureau (48 en haut, 36 sur les côtés, 28 en bas), plus étroites que celles de tvOS (60 et 80), ne conviennent pas à celui-là. Elles se règlent désormais **par téléviseur** :

- **Réglages › Graphismes › Marges de l’écran › « Régler avec la mire »** ouvre une mire sur toute l’image, bords compris (`ScreenCalibrationView`, Apple TV seulement). Elle montre le cadre que le bureau tiendra. On règle deux coins l’un après l’autre avec les quatre flèches, 4 points par appui : le coin haut gauche, puis le coin bas droit ; chacun emmène ses deux bords. OK passe au coin suivant puis enregistre ; Lecture/Pause redonne les valeurs d’origine ; Menu sort sans rien changer. Les quatre valeurs sont affichées sur la mire et dans les réglages.
- Les marges sont celles de l’appareil (`ScreenMargins`, cœur, testé ; clé `fluxiptv.screen.margins.v1`) : chaque bord va de 0 à 200 points en largeur et 130 en hauteur. Tout l’écran les suit aussitôt : le bureau, le guide, les lignes de la fiche d’une série, la jaquette agrandie. « Valeurs d’origine » apparaît dans les réglages dès qu’elles ont été changées.
- `FluxTelevisionMargins` ne savait que réduire les marges de tvOS ; il sait aussi les élargir.
- Un banc ne garde ces marges qu’en mémoire : le parcours `testTheTestCardSetsTheMarginsOfTheScreen` les règle, vérifie que l’écran s’y tient, que Menu ne change rien et que les réglages rendent les valeurs d’origine, sans rien laisser aux parcours suivants.

À savoir pour ce téléviseur : le réglage « Zone d’affichage » d’une Bravia (« Plein pixel » au lieu de « Normal » ou « +1 ») montre toute l’image et règle la question pour toutes les applications ; tvOS a aussi sa propre mire, dans Réglages › Vidéo et audio › Calibrer › Zoom et surbalayage. La mire de FLUX sert quand on ne veut ou ne peut pas toucher au téléviseur. Non essayé sur la Bravia au moment d’écrire ces lignes.

### Point ouvert : Menu juste après avoir décoché une section du dock

`testAFilmRecognizesAndRemovesItsDockSectionFavorite` échoue quand il est le premier parcours du banc complet (deux fois sur deux, sur `21ce2f6` puis `4cc30d5`) et réussit rejoué seul (deux fois sur deux). Les chronologies disent pourquoi : dans le banc complet, simulateur déjà chaud, Menu part 1,4 s après l’appui qui décoche « Raccourcis » dans « Favoris, listes et dock », et le panneau reste ouvert, la sélection toujours sur la ligne ; seul, simulateur froid, Menu part 2,5 s après et ferme le panneau. Un spectateur rapide peut donc voir Menu sans effet à cet instant et devoir appuyer une seconde fois. La cause n’est pas trouvée : sans touche réaffectée, le routeur des touches (`FluxRemoteKeys.began`) laisse Menu au système, et `onExitCommand` ferme le panneau quand il le reçoit ; reste à savoir ce qui retient l’appui pendant la seconde qui suit le changement du dock. Le parcours n’a pas été rejoué sur l’arbre du relais dans les conditions du banc complet : je ne sais pas si le défaut précède cette reprise.

### Chambre avec la liste de David : parcours, captures, et ce qu’elles ont montré (2 décembre au soir)

« teste avec ma playlist sur appletv chambre et capture » (David), puis, à la question posée, « Oui, installe par-dessus ». Le lot en cours a remplacé l’application personnelle de Chambre, sous le même identifiant : sa liste et ses réglages sont gardés. Elle affichait 0.9.40 (82), un paquet d’essai du 1ᵉʳ décembre (voir « Deux lignes de travail ») ; elle affiche 0.9.39 (81).

`testWalkTheInstalledApplicationAndCaptureIt` pilote l’application installée et la photographie : ouverture, accueil, Films, fiche d’un film, Séries, fiche d’une série, ses saisons, ses épisodes, Télévision, Réglages › Graphismes, mire. Il ne se joue que sur demande (`FLUX_UI_INSTALLED_APP` nomme l’application), ne suppose rien du dock de son propriétaire, ne lit rien de la liste et ne photographie jamais la page des sources. L’outil qui construit, installe, joue et sort les captures est hors dépôt (`work/claude-qa/chambre-perso.py`, journaux masqués).

Trois passages :

1. Échec. Le parcours cherchait Réglages sous `navigation-tab-settings` (c’est `navigation-settings`), a cru ne pas être sur l’accueil et a pressé Menu, qui en sort.
2. Quatorze captures, et **une erreur du pilote** : sa garde cherchait `media-detail-fullscreen`, que la fiche des séries ne porte pas, et il a validé une fois de trop. Le premier épisode d’une série a été lu environ huit secondes sur la ligne de David, et l’épisode est entré dans les récents de son dock. La garde lit maintenant `media-detail-play`, et le parcours ne valide plus rien sur une fiche de série. L’entrée se retire par un appui long sur sa vignette (« Retirer des récents du dock ») : à David de dire s’il veut que ce soit fait.
3. Après les correctifs ci-dessous : quinze captures, parcours réussi en 168 s.

Ce que la liste (58 224 films, 6 522 séries, 24 757 chaînes) a montré, et ce qui est corrigé :

- **L’ouverture.** L’application s’ouvrait sur le catalogue des films, « 0 films », « Chargement du catalogue… », pendant quelque vingt-cinq secondes, et Menu menait à l’accueil. La liste gardée est choisie pendant que l’application s’ouvre ; `onChange(of: library.selectedSourceID)` appelait alors `home()`, qui, malgré son nom, ouvre le catalogue. Sur Mac et Apple TV, le choix de la liste à l’ouverture ne quitte plus l’accueil, et la reprise du dernier endroit visité attend que sa section s’ouvre. L’accueil montre « Chargement de la liste… » et une barre dans une fenêtre du thème, d’abord sous le nom de la section, puis au milieu de l’écran et aux couleurs du thème, comme David l’avait demandé le 1ᵉʳ décembre (voir « Fusion des deux lignes ») : entre le nom et la barre des icônes, sur aucun des deux. La barre avance en six étapes pour un compte Xtream (liste choisie, compte vérifié, trois sections, index) et quatre pour une liste M3U (`IPTVLibrary.completedLoadSteps`, `XtreamClient.fetchCatalogSections(didLoadPart:)`). Mesuré sur Chambre : accueil à l’écran à la première capture, 4,6 s après le lancement ; les films, demandés aussitôt, se montrent 13 s plus tard.
- **Les noms d’épisodes.** Le fournisseur écrit « FR - WandaVision (2021) (US) - S01E01 - Filmé devant public » : sous chaque vignette le nom commençait pareil et sa fin, qui seule distingue les épisodes, était coupée. `TitleFacts.episodeTitle(_:series:)` retire le nom de la série (tel quel, sans son préfixe de langue, sans ce qui le suit entre parenthèses) et la place de l’épisode (« S01E01 », « 1x04 », « Saison 1 Épisode 6 », en tête ou en fin), et rend `nil` quand il ne reste rien : la fiche écrit alors « Épisode 2 ». Un nom qui commence comme sa série (« Lost and Found ») est gardé. La fiche n’écrit plus « E1 · » devant un nom dont le numéro est déjà à côté.
- **La fiche d’un film.** « Extrait du film » s’écrivait « Extrai… » : le décompte et ses secondes, à côté de la touche, prenaient sa place. Le décompte est une ligne au pied de la touche, qui se remplit jusqu’au départ de l’extrait.

Vu : la rangée du haut et celle du bas d’une grille étaient coupées parce que le tableau s’ouvrait sur le titre quitté, au milieu de la deuxième rangée ; Films et Séries s’ouvrent maintenant sur leur premier titre (voir « Fusion des deux lignes »). Laissé : l’Apple TV de David est réglée sur « Fluide » alors que « Qualité » y est conseillé (son réglage, non touché).

Non couvert : cette branche n’a pas de banc de l’ouverture à froid. La preuve du correctif est le passage sur Chambre.

### Fusion des deux lignes de travail parties de `5c71371`

Trouvé en cherchant pourquoi l’application de Chambre s’ouvrait autrement avant :

- `~/Projects/FluxIPTV` est sur cette même branche, à `5c71371`, avec **51 fichiers jamais commités** (47 modifiés, 4 nouveaux ; 2 166 lignes ajoutées, 1 266 retirées), écrits le 1ᵉʳ décembre entre 20 h 14 et 20 h 17. `web/version.json` y dit 0.9.41 (83). Les paquets d’essai 0.9.40 (82), celui que Chambre portait, et 0.9.41 (83) viennent de cette ligne. Ni l’un ni l’autre n’a été publié.
- Cette branche part du même `5c71371` et porte les commits du 1ᵉʳ décembre au soir (`74a5861` et suivants), puis ceux du 2 décembre.

Les deux lignes répondent aux mêmes demandes de David, celles du 1ᵉʳ décembre entre 19 h et 20 h, relues dans la mémoire des échanges : l’une dans le dossier de travail, l’autre par les agents lancés ensuite (« go economiser a fond tes tokens avec des agents »). David, le 2 décembre : « elle doit pas arriver sur film au lieu d’accueil / on avait dit que la liste charge avec barre progress sur accueil et reste sur accueil quand on lance l’app / go tout fusionner tout terminer tout commit push deploy », puis « oui tout go ».

Une fusion ligne à ligne ne tient pas : 19 fichiers en conflit, dont 52 endroits de `ContentView.swift`, et là où Git ne voit pas de conflit les deux lignes posent chacune leur grille continue, leur axe de défilement et leurs types (`CatalogScrollAxis` deux fois). La fusion est donc faite demande par demande, cette branche servant de base :

| Demande du 1ᵉʳ décembre (mots de David) | Cette branche | Repris de l’autre ligne |
|---|---|---|
| « pourquoi quand je le démarre sur appletv chambre il va direct dans films ? au lieu de rester à l’accueil ? » | absent | l’ouverture reste sur l’accueil ; quittée pour l’accueil du téléviseur pendant qu’elle montrait un catalogue ou une série, l’application revient sur le sien |
| « il fait une barre de progress de chargement de la liste au milieu de l’écran et puis il reste sur accueil », « barre dans le theme et couleurs choisies » | absent | la barre, au milieu de l’écran, dans une fenêtre du thème et à ses couleurs (`FluxWindowLook.progressColors`) ; sur le web et Android, une barre dans la fenêtre « Ouverture de la source… » (`sourceLoading`, progression de `loadXtream`) |
| « quand il charge le tableau film ou serie il doit rester sur le premier en haut a gauche pas en plein milieu de la seconde ligne a chaque fois » | reprenait le titre quitté | Films et Séries, ouverts par le dock ou depuis l’accueil, s’ouvrent sur leur premier titre ; la Télévision garde la chaîne quittée ; le retour d’une fiche garde sa jaquette ; Menu, qui revient à l’écran précédent comme le Précédent d’un navigateur, retrouve la section là où elle a été laissée |
| « rester appuyé sur valid […] sur une jaquette […] fait pop menu favoris » | présent | — |
| « pas de fleche suivante quand on est sur fiche film », « ni precedent » | présent | — |
| « dans reglage le changement de zone ne marche pas » | présent (`settingsHop`) | — |
| accès au dock sans descendre tout le tableau (« maintenir une touche ou autre ») | présent (direction maintenue, retour à la jaquette) | — |
| une seule page, flux continu ; choix du défilement vers le bas ou la droite ; bouton du résumé retiré | présent | — |
| configuration des touches des télécommandes | présent | — |

Laissé dans l’autre ligne, parce que cette branche a sa propre réalisation de la même chose : sa grille continue native et web (`web/catalog-grid.mjs`), son axe de défilement, ses retouches du pointeur et son filtre de recherche par paires de lettres. Son banc de l’ouverture à froid (`Tests/Native/TVHomeStartupTests.swift`, `scripts/test-tvos-home-startup.py`) n’est pas repris non plus : il demande une variante du générateur de cible que cette branche n’a pas.

L’autre ligne est gardée telle qu’elle a été trouvée dans la branche locale `ligne-a-20261201`, et le commit de fusion l’a pour second parent, sans prendre son arbre : l’historique dit d’où viennent les reprises. Rien n’a été modifié dans `~/Projects/FluxIPTV`.

Deux parcours gardent les reprises : `testFilmsAndSeriesOpenOnTheirFirstTitle` et `testLeftForTheTelevisionTheApplicationComesBackOnItsHomeScreen`. La barre de l’accueil n’a pas de parcours : elle se voit sur Chambre.

Deux défauts de la première reprise, trouvés avant la publication et corrigés :

- sur Chambre, les films, ouverts pendant que la liste chargeait encore, se replaçaient sur le titre quitté : la liste, une fois lue, rendait ce qu’elle avait gardé. L’intention d’ouvrir sur le premier titre est tenue jusqu’à la reprise (`opensFromTheTop`) et abandonnée au retour sur l’accueil ;
- au banc, `testMenuRetracesTheScreensLikeTheBackOfABrowser` : Menu, revenant aux films, n’y retrouvait plus le titre quitté. Le retour arrière passe par la même action que le dock ; il dit maintenant qu’il revient (`dockAction(_:returning:)`).

### Android : la mise à jour directe (demande du 2 décembre)

« et la maj de la version android aussi stp, et quand on fait update, ça peut pas update direct sans m’envoyer sur le site pour dl ? direct update et restart autonome / il check update au startup / ou pas, au cas ou je vire le site... / ca passera par le store apres pour les maj / la c la version beta quoi... » (David).

- **Ce qui existait** : l’application lit `https://flux.estrasse.fr/version.json` à l’ouverture, sept secondes au plus, et se tait si le site ne répond pas (`web/app.mjs`). Elle proposait un lien vers le site.
- **Ce qui est ajouté** : la fenêtre propose « Mettre à jour ». La page nomme la version annoncée (`window.prompt("flux-android-update-v1", …)`), jamais une adresse. L’application en déduit la seule adresse du paquet, `https://flux.estrasse.fr/telechargements/<version>/FLUX-Android.apk`, et celle de sa preuve, le `.sha256` que `deploy/web/preparer-mise-a-jour.py` écrit déjà à côté ; elle télécharge, compare l’empreinte, vérifie le nom du paquet et son numéro de build, puis le remet à l’installateur d’Android, qui refuse lui-même un paquet signé d’une autre clé (`UpdatePackage`, `UpdateAccess`, `UpdateReceiver`). La page écrit le téléchargement en pourcentage, puis l’installation ; en cas d’échec elle le dit et montre de nouveau le lien.
- **Si le site disparaît** : la vérification échoue en silence et rien n’est proposé. Un autre site sous le même nom ne pourrait rien installer : il lui faudrait la clé de signature.
- **Le magasin** : `FLUX_ANDROID_STORE=1 ports/android/build.sh` construit une édition sans les deux permissions (`REQUEST_INSTALL_PACKAGES`, `UPDATE_PACKAGES_WITHOUT_USER_ACTION`) ni le récepteur, où la page garde son lien. Vérifié sur les deux paquets construits.

Éprouvé sur l’émulateur Android 15 (API 35), avec deux paquets d’essai signés d’une clé jetable et servis sur la boucle locale (seule différence avec le paquet réel : l’adresse et HTTP au lieu de HTTPS) :

- la fenêtre s’ouvre au lancement, « Mettre à jour » télécharge la preuve puis le paquet ;
- la première fois, Android refuse (« n’est pas autorisé à installer des applications inconnues depuis cette source ») et mène au réglage où FLUX s’autorise, une fois pour toutes ; l’annulation ramène à la fenêtre, qui dit l’échec et propose de recommencer ;
- l’autorisation donnée, la mise à jour s’installe **sans aucune confirmation** (81 → 999, mesuré) ;
- **la relance automatique est refusée** : Android 10 et suivants interdisent à une application sans écran d’en ouvrir un (« Background activity launch blocked », lu dans le journal du système), que la demande vienne de l’application ou d’une alarme du système, essayée aussi. L’application se ferme et se rouvre à la main. Jusqu’à Android 9, cette règle n’existe pas et `UpdateReceiver` la rouvre. La seule voie sur Android 10 et suivants serait une seconde autorisation (« superposition aux autres applications »), non retenue.

Avant Android 12, Android demande une confirmation à chaque mise à jour. Rien de cela n’a été essayé sur un téléviseur Android réel ; l’essai de bout en bout avec le vrai site ne sera possible qu’à la version qui suivra la première version publiée avec ce mécanisme.

## 2 décembre · Dock, marges du téléviseur et retour de lecture

Sur Mac et Apple TV, le premier démarrage affiche le dock sous la colonne gauche. Les préférences déjà enregistrées gardent leur priorité. Un second emplacement compact, « Au-dessus de la colonne », s’aligne sur la recherche. Le panneau des films, séries ou chaînes peut occuper toute la hauteur à côté d’un dock compact ou latéral. Dans les écrans de navigation, le témoin de zone et la touche associée se placent dans le coin supérieur droit. Un dock visible sur le bord droit les décale vers la gauche. David a précisé que le témoin devait disparaître sur la vidéo. La lecture d’un film, d’un épisode ou du direct, y compris en pause, libère donc le coin. Ouvrir le Guide TV ou revenir à la fiche rétablit le repère.

La photo de la Bravia de Chambre montre le contour des commandes et des jaquettes au ras du cadre. Le premier essai ajoute huit points sur chaque bord. Après observation du champ de recherche sur la dalle, le retrait supérieur passe de 32 à 48 points. Les côtés restent à 36 points et le bas à 28. Le retrait est propre aux commandes et aux panneaux. Le fond et l’image du lecteur continuent de remplir l’écran.

Les fiches plein écran gardent le titre ouvert. Les commandes pour changer de film ont été retirées. Les saisons, les épisodes, les pages du synopsis et les crédits restent accessibles. Le passage de la fiche au lecteur conserve le catalogue en arrière-plan. Retour retrouve directement la fiche ouverte, puis la jaquette et sa position de défilement. Les mêmes clés de préférences, la position du dock sur l’accueil et la présentation tactile sont conservées.

### Fluidité et mémoire à qualité maximale

- **Guide des programmes.** Le guide utilise les positions déjà indexées du catalogue et s’arrête au dernier programme du créneau affiché. Sur le M5 en compilation optimisée, 300 déplacements vers la fin de 12 000 chaînes demandent 0,03 ms au lieu de 160,25 ms. Sur 8 000 fenêtres de deux heures, les lectures de programmes prennent 2,82 ms au lieu de 57,82 ms. Les résultats des deux algorithmes ont été comparés sur chaque lot. Ces mesures concernent les recherches de données.
- **Direct avec retour arrière.** Le tampon MPEG-TS retire les points de reprise périmés en tête de liste. Ses repères sont ordonnés à la fois en octets et en temps. Sur le M5, les trois passages appariés avec la même capacité, les mêmes paquets et la même durée de rétention prennent 0,359–0,373 s avant et 0,018–0,025 s après. La fenêtre lisible, le point de reprise et les tables PAT/PMT sont identiques. Le banc natif du lecteur repasse avec les deux moteurs, en vérifiant les images et le son jusqu’à la reprise après erreur.
- **Images.** La réception HTTP vérifie la limite de 8 Mio pendant le transfert. Sur quatre réponses synthétiques de 32 Mio, le pic RSS mesuré sur Mac passe de 204,5 à 46,45 Mio. Les packs du dock se décodent hors du fil principal et libèrent leur cache sous pression mémoire. Les empreintes RGBA et les dimensions de 150 icônes et dix plaques sont identiques avant et après correction.
- **Rendu du catalogue.** Sur le simulateur, trois déplacements dans une rangée visible ne redessinent aucune jaquette. Sur le parcours de vingt déplacements répété trois fois dans 58 093 films, le témoin de zone cesse de reconstruire les identifiants de la colonne. Les 52 reconstructions attribuées au témoin ont disparu.

## 2 décembre · Démarrage du guide sur simulateur Intel

Sur `22b4852`, Xcode 26.3 compile le banc et le parcours Accueil → Guide réussit en 59,542 s. Les deux parcours avec le média local perdent leur processus avant le premier appui. Le journal système de tvOS 26.5 consigne un SIGBUS du processus de test, 14,188 s après son lancement. Le même média et les trois parcours passent sur Chambre. La cause du signal sur Intel reste à confirmer. [Exécution et diagnostics Xcode](https://github.com/M4D135/FluxIPTV/actions/runs/46887312225)

La peinture de la pile est désormais réservée au banc qui la mesure. Ses seuils de 512 Kio sur ARM et 768 Kio sur Intel sont conservés. Une perte de processus au démarrage du guide déclenche une reproduction sous LLDB sur le simulateur du job afin de recueillir les piles avant son retrait.

## 2 décembre · Guide TV et bandeau du direct sur Apple TV et Mac

Le Guide TV occupe l’écran et présente deux heures de programmes. Il est accessible depuis l’accueil, la colonne Télévision et le bandeau du direct. La télécommande parcourt les chaînes verticalement et les émissions horizontalement. Un appui ouvre les détails. Menu retrouve la cellule exacte, puis le contrôle qui avait ouvert le guide. En direct, Droite ouvre les programmes, OK affiche le synopsis paginé. Le son et l’image continuent pendant la consultation.

La grille et le bandeau affichent les logos déclarés dans M3U ou Xtream et les initiales en l’absence de visuel. Le fournisseur peut déclarer une adresse XMLTV dans la playlist. Pour Xtream, FLUX sait construire l’adresse du guide. Une adresse explicite peut aussi être indiquée pour chaque source. Le téléchargement prend en charge XMLTV et gzip, l’heure locale, les traductions et les chaînes sans programme. Le cache est lié à la source, à son adresse et à la langue.

- **Apple TV Chambre.** Le guide d’iPlayTV a servi de référence de navigation sur l’appareil. Le banc FLUX utilise 13 chaînes fictives, des logos locaux, 35 émissions et une mire animée. Les tests à la télécommande ont parcouru deux chaînes au même horaire, puis ouvert et refermé une fiche en retrouvant l’émission et l’entrée du catalogue. Le même objet AVPlayerItem a continué de lire la vidéo sous les panneaux. Les deux parcours ont réussi ensemble en 74,663 s. Depuis l’accueil, le test physique complémentaire part de Films, monte sur Guide TV, ouvre la grille, revient au bouton puis redescend sur Films en 21,022 s.
- **Dimensions à 1920 × 1080.** Sur Chambre, le bandeau de changement de chaîne fait 1215 × 166 points, le panneau de consultation 1148 × 350 et sa carte environ 1012 × 228. La géométrie a été comparée sur des programmes courts et longs, sur les pages du synopsis et sur une chaîne sans horaire. Dans la fenêtre du banc Mac, le panneau mesure 861 × 262,5 points et sa carte 759,5 × 171,5.
- **Mac et données.** Les quatre flèches du clavier, Entrée puis deux appuis sur Échap ont été vérifiés dans une fenêtre AppKit. Les 309 tests Swift passent, dont la lecture du XMLTV compressé en gzip. Le banc réseau natif vérifie la réception par morceaux, l’annulation, les erreurs, les limites de taille, l’isolation et l’expiration du cache. Les déclarations de 158 fichiers Swift passent le contrôle du dépôt.
- **Décodeur de l’édition tvOS payante.** La [reconstruction VideoLAN](https://github.com/M4D135/FluxIPTV/actions/runs/46869072710) fournit le SDK tar.gz de SHA-256 `a36d2c8e07ca3d421a1441fda5bcd021ffb6939d252f2509345096ec2e218ed9`. Le banc a vérifié l’UUID du framework embarqué, effectué 7 mesures AVPlayer et 8 VLC sur chacun des deux appareils, puis reconnu « FLUX SUBTITLE 742 » dans une capture de chaque écran. Les deux parcours incluent un 404 et la reprise avec le même contrôleur. Journaux SHA-256 de Chambre `1e9b2a72d45cbbd45823e5624bcdd46cf71d4205eef7a21f995a1d44f76693c8` et de Séjour `b5e985db910203656c32095f618dd4ec7217b30038c590e9c25247c0d4591069`. Les applications personnelles ont été conservées.

Les contrôles d’archive de `ec95535` passent pour macOS universel (arm64 et x86_64) et tvOS arm64 avec le décodeur interne, en 0.9.39 (81). SHA-256 des exécutables avant signature, Mac `bc1e264032c5d747f97fa9a49592e0ea2ad9f7b2ccf44be7cb414874da85c787` et Apple TV `12b785a2ba5e93e5d5957c57ed057739841f5d37bb546aa47a8276df7ae05837`. Le paquet Mac remis pour essai a passé le contrôle des droits du bac à sable, la vérification stricte de signature ad hoc et le contrôle du ZIP (SHA-256 `66014a7e4265a781ef24ebdae106d89fff618344d27a927482a5d0d9abc92e1e`). Sur Mac, Haut, Entrée, Droite, Échap et Bas ont également validé le parcours complet depuis l’accueil et la restitution du focus.

## 2 décembre · qualification de la reprise sur Mac et diagnostic des campagnes Apple

Point de départ vérifié sur GitHub et dans un clone propre de `work/fluxiptv-web` :
`f66fbd5650c9cd3cec314f4d01e907cedd1f057e` (arbre `87e8cd7`). Les deux projets
Xcode, le générateur et les configurations Web et Android indiquent 0.9.39 (81).

- **Lecture sur Mac physique**. Sur M5, macOS 27.2.1, Xcode 27.2, `bash scripts/test-playback-resume.sh --engine all` réussit sur `f66fbd5`. Le format OpenGL accéléré, le contexte et `makeCurrent` réussissent. Chacun des six parcours AVPlayer donne trois images distinctes et neuf blocs PCM. Les six parcours VLC passent aussi. Après le 404, le film affiche 6 → 13 images et l’audio décodé avance de 4 → 6 blocs, puis le direct affiche 0 → 5 images et 0 → 4 blocs audio. Le flux fournisseur d’origine reste inconnu.
- **Banc renforcé**. `Tests/Native/PlaybackResumeSmoke.swift` (blob `e6e5489f6174156bc2ae1fabdd16606ae08e303f`) exige désormais la livraison des arrêts aux deux anciens décodeurs pendant le film suivant. Le même contrôleur lit ensuite un épisode en plein écran puis en fenêtre et une chaîne. Une variante audio seule exerce les deux tentatives VLC matériel/logiciel avant la reprise de la variante vidéo à 65,067 s. Sur le même M5, `--engine all` réussit avec 8 mesures AVPlayer et 9 VLC. Empreinte SHA-256 du journal `6327a17a37664d5ff660030ae84293482a388e85ce81057690b5d2b504330a5c`. David a confirmé que les deux Apple TV ont présenté l’écran noir. Le moteur de l’incident reste inconnu.
- **Cœur**. Sur le même clone, `swift test` réussit (303 tests), `bash scripts/check-state-declarations.sh` vérifie 152 fichiers, puis `python3 scripts/generate-xcodeproj.py` reproduit les deux projets suivis sans différence.
- **Interface Mac**. Dans la [campagne du lecteur](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968/job/143036132756), l’archive `15547823613` contient 72 PNG de référence avant l’échéance globale de 420 s, jusqu’à `home-more.png` à 22:48:18 UTC. Les écritures ont continué après le contrôle des 12 icônes et 55 points de dégagement. La capture `catalog-films-pages.png` manque. L’[ancien job Mac](https://github.com/M4D135/FluxIPTV/actions/runs/46750211984/job/143011184202) avait terminé avec 81 captures et la recherche native en environ 385 s. Les dates des PNG renseignent la progression réelle malgré les sorties groupées du journal.
- **Interface tvOS**. Comparaison des [journaux récents](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968/job/143036132802) avec le [job précédent](https://github.com/M4D135/FluxIPTV/actions/runs/46750211984/job/143011184148) : 21 méthodes avec assertion en échec contre 20, dont 20 communes. Le test supplémentaire de la fiche série atteint « Favorites » au lieu de « Favoris ». Les deux campagnes sont interrompues avant la finalisation du résultat XCTest. Les artefacts [texte](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968/artifacts/15557130018), [navigation](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968/artifacts/15556656034) et [complet](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968/artifacts/15554989839) portent sur `004565d`. Les parcours locaux utilisent un simulateur isolé.

### Distribution macOS et Apple TV

David a retenu deux achats séparés le 2 décembre. Les identifiants existants sont conservés. Le projet Store généré exclut le canal de mise à jour directe sur Apple TV, les clés Sparkle et l’exception de bac à sable de l’installateur sur Mac. Les archives préliminaires Release 0.9.39 (81), sans signature de distribution, ont été construites avec Xcode 27.2 en n’autorisant que les versions du verrou SwiftPM. Les binaires VLCKit embarquent des composants de chiffrement. La valeur qui supposait le seul usage des services cryptographiques du système a été retirée des Info.plist.

La politique accessible dans Réglages › Bibliothèque est la copie du document public. Un parcours XCUIRemote sous tvOS 27.2 a ouvert « Sources et stockage », fermé avec Menu et vérifié le retour du focus au bouton. Réglages › Diagnostic crédite les données de TVmaze. La [liste d’essai](https://raw.githubusercontent.com/M4D135/FluxIPTV/9a7b26ca21603807d3db2843947c176b3329102f/docs/demo-review.m3u) contient un film synthétique sans piste son. Vérifications indépendantes par téléchargement anonyme, import avec le parseur M3U du produit et décodage AVFoundation de trois images différentes sur 120 s. Les éléments encore à qualifier pour la distribution figurent dans [le dossier App Store](docs/APP-STORE.md).

### Fiches et commandes Web

Sur écran étroit, le CSS masquait les commandes de la série avec son aperçu. Sur un film à 320 × 568, les crédits interceptaient le clic sur Favoris. `web/style.css` rend les commandes de l’épisode visibles et réserve la hauteur nécessaire à chaque ligne de la fiche film. `web/tv-navigation.mjs` lie Droite/Gauche entre les deux commandes. `web/app.mjs` sélectionne l’épisode au mouvement effectif du pointeur pour conserver le premier épisode lors d’un changement de saison au clavier. Le smoke `continuous-grid-browser-smoke.mjs` rejoue ces régressions. Les deux bundles TV ont été régénérés par le script du dépôt.

Sur Mac M5, Node 24.18 et Chromium 158, 34 tests Node réussis dont les trois du pont Android, ainsi que les tests JVM `HttpSourceTest` et `MediaSourceTest`. Le smoke des 30 037 titres passe en continu sur les deux axes. À 320 et 390 px, film et série acceptent l’ajout et le retrait et conservent les deux commandes accessibles dans l’ordre attendu. Les appuis longs souris/tactile ouvrent les listes sur les trois types de cartes et consomment le relâchement. Le même élément vidéo Chromium reprend après un 404 avec au moins trois images distinctes et un pic PCM de 0,25 à 0,26 par lecture. Les tests de navigateur et du pont ne qualifient pas un téléviseur Android ou webOS physique.

La [CI Desktop de `5f1b866`](https://github.com/M4D135/FluxIPTV/actions/runs/46840627671) a réussi sur Windows 2025 et Ubuntu 24.04, y compris la construction des paquets et le smoke de l’application extraite ou installée.

Le correctif tactile additionnel `3fbaab5` consomme le relâchement après l’ouverture des listes par appui long. La [CI Desktop après ce correctif](https://github.com/M4D135/FluxIPTV/actions/runs/46848431074) a réussi.

### Délais de rendu et résultats XCTest

- Sur `004565d`, la dernière image Mac s’écrit encore une seconde avant le délai global de 420 s. L’ancien job complet avait atteint le même écran après 337 s. L’attente globale masquait aussi les erreurs déjà collectées. Le banc suit désormais la préparation, chaque image et chaque recherche individuellement. Les intervalles observés entre deux PNG atteignaient 30 s. La garde de 60 s s’applique à une seule étape, et le workflow conserve son plafond de 20 minutes. Les assertions portent toujours sur les rectangles, la sélection, le focus et les images.
- Sur M5, le pointeur matériel immobile était à l’intérieur de la fenêtre lors de son ouverture. `onContinuousHover` basculait le direct du bandeau vers les commandes avant la première flèche (`cinema-controls` → `player-back` → `zap-list`). La position réelle est mémorisée à l’entrée dans le direct ; la première notification à position identique laisse les flèches changer de chaîne. `keys-zap` atteint ensuite `fixture-live-1` en gardant `cinema-controls`. Une mise en veille écran à 09:32:30 (heure de Paris, `pmset -g log`) a par ailleurs rendu noirs les PNG WindowServer alors que les caches de vue montraient les interfaces. Le script garde l’écran actif uniquement pendant la capture avec `caffeinate -d`.
- Sur tvOS Intel, du début d’un scénario au début du suivant (lancement, rapport, capture compris), les trois configurations de grand catalogue ont pris 34,9 / 23,4 / 33,6 s dans l’ancien job réussi pour ces images, puis 40,6 / 44,6 / 38,4 s dans le job qui manque ces trois rapports. Le délai externe commençait avant l’indexation de la fixture et pouvait couper l’observation native avant son propre rapport d’échec. La cause de chaque dépassement historique n’est pas récupérable dans les journaux de processus vides. Chaque lancement a désormais un identifiant unique, une trace de préparation et deux attentes bornées. L’entrée dans l’observation ne vaut jamais réussite. Sur le simulateur 27.2 du M5, `FLUX_TVOS_CAPTURES='welcome movies-many movies-many-lean folds-column-movie:movies-many' bash scripts/test-tvos-catalog-ui.sh` réalise les quatre captures 1920 × 1080. Préparation mesurée à 1–2 s, observation à 3–4 s ; le bouton d’accueil et le focus ont le même rectangle de 353 × 81 pt. La largeur minimale tvOS garantit aussi la cible avec un libellé plus court.
- Le workflow général conserve toutes les captures sur la destination tvOS et répartit les 67 méthodes XCUIRemote sur trois jobs indépendants. L’exécution locale de la sélection YAML confirme 23/22/22 méthodes sans doublon ni omission ; le workflow ciblé garde ses 19 méthodes. Les sept mesures optionnelles gardent leurs conditions habituelles. Chaque groupe finalise et exporte son propre résultat ; chaque assertion échouée fait toujours échouer son groupe.

Le [job Mac sur Intel](https://github.com/M4D135/FluxIPTV/actions/runs/46842947194) a terminé le catalogue sur `c53a51f`. Sur M5, le banc qui envoie directement les mouvements synthétiques tombait parfois sur zéro zone de suivi, alors que le point appartenait au rectangle de vue. Une sonde de la classe AppKit réelle reproduit 0 puis 1 récepteur après mise à jour des tracking areas. `15d49ac` synchronise ces zones avant l’événement. Sur l’arbre isolé `9a7b26c` avec le fichier exact de `15d49ac`, le script catalogue termine en 328,99 s, 81 captures / 162 PNG, étape la plus lente 8,82 s. Le survol atteint 4 rangées de chaînes et 2 rangées de films avec un récepteur unique, le dock montre 12 icônes avec 56 pt de dégagement et les 3 recherches natives passent. SHA-256 du journal : `e4b71a3cfc5475c401622f65e770e907b55e4d54551465159213137d9975af69`.

### Navigation tvOS — reprise des 21 assertions distinctes

Les journaux de XCTest ont été comparés par nom de méthode. Chaque ligne ci-dessous a ensuite une fin de test réussie sur Apple TV Simulator 27.2 (M5) avec XCUIRemote. La dernière colonne identifie un lot de la campagne locale. La fixture impose la langue du système et de FLUX pour conserver les assertions françaises exactes.

| Test de la campagne `004565d` | Échec examiné et contrôle exercé | Lot XCTest réussi |
|---|---|---|
| `testAFilmRecognizesAndRemovesItsDockSectionFavorite` | Libellé français exact du statut favori du dock. | `french` |
| `testAFilmRecognizesAndRemovesItsNestedDockFavorite` | Même statut après ouverture du dossier imbriqué. | `navigation` |
| `testBackHeldGoesStraightToTheHomeScreen` | Libellé Retour en français et appui long vers l’accueil. | `french` |
| `testContinuousChannelsKeepTheirColumnAfterSidebarChanges` | Le trajet vers le repli de colonne passe par l’en-tête Accueil. | `fixes` |
| `testCountryChangeReopenAndMenuPreservesSelection` | Libellé Pays et ponctuation française à la réouverture. | `navigation` |
| `testDockShortcutsOfASeriesOpenItsSeasonsAndItsEpisodes` | Le dock range les raccourcis excédentaires dans Autres raccourcis. Le parcours y ouvre la saison puis l’épisode. | `fixes` |
| `testFailedSourceReconnectHighlightFollowsRemoteFocus` | La première destination de la colonne est l’en-tête Retour/Accueil. Le parcours rejoint ensuite le sélecteur de pays. | `navigation` |
| `testFilmFicheHoldsTheRemoteAndGivesItBack` | Le bouton Favoris de la fiche film est contrôlé dans la langue effective de la fixture. | `french` |
| `testHeldDirectionVisitsDockAndReturnsToOriginalCover` | Retour à la jaquette d’origine puis appui long ouvrant son menu. | `geometry` |
| `testHoldingFavoriteAddsOnlyToGeneralFavorites` | Le parcours distingue le libellé français et l’état ajouté. | `navigation` |
| `testHorizontalCataloguesCrossFormerPagesInBothDirections` | Le défilement programmatique horizontal et celui du focus UIKit se disputaient la destination. Focus vérifié au-delà du titre 64 dans les deux sens. | `fixes` |
| `testPlayerPanelsKeepTheRemoteWhileAStreamPlays` | Le panneau « Profils réseau » est vérifié dans la langue de la fixture. | `french` |
| `testRestoredChannelCanLoseAndRegainRemoteFocus` | Le libellé Pays emploie la ponctuation française. | `french` |
| `testSavedFilmOffersResumeRestartAndCancel` | Les trois actions du dialogue de reprise sont vérifiées en français. | `french` |
| `testSeriesFicheColumnsOpenOnWhatIsSelected` | Libellé « Favoris » sur la fiche série. Seul cas supplémentaire par rapport à la campagne précédente. | `french` |
| `testSeriesFicheDefaultsToFirstEpisodeAndChangesSeason` | Valeur d’accessibilité « Sélectionnée » pour la saison ouverte. | `french` |
| `testTheCinemaSidebarStaysVisibleWhileBrowsing` | Valeur « Sélectionné » et présence de la colonne. | `navigation` |
| `testTheDockKeepsShortcutsAndOpensItsFolder` | Lecture/Pause rejoint la zone du dock depuis le catalogue. | `fixes` |
| `testTheFilmTrailerPlaysAndReducesToTheCompleteDescription` | Extrait local au format 16:9, mesuré 1106 × 622 ; la fiche donne accès aux huit pages de texte. Contrôle du dernier fragment dans la vue native. | `geometry` |
| `testThePointerChoosesTheLanguagesOverThePicture` | État « Sélectionnée » de la piste confirmée au pointeur. | `navigation` |
| `testThemedCatalogueRaisesMovieAndChannelOverNeighbours` | Le seuil de 100 porte sur la zone vraiment recouverte. La partie exposée du numéro voisin doit rester visible. | `geometry` |

Dans `654a39a`, UIKit garde la main sur le défilement d’une jaquette déjà focalisée. Les films regagnent leur rangée verticale sur quatorze rangées dans chaque sens, et les catalogues franchissent les anciennes pages sur les deux axes. Quand le placement du premier titre accaparait 0,75 s, le chronomètre d’une touche réaffectée partait trop tard : sur un maintien de 1,1 s la répétition ne se produisait pas. Son échéance suit maintenant l’enfoncement réel. Après trois changements d’axe, Lecture/Pause réaffecté à Droite mène du film 1 au film 5 et les déplacements inverses repassent par chaque colonne. Les 61 méthodes fonctionnelles sur 68 ont chacune réussi dans les lots locaux successifs sous tvOS 27.2 ; les 7 mesures de performance sont optionnelles. Les trois groupes CI correspondent désormais à 23/23/22.

Sur une configuration système en anglais (`en-US`, `en_US`), la fixture française a aussi passé les cinq vérifications linguistiques. Un parcours de Réglages désactivait la reprise pour la prochaine app de test. L’enchaînement réel Réglages (18,469 s), puis choix Reprendre à 1:04 / Lire depuis le début / Annuler (7,239 s), passe après activation explicite de la reprise à la préparation de cette fixture. Les huit cas du lot grilles/reprise ont ainsi chacun réussi sur ce système. [Exécution Intel complète sur l’arbre de navigation](https://github.com/M4D135/FluxIPTV/actions/runs/46852944140)

### Décision sur le SDK de l’édition Apple TV payante

L’archive de `654a39a` confirme la présence du framework macOS universel et de la tranche tvOS arm64. La politique et la licence dans les deux apps correspondent aux fichiers versionnés. SHA-256 des exécutables Release de ces archives locales, sans identité de distribution : Mac `e608213ebde50281ca860b1ca131d2dc3926f7d94226220f7843d5831814e1dc`, Apple TV `033505d5430eae6ea62b6ba46a9ad3a1c268345928256966ae478960834acae6`. Le Mac passe le contrôle d’archive. Sur tvOS, la bibliothèque officielle échoue au contrôle par composant décrit dans [le dossier App Store](docs/APP-STORE.md). Le manifeste de l’app a un usage propre et vérifié de la capacité libre avant écriture du tampon dans `LiveTransportBuffer.swift`.

Le Mach-O tvOS officiel et son dSYM partagent l’UUID `6401751E-DF73-3E2E-9713-8F7E26D09CF2`. Les deux appels à `fstatfs` se trouvent dans FileOpen et FileControl de libVLC et ne lisent que le drapeau local/distant du volume. Les sources sont celles de VLCKit `7f98c70f`, base libVLC `f7caf792` et douze patches. Le binaire indique `d107c01fbc804b91353b7ef8c51b8ef6459df0e4` après application des patches. Les dépendances précompilées en cache local ne contiennent pas les objets d’édition de liens. David a retenu la reconstruction à partir des sources en conservant VLC. La distribution du binaire officiel et la qualification de la reconstruction sont deux états distincts.

Dans `515bbdb` la cible de vente tvOS lie son XCFramework local et le banc séparé accepte `--store-decoder`. Sur le SDK 27.2, une archive tvOS et un build du banc ont exercé ce lien avec l’ancienne tranche comme témoin ; son UUID et son rejet sont conservés. Dans `9794f38`, l’option `--mac-tv-only` donne exactement les deux schémas de vente et ne résout aucun paquet iOS. La nouvelle archive Mac a passé le contrôle avec le framework tvOS absent ; SHA-256 de son exécutable universel `1b7bd45071f8535c81416233d453a30ac9db1a4345d3ae09f82d1e481d36fa52`. Les 303 tests du cœur réussissent et la garde syntaxique vérifie 153 fichiers.

Le banc autonome dispose d’un argument `--subtitle-capture` pour qualifier les modifications des fontes. La piste ASS séparée a été essayée avec le décodeur officiel sur tvOS Simulator 27.2 : la sélection de piste réussit et Vision lit réellement « FLUX SUBTITLE 742 » dans la capture du simulateur à 00:00:02.017. La séquence complète de reprise réussit ensuite. Ce témoin précède la mesure du framework reconstruit.

La [compilation du décodeur FLUX pour Apple TV](https://github.com/M4D135/FluxIPTV/actions/runs/46858685917) est partie de `e23d401`. `bash scripts/build-store-tv-decoder.sh --prepare-only <répertoire-vide>` a récupéré les deux SHA publics et produit l’arbre libVLC corrigé `ecdad67ae05698efd8165ecbead68bcea4a70695`. Les sources appliquent les 12 patches du wrapper puis ceux du module fichier, des fontes et du lecteur XML. Le manifeste propre au framework (SHA-256 `87789e31cce8c58223219f4a7e7ab457587ae22fc540f6024a7ad5ac6a18d4ce`) décrit `VLCParams` et les fichiers du conteneur. Le SDK officiel a échoué au contrôle négatif sur les deux appels à fstatfs, trois appels OpenCV à l’horloge et trois appels des bibliothèques de fontes identifiés via son dSYM. Les unités sources modifiées ont compilé sur device et simulateur ; la qualification de l’archive reconstruite exige son propre résultat de compilation et ses propres mesures. [Justification par composant](vendor/vlckit-tvos/CONFIDENTIALITE-DU-DECODEUR.md)

GitHub a clos le premier job de reconstruction après 15 minutes sans lui attribuer de machine (« The job was not acquired by Runner of type hosted even after multiple attempts », capacité macOS arm64). Aucune commande de build n’y a été exécutée. Le workflow utilise maintenant le pool Intel qui a attribué les trois machines de navigation, avec le même Xcode 26.3 et la même cible de compilation tvOS arm64.

La [deuxième campagne de reconstruction](https://github.com/M4D135/FluxIPTV/actions/runs/46861500811) a effectivement exécuté le checkout et le relevé d’environnement sur Intel, puis est entrée dans la construction du SDK. Dans le [groupe 0 de navigation Intel](https://github.com/M4D135/FluxIPTV/actions/runs/46852944140/job/143362078855), les deux essais du retour depuis Pays ont laissé le focus sur Retour alors que le filtre Espagne restait enregistré et que la commande Pays était montée.

La fermeture sur tvOS réutilise désormais la restitution native `holdRemote(on: "countries")` jusqu’à ce que le bouton Pays reçoive le focus, avec les mêmes conditions d’écran. Le parcours local inchangé passe en 38,640 s sur tvOS 27.2 : Espagne est sélectionnée, les deux fermetures rendent la télécommande à Pays, et Retour à la racine sort de l’app. Le workflow ciblé accepte un ou plusieurs noms XCTest pour vérifier les différences du runner Intel sur une seule machine.

La première exécution Intel de la reconstruction a téléchargé et contrôlé les sources. Elle a échoué après 11 min 48 pendant la compilation des contributions : GNU make 3.81 de Xcode a perdu le canal de partage de ses tâches avec Ninja. Le journal indique `read jobs pipe: Resource temporarily unavailable` ; le disque du runner disposait de 136 Gio. Un sous-make suivi de Python puis du même Ninja Kitware reproduit la perte du canal sur le M5. Avec GNU make 4.4.1 installé dans le répertoire temporaire et sa FIFO, le banc réussit. La recette vérifie l’empreinte du tarball GNU et utilise désormais ce make pour les étapes VideoLAN.

Le [build avec la FIFO](https://github.com/M4D135/FluxIPTV/actions/runs/46864179960) a dépassé libdvbpsi. La génération de LAME échouait ensuite sur la macro non résolue `PKG_CHECK_MODULES(SNDFILE, …)`. Dans `3ca34e1`, aclocal reçoit le fichier `pkg.m4` de la version déjà épinglée et contrôlée en SHA-512 par VLC. Avec le même LAME 3.100 sur M5, le configure échoue sans la macro et construit `libmp3lame.a` pour tvOS arm64 avec elle. Le [build du SDK complet](https://github.com/M4D135/FluxIPTV/actions/runs/46869072710) vérifie ensuite les dépendances ensemble.

### Interface des éditions Mac et Apple TV

La [campagne Intel sous Xcode 26.3](https://github.com/M4D135/FluxIPTV/actions/runs/46852944140) a achevé ses trois groupes. Sur 68 méthodes, 57 ont réussi après les répétitions XCTest, 4 ont échoué et 7 mesures de performance étaient facultatives. La fiche film a échoué puis réussi. Les problèmes reproductibles concernaient le retour du sélecteur de pays, les deux galeries et le changement d’axe. Dans `edd313e` et `da81649`, le retour du focus est explicite et le défilement garde la rangée à l’écran. Un blocage de la boucle UI de 1,4 s reproduisait la perte d’une répétition sur un appui physique de 1,1 s. La correction utilise la durée mesurée par UIKit. Les cinq parcours ont depuis réussi localement sur tvOS 27.2.

Le sélecteur de pays distingue maintenant la ligne qui a le focus des pays cochés. « Tous les pays » réinitialise la sélection et la loupe filtre les noms et codes du catalogue. Le premier lancement garde Palmarès et met « Charger une liste » au premier plan. Sur un catalogue chargé, l’accueil affiche le nom de la source et l’heure au-dessus du fond choisi. La commande `FLUX_TVOS_CAPTURES='country-picker welcome home settings settings-appearance' bash scripts/test-tvos-catalog-ui.sh` a produit les cinq vues natives en 1920 × 1080 sous tvOS 27.2 et validé leurs points de contrôle.

Les changements d’interface sont réunis dans `12db117` sur `work/fluxiptv-web`. Les fiches film et série de `64e13f4` conservent le grand bouton Favoris à droite de Lecture. Sur Mac, le défilement d’une saison sous un pointeur immobile pouvait remplacer l’épisode restauré ; les captures affichent désormais S12E15 sur les deux plateformes. Sur tvOS 27.0, les parcours natifs de retour de fiche, de choix de saison/épisode et de consultation des films voisins et crédits ont réussi. Les cinq captures des réglages dans `d91452e` couvrent Sources, Apparence, Dock, Graphismes et Télécommande sur Mac.

Sur tvOS 27.2, `testCountrySearchFiltersAndRestoresSelection` saisit « Esp » dans le clavier du système, vérifie le résultat unique, active Espagne, retrouve les chaînes espagnoles et rouvre le filtre sur Espagne. Ce parcours et la sélection multiple avec retour Menu ont réussi en 88,0 s. La [validation ciblée sur Intel](https://github.com/M4D135/FluxIPTV/actions/runs/46871633790) sur `12db117` est terminée. Les 6 parcours passent, avec 0 échec en 920,393 s. Elle couvre ces deux cas, les deux galeries, le changement d’axe et le retour de fiche. [Journaux XCTest](https://github.com/M4D135/FluxIPTV/actions/runs/46871633790/artifacts/15599287990). Sur M5, `swift test` réussit avec 303 tests, les déclarations de 153 fichiers Swift sont valides et le générateur reproduit les deux projets suivis.

Sur Mac, `FLUX_CATALOG_UI_ONLY=country-search.png bash scripts/test-catalog-ui.sh` a tapé dans le champ AppKit de production. Les cas couvrent un code ISO, un fragment de nom, « etats » pour « États-Unis », l’absence de correspondance et l’effacement avec France toujours cochée. La fenêtre mesure 2880 × 1864 pixels. En fenêtre de 1024 × 640 points, `9608bda` garantit une zone Lecture de 100 × 44 points pour le film et 115,5 × 44 pour la série. Les deux jaquettes restent entièrement visibles. Sur le simulateur tvOS 27.0, l’extrait vidéo et le retour au synopsis entier ont aussi réussi.

L’archive Mac de `9608bda` passe `scripts/check-app-store-archive.py` sous Xcode 27.2 en Release universelle (`arm64 x86_64`). L’exécutable avant signature a pour SHA-256 `62f955061fb1811d276275ce35a56a8e3d2d118d91ca045238ef86768e230f9a`. La copie locale pour essai a reçu une signature ad hoc avec les droits du canal Store. `codesign --verify --deep --strict` valide l’app et son framework. L’empreinte du ZIP remis à David est `67abeb5b905534b94209b6b79fc6523b5fba720f434f098f9500639d0b4c1517`.

### Lecture physique sur les appareils du signalement

Le banc de `34e4f5c` étendu à tvOS utilise le vrai contrôleur, ses surfaces et le VLCKit mobile épinglé, une mire et une tonalité locales, un serveur HTTP sur boucle locale et un 404 réel. `python3 scripts/prepare-tvos-playback-smoke.py` prépare un projet Xcode distinct ; le schéma `FluxPlaybackQualification` conserve les données de l’app personnelle. Le banc Mac partagé a repassé `bash scripts/test-playback-resume.sh --engine all` avec 17 mesures. Journal SHA-256 `b4f6f25dcbb760494242712f22d2032b305b1cd3260dd2f8bcfaf75a20c70172`.

| Matériel · tvOS 26.6.1 (23L781) | Mesures AVPlayer / VLC | Film VLC après 404 et deux arrêts tardifs | Reprise après les tentatives matérielle et logicielle |
|---|---|---|---|
| Apple TV HD | 7 / 8 | Images affichées 7 → 13, blocs audio 141 → 161 | 65,979 s, images 34 → 40, audio 526 → 546 |
| Apple TV 4K (1ʳᵉ génération) | 7 / 8 | Images affichées 4 → 10, blocs audio 141 → 161 | 65,978 s, images 33 → 39, audio 526 → 546 |

Le même exécutable de qualification Release a servi sur les deux appareils (SHA-256 `9ad72551f3d708fa18c8ceea15677a549d4e9a46efba923b93bc13aee46ac264`). Les deux processus terminent avec le code 0. Journaux SHA-256 `3a31196fffde87775b137dcec39d24dbfbfde97ceb37d7d2c89dcf6ffa984df6` et `dc660a359cbb881dc952ec515d3b13c5f9c0d92d1d9897a4a86861e1d7705e27`. Le simulateur tvOS 27.2 réussit les mêmes mesures. Après désinstallation, le contrôle `devicectl` trouve zéro application de diagnostic sur les deux téléviseurs. Les mesures qualifient les fixtures ; l’origine exacte de l’incident sur le flux utilisateur reste inconnue.

## 1er décembre · écran noir après reprise : récupération du lecteur — 0.9.39 (81)

Le signalement porte sur une reprise de film noire, suivie de lectures également
noires dans la même session. La revue a trouvé deux défauts du cycle de vie Apple :
le lecteur AVPlayer était conservé même après son statut global `.failed`, et
les tentatives VLC de VOD pouvaient réutiliser un décodeur dont l'arrêt
asynchrone n'était pas terminé. Ces chemins sont compatibles avec le symptôme ; aucun journal de
l'appareil n'identifie encore lequel a causé l'incident signalé.

AVPlayer est maintenant remplacé lorsqu'il est en échec, et son statut global
est observé avec les gardes de session et d'identité. Cette exigence est
documentée par [Apple](https://developer.apple.com/documentation/avfoundation/avplayer/status-swift.property).
Chaque tentative VLC reçoit un décodeur distinct ; l'ancien lecteur et sa sortie
sont conservés pendant son retrait, sans agir sur le nouveau lecteur. La
libération attendue par libVLC se fait hors du fil d'interface. Après une attente
de changement de position dans le direct, la surface vidéo courante est relue
avant le rattachement.

Le banc `PlaybackResumeSmoke` garde désormais le même contrôleur après une
reprise interrompue et un échec HTTP réel, démonte/remonte la surface, puis exige
de nouvelles images et de l'audio sur un film et une chaîne. Des commandes
d'arrêt tardives envoyées aux anciens VLC doivent laisser avancer la nouvelle
lecture. Le cas HTTP vérifie l'échec d'un média ; il ne simule pas le rare statut
global `.failed` d'AVPlayer. La première exécution du banc complet dans la CI
Apple a sauvegardé les diagnostics. Sur
[`004565d`, exécution 46757268968](https://github.com/M4D135/FluxIPTV/actions/runs/46757268968),
les quatre reprises/redémarrages AVPlayer et les deux lectures après erreur
réussissent avec images distinctes et PCM non silencieux. La première ouverture
VLC échoue avant l'émission du seek, après les deux délais initiaux de 12 secondes
(matériel puis logiciel), avec absence de première image validée. Le correctif
reste donc partiellement qualifié. Un workflow ciblé reprend le même banc sur
`work/playback-check-*` pour obtenir les métriques vidéo manquantes, sans annuler
les compilations Apple en cours ni modifier les assertions ou les délais.
Ces résultats ne valent pas validation matérielle de l'Apple TV.
La [passe instrumentée 46758941640](https://github.com/M4D135/FluxIPTV/actions/runs/46758941640),
sur l'arbre exact de `e3fdf2f`, précise l'échec VLC : host et drawable montés à
320 × 180, durée 110 s et recherche possible, vidéo et audio effectivement
décodés, mais `hasVideoOut=false` et zéro image affichée dans les deux tentatives.
Le seek de reprise n'est jamais émis. Le banc ciblé compare ensuite les runners
Mac standard Intel et ARM ; aucun seuil ni assertion n'est relâché.
Les sondes du run `46761091483`, sur l'arbre exact de `5e4ffc5`, établissent
le même blocage sur [Intel](https://github.com/M4D135/FluxIPTV/actions/runs/46761091483/job/143049560138)
et sur [ARM](https://github.com/M4D135/FluxIPTV/actions/runs/46761091483/job/143049560794) : le format
OpenGL accéléré exigé par le décodeur VLC ne peut pas être créé
(`pixelFormat=false`, `context=false`), malgré une fenêtre montée. VLC confirme
`Failure to create CGL context!` puis `video output creation failed`.
Les six contrôles AVPlayer passent sur chacune des deux architectures avant
cet échec, avec trois images distinctes et huit ou neuf blocs PCM non silencieux
par lecture. La sonde ne saute aucun test : les deux tentatives VLC et leurs
délais restent exécutés. **VLC n'est pas qualifié par ces runners.**

Le job général devient donc `AVPlayer resume and recovery` et sélectionne
explicitement `--engine native`, avec les six mêmes parcours. Le script garde
`all` comme valeur par défaut ; `--engine vlc` permet la qualification séparée
sur un Mac fournissant la sortie graphique requise. Le workflow ciblé reste
strict pour les deux moteurs et continue à signaler l'échec VLC sur les runners
hébergés testés. Aucun saut automatique, seuil réduit ou rendu de remplacement
ne transforme cet échec en validation.
La sélection des moteurs est vérifiée par neuf cas CLI, le parsing Swift et
les contrôles shell/YAML. Les lectures natives attestées ci-dessus proviennent
du banc complet sur l'arbre `5e4ffc5` ; le code du lecteur reste celui de
`004565d`, sans modification produit supplémentaire pour ces diagnostics.

Sur `004565d`, les 303 tests Swift et les quatre compilations Apple — macOS,
iOS Simulator, tvOS Simulator et tvOS pour appareil — réussissent. Les jobs iOS
et tvOS pour appareil sont terminés avec succès, mesure de pile comprise ;
les deux jobs Mac/tvOS Simulator se terminent en échec dans les bancs d’interface. La campagne complète n'est pas
verte, son job de lecture initial incluant VLC étant en échec.
Le parsing Swift macOS 14, iOS 17 et tvOS 17 réussit, ainsi que les contrôles
YAML, shell et `git diff --check`. Le préparateur VLC du banc est appelé par
Bash, ce qui permet son lancement depuis un clone neuf sans build préalable.

Le même enchaînement Web, sur un lecteur Chromium réutilisé, reprend les images
après erreur HTTP et changement film/épisode/direct. Les trois tests du pont
Android passent également ; aucun correctif Web spéculatif n'est ajouté.

## 1er décembre · accueil Palmarès et accès aux favoris — 0.9.39 (81)

À la demande de David, « Palmarès » (`favoris-festival`) devient le fond par
défaut de l'accueil sur les clients Apple et Web, donc aussi dans les clients
Android TV, webOS, Windows et Linux qui utilisent ces ressources Web.
Le repli CSS affiche la même image en paysage et en portrait ; le bundle de
compatibilité TV est reconstruit. Les images déjà choisies dans les préférences
restent conservées, et l'ancien fond FLUX reste disponible dans le Studio.

Le bouton Favoris reste à droite de Voir dans les fiches film et série :
libellé visible, étoile et fond dorés, cible agrandie et focus marqué. Sur Apple,
les cartes film, série et chaîne partagent le bouton d'appui long existant :
il ouvre le menu Favoris/listes et consomme le relâchement, sans lancer la
lecture ni ajouter automatiquement le titre. Les anciens gestes concurrents
sont retirés ; les directions de navigation restent inchangées.

Les seize tests `SpaceAppearanceTests` réussissent, dont le choix initial,
la conservation des préférences sauvegardées et la présence des images Apple TV.
Le contrôle de reconstruction du bundle TV réussit. Dans Chromium, les fonds
par défaut et personnalisés sont vérifiés en paysage/portrait, ainsi que
l'appui long sur les trois types de cartes (télécommande, souris, tactile),
le retour aux actions courtes et l'accès par Droite de Voir à Favoris.
À 390 pixels de large, les deux boutons restent côte à côte sans débordement.
Le parsing Swift tvOS 17, iOS 17 et macOS 14 réussit ; les assertions UI natives
renforcées font partie de la campagne `46757268968` sur `004565d`, dont le
parcours tvOS s’est terminé en échec. La campagne Apple `46750211984` citée
ci-dessous porte sur `b95c54a`, avant ces ajustements.
Le commit [`acb3772`](https://github.com/M4D135/FluxIPTV/commit/acb3772b82cc38e03384063f73daef9ec0092396)
est poussé ; les deux jobs Windows et Linux de
[l'exécution 46754645094](https://github.com/M4D135/FluxIPTV/actions/runs/46754645094)
réussissent, avec construction et smoke des applications.

## 1er décembre · grilles continues et télécommandes — 0.9.39 (81)

La reprise des trois lots est sur `work/fluxiptv-web`. Le commit GitHub
`74a5861db3f0c6511971235f2626547fe77fb493` contient exactement les mêmes fichiers
que le commit local de passation `fb2e8c7dc23cc50f7e47906d3c063db8e7eaac3c` :
grilles continues Apple dans les deux axes, profils et réaffectation des touches
Apple, puis mappeur commun Web/Android/webOS/Electron. Les anciennes limites de
pagination disparaissent ; sélection, recherche et filtres sont conservés.

La revue de reprise a corrigé trois défauts supplémentaires :

- [`b6c4ea3`](https://github.com/M4D135/FluxIPTV/commit/b6c4ea381f7a73a994184cd2f570d8b62377fa2c) :
  une direction réaffectée maintenue suit maintenant le nouveau contrôle ayant
  le focus à chaque répétition. Auparavant elle restait attachée à la première
  case. OK garde sa cible initiale pour préserver son appui court/long. Le bundle
  TV est reconstruit ; le test de régression tourne aussi dans le smoke Electron.
- [`983b23e`](https://github.com/M4D135/FluxIPTV/commit/983b23e804f6422108f979d20ed14de330dbce99) :
  sur Apple TV, Valider réaffecté active Retour/Accueil, les icônes et les lignes
  des dossiers du dock depuis Réglages. Le routage utilise le focus natif réel,
  sans reprendre une ancienne sélection de catalogue. Trois parcours XCUIRemote
  ont été ajoutés pour vérifier ces trois cas avec les vrais événements de
  télécommande, en sauvegardant Play/Pause → Valider dans le bundle isolé ;
  leur résultat natif reste en attente.
- Grille horizontale Mac/tvOS : elle reprend maintenant le nombre de rangées
  déjà réservé par le bandeau. Sur la capture Mac, le calcul indépendant de la
  grille n'en retenait qu'une alors que deux rangées complètes tenaient dans
  son cadre. Les tailles des cartes, les marges et la densité restent celles
  du calcul existant. Les contrôles natifs horizontal Mac et tvOS sont renforcés
  pour vérifier les deux rangées et leur visibilité entière.

La [campagne Apple 46750211984](https://github.com/M4D135/FluxIPTV/actions/runs/46750211984)
valide maintenant le commit [`b95c54a`](https://github.com/M4D135/FluxIPTV/commit/b95c54a6952e52213c1c1e1d1f06fdd4e18a4d3d),
qui réunit les corrections des bancs de saisons et de clavier Mac ainsi que
les deux rangées horizontales. Les 303 tests Swift, les contrôles du projet et
le paquet de sources et les quatre builds Apple ont réussi. Les jobs macOS,
iOS et tvOS pour appareil sont terminés avec succès ; le parcours d'interface
tvOS s’est terminé en échec. La campagne `46757268968` teste aussi ces changements,
avec les ajustements des favoris et du lecteur décrits en tête de ce fichier.
La passe précédente sur `865b920` a été remplacée par
ce push ; ses succès intermédiaires sont conservés dans le tableau ci-dessous.

### Preuves de cette reprise

| Contrôle | Révision et résultat |
|---|---|
| Windows et Linux natifs | [`b6c4ea3`, exécution 46741384173](https://github.com/M4D135/FluxIPTV/actions/runs/46741384173) : les deux jobs réussissent, avec construction des paquets, installation du DEB/extraction du ZIP et lancement réel du smoke, incluant la direction réaffectée maintenue. Le code Web est identique dans `983b23e`. |
| Web | Sur les sources de `b6c4ea3` : 34 tests Node réussis ; smoke de 30 037 titres réussi ; menu Télécommande et répétition vérifiés dans Chromium en modes Web, Android TV, webOS et bundle de compatibilité TV. Le nouveau test échouait avant le correctif. |
| Cœur Swift | Sur [`b95c54a`, exécution 46750211984](https://github.com/M4D135/FluxIPTV/actions/runs/46750211984) : 303 tests XCTest réussis, zéro échec, puis contrôles de déclarations et régénération Xcode réussis. Les fichiers du cœur sont inchangés. |
| Android | APK non signé 0.9.39 (81) reconstruit après correctif, CRC ZIP et alignement validés, DEX présent. Les trois ressources du mappeur/bundle TV sont identiques octet pour octet à `b6c4ea3`. SHA-256 APK : `d4bf2674d7c7a0432f32d9fc45817e5202f43e3a97f3def4642507c8e271583b`. |
| Apple natif | Sur [`b95c54a`, exécution 46750211984](https://github.com/M4D135/FluxIPTV/actions/runs/46750211984), les quatre builds Apple réussissent. Les jobs macOS et iOS sont terminés avec succès, ainsi que tvOS ARM64 Release avec sa mesure de pile. Le contrôle Keychain, les trois essais vidéo Mac et le parcours de catalogue Mac réussissent. Le parcours d'interface tvOS s’est terminé en échec. |
| Interface Mac | Le [banc natif indépendant 46743781385](https://github.com/M4D135/FluxIPTV/actions/runs/46743781385) a compilé les sources réelles et produit 48 captures sur `983b23e`, puis s'est arrêté sur une ancienne attente du trajet clavier vers Recherche. Les mesures de grille et les fiches précédentes passent. Ce banc ne remplace pas la construction complète de l'application distribuée. |

### Incident de validation macOS

Le [job macOS 142980356101](https://github.com/M4D135/FluxIPTV/actions/runs/46741565862/job/142980356101)
échoue pendant `Resolve Package Graph` : le runner ne résout pas `github.com`
pour cloner Sparkle et VLCkit (`Could not resolve host`, sortie 74). L'envoi des
diagnostics rencontre aussi un timeout `CreateArtifact`. Ce résultat ne prouve
aucune erreur Swift : la compilation des sources n'a pas commencé.

La relance ciblée a été demandée ; GitHub l'a refusée parce que la campagne
était encore active (`The workflow run containing this job is already running`).
La campagne `46747792669` a ensuite construit macOS avec succès. Les dépendances
et le produit n'ont pas été modifiés pour masquer cette défaillance DNS du runner.

### Correction du banc des saisons

Le premier passage du contrôle de pile a validé treize scénarios, avec des pics
de 329 à 433 Ko sur Intel pour un seuil de 768 Ko. Le scénario `seasons` a rendu
`failed` : son ancienne attente `season-sleeve-1` n'existe plus alors que la
fixture ouvre déjà la fiche S1/E1. Le focus réel était le bouton de lecture de
184 × 66 points. Le résumé `-1 KB` signifie que la préparation a échoué ; ce
n'est pas une mesure de dépassement de pile.

Le banc attend maintenant `media-detail-play`, conserve les contrôles stricts
de focus et exige aussi la géométrie et la visibilité de la grande jaquette.
Le nouveau parcours `testSeriesFicheDefaultsToFirstEpisodeAndChangesSeason`
vérifie les libellés exacts S1/E1 puis S2/E1 et les saisons sélectionnées après
de vrais événements XCUIRemote. Aucun code produit ni seuil de pile ne change.
Parsing Swift tvOS, syntaxe shell et les trois blocs Python du script passent ;
les contrôles natifs corrigés doivent encore être rejoués.

### Correction du parcours clavier Mac

Le banc Mac a confirmé quatre lignes de chaînes et deux lignes de films
complètes, les zones de pointeur AppKit et les fiches film et S12/E15. Il s'est
ensuite arrêté sur `keys-up-search.png` : un seul Haut atteint maintenant le
bouton `catalog-axis`, alors que l'ancien scénario attendait Recherche.

Le scénario Recherche conserve son résultat attendu avec Haut puis Gauche.
Un cas distinct vérifie Haut vers le bouton d'axe ; un second sélectionne le
deuxième film, change l'axe en Horizontal puis descend, et exige le retour à
ce même film ainsi que la préférence enregistrée. Les autres trajets Haut ont
été audités. Aucune source produit ni durée ne change ; les parsings macOS
Intel/ARM et `git diff --check` passent. La prochaine campagne Apple doit
rejouer ce banc et le banc tvOS corrigé ensemble.

### Deux rangées dans la grille horizontale

La revue de six captures de l'[artifact Mac 15539839781](https://github.com/M4D135/FluxIPTV/actions/runs/46743781385/artifacts/15539839781)
a montré une rangée dans `keys-axis-horizontal.png`, contre deux complètes
dans le même cadre en vertical. Les indices successifs 0 à 6 sur cette seule
rangée prouvent que le composant horizontal utilisait un pas d'une carte.
Le relevé AppKit vertical mesure un cadre de 1121 × 489 points, deux centres
de rangées à 402 et 642, et aucune carte partiellement visible.

Le bandeau calcule déjà combien de rangées réserver. Refaire le calcul inverse
dans le `GeometryProxy` enfant pouvait donner un résultat différent. Le chemin
Mac/tvOS transmet désormais le nombre calculé par le parent à la grille, sans
tolérance arbitraire ni modification des hauteurs, marges ou cartes. Le calcul
non-desk reste en place. L'artefact précédent n'enregistrait pas les dimensions
SwiftUI exactes : il ne permet pas d'attribuer l'écart à une précision flottante
ou à l'alignement au pixel en particulier.

Le contrôle Mac existant de rangées entières s'applique aussi à la capture
horizontale. Le parcours tvOS existant de changement d'axe vérifie la première
colonne et les deux cartes entièrement dans le cadre. Ces contrôles renforcés
doivent encore être exécutés nativement sur la révision corrigée.

Le parsing Swift tvOS et le contrôle des déclarations des fichiers modifiés
passent localement ; ils ne remplacent pas le typecheck Xcode ni les tests du
simulateur. La revue indépendante de la grille et les neuf tests de navigation
continue du cœur n'ont pas révélé de défaut supplémentaire. Android et webOS
restent à éprouver sur téléviseur ; les modes Chromium ne constituent pas cette
preuve matérielle. Le wrapper webOS charge le site publié, dont le déploiement
reste une opération distincte du push de cette branche.

**Reprise de la validation :** vérifier le commit réellement testé sur
`work/three-rooms-validation-20261201` : `46750211984` teste `b95c54a`, avec
la correction des deux rangées. Lire les diagnostics d'une éventuelle
erreur avant de modifier le produit, puis mettre à jour cette section avec
les résultats réels. Les trois lots sont déjà
intégrés : ne pas les réimplémenter. Aucun marqueur de validation native n'est
annoncé tant que ses builds et parcours ne sont pas terminés.

## 29 novembre · 0.9.22 (63)

Un appui long sur un film dans l’éventail du dock ouvre son classement. Le bouton de retrait nomme son dossier, y compris les dossiers imbriqués. Une épingle allume l’étoile du film et le rend visible dans Favoris. Le pointeur garde sa position quand un menu prend le focus.

La fiche film occupe l’écran. Après trois secondes, Flux ouvre la bande-annonce intégrée. Sur Apple TV, quand la source ne donne qu’une page YouTube ou aucune bande-annonce, Flux utilise un extrait de trente secondes du film. La commande Réduire rend le synopsis paginé. Le simulateur tvOS a vérifié l’appui long dans un sous-dossier, les deux types d’aperçu, la pause, la réduction, la dernière page du synopsis et le pointeur. Installation de la 0.9.22 relue sur Chambre et Séjour.

Le bureau web propose le même parcours au clavier et au toucher. La page publique reste en HTTPS. La page privée sur le VPN sert la même application pour les fournisseurs HTTP. Les requêtes Xtream et les vidéos vont du navigateur au fournisseur. Les essais de lecture utilisent un abonnement fictif.

## 29 novembre au soir · 0.9.21 (62)

La branche `work/fluxiptv-web` reprend la 0.9.20. En Télévision, la colonne des catégories garde sa largeur quand la télécommande entre dans les chaînes. Le Studio propose désormais Favoris dans Fonds et Thème. Le choix du fond et du thème se conserve par écran. Le mode Halo dessine un dégradé autour de l’icône du dock. Les lignes de catégories et les commandes rapprochées des réglages gardent leur contour dans leurs limites.

Dans « Favoris, listes et dock », un bouton retire le titre de la liste indiquée, de sa section du dock ou des récents du dock. Retirer la dernière épingle écarte aussi sa copie dans les récents du dock. Les autres listes et les autres sections gardent le titre.

Les 268 tests Swift passent. Le banc tvOS 27.2 vérifie l’entrée dans la grille TV, le retour à la catégorie active, le retrait direct d’une épingle et la navigation dans le Studio. Les cibles macOS et iOS compilent. La version tvOS signée utilise le profil valable jusqu’au 6 décembre à 21 h 52, heure de Paris.


La version 0.9.21 (62) a été installée puis relue sur Chambre et Séjour le 29 novembre vers 22 h 42. Deux essais supplémentaires à la télécommande vérifient « Retirer des favoris » depuis la fiche d’un film et « Retirer des récents du dock » après un appui long sur la chaîne de l’accueil. La capture de ce dernier état est conservée par le test.

La version navigateur reprend les écrans du Mac. Elle se publie avec `deploy/web/publier.sh` depuis la révision Git validée. Les essais locaux couvrent HLS, MP4, films, épisodes, favoris, personnalisation de Favoris, retrait des raccourcis et navigation au clavier, sur grand et petit écran. Les imports M3U et Xtream utilisent des catalogues de test. Les identifiants de connexion restent dans l’onglet.

Le site public répond en HTTPS sur [flux.estrasse.fr](https://flux.estrasse.fr/), avec les fichiers de la révision publiée vérifiés par empreinte. Le lecteur HLS natif WebKit sur Mac et le lecteur Chromium ont joué la chaîne de démonstration. Le Studio web inclut le diaporama par écran et le dock prend en charge les sections nommées, les dossiers et le retrait indépendant de chaque raccourci.

Ce fichier dit où en est le travail et comment le reprendre si une session s’arrête en route, par exemple faute de jetons (« assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens », David, 28 novembre). Il est mis à jour à chaque étape et poussé sur GitHub :

- **`main`** porte la candidate demandée, poussée en avance rapide seulement ;
- **`work/reprise-focus-0.9.20`** porte les correctifs du 29 novembre au soir.
  La première section ci-dessous donne leur validation et leur état de livraison.
- `work/three-rooms-native-validation-0.9.20` réunit la candidate et les
  finitions parallèles pendant leur validation ; les anciennes branches et
  copies citées plus bas appartiennent aux étapes précédentes.
- `work/tvos-navigation-check-native-0.9.20` porte les observations ciblées
  des parcours tvOS, désormais sur le même pool Intel que la CI complète.
- `work/tvos-navigation-check-native-fixes-0.9.20` vérifie les treize parcours
  après diagnostic, en laissant la passe précédente terminer ses observations.
- `work/navigation-review-native-0.9.20` conserve la réconciliation et les
  résultats intermédiaires sans interrompre les exécutions natives du code.
- `work/three-rooms-grid-restore-0.9.20` porte le dernier correctif de défilement
  et ses observations natives ; le ciblé sur `work/tvos-navigation-check-native-0.9.20`
  vérifie les mêmes sources.

Le détail de chaque version est dans `docs/ROADMAP.md` et `docs/VALIDATION-<version>.md`.

## Reprise du 29 novembre au soir — télécommande et fiche film

La branche `work/reprise-focus-0.9.20` repart de `215e5fd` (0.9.20, build 61).
Sur cette base, le [banc ciblé tvOS 26.5](https://github.com/M4D135/FluxIPTV/actions/runs/46263203319)
a reproduit deux défauts. Dans la fiche, Gauche depuis « Film suivant » sautait
à « Film précédent » au lieu de revenir sur « Favoris ». En quittant la fiche,
la catégorie « Tous les films » pouvait prendre la sélection de la jaquette.
Le [banc complet de cette base](https://github.com/M4D135/FluxIPTV/actions/runs/46263204979)
a aussi signalé des échecs en navigation dans les chaînes et en bas de grille.

Le premier défaut a été reproduit sur le simulateur local tvOS 27.2. Après
correction, le même parcours revient sur « Favoris », ouvre et ferme les listes
de favoris puis retrouve la jaquette choisie. Pour le second défaut, le dock
reprend sa place pendant la fermeture de la fiche et la catégorie attend la
fin de la restitution de la sélection. La compilation Release pour Apple TV
physique réussit sur le Mac, ainsi que les 266 tests du cœur.

Les [treize parcours GitHub sur tvOS 26.5](https://github.com/M4D135/FluxIPTV/actions/runs/46301643643)
passent à `96ce765`. Douze passent au premier essai. À la première fermeture
de fiche du scénario « favori imbriqué », la sélection est allée sur « Films »
dans le dock. Le correctif suivant garde la fiche sortante et le dock hors de
la sélection pendant que la jaquette reprend la télécommande.

Sur tvOS 27.2, la trace d'un second défaut montrait la jaquette 1, la jaquette
10, puis directement « Page suivante ». Bas continue maintenant dans la même
colonne tant qu'il reste une rangée sur la page. Le simulateur a parcouru les
douze rangées, atteint le pied de page depuis sa première jaquette et retrouvé
le film après un tour des zones avec Lecture/Pause. Le parcours des chaînes
mesure la première rangée avant de quitter le haut de la grille, pendant
qu'elle est encore à l'écran. Ses contrôles de déplacement aux bords passent.

Le banc complet du Mac avec le runtime tvOS 27.2 a terminé ses 45 exécutions
de capture, reprises comprises, et ses 46 parcours actifs sans échec. Les sept mesures optionnelles
étaient désactivées. Ce passage inclut les corrections de la fiche et des
rangées. Après le dernier ajustement qui empêche le dock et la fiche sortante
de reprendre la sélection, les cinq parcours de vérification de `ceaa663`
(favori imbriqué, fiche, zones, dossier du dock et bande-annonce) passent
tous au premier essai. Le banc de pile a mesuré 308 Ko au maximum sur ses
14 écrans, pour une limite de 512 Ko sur ce Mac.

Sur le code livré `ceaa663`, les [13 parcours ciblés sur tvOS 26.5](https://github.com/M4D135/FluxIPTV/actions/runs/46304699958)
passent chacun au premier essai, y compris le retour à la jaquette après la
fermeture des favoris. Un groupe a redémarré après un échec DNS pendant le
téléchargement de VLCKit, avant le début des tests. Les compilations macOS
et simulateur iOS passent également.

Le 29 novembre, la 0.9.20 (build 61) a été installée sur les deux Apple TV
sous tvOS 26.6.1. La chambre passe de la 0.9.15 (56) à la 0.9.20 (61) et
le séjour de la 0.9.19 (60) à la 0.9.20 (61). Chaque appareil a confirmé la
version et le build après installation. Le profil de développement utilisé
expire le 2 décembre 2026 à 21 h 05 (heure de Paris). Le ressenti du relief
des jaquettes reste à vérifier au doigt sur la Siri Remote.

Le même soir, Apple a émis un nouveau profil de sept jours couvrant les deux
appareils. Le build 61 signé avec ce profil a été réinstallé dans la chambre
et le séjour. Les deux Apple TV ont confirmé l’installation et la version
0.9.20 (61). La nouvelle échéance est le **6 décembre 2026 à 21 h 52**
(heure de Paris).

## Correctifs en cours — 29 novembre 2026 — candidate 0.9.20 (61)

Demandes complémentaires sur les captures du 29 novembre :

- TV, Cinéma et Séries : OK sur une catégorie ou Droite vers la grille masque
  temporairement la colonne de gauche, avec glissement ; Gauche depuis la
  première colonne la rétablit sur la catégorie active. Le titre sélectionné
  reste le même quand la largeur et le nombre de colonnes changent. Les plis
  manuels enregistrés restent distincts de ce masquage temporaire.
- Grilles resserrées dans les trois sections, jaquettes occupant leur cellule,
  écarts réduits et rangées entières. Le relief reste léger pour ne pas envahir
  les titres voisins.
- Fiche film plein écran inspirée des captures : jaquette à droite, synopsis
  entier dans la fiche (pages sur place si nécessaire), réalisation/production,
  distribution avec les noms, rôles et portraits réellement fournis. Le bouton
  « Description complète » disparaît pour les films.
- Film précédent/suivant dans le catalogue filtré, y compris au-delà de la page
  courante ; commandes au bord, sans fermeture/réouverture de la grille.
- Une vidéo native fournie est préférée à YouTube, même si elle figure dans un
  autre champ de métadonnées ; les URLs signées sont conservées intégralement.
  YouTube sur Apple TV utilise le lien de l'application `youtube://watch/<id>`.
  Il s'agit d'une ouverture explicite dans YouTube, pas d'une lecture intégrée.
- Inclinaison et reflet fournis par l'effet natif `hoverEffect(.highlight)` de
  tvOS, qui conserve le moteur de focus de la télécommande. Le survol du Mac
  garde une inclinaison légère calculée depuis le pointeur. Réduction des
  animations et réglage des mouvements respectés.

### Base publiée et preuves acquises

La première base publiée `870fd54` réunit le lot 0.9.20 initial `2b033df`, relief natif et bancs
Mac `14d88bf`, puis compatibilité tvOS 17. Sa CI :
<https://github.com/M4D135/FluxIPTV/actions/runs/46246913773>.

- 266 tests du cœur réussis, 137 fichiers Swift contrôlés, projets Xcode cohérents.
- Quatre compilations Apple réussies : Mac, iOS, tvOS simulateur et tvOS appareil.
- Banc Mac complet réussi : trousseau silencieux, aperçu TV, décompte et décodage
  de bande-annonce, API IFrame YouTube locale, captures et parcours clavier.
- Banc de pile historique réussi : 13 écrans, 304 à 406 Ko, limite Intel 768 Ko.
- Parcours tvOS terminés en échec : neuf méthodes échouent deux fois. Les
  défauts et les corrections issus de leurs captures sont détaillés ci-dessous.

Le total initial était de 269 tests : trois tests de l'observateur Game Controller
ont été retirés avec ce mécanisme remplacé par le relief natif. Le défaut de
compilation de `14d88bf` venait uniquement du contour `ContentShapeKinds.hoverEffect`
(tvOS 18), désormais protégé ; le survol lui-même reste compatible tvOS 17.

### Candidate réunie — branche de validation

`work/three-rooms-native-validation-0.9.20` réunit les deux travaux parallèles :

- `b44ec22` : contrôle de pile étendu à 14 écrans, dont la nouvelle fiche film
  avec 12 acteurs, portrait local, réalisation/production et synopsis long.
- `5f0a30f` : Droite depuis Pays/Langue masque aussi la colonne et revient
  directement au titre mémorisé ; le test refuse un rattrapage par Bas.
- Rangées entières : suppression de la largeur réservée par l'ascenseur des
  films Mac, et hauteurs réelles des légendes TV alignées sur le calcul de grille.
- Vérification native Mac sur les rectangles réellement montés : aucune carte
  non sélectionnée ne doit montrer plus d'un point sans être entière en hauteur.
  Les PNG sont conservés avant l'assertion et les rapports `*-rows.json` gardent
  les cadres et intersections ; deux rangées films et quatre TV à 1440 × 900.
- `faf1651`, arrivé sur `work/three-rooms-navigation-polish-0.9.20` : rôles des
  acteurs sur deux lignes, avec un portrait ajusté dans la même bande. Son
  correctif de largeur des films est identique ; un seul traitement est conservé,
  avec le contrôle de rangées qui couvre aussi la TV.

Les branches de travail peuvent avoir des runs remplacés. La passe de `main`
est terminée sur sa révision figée. La candidate réunie doit encore confirmer
ses parcours de télécommande, dont Pays/Langue. Les seuils de pile restent
512 Ko par défaut et 768 Ko sur Intel ; aucune assertion
existante n'est abaissée. L'analyse syntaxique des trois cibles, production et
fixtures, et la garde SwiftSyntax passent.

La fusion `80a14b0` est poussée ; sa CI est
<https://github.com/M4D135/FluxIPTV/actions/runs/46250373791>.
Les 266 tests du cœur, 137 fichiers Swift et projets Xcode passent. Le banc Mac
complet passe, dont les deux nouvelles observations natives : quatre rangées TV
et deux rangées films entières, sans carte supplémentaire partiellement visible.
Les quatre compilations Apple passent aussi : Mac, iOS, tvOS simulateur et appareil.
Les PNG ont été relus : rangées complètes et rôles des acteurs lisibles sur deux
lignes. Le banc de pile passe ses 14 écrans entre 304 et 406 Ko ; la fiche film
avec crédits et synopsis long mesure 386 Ko, sous le seuil Intel de 768 Ko.
L'archive source a été comparée aux 323 blobs de ce commit : projet Apple TV
dédié et schéma `FluxIPTVTV` présents, version 0.9.20 / build 61.

`ff8353f` réunit le workflow ciblé Apple silicon avec exactement les mêmes
sources de production, tests, scripts et projets que `80a14b0`. L'ancienne
base `de82cf0` a depuis fini avec trois méthodes tvOS en échec. La bannière
était interrogée comme un texte agrégé alors qu'elle contient désormais ses
textes séparés : l'assertion vise maintenant le titre réellement affiché.
Le parcours du synopsis attend et journalise chaque progression de page,
sans changer sa borne ni renoncer à vérifier le dernier paragraphe. Aucun
défaut de production de pagination n'est encore établi. L'ancien retour de
bande-annonce vers le panneau de description est remplacé par la fiche
intégrée en 0.9.20 ; son nouveau parcours reste à confirmer.

Le banc ciblé couvre désormais onze parcours et conserve aussi un petit
artefact de journaux, rapports et arbres d'accessibilité, séparé des captures
et du bundle Xcode. La fusion de `a2a0ba4` et `dc9a446` ajoute un nom accessible
au groupe de la bannière, en conservant `.contain` et les assertions qui lisent
le vrai `Text` enfant. Le synopsis conserve une trace de toutes les pages et
exige des indices consécutifs, un nombre de pages stable, un texte différent
après OK et le marqueur final sur la dernière page. La géométrie, le focus,
le pliage et la limite de 24 pages restent contrôlés.

Après plus de 25 minutes sans runner ARM, les bancs ciblés passent à
`macos-26-intel` ; le banc visuel garde 20 minutes de capture. La CI complète
sauvegarde elle aussi un petit artefact texte tvOS avant son archive intégrale,
dont la base `de82cf0` dépassait la limite de téléchargement du connecteur.
La fusion `90882a8` est publiée sur les deux branches de validation. Ses quatre
compilations Apple, ses 266 tests du cœur et tout le banc Mac passent :
<https://github.com/M4D135/FluxIPTV/actions/runs/46253516618>.
Sa passe ciblée de onze parcours est terminée : cinq méthodes passent dès
la première tentative (Pays/restauration, bannière, favoris de section,
favoris imbriqués et pointeur). Les six autres échouent deux fois sur les
causes traitées ci-dessous, soit 17 exécutions et 12 échecs :
<https://github.com/M4D135/FluxIPTV/actions/runs/46253514873>.
Ses PNG et les dernières images décodées des deux vidéos TV montrent trois
rangées entières avant masquage, en pleine largeur et après retour stabilisé
de la colonne. Le débordement TV de la branche parallèle n'est pas reproduit
avec les hauteurs de légendes corrigées.

### Corrections fondées sur les captures tvOS

Le ciblé parallèle `dc9a446` a terminé avec six méthodes en échec répété ;
un premier échec de focus des favoris passe à sa seconde tentative. Ses
captures et vidéos ont été récupérées et relues :
<https://github.com/M4D135/FluxIPTV/actions/runs/46252944151>.
La passe complète `870fd54` échoue aussi sur la bannière, le cadre plein écran
et le retour au bouton de reconnexion, soit neuf méthodes en échec répété.

- **Grilles cinéma/séries : défaut visible.** Une carte de la deuxième rangée
  descendait à 909 points alors que le panneau s'arrêtait vers 899. Le calcul
  demandait onze colonnes, puis un plafond final de dix l'annulait. Le plafond
  ne s'applique plus qu'à la densité de départ ; le nombre calculé pour deux
  rangées entières peut désormais prendre le dessus.
- **Barre latérale et fiche : cadres d'accessibilité incorrects.** Le reflet
  masqué de la barre gonflait son cadre AX hors écran ; la fiche plein écran
  n'exposait que 523 points en hauteur. Les vidéos montrent pourtant la barre
  entière et les derniers acteurs dans la fiche. Le contour d'accessibilité
  est maintenant fixé au vrai rectangle de la barre, de la fiche et de chaque
  carte acteur. Les contrôles de géométrie restent exigés ; le nom et le rôle
  du dernier acteur sont également contrôlés dans sa carte.
- **Synopsis : fin visible, valeur AX limitée.** Les trois pages catalogue
  exposent chacune exactement 512 caractères dans `.value`, alors que leurs
  textes font environ 1 400, 1 400 et 860 caractères. Les vidéos montrent
  `FIN_SYNOPSIS_COMPLET` sur la dernière page du catalogue et de la fiche.
  Le banc vérifie désormais cette fin par OCR Vision de la capture du texte,
  conserve PNG et transcription, et garde progression, total stable, géométrie,
  changement de contenu, retour et pliage. Aucun changement de pagination.
- **Source indisponible : retour à Reconnecter.** Droite depuis les catégories
  ne doit pas chercher une chaîne dans une grille vide. Si le bouton de
  reconnexion est affiché, le focus lui revient directement et la colonne
  reste visible. Les mêmes conditions que celles de l'affichage du bouton
  sont utilisées ; un catalogue simplement vide conserve ses catégories.

La nouvelle passe ciblée ajoute le retour à Reconnecter et le parcours de
focus de la fiche : treize méthodes réparties en trois groupes disjoints,
avec les mêmes assertions, limites et délais que la suite complète. Cette
répartition raccourcit l'attente et conserve séparément les diagnostics de
chaque groupe. Les 266 tests du cœur, les 137 fichiers de la garde et les
analyses syntaxiques des trois plateformes passent après ces corrections.
Les correctifs doivent encore être confirmés nativement.

Le correctif est publié à `cf99549`. Son cœur passe aussi en CI. La nouvelle
passe ciblée est <https://github.com/M4D135/FluxIPTV/actions/runs/46257818754> ;
la passe complète est <https://github.com/M4D135/FluxIPTV/actions/runs/46257820007>.
Le premier groupe ciblé est réussi : cinéma/colonne, bannière, synopsis et
pointeur passent tous au premier essai, sans saut ni échec (4 tests, 318,846 s).
La dernière page de synopsis donne 860 caractères à l'OCR et son marqueur final
est présent, alors que la valeur AX reste limitée à 512. Le groupe séries,
crédits/précédent-suivant, favori de section et reconnexion passe lui aussi au
premier essai, sans saut ni échec (4 tests, 572,060 s). Le groupe TV, restauration,
bande-annonce, favori imbriqué et retour de fiche poursuit son exécution.

La finition parallèle `c33d192` est réconciliée : le README décrit désormais
le relief natif de tvOS 17 et sa limite de validation sur télécommande physique.
Son intersection du cadre de grille avec le `visibleRect` AppKit est déjà
incluse dans notre contrôle commun TV/films ; celui-ci est conservé. Cette
réconciliation ne modifie aucune source d'application ni aucun test de
`cf99549`, en cours de validation native.

### Défilement après retour de la colonne — contrôle renforcé

La relecture des PNG des groupes cinéma et séries réussis révèle un défaut supplémentaire :
après Bas vers la deuxième rangée puis Gauche, une troisième rangée est dessinée
sous le dock. La capture `sidebar-movies-03-active-category-restored`, prise
plus de huit secondes après Gauche, exclut une simple image de transition.
La capture équivalente des séries présente le même débordement. La dernière
page d'acteurs a aussi été relue : noms et rôles 10 à 12 sont entiers et lisibles.
Le test vérifiait les deux rangées immédiatement après masquage, puis seulement
le focus et la barre lors de son retour : sa réussite ne validait pas cet état.

Le défilement recentrait chaque nouvelle rangée, même déjà entièrement visible.
Les demandes de focus d'une jaquette tvOS utilisent désormais une ancre minimale
(`nil`), y compris lors du retour dans le catalogue. Le clipping du ScrollView
est aussi explicitement activé, en plus du masque extérieur existant.

Les parcours cinéma et séries observent maintenant le vrai UIScrollView : cadre
dans la fenêtre, offset, taille du contenu et `clipsToBounds`. Deux probes et un
readout sont compilés uniquement dans la fixture, activés par son drapeau de
barre latérale ; ils ne modifient ni défilement ni focus. Le banc exige que Bas
ne déplace pas une deuxième rangée déjà visible, puis contrôle la jaquette
mémorisée, la limite du dock et le bord inférieur commun avec la barre restaurée.
Une capture avec OCR doit reconnaître au moins deux titres et refuser tout titre
dessiné sous le véritable viewport, après Gauche et après Droite.

Les analyses syntaxiques tvOS ARM64/Intel, iOS et Mac et la garde sur 137 fichiers
passent. **Cette correction visuelle attend encore son exécution native** ; le
passage vert de `cf99549` ne suffit pas à la confirmer.

Le correctif est poussé à `638d375`. Ses 266 tests du cœur, le contrôle des
137 fichiers Swift et la régénération des projets passent aussi en CI :
<https://github.com/M4D135/FluxIPTV/actions/runs/46260855010>.
Son archive source est publiée ; les quatre jobs Apple attendent leur runner.
Les treize parcours ciblés sont sur
<https://github.com/M4D135/FluxIPTV/actions/runs/46260853381> et attendent eux aussi.
La passe `cf99549` continue séparément : iOS, tvOS simulateur et appareil sont
compilés ; ses 14 mesures de pile passent entre 304 et 406 Ko sous la limite
Intel de 768 Ko, dont la fiche film à 386 Ko. Son Mac attend encore un runner.

### Réunion avec la nouvelle branche principale

`main` a entre-temps avancé à `f05895c`, depuis la finition `c33d192` déjà
intégrée ici. Ce commit apporte un correctif indépendant du défilement : les
restitutions simultanées de télécommande lors de la fermeture d'une fiche ont
chacune une identité ; seule la plus récente peut écrire ou libérer le focus.
La destination de retour est conservée pendant le fondu. Les tâches devenues
périmées après une autre ouverture/fermeture ne reprennent plus la main.

La fusion conserve ce correctif, notre ancre minimale et le clipping. Le
handler Droite d'une catégorie est également absent lorsque la grille est
vide ; le retour explicite à Reconnecter reste disponible sur les autres
chemins d'entrée. Les deux travaux convergent sur le nombre de colonnes calculé.

Les observations de synopsis sont réunies : les petits fragments UIKit de
`f05895c` donnent toute la chaîne passée au vrai `Text`, avec longueur UTF-16,
index, total stable et préfixe AX contrôlés. Notre OCR de la dernière page
reste exigé, ainsi que les cadres, le changement de texte et Précédent/Suivant.
Les cadres UIKit s'ajoutent aux contrôles AX corrigés ; noms et rôles du dernier
acteur restent contrôlés. Les treize parcours, les trois groupes et le banc
de pile à quatorze écrans sont conservés. Les archives PNG/texte lisibles de
`main` sont ajoutées avant les bundles complets.

Le code réuni passe localement les 266 tests du cœur, la garde sur 137 fichiers
et l'analyse syntaxique des cibles Apple, y compris les fixtures tvOS ARM64/Intel.
Il attend sa compilation et ses parcours natifs. Les huit
succès ciblés de `cf99549` restent des preuves de cette révision seulement ;
son défaut visuel après retour de colonne est traité dans `638d375` et ne doit
pas être oublié lors de la relecture de la fusion. La CI iOS de `638d375` a
réussi ; son code cœur, sa garde Swift et ses projets Xcode passent aussi.

Aucun appareil réel n'a été installé. Le geste physique de la Siri Remote et
l'ouverture effective de la vidéo dans l'application YouTube restent des
vérifications matérielles. Les poses synthétiques et l'API IFrame locale ne les
prouvent pas. Le détail historique, les sources et les liens de CI restent dans
`docs/VALIDATION-0.9.20.md`.

## Candidate précédente — 0.9.19 (60)

La candidate a été poussée à la demande de David sur `main` (`f383258`).
La CI a révélé une expression de navigation trop complexe pour le compilateur
Apple dans `ContentView.focusRows` ; elle est maintenant décomposée en ajouts
explicitement typés, sans changer l'ordre des commandes. Les 249 tests du cœur
passent ; les tests natifs restent bloqués tant que cette compilation n'est pas
confirmée par un nouveau passage de CI.

Demandes suivantes en cours : bande-annonce sur Apple TV, fiche sans détour
« Description complète », acteurs/crédits, film précédent/suivant, barre de
gauche qui glisse hors champ en entrant dans la grille et revient au bord gauche
dans TV/Cinéma/Séries, grilles compactes inspirées des captures fournies.

La demande du 29 novembre porte sur les favoris du dock, la fiche film plein écran,
le décompte de bande-annonce de trois secondes, le synopsis entier, le pointeur
sans repositionnement automatique et les commandes de télécommande/clavier.
Le travail de cette demande est sur **`work/three-rooms-navigation-0.9.19`**,
parti de `main` à `58854a5`. Aucun appareil réel n'est installé.

- Étoile fondée sur toutes les listes et tous les dossiers/sections du dock ;
  le menu relit les appartenances enregistrées et conserve les retraits ciblés.
- Fiche film plein écran, dock masqué pendant sa présentation, synopsis paginé.
  Une bande-annonce vidéo native démarre après un décompte visible de trois secondes ;
  une action volontaire l'annule, la commande manuelle reste disponible.
  Réduire ou Retour depuis la vidéo ouvre le synopsis entier, sans relance automatique.
- YouTube : lecteur officiel IFrame sur Mac/iPhone ; ouverture externe explicite
  sur Apple TV, aucun extracteur de flux YouTube.
- Pointeur conservé entre les panneaux ; résumé du catalogue paginé selon la
  place réelle, commande de réduction accessible depuis la première rangée.
- Cinq parcours tvOS ajoutés (section, dossier imbriqué, pointeur, vidéo réelle,
  synopsis complet), deux parcours clavier Mac, deux bancs natifs de lecteur.

Vérifications Linux : 249 tests du cœur réussis, analyse syntaxique des trois cibles
Apple et garde SwiftSyntax réussies. **Compilations et exécutions natives encore
à valider par la CI**. Le détail et les limites sont consignés dans
`docs/VALIDATION-0.9.19.md`. Ne pas déclarer la candidate validée avant leurs résultats.

## État — 29 novembre 2026, 4 h 11

| | |
|---|---|
| En ligne (`main`) | **0.9.18 — build 59** (`64658b8`), poussée le 29/11 vers 1 h 49 sur `main` et `work/three-rooms-0.9.0` ; vers 2 h 40, la correction du banc du Mac (`0f19544`) et son suivi (`3b0fad2`), sur les deux ; vers 4 h 11, ce suivi sur `main`. |
| CI | Celle de la 0.9.17 (`50f35bd`) puis celle de la 0.9.18 (`7e5fc0d`) ont échoué sur le seul banc du Mac, sur les deux branches. La trace des touches a montré la cause : une flèche après une pause de 0,4 s franchit un bord, et sur la machine hébergée les touches du banc, enchaînées à 60 ms, attendaient parfois plus que cette pause. Reproduite en local sur un Mac ralenti et corrigée dans `0f19544` (`docs/VALIDATION-0.9.18.md`). **Celle de `3b0fad2` sur `main` passe entièrement** (cœur, Mac, iPhone, Apple TV au simulateur et pour l’appareil), la première depuis `6028483` ; celle de `7e5fc0d` sur la branche passait partout sauf le banc du Mac. `work/three-rooms-0.9.0` reste à `3b0fad2` pendant sa CI ; ce suivi l’y rejoindra avec la prochaine version. Ne rien pousser sur une branche dont la CI tourne, un push l’annule. |
| **0.9.17 — build 58** | Validée et livrée dans `~/Downloads/FluxIPTV-0.9.17` (`docs/VALIDATION-0.9.17.md`) : demandes 3 à 8, 13 et 14, une partie de la 9. Pas encore installée sur l’Apple TV de la chambre. |
| **0.9.18 — build 59** | Validée et livrée dans `~/Downloads/FluxIPTV-0.9.18` (`docs/VALIDATION-0.9.18.md`) : demandes 9, 10, 15 et 16 — la télévision en vignettes 16:9 comme Canal+, l’aperçu dans la vignette sélectionnée, des rangées entières sur toute la hauteur, une interface plus fine (colonne de 410 à 340 points, recherche de 83 à 52 de haut), et sur l’Apple TV toutes les touches qui grandissent, s’inclinent et brillent. Banc complet de l’Apple TV (45 captures, 37 parcours, dont deux corrigés pour les vignettes), pile sous 512 Ko, banc du Mac (103 captures, 31 parcours de touches). Mesurée contre la 0.9.17 en séries alternées, sans le dock : la télévision et l’accueil au repos à 2 % près, les films +2 % d’instructions ; vingt « Bas » puis vingt « Haut » dans les chaînes coûtent 30 % de moins, sur un chemin plus court (une page de vignettes tient huit rangées) ; la télévision au repos tient 77 Mo au lieu de 99. Les brouillons restent sur `work/tv-vignettes` (de `0c7e301` à `9e8750d`). |
| Apple TV de la chambre | 0.9.15. La 0.9.17 ou la 0.9.18 ne s’y installe qu’avec l’accord de David (l’installation ferme l’application). |
| Travaux mis de côté | Branches `wip/ipad-bureau` (l’iPhone et l’iPad sur le bureau commun) et `wip/couleurs-theme` (les couleurs dans le thème), poussées sur GitHub, à reprendre. |

## Les demandes de David, 28 novembre au soir

Envoyées depuis l’iPhone pendant la préparation de la 0.9.16 ; les douze dernières sont restées en file d’attente jusqu’à 20 h 40. Les 15 et 16 sont arrivées vers minuit, sur deux photos de l’Apple TV de la chambre, encore en 0.9.15. Mots de David entre guillemets.

| # | Demande | Version | État |
|---|---|---|---|
| 1 | « les images de fond sont trop assombries, on doit pouvoir le régler » ; « tu fais dans le menu option le moyen de regler cette option » | 0.9.16 | Fait : Réglages › Apparence › Image du titre, Aucun / Léger (par défaut) / Moyen / Fort (= 0.9.15), avec un plancher qui garde le texte lisible sur une image claire. |
| 2 | « reorganise les options, interface, theme et dock etc les section c mal foutu » | 0.9.16 | Fait : pages Apparence et Dock. |
| 3 | « une seule ligne c peu il faut au moins deux lignes de film et compacte le haut limite ou trouve une astuce » (photos des films et des séries) | 0.9.17 | Fait : bannière plus basse ; les jaquettes se resserrent pour que deux rangées entières tiennent dessous. |
| 4 | « description repliable pour mode grille avec 3 lignes minimum pour recherche rapide » | 0.9.17 | Fait : le résumé replié tient au moins trois lignes. |
| 5 | « texte tronqué faut pouvoir lire la suite... » | 0.9.17 | Fait : la touche « Lire tout le résumé », au bout de la ligne de la recherche, le déplie en entier, une rangée de jaquettes dessous. |
| 6 | « par defaut pas de dock partout, on l'active dans option comme c actuellement mais par defaut on desactive » | 0.9.17 | Fait : `FluxDockVisibility.defaultValue` à faux. Redemandé le 28/11 à 23 h : la clé change (`fluxiptv.dock.shown.v2`), un appareil déjà réglé perd aussi son dock à la mise à jour. |
| 7 | « apercu automatique des chaines tv activé 1s par defaut aussi » | 0.9.17 | Fait : le délai est d’une seconde ; tous les préréglages gardent l’aperçu, Fluide compris. Redemandé le 28/11 à 23 h : ses deux clés changent aussi (`fluxiptv.liveTV.automaticPreview.v2`, `fluxiptv.liveTV.previewDelay.v2`), l’aperçu revient à une seconde sur un appareil déjà réglé, l’Apple TV HD que Fluide en privait comprise. |
| 8 | « en qualité on est pas mal sur l'apple tv chambre, bench moins severe » ; « je veux rester en qualité max tant que possible, quand on reduit on doit lever des choses peu visibles, ne pas nuire a la qualité » | 0.9.17 | Fait : Automatique choisit Qualité sur toutes les Apple TV et les Mac, Équilibré sur un iPhone ou un iPad modeste ; Équilibré ne retire que le reflet, Fluide le verre et les mouvements. La taille des images suit l’appareil, pas le préréglage. |
| 9 | « le genre de mouvement quand on glisse pas fort que ça fait dans l'app tv au menu principal … l'effet genre 3d de mouvement des icones » | 0.9.17 puis 0.9.18 | Fait : en 0.9.17, l’inclinaison sous le pouce revient sur l’Apple TV HD, adoucie, et une brillance suit le pouce sur les jaquettes et les chaînes ; en 0.9.18, toutes les touches de l’Apple TV grandissent, s’inclinent et brillent sous la télécommande (bureau, haut des écrans, fiches, lecteur). |
| 10 | « pour la tv notre systeme 3 colonnes avec apercu a part c nase … comme canal+ chaque chaine a sa vignette aperçu video qui demarre quand on est dessus … la vignette selectionné grandit comme on a fait sur le dock » ; « regarde bien la grille de chaine tv avec aperçu sur canal+ … en gardant ma barre de gauche mais une interface moins imposante plus compacte polices … plus fines petites moins de vide inutile … favoriser haut bas gauche droite valider retour play/pause » | 0.9.18 | Fait : une vignette 16:9 par chaîne, son numéro, son nom et son groupe dessous, plus petits et plus fins ; l’aperçu démarre dans la vignette sélectionnée après une seconde, et elle grandit de 8 % ; le panneau d’aperçu de droite disparaît, la colonne reste. Des rangées entières sur toute la hauteur : 5 × 4 sans le dock, 4 × 3 avec, 6 × 4 la colonne repliée. |
| 11 | « barre de progress pour aperçu full screen bande annonce si on bouge pas » — « pour film serie » | 0.9.18 | Question à David : d’où vient la vidéo. L’Apple TV ne lit pas YouTube (pas de navigateur intégré), et l’extracteur de flux YouTube a été retiré en 0.9.10 (conditions de YouTube et de l’App Store). |
| 12 | « assure un fichier suivi regulier sur le github pour continuer le boulot en cas de panne de tokens » | — | Fait : ce fichier, mis à jour à chaque étape. |
| 13 | « prend bien toute la place sur les bords aussi là on gache trop de place a coup de marges etc, maximize au max recup de la place tant que posible pour afficher au mieux tout » | 0.9.17 | Fait : marges du bureau 24 / 20 / 28 points au lieu de 60 / 80 (système d’un téléviseur), espaces internes resserrés. |
| 14 | « mieux » (capture sans dock, sept jaquettes par rangée) ; « mais j'aime pas les jaquette hors cadre en base, c pas joli ça fait buggé » ; « hors cadre en bas » | 0.9.17 | Fait : le cadre des jaquettes ne tient que des rangées entières, et rien ne dépasse sous lui. |
| 15 | « le gui est ptet un peu trop imposant et faudrait favoriser fond et jaquette je pense, barre gauche et recherche moins epais et moins large plus compacte » (photo des films) | 0.9.18 | Fait : la colonne de 410 à 340 points de large, ses lignes de 56 à 50 ; la recherche de 83 à 52 points de haut, 600 de large au plus ; les touches du haut de 62 à 44 ; le reste va aux jaquettes et à l’image du titre. |
| 16 | « idem tv et serie etc » (photo de la télévision) | 0.9.18 | Fait : la même finesse sur la télévision, les séries, les favoris, la recherche, le choix du pays et les Réglages. |

## Prochaines étapes, dans l’ordre

1. **0.9.18** : si le banc du Mac échoue de nouveau sur la CI, la trace des touches du journal (`Keys trace`) dit où ; l’installer sur l’Apple TV de la chambre seulement avec l’accord de David, et y juger les vignettes, l’interface plus fine, l’inclinaison et la lumière sous le pouce (le simulateur n’a pas de surface tactile).
2. **Demande 11** (bande-annonce plein écran) : selon la réponse de David sur la source de la vidéo.
3. **Fluidité des vignettes** : dans les chaînes, l’écran entier se reconstruit 5 fois par passage au lieu de 3 ; le mesurer de près (un parcours qui reste dans la grille) avant d’y toucher.
4. Puis la feuille de route : l’iPhone et l’iPad sur le bureau commun, le dock en mode édition, les couleurs dans le thème, les saisons en onglets, le programme TV, le catalogue gardé sur l’appareil, la version web sur flux.estrasse.fr (après l’accord de David).

## Reprendre le travail

- **Copies** : le worktree `~/Projects/FluxIPTV-dock` (branche `work/dock`) porte la version à valider ; le worktree `~/Projects/FluxIPTV-tv` (branche `work/tv-vignettes`) garde les brouillons de la 0.9.18, réunis en un commit sur `work/dock` ; le dépôt `~/Projects/FluxIPTV` (branche `work/three-rooms-0.9.0`) sert à publier.
- **Version** : `MARKETING_VERSION` et le build se règlent dans `scripts/generate-xcodeproj.py`, puis `python3 scripts/generate-xcodeproj.py` régénère les deux projets Xcode.
- **Bancs**, au simulateur seulement :
  - `swift test` — le cœur ;
  - `FLUX_CATALOG_UI_BACKGROUND=1 FLUX_CATALOG_UI_GALLERY=1 bash scripts/test-catalog-ui.sh <dossier>` — le Mac et ses captures, 7 minutes environ ;
  - `bash scripts/test-tvos-catalog-ui.sh <dossier>` — l’Apple TV : 45 captures et 44 parcours de la télécommande, 30 minutes environ ; `FLUX_TVOS_CAPTURES="…"` ne prend que ces écrans, `FLUX_TVOS_FLOWS="…"` ne joue que ces parcours ;
  - `TEST_RUNNER_FLUX_UI_MEASURE=1 FLUX_TVOS_FLOWS="testMeasureTheSelectionRestingOnFilms …" bash scripts/test-tvos-catalog-ui.sh <dossier>` — les mesures, depuis une copie figée de chaque version, en séries alternées (ancienne, nouvelle, ancienne, nouvelle) ; `TEST_RUNNER_FLUX_UI_DOCK_HIDDEN=1` mesure sans le dock ;
  - `bash scripts/test-tvos-stack.sh` — la pile du fil principal de chaque écran, sous 512 Ko (une Apple TV en a 1 Mo).
- **Publier** : vérifier `gh run list` ; puis, depuis `~/Projects/FluxIPTV`, `git merge --ff-only work/dock` et `git push origin work/three-rooms-0.9.0 work/three-rooms-0.9.0:main`. Jamais de force-push.
- **Livrer** : chaque version dans un nouveau dossier `~/Downloads/FluxIPTV-<version>`.
- **Règles** :
  - Ne jamais lire ni saisir les identifiants Xtream de David.
  - Le dépôt est public : aucune adresse de serveur, aucun identifiant d’appareil ou d’équipe Apple, aucun secret.
  - Tests au simulateur ; rien ne s’installe sur une Apple TV sans l’accord de David.
  - Mesurer avant d’optimiser ; la fluidité d’abord, à qualité égale.
