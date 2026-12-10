# Politique de confidentialité de Dock IPTV sur Apple

Mise à jour le 4 décembre 2026. Dock IPTV, anciennement FLUX IPTV, lit les sources que vous ajoutez sur Mac, iPhone, iPad et Apple TV. Vous pouvez l’utiliser sans compte Dock IPTV. L’application ne contient ni publicité ni outil de mesure d’audience.

## Sources et stockage

Lorsque vous ajoutez un compte Xtream ou une adresse M3U, l’application conserve le serveur, le lien et, s’il y en a, les identifiants dans le trousseau de l’appareil. Sur Mac, vous pouvez choisir un fichier privé sur votre Mac à la place du trousseau. Si vous importez une playlist locale, l’application en conserve une copie. Les URL d’une playlist peuvent elles-mêmes contenir des identifiants.

## Lecture et personnalisation

Les noms des sources, les choix de langue, les filtres, les recherches récentes, les favoris, le dock et les réglages sont conservés sur l’appareil. L’historique de lecture conserve l’identifiant du titre, sa position, sa durée, la date de lecture et son état de visionnage. Il garde au plus les 1 000 entrées les plus récentes. L’éditeur ne reçoit pas cet historique.

## Qui reçoit les requêtes de lecture

Votre fournisseur reçoit les requêtes de catalogue, d’identification et de lecture nécessaires au service choisi. Les serveurs auxquels renvoient la playlist et le catalogue peuvent aussi fournir les flux, jaquettes, images et aperçus. Comme lors de toute connexion Internet, chacun des serveurs contactés reçoit votre adresse IP et les renseignements techniques nécessaires à la réponse. Leur conservation dépend du responsable du serveur.

## Guide des programmes sur Mac et Apple TV

Lorsque vous ouvrez le Guide TV, regardez une chaîne en direct ou en choisissez une sur l’écran d’accueil, l’application peut télécharger les horaires depuis le serveur du guide XMLTV. Elle utilise l’adresse du guide saisie dans Réglages › Sources, celle annoncée par la playlist M3U ou celle de votre fournisseur Xtream. Le serveur du guide reçoit votre adresse IP et les paramètres de l’adresse demandée. Pour le guide automatique Xtream, ces paramètres comprennent votre identifiant et votre mot de passe. Une adresse de guide saisie manuellement peut aussi contenir un jeton d’accès. L’application la conserve avec les informations privées de la source.

L’appareil garde en cache les identifiants et noms de chaînes, les horaires, les titres et les descriptions disponibles. Une empreinte de l’adresse du guide permet de reconnaître le cache correspondant. Tant que vous consultez le guide ou regardez le direct, l’application tente de renouveler ces données après six heures. Un guide téléchargé reste utilisable pendant sept jours au maximum. Le cache des guides de toutes les sources est limité à 128 Mio.

## Portraits et vidéos externes

