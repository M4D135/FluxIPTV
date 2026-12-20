# GitHub Actions — Dock IPTV 0.9.87 — build 131

Le workflow [Swift / Apple platforms](https://github.com/M4D135/FluxIPTV/actions/workflows/ci.yml) vérifie le commit indiqué en tête de chaque exécution. Il fonctionne sur `main`, sur les branches `work/three-rooms-*`, sur les pull requests et par lancement manuel.

Pour les éditions payantes macOS et tvOS, la génération du projet de distribution et le contrôle des vraies archives sont décrits dans [le dossier App Store](APP-STORE.md). Le contrôle lit les ressources et binaires livrés. Une archive locale sans identité de distribution ne vérifie pas l’admissibilité du compte ni la validation serveur.

## Vérifier la version Windows x64

Le paquet Windows reste un ZIP portable. Pour passer de la 0.9.79 à la première version qui sait se mettre à jour, fermer Dock IPTV, extraire tout le ZIP dans un dossier accessible en écriture et lancer `Dock IPTV.exe`. Le profil reste dans les données de l’utilisateur. Les versions suivantes proposent **Mettre à jour** ou **Plus tard** dans l’application. On peut aussi lancer la vérification depuis **Réglages → Diagnostic**.

Le workflow `ports-desktop.yml` utilise Node 24 et Go 1.25 ou plus récent. La commande `node package.mjs win32 x64 out` exécutée dans `ports/desktop` compile le programme de remplacement. L’étape de signature finale de `deploy/web/preparer-mise-a-jour.py` produit `site/windows-update.json` avec le numéro de version, le build, les tailles compressée et décompressée, l’empreinte SHA-256 et la signature Ed25519. L’annonce et le ZIP doivent venir de la même préparation.

Le test `update-smoke.cjs` emploie une paire de clés éphémère et un dossier temporaire. Il vérifie le passage d’un ancien exécutable à un nouveau, le redémarrage, la playlist et le profil. Le test `smoke.mjs` lance le vrai programme extrait du ZIP avec un profil vierge et vérifie aussi le refus d’écriture web, le guide et la fenêtre native.

Sur Windows, `parity.mjs` importe un fichier M3U sans modifier la case de mémorisation. Il quitte complètement l’application puis la rouvre avec le même profil, sans le fichier d’origine. Il vérifie le retour du film dans le catalogue, des favoris, du réglage réseau et de la position de lecture. Le parcours des séries vérifie aussi les vignettes en bas du lecteur et le passage d’une saison à l’autre au clavier.

Pour le contrôle manuel, partir d’une fenêtre redimensionnée, puis d’une fenêtre maximisée. Lancer une chaîne, un film et un épisode. Seul le lecteur principal doit occuper tout l’écran. Vérifier Échap, F11, Ctrl + Maj + F, le bouton et le double-clic. Un clic simple doit masquer ou afficher les commandes. Retour doit rétablir l’état de la fenêtre avant lecture. Les bandes dues au format de la vidéo doivent conserver les proportions de l’image.

## Vérifier le passage de la vignette au plein écran sur tvOS

Sur Mac, générez le projet de test avec `python3 scripts/prepare-tvos-playback-smoke.py --quality-hls "$(command -v ffmpeg)"`.
FFmpeg doit inclure libx264. Le projet contient un flux de test HLS à deux qualités. Le serveur
du banc écoute uniquement sur l’adresse locale du simulateur pendant l’essai.

Dans Xcode, ouvrez le projet généré et lancez le schéma `FluxPlaybackQualification` avec
l’argument `--quality-hls`. Sur le simulateur Apple TV 4K configuré en 1080p, vérifiez trois cas.

| Génération du projet | Arguments de lancement | Images décodées attendues |
|---|---|---|
| Commande ci-dessus | `--quality-hls` | 720p puis 1080p |
| Même projet | `--quality-hls --simulate-hd` | Profil Apple TV HD, 720p puis 1080p |
| Ajouter `--uhd` à la commande de génération | `--quality-hls` | 720p puis 2160p, y compris avec la sortie en 1080p |

Le test lit les pixels fournis par AVPlayer et contrôle que le même lecteur et le même élément
restent actifs. Une seconde ouverture avec une limite explicite de 2 Mbit/s doit rester en 720p.
Le profil HD du simulateur exerce le choix de résolution de l’application. La mesure des
performances de la puce A8 nécessite un véritable boîtier HD.

## Ce que produit une exécution

| Job | Travail | Fichiers disponibles |
|---|---|---|
| Tests du cœur | Tests Python des scripts et du site, contrôle en mémoire de la variante App Store, Swift 6.2 sur Linux, garde syntaxique et déclarations SwiftUI, présence des fonds dessinés et cohérence des projets Xcode partagé et Apple TV générés | Journal des tests et vérifications |
| Reprise et récupération vidéo | Banc macOS indépendant sur le moteur AVPlayer (`--engine native`), avec vérification des images et de l’audio après reprise, interruption et changement de média | Versions d'outils et journal `playback-resume-native.log` |
| macOS | Compilation Xcode de `FluxIPTV`, signature désactivée | Journal, résultat `.xcresult` |
| tvOS | Compilation de `FluxIPTV-AppleTV.xcodeproj`, schéma `FluxIPTVTV`, pour simulateur | Journal, résultat `.xcresult` |
| tvOS pour appareil | Compilation ARM64 Release optimisée du même projet Apple TV, en module entier et sans symboles, signature désactivée | Journal, résultat `.xcresult` |
| Pack des sources | Archive de tous les fichiers suivis par Git dans le commit exécuté | ZIP complet, SHA-256 et identifiant du commit |

Les étapes de conditionnement et de conservation des applications exigent un dépôt privé et la réussite des étapes précédentes du job. Sur le dépôt public, les artefacts disponibles sont les diagnostics et le pack de sources. Le workflow Desktop construit ses paquets pour les essais Windows et Linux sans les téléverser.

Les trois compilations Apple sont indépendantes : l’échec de l’une n’annule pas les autres. Le job du pack des sources est lui aussi indépendant. Un pack disponible ne signifie donc pas que tous les tests ou toutes les compilations sont réussis.

Les jobs Apple utilisent l’image `macos-26-intel` et Xcode **26.3** explicitement sélectionné. Une garde refuse un SDK macOS, tvOS Simulator ou tvOS pour appareil antérieur à 26. Cela empêche une compilation apparemment réussie avec l’ancien Xcode 16 de retirer silencieusement le code Liquid Glass. La version de Swift, de Xcode et des SDK est jointe aux diagnostics.

Le job indépendant `AVPlayer resume and recovery` exécute
`scripts/test-playback-resume.sh --engine native` avec les mêmes sources du
lecteur. Il ne dépend pas des longs parcours de catalogue. Les huit mesures AVPlayer couvrent reprise et redémarrage du film et de la série, puis film, épisode en plein écran et en fenêtre, et direct après une reprise interrompue et une erreur HTTP dans le même contrôleur. Le banc
utilise une vidéo et un son locaux, et exige de nouvelles images ainsi que du
PCM non silencieux. Son résultat ne qualifie ni VLC ni le matériel Apple TV.

Le script sélectionne explicitement `--engine all`, `--engine native` ou
`--engine vlc` ; sa valeur par défaut reste `all`. Les exigences de chaque
moteur et les délais restent identiques quel que soit le périmètre sélectionné.

Le workflow ciblé `Native playback recovery` exécute le même script sur les
deux runners standard `macos-26-intel` et `macos-26` (ARM), via les branches
`work/playback-check-*` ou manuellement. Il permet de diagnostiquer une
régression du lecteur sans annuler ni recommencer les compilations et parcours
Apple déjà en cours. Il garde les mêmes délais, assertions et permissions de
lecture que le banc complet ; les diagnostics distinguent les deux machines.
Il conserve le périmètre `all`, sans saut automatique d'un moteur. Aucun runner
large/xlarge n'est utilisé.

Le banc VLC exige la vraie sortie graphique du décodeur livré, avec le format
OpenGL accéléré demandé par son module macOS. La trace `OpenGL` vérifie ce format
et son contexte ; annoncer un écran ou une accélération disponible ne suffit pas.
Un échec de création du contexte laisse le test VLC en échec, sans le remplacer
par un rendu en mémoire ni retirer l'exigence d'images affichées.
Le run [46761091483](https://github.com/M4D135/FluxIPTV/actions/runs/46761091483)
établit cet échec de contexte sur les deux runners hébergés testés. La
qualification VLC sur un Mac physique M5 est consignée dans `SUIVI.md`. Le moteur mobile embarqué sur tvOS demande un essai distinct.

Le job macOS vérifie le compte à rebours et le décodeur des bandes-annonces avec `scripts/test-trailer-preview.sh`, puis le lecteur YouTube intégré avec une page IFrame locale via `scripts/test-youtube-trailer.sh`. Le banc séparé `scripts/test-native-youtube.sh --live` utilise le réseau et ne fait pas partie de cette CI.

`scripts/test-live-preview.sh` crée une vraie vidéo locale avec AVFoundation et vérifie délai, sélection stable, annulation, repli d’URL, sourdine et nettoyage de l’aperçu TV.
`scripts/test-catalog-ui.sh` exerce `ContentView` dans une fenêtre Mac. La passe ordinaire couvre 81 captures, les grilles, le dock, les réglages, les fiches et trois soumissions de recherche. Chaque étape annonce son nom, sa durée et les erreurs avant de passer à la suivante. Une étape bloquée pendant 60 secondes échoue même si le fil principal ne répond plus. Une assertion d’alimentation macOS garde l’écran actif pendant la capture. Le plafond de 20 minutes de l’étape CI couvre aussi la compilation. Avec `FLUX_CATALOG_UI_BACKGROUND=1`, les fenêtres restent hors écran et les essais de recherche nécessitant la fenêtre active sont omis et signalés.

`scripts/test-tvos-catalog-ui.sh` utilise un simulateur isolé, des données locales et les vues du produit. Le job de compilation tvOS passe `FLUX_TVOS_CAPTURES=all` et conserve toutes les captures, dont les trois démarrages à froid du catalogue restauré. Chaque lancement écrit son propre rapport. Le contrôleur attend jusqu’à 30 s que l’application prépare ses données et commence ses observations, puis jusqu’à 30 s pour le résultat. La fixture conserve ses 80 observations maximales avec vérifications d’identité, recouvrement, visibilité et stabilité du focus natif. Un simple signal de démarrage ne valide aucune capture. Sans sélection de captures ni de tests, le script local enchaîne les deux suites.

`scripts/test-keychain-interaction.sh` vérifie le pont de compatibilité Mac sans accéder aux identifiants. `scripts/check-keychain-platform.sh` type-vérifie le code réel avec les SDK tvOS et les avertissements traités comme erreurs. tvOS utilise le petit pont C vers la constante publique de refus d’interaction. La dépréciation est isolée à la fonction de compatibilité, jamais masquée sur tout le projet.

Les tests du cœur couvrent aussi le dock (ordre enregistré, agrandissement sans chevauchement et sans saut, séparateurs qui gardent leur place sans grossir, navigation selon le bord), ce que le dock garde (raccourcis, sections nommées une seule fois, récents bornés, dossiers, barre trop longue qui perd ses récents puis range ses derniers raccourcis dans un dossier, source retirée, rien d’autre que des identifiants et des noms dans ce qui est enregistré), l’historique que parcourt Retour jusqu’à l’accueil, les zones de l’écran (chacune atteignable depuis chaque autre, pour chaque bord du dock), la navigation du bureau entre colonne, grille et actions, et la détection de la langue des films et des séries dans les étiquettes de titre et de catégorie.

La couverture du cœur vérifie les 249 codes ISO de pays/territoires, leurs drapeaux et leurs noms français/anglais, puis construit un catalogue mixte et filtre séparément chacun des 249 pays. France et Espagne servent uniquement de cas de navigation native ; la détection n’est pas limitée à ces pays.

Les scénarios tvOS couvrent le bureau porté sur Apple TV : accueil, télévision, télévision d’un catalogue de 24 665 chaînes avec les effets complets puis sans, films, films d’un catalogue de 58 093 titres, les mêmes avec le pouce posé sur la télécommande, fiches en verre, listes d’un titre, rayon des saisons, commandes de lecture d’un direct et d’un film, langues, réglages pendant un flux, bandeau d’une chaîne en direct puis en ouverture, liste de zapping, réglages, accueil sans source, formulaire d’une source — qui doit tenir en plein écran sans défilement, son bouton d’envoi dans la zone sûre —, recherches, France, Espagne, pays dans la colonne et restauration du catalogue : vingt-sept captures au total. Douze parcours XCUIRemote passent par le vrai moteur de focus, parmi lesquels : chaque zone de l’écran par les flèches seules, Menu qui retrace les écrans comme le Précédent d’un navigateur, les pays, la fiche d’un film avec ses listes et sa description, la fiche d’une série colonne par colonne, et les panneaux du lecteur sur une lecture simulée — les commandes se masquent comme pendant un flux, et les réglages puis les langues doivent garder la télécommande plus longtemps que ce délai. Ils vérifient le filtrage du modèle réel, la séparation des préférences par section et leur relecture par une nouvelle bibliothèque. Le scénario de restauration ouvre ContentView sans sélection injectée et exige le retour du focus natif sur la chaîne mémorisée. Il est exécuté trois fois, avec terminaison puis nouveau lancement du processus entre chaque passage ; chaque passage conserve les mêmes assertions et ses diagnostics. Les onze captures canoniques restent présentes.

La CI exige dans le journal le marqueur de réussite exact de `check-keychain-platform.sh` pour chacune des destinations `tvOS` et `tvOS-device`.

Le banc Apple TV garde les effets complets actifs, comme l’application sur une Apple TV 4K de 2ᵉ génération ou plus récente : ses contrôles de focus et de géométrie sont mesurés sur les panneaux de verre. Un scénario montre l’écran sans eux, tel qu’une Apple TV HD le dessine au départ. Le rendu sur appareil n’est pas mesuré ici.

Un parcours compte ce qu’un appui de télécommande reconstruit, dans un catalogue de 58 093 films puis de 24 665 chaînes : l’écran au plus deux fois pour trois appuis — depuis la 0.9.10, un déplacement dans la page ne le redessine plus —, aucune jaquette le long d’un rang, ni la ligne du haut ni la barre du bas. Il lit des compteurs que la fixture expose ; l’application n’en tient aucun. C’est un compte, pas un temps : il est le même sur une machine lente.

La CI complète appelle le workflow de navigation avec `full_suite: true`. Ses trois jobs indépendants se partagent les méthodes `test…` de `TVRemoteNavigationTests`. Le journal `selected-remote-flows.log` donne la liste exacte de chaque groupe. XCTest ignore les mesures sans leur configuration dédiée et le parcours de l’application installée sans sélection explicite. Le banc refuse les sélections composées uniquement de parcours qui seraient ignorés. Chaque job a son simulateur, ses journaux, ses pièces jointes et son propre `.xcresult`. Une assertion échouée conserve sa valeur et un groupe en échec laisse les autres se terminer. Les deux campagnes de décembre avaient atteint la limite de 6 600 s avant la finalisation du résultat commun.

Trois parcours portent sur le dock. Le premier le remplit par le modèle de l’application — raccourcis en deux sections, film laissé en route, liste de favoris en dossier —, ouvre le dossier en éventail, parcourt ses titres, vérifie que rien à côté ne prend la télécommande, le referme par Menu sur son icône, ouvre la fiche d’un film depuis son raccourci — depuis les films, puis depuis la télévision —, lance une chaîne depuis le sien sur une lecture simulée, puis, par un appui long, ouvre les listes du film, d’où il le retire du dock. Le deuxième ouvre, depuis les films, le raccourci d’une saison, celui d’un épisode et celui d’une série : la fiche de la série s’ouvre sur la saison, puis sur l’épisode, et la série sur son rayon ; la bibliothèque du banc sert les saisons sans rien télécharger. Le troisième maintient OK sur le bouton Retour du dock, deux écrans après l’accueil, et exige l’accueil.

Un parcours ouvre la recherche depuis le dock (0.9.7) : le champ prend la télécommande, la colonne de la recherche liste Chaînes, Films et Séries, et Menu ramène aux films, sur le titre laissé. Depuis un résultat, Gauche entre dans la colonne sur la catégorie de la recherche ; les séries puis les films, ouverts depuis le dock, montrent tout ce qu’ils tiennent, sans la recherche. Le parcours de la chaîne restaurée vérifie qu’une recherche enregistrée par la 0.9.6 avec la section n’est plus remise.

Deux parcours portent sur la 0.9.8. Le premier vérifie l’accueil : une seule barre, au pied de l’écran, à la taille de l’accueil, et ce qu’elle ne tient pas dans « Autres », dont l’éventail s’ouvre sous le nom de l’application et l’heure. Films sélectionné, le fond est celui des films, bien que l’accueil ait le sien ; « Autres » sélectionné, c’est celui de l’accueil. Le second masque le dock : les films prennent tout l’écran, sans le plan des zones ; Lecture/Pause fait le tour de la colonne et de la recherche ; Menu confie la télécommande à Retour, en haut de la colonne, puis ramène à l’accueil, qui garde sa barre. Sur le Mac, deux scénarios font de même au clavier. Le parcours des zones vérifie en plus que l’aperçu d’une chaîne lui reste quand la télécommande passe sur Regarder, puis sur Favoris : en 0.9.7, il s’arrêtait. Depuis la 0.9.10, il vérifie aussi que l’aperçu reste quand la télécommande quitte la liste pour la recherche, la colonne ou le dock.

Deux parcours portent sur le pointeur de la 0.9.9. Le premier mène le pointeur sur la liste des chaînes : le pouce vers le bas fait défiler la liste pendant que le pointeur garde sa hauteur, et la sélection change de chaîne. Depuis la 0.9.14, le pointeur doit garder sa forme au repos sur la liste, ne prendre celle du pointeur de défilement que pendant que la liste défile, la quitter une fois la liste arrêtée, et, remonté au-delà du haut de la liste, atteindre sa première rangée. Tiré vers la gauche, il sort de la liste, y revient, et son clic regarde la chaîne désignée. Le second ouvre Réglages › Télécommande en mode souris : le pointeur pousse la page jusqu’aux formes, sous son bas, et le clic choisit « Halo » ; il remonte sur « Classique », que le clic du pointeur ne choisissait pas en 0.9.8, et le clic rend la télécommande classique, avec la bulle du mode. Chaque lancement du banc remet le pointeur à ses réglages par défaut.

Un parcours porte sur la 0.9.10 : pendant un film en lecture simulée, dont la position avance comme celle que donne un moteur, le temps affiché sous l’image doit changer. Depuis la 0.9.10, seul ce bandeau suit la position ; l’écran ne la lit plus.

Trois captures portent sur la 0.9.11 : les Réglages en Fluide, comme une Apple TV HD les montre, la page coupée au bord de sa fenêtre (`settings-graphics-light`) ; la télévision dans le thème Néon et les films dans le thème Art déco, lancés avec `FLUX_UI_THEME`. Dans les deux dernières, le thème habille le dock et les fenêtres ; le focus natif doit se poser sur le contrôle attendu, comme dans les autres captures. Sur le Mac, les captures des thèmes de la galerie montrent de même la colonne et les panneaux de l’écran dans chaque thème. Le banc du Mac emporte désormais les images des docks dessinés, comme l’application : Néon 90, Verre nocturne et Art déco y paraissent tels qu’ils s’affichent, et non plus sur les icônes simples de leur repli.

Trois captures et un parcours portent sur la 0.9.12. Les captures montrent la télévision l’aperçu replié, puis la colonne aussi, et les films la colonne repliée, lancés avec `FLUX_UI_FOLDS` : le focus natif doit se poser sur le contrôle attendu, comme dans les autres captures. Le parcours replie l’aperçu puis le rouvre, replie la colonne puis la rouvre, la télécommande chaque fois sur le contrôle attendu, et tourne la page par son pied : Bas depuis la dernière rangée mène à Page suivante, et la page suivante s’ouvre sur son premier titre. Les parcours qui longent la ligne d’une chaîne comptent les deux cases du tableau et la touche qui replie l’aperçu. Sur le Mac, deux scénarios replient l’aperçu et la colonne au clavier et lisent ce que l’application a enregistré ; un troisième vérifie que Haut depuis la première chaîne mène à la recherche, au-dessus d’elle, et non à la touche de la colonne. Depuis la 0.9.12, la télévision du banc Mac s’ouvre sur sa première chaîne, comme l’écran le demande : jusqu’à la 0.9.11, le premier focus de la fenêtre la posait sur la première ligne de la colonne, et les scénarios du bord de l’écran partaient de là.

Un parcours porte sur la 0.9.13. Lancé dans les Réglages avec le pointeur et sans le dock (`FLUX_UI_DOCK_HIDDEN=1`), il mène le pointeur sur Accueil puis sur Retour, en haut de la colonne : chacun doit prendre la télécommande. Le clic sur Retour mène à l’accueil, dont la barre rouvre les Réglages ; le clic sur Accueil y ramène. Relancé sur les réglages posés sur l’image, il mène le pointeur sur une ligne de la colonne puis sur Fermer, et le clic doit fermer les réglages. Jusqu’à la 0.9.12, l’en-tête de la colonne des Réglages ne donnait pas leurs noms au pointeur, qui ne pouvait pas leur donner la télécommande.

Trois parcours portent sur la 0.9.14. Dans les films, la bannière doit nommer le film qui a la télécommande, et le fond de l’écran devenir son image une fois la sélection posée : son image large, puis, pour un film qui n’en a pas, son affiche étalée ; Gauche jusqu’à la colonne garde la bannière et l’image du film quitté. Les captures des films, de la recherche et du dock attendent l’image du film sélectionné et la nomment dans leur rapport (`selectionBackdropShown`). Les images larges de la fixture sont des paysages sans texte, de jour, au crépuscule et en mer : celle du jour, la plus difficile sous un texte blanc, est celle du film sélectionné d’abord. Les deux autres descendent au pied d’une page (« impossible d'aller sur boutons page precedente suivante », photo du téléviseur) : à la télévision, la colonne et l’aperçu repliés comme sur la photo, quatre chaînes par rangée, Bas depuis la deuxième puis la première chaîne de la dernière rangée doit mener à Page suivante, qui ouvre la page suivante sur sa première chaîne ; dans les films, cinq par rangée, Bas depuis le premier film de la dernière rangée. Le parcours des panneaux repliés, depuis la 0.9.12, descendait d’une rangée de deux chaînes, où Page suivante se tient sous la chaîne : sans le correctif, les deux nouveaux échouent.

Les parcours de mesure donnent le temps de calcul, les instructions, les cycles et la mémoire de l’application, et comptent ce qui se redessine : l’accueil, la télévision et le pointeur au repos, un film en lecture, une liste de 24 665 chaînes et une grille de 58 093 films parcourues à la télécommande, et, depuis la 0.9.14, la sélection posée une seconde sur dix films de suite, qui compose chaque fois l’image du fond. Ils ne jouent qu’avec `TEST_RUNNER_FLUX_UI_MEASURE=1`, hors de la CI : sur une machine hébergée, un temps ne se compare pas d’une exécution à l’autre (voir `docs/OPTIMISATION.md`).

Depuis la 0.9.15, le travail tvOS-device mesure aussi la pile du fil principal sur les écrans du bureau, dans une compilation optimisée du banc d’écrans lancée au simulateur (`scripts/test-tvos-stack.sh`) : chaque écran peint, au lancement, la partie libre de la pile, et dit à quelle profondeur la peinture a été recouverte. Une Apple TV ne donne que 1 Mo de pile à son fil principal, un simulateur les 8 Mo du Mac : la 0.9.14, verte à tous les autres bancs, s’arrêtait sur l’Apple TV de la chambre au chargement de sa liste (934 Ko au simulateur sur la liste des chaînes). La limite est de 512 Ko sur un Mac à puce Apple, la moitié de ce qu’a la télévision ; les simulateurs des machines hébergées exécutent du code Intel, d’où 768 Ko sur la CI (`FLUX_STACK_LIMIT_KB`). Un Mac à puce Apple ne peut pas mesurer ce code : ses simulateurs tvOS le refusent, même sous Rosetta. La limite de la CI se resserrera sur ce que donneront ses premiers passages ; la 0.9.14 dépassait 900 Ko au simulateur. Le résumé et les rapports de chaque écran sont dans `build/logs/tvos-stack/`, parmi les diagnostics du travail.

Depuis le 13 décembre 2026, `scripts/test-tvos-first-start.sh` rejoue le premier démarrage d’une Apple TV, hors CI : l’app de production démarre dans un simulateur temporaire, son dossier Application Support verrouillé comme sur l’appareil. Elle doit rester ouverte, garder sa bibliothèque personnelle dans ses préférences et ne rien écrire dans ce dossier. La version du 12 décembre s’arrêtait là sur les Apple TV, alors que le simulateur accepte ce dossier et que les captures rangent la bibliothèque dans un dossier temporaire. `--app` vérifie une app déjà compilée pour le simulateur ; `FLUX_PACKAGES_DIR` compile sans résoudre les paquets en ligne.

Un parcours vérifie qu’aucune touche ne reste morte au bord de l’écran, chaque appui venant après une pause. Depuis la télévision, Gauche mène à la colonne, puis au bouton Retour, puis à Réglages, la barre faisant le tour ; Droite revient à Retour. Bas mène au champ de recherche, Haut à l’icône TV, Haut encore dans l’écran ; de la quatrième chaîne, Droite mène à Regarder puis à Favoris, et Droite encore repart à gauche, hors du dock, à la même hauteur : sur la catégorie de la colonne qui se tient là (0.9.9 ; en 0.9.8, ce Droite ramenait à l’icône TV). Au bord de l’écran, tvOS ne propose aucun contrôle à la télécommande : quatre bandes invisibles, armées après une courte pause, reçoivent cet appui et le donnent au contrôle que le bord désigne.

Sur le Mac, le banc lit la sélection quand l’écran lui dit que la dernière touche d’un parcours a été jouée. Il la lisait jusque-là après un délai fixe de 1,8 seconde : quatorze touches en demandent au moins 1,3 ici — une demi-seconde d’attente, puis 60 millisecondes par touche —, et davantage sur une machine hébergée. Les deux premiers envois du lot (`65875ef`, `f29ee50`) y ont échoué sur le seul parcours de quatorze touches, celui qui ouvre le dossier du dock, lu en chemin sur Réglages, quatre icônes avant le dossier ; les huit parcours plus courts passaient, et celui qui referme le dossier, placé après, n’a pas été joué. Le premier diagnostic était faux : il supposait que le focus natif de la fenêtre, en retard d’une touche, ramenait la sélection en arrière, et l’attente que `f29ee50` avait ajoutée entre deux touches n’a rien changé ; elle est retirée. L’échec se reproduit ici à l’identique en portant chaque touche de 60 à 190 millisecondes, et le banc corrigé passe dans les mêmes conditions.

Une machine hébergée deux fois plus lente que d’habitude a fait échouer trois parcours du lecteur sur le commit `36236ca`. Deux échecs venaient du banc : après une vérification réussie, il relisait le nom et le cadre d’une commande pour son journal, alors que les commandes s’étaient retirées comme elles le doivent au bout de cinq secondes ; il ne les relit plus que si elles sont encore là. Le troisième venait de l’application : au lancement, la demande de focus sur Pause, faite une seule fois, avait été refusée. Elle est maintenant répétée jusqu’à ce que la commande dise avoir la télécommande.

Cette précaution du banc laissait une fenêtre : entre la question « est-elle encore là ? » et les trois lectures qui la suivaient — nom, focus, cadre —, une commande pouvait encore se retirer. Le premier envoi du lot du dock (`65875ef`) y a perdu son dernier parcours, celui du zapping, après que tout ce qu’il vérifie eut réussi. Le banc lit maintenant l’état d’un contrôle en une seule fois ; si le contrôle n’est plus là, cette lecture ne dit rien et n’est pas comptée comme un échec.

Le journal de cet échec montre aussi d’où venait le peu de marge. Chaque attente de XCTest commence par une seconde à elle, sur ce Mac comme sur une machine hébergée, et trois attentes séparaient le lancement du lecteur de la première vérification, pour des commandes qui restent cinq secondes : la marge était d’une seconde ici, de moins encore là-bas. Les trois parcours qui s’ouvrent sur ces commandes les regardent d’abord sans attendre. Celui qui lance une chaîne depuis le dock regarde d’abord son bandeau, qui reste quatre secondes : écrit avec deux attentes avant lui, il passait ici de justesse et n’aurait pas passé sur une machine hébergée.

**La patience des machines hébergées.** L’écran garde cinq secondes les commandes du lecteur, quatre le bandeau d’une chaîne et douze sa liste, puis les retire de lui-même ; les parcours agissent dans ces délais, au rythme d’une main. Une machine hébergée répond au banc environ trois fois plus lentement qu’un Mac, et il lui arrive de ne plus répondre du tout pendant plusieurs secondes : dans l’exécution de `f29ee50`, une question y est restée près de sept secondes sans réponse, et la liste des chaînes était partie quand le parcours du zapping a envoyé la touche suivante, alors que les quatorze autres parcours avaient passé. L’étape Apple TV du workflow pose donc `TEST_RUNNER_FLUX_UI_PATIENCE=3`, que les parcours transmettent à l’application lancée pour eux : ces trois délais y durent trois fois plus longtemps, et les parcours attendent d’autant ce qui doit se retirer. Sans cette variable — ici, et dans toute exécution locale — les délais sont ceux de l’application, et les parcours utilisent ces délais avant chaque envoi. Ce réglage n’est compilé que pour les bancs : l’application ne le lit jamais. Ce qui a retenu la machine sept secondes n’est pas connu.

Deux échecs de ces bancs ne se voient que sur les machines hébergées et ont été corrigés dans les bancs eux-mêmes : sous tvOS 26, l’identifiant du champ de recherche nomme aussi l’icône voisine, et le parcours interroge désormais le champ ; dans une fenêtre au premier plan, le premier focus natif arrive après l’ouverture et écrasait le résultat de touches envoyées trop tôt, que le banc Mac attend maintenant.

Le build 35 ajoute à cette même copie temporaire un bundle XCUITest tvOS. `XCUIRemote` envoie les directions, Valider et Menu au simulateur ; les tests attendent le focus réellement exposé par UIKit. Ils couvrent le passage France → Espagne, la réouverture et la fermeture du sélecteur, les déplacements après restauration et les commandes de reconnexion après un échec de source. Un marqueur d’accessibilité non interactif, compilé uniquement dans la fixture, permet de comparer ce focus avec la sélection dessinée par ContentView. Le résultat `.xcresult` et ses captures sont conservés ; aucun target de test n’est ajouté aux projets livrés.


Toutes les vérifications natives restent des étapes séparées après compilation. Leur échec bloque la livraison du job. Aucun score de fluidité sur Apple TV physique n’est déduit d’une capture ou d’un build.

Le workflow dispose uniquement de la permission GitHub `contents: read`. Il ne publie pas de release, ne modifie pas le dépôt et n’emploie aucun certificat de signature Apple. Une nouvelle exécution sur la même branche annule celle qui serait encore en cours.

### Mesurer le rythme d’affichage sur une Apple TV

Pour comparer deux révisions à effets maximums sur une Apple TV appairée, lancer le banc de développement depuis un Mac avec Xcode. L’option `--sources` permet d’utiliser le même instrument et le même catalogue sur deux copies de code produit. Choisir un répertoire de résultats neuf pour chaque révision.

```bash
python3 scripts/test-tvos-display-performance.py --device "$APPLE_TV_UDID" --team "$DEVELOPMENT_TEAM" --output "$RUN_OUTPUT"
```

Chaque phase garde aussi la liste de ses pauses (`hitches` : place dans la phase, durée, temps processeur du fil principal) et les compteurs du banc (`probes`). Une pause sans temps processeur est une attente ; sur l’Apple TV HD, celles qui ont été mesurées le 2 décembre étaient du calcul. Pour savoir lequel, un passage de diagnostic échantillonne la pile du fil principal pendant les pauses, puis un second script nomme les adresses avec le dSYM du banc et les symboles de l’appareil que garde Xcode. `xctrace` ne suit pas l’Apple TV HD : ce passage le remplace. Ses chiffres ne sont pas ceux d’un passage simple, et XCTest active l’accessibilité, dont le script indique la part.

```bash
python3 scripts/test-tvos-display-performance.py --stacks --samples 1 --device "$APPLE_TV_UDID" --team "$DEVELOPMENT_TEAM" --output "$DIAGNOSTIC_OUTPUT"
python3 scripts/name-tvos-display-stacks.py "$DIAGNOSTIC_OUTPUT/sample-1" --symbols "$HOME/Library/Developer/Xcode/tvOS DeviceSupport/AppleTV5,3 26.6.1 (23L781)/Symbols"
```

Le banc enregistre les intervalles entre rappels du `CADisplayLink` sur l’appareil, la fréquence mesurée, les intervalles au-delà de deux cycles et l’empreinte mémoire échantillonnée. Les parcours portent sur la grille, la fiche, le passage au lecteur et le retour. Les compteurs de décodage vidéo apparaissent lorsque le moteur les fournit. La cadence des rappels du fil principal et les images perdues par le décodeur sont des mesures distinctes.

## Vérification ciblée de la navigation tvOS

Le workflow `Native tvOS navigation check` réutilise
`scripts/test-tvos-catalog-ui.sh` sur `macos-26-intel`, avec Xcode
26.3 et la même patience de 3 que la CI complète. Il démarre sur les branches
`work/tvos-navigation-check-*` ou manuellement. La sélection de vingt-quatre parcours
vérifie les trois colonnes coulissantes, l'entrée depuis Pays/Langue et le
retour direct à la chaîne mémorisée, le titre et l'image de la sélection,
la fiche et le retour au film sélectionné, les crédits, la grande jaquette, le synopsis
complet, les favoris du dock, la position du pointeur, le retour au bouton de
reconnexion et le focus de la fiche plein écran. Elle vérifie aussi la lecture continue sous le bandeau de programmes, sa taille constante, le retour sur l’émission sélectionnée dans la grille et l’accès au guide depuis l’accueil. Les tests de disposition mesurent la place laissée au catalogue par le dock et retrouvent la sélection après la lecture d’un film. Une garde refuse tout nom
absent ou dupliqué. Trois jobs reçoivent les indices 0, 1 et 2 de cette même
liste, puis prennent un test sur trois : leur union contient les vingt-quatre
méthodes, sans omission ni duplication. Un groupe en échec n'annule pas les autres.

Ce passage ne produit pas les captures initiales de catalogue ni les autres
parcours de la suite complète. Les pièces jointes XCUIRemote et journaux sont
conservés, y compris en cas d'échec. Un artefact séparé
`tvos-navigation-check-text-<groupe>-<tentative>` regroupe les journaux, rapports JSON et pièces
jointes TXT, dont le manifeste, sans images ni bundle `.xcresult`, pour garder
les diagnostics consultables lorsque l'archive complète est trop volumineuse.
Un deuxième artefact `tvos-navigation-readable-<groupe>-<tentative>` ajoute
les captures PNG aux journaux et traces, sans les vidéos ni le bundle XCTest.
Les noms distinguent les trois groupes. Les deux archives légères sont
publiées avant l'archive native complète, y compris après un échec : deux
archives complètes précédentes avaient dépassé la limite de 512 Mio du
téléchargement par connecteur.
Le banc de pile reste exécuté par le workflow complet sur Intel. Les parcours
ciblés utilisent les mêmes méthodes, assertions et délais que la suite complète.

Les synopsis longs restent contrôlés page par page. Sur le simulateur, la
valeur d'accessibilité est tronquée à 512 caractères ; la fin visible est donc
lue par Vision dans la capture du `Text` de la dernière page. Le PNG et l'OCR
brut sont joints au résultat. Le texte, le nombre de pages et les dimensions
du produit ne sont pas modifiés pour le banc.

Le script affiche désormais le début et le résultat de chaque test pendant
son exécution, ainsi que les mesures natives de grille et les contrôles OCR.
Le journal complet est conservé par `tee` ; `pipefail` maintient l'échec de
la commande native même lorsque le filtre d'affichage réussit.

Les bancs ciblés de cette candidate ont d'abord demandé `macos-26` ARM, puis
sont passés au même pool Intel que la CI complète après plus de 25 minutes
sans runner. Le banc visuel Mac dispose des mêmes 20 minutes de capture que
la CI complète. Cette affectation ne modifie aucune attente de focus ou de
géométrie.

Le job de captures de la CI complète garde les journaux et JSON dans `apple-text-diagnostics-tvOS-*` et les PNG dans `apple-diagnostics-tvOS-*`. Les trois groupes XCUIRemote conservent leurs propres archives de texte, de captures lisibles et de diagnostics complets pendant 14 jours, y compris après un échec.

## Télécharger

1. Ouvrir [Actions](https://github.com/M4D135/FluxIPTV/actions).
2. Choisir l’exécution correspondant au commit voulu et consulter les résultats de ses jobs.
3. Dans **Artifacts**, télécharger le pack des sources ou les diagnostics de la plateforme voulue.
4. Pour le pack des sources, comparer l’empreinte du ZIP au fichier SHA-256 fourni et consulter le fichier indiquant le commit.

Les archives d’applications conservent leur structure et leurs permissions. Le build macOS n’est pas une distribution signée ou notariée. Le build tvOS Simulator cible le simulateur. Le build tvOS pour appareil est non signé ; ouvrir `FluxIPTV-AppleTV.xcodeproj` et sélectionner une équipe de signature pour l’installation sur une vraie Apple TV.

## Relancer

Depuis le workflow, utiliser **Run workflow** et choisir `main` ou une branche de travail. Depuis une exécution déjà terminée, **Re-run jobs** permet de retenter les jobs. Un push du correctif lance automatiquement une nouvelle exécution sur les branches couvertes.

Pour lancer localement les mêmes compilations Apple depuis un Mac disposant de Xcode :

```bash
bash scripts/build-platforms.sh macOS
bash scripts/build-platforms.sh tvOS
bash scripts/build-platforms.sh tvOS-device
```

Sans argument, le script compile les trois destinations ci-dessus. Un argument invalide échoue immédiatement. Les logs et résultats Xcode sont écrits dans le répertoire `build/` du projet ; ce répertoire n’est pas suivi par Git.

## Lire un échec

Un job qui échoue avant l’affectation d’un runner et sans étape exécutée n’a pas compilé le projet. Lire le message de l’exécution GitHub avant de conclure à une erreur Swift. Quand Xcode a démarré, le journal et le résultat `.xcresult` permettent d’identifier les erreurs réelles. Une compilation réussie reste distincte d’un essai de lecture et de navigation sur appareil.