Lorsque les illustrations sont activées, un portrait de distribution manquant peut être recherché auprès de TVmaze avec le nom de la personne créditée. Une correspondance exacte peut entraîner le téléchargement de son portrait. Le compte du fournisseur et le nom du film ne font pas partie de cette recherche. Vous pouvez désactiver cette recherche en désactivant « Afficher les jaquettes » dans Réglages › Apparence. Lorsque le lecteur intégré d’une bande-annonce YouTube s’affiche sur Mac, iPhone ou iPad, il communique avec Google et YouTube. L’identifiant de la vidéo et l’origine de l’application sont utilisés pour l’intégration. Les données reçues par ces services relèvent de leurs propres politiques. [Confidentialité de TVmaze](https://www.tvmaze.com/site/privacy) · [Confidentialité de Google](https://policies.google.com/privacy)

Lorsque « Chercher les bandes-annonces en ligne » est activé dans Réglages › Apparence, ouvrir la fiche d’un film ou d’une série dont la source ne fournit pas de bande-annonce directement lisible déclenche quelques recherches (une seule bande-annonce par série, jamais par épisode). Le nom du film, sans son étiquette de langue, son année et son numéro public dans The Movie Database, quand la source les donne, sont envoyés à Wikidata (wikidata.org) pour retrouver son titre original et sa langue. Ces titres sont envoyés à Internet Archive (archive.org) pour y chercher sa bande-annonce. Si elle s’y trouve, son fichier est lu depuis archive.org. Ces titres sont aussi envoyés à l’API de recherche publique de l’iTunes Store d’Apple (itunes.apple.com), avec le pays de la boutique choisi dans la langue de l’interface, puis le pays des États-Unis pour la version originale, pour y chercher un extrait de sa bande-annonce ; si l’extrait s’y trouve, il est lu depuis son adresse, sans clé ni compte. Une bande-annonce se lit toujours dans la fiche : aucun bouton n’ouvre YouTube, un navigateur ou une autre application. Sur Apple TV, qui ne peut pas incruster YouTube, seule une vidéo directement lisible sert ; sinon le bouton « Bande-annonce » n’apparaît pas. Pour une série, seuls Wikidata et, avec votre clé, The Movie Database sont interrogés. Si vous saisissez une clé gratuite de The Movie Database dans Réglages › Apparence › Fiches, elle reste sur l’appareil, n’est plus jamais affichée en clair et n’est écrite dans aucun journal ; le nom du titre, son année et son numéro public sont alors envoyés avec elle à api.themoviedb.org pour y lire ses bandes-annonces. Sans clé, rien n’est demandé à The Movie Database. Sur les appareils où le lecteur YouTube s’affiche dans l’application, l’identifiant des vidéos que la source ou Wikidata désigne est envoyé à youtube.com pour vérifier qu’elles sont en ligne et lire leur titre. Le compte du fournisseur, l’adresse de la source et l’historique de lecture ne font pas partie de ces recherches. L’appareil garde la réponse pendant un mois au plus, pour 400 films au plus, afin de ne pas reposer la question. Vous pouvez désactiver ces recherches dans Réglages › Apparence. [Conditions et confidentialité d’Internet Archive](https://archive.org/about/terms.php) · [Confidentialité de Wikidata](https://foundation.wikimedia.org/wiki/Policy:Privacy_policy) · [Confidentialité d’Apple](https://www.apple.com/legal/privacy/fr-ww/) · [Confidentialité de The Movie Database](https://www.themoviedb.org/privacy-policy)

## Mises à jour et démonstration

L’édition App Store reçoit ses mises à jour par Apple. Les éditions distribuées directement peuvent consulter le manifeste de version ou le flux de mise à jour sur flux.estrasse.fr. La playlist publique de démonstration et sa mire, si vous les ouvrez, sont servies par GitHub. [Confidentialité de GitHub](https://docs.github.com/fr/site-policy/privacy-policies/github-general-privacy-statement)

## Conservation et effacement

Les sources et les réglages restent sur l’appareil jusqu’à leur modification ou leur suppression. Dans Réglages › Sources, supprimer une source retire sa configuration, demande l’effacement de ses identifiants et supprime la copie de sa playlist importée ainsi que le cache de son guide. Les favoris et les épingles du dock liés à cette source sont retirés. Dans Réglages › Bibliothèque, « Effacer l’historique » efface les positions de lecture de toutes les sources. Vous pouvez également retirer un titre d’une liste depuis le menu Favoris. Toute demande concernant les journaux d’un fournisseur doit être adressée directement à ce fournisseur.

## Contacter le projet

Pour une question sur le fonctionnement de Dock IPTV, utilisez le suivi public du projet GitHub. Les messages qui y sont publiés sont visibles de tous. Gardez privés votre playlist, votre adresse de flux, vos identifiants et vos journaux non expurgés. [Questions sur Dock IPTV](https://github.com/M4D135/FluxIPTV/issues)
