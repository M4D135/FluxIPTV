# Politique de confidentialité de Dock IPTV sur Windows

Mise à jour le 20 décembre 2026. Dock IPTV lit sur votre ordinateur les sources que vous ajoutez. Vous pouvez l’utiliser sans compte Dock IPTV. L’application ne contient ni publicité ni outil de mesure d’audience.

## Sources et stockage

Sur Windows, « Mémoriser la source sur cet appareil » est coché par défaut pour les comptes Xtream, les adresses et les fichiers M3U. Décochez cette case avant de valider pour utiliser la source uniquement pendant la session en cours.

Lorsque vous ajoutez un compte Xtream ou une adresse M3U avec « Mémoriser la source sur cet appareil », l’application garde le serveur, le lien et, s’il y en a, les identifiants dans le dossier de données de votre session Windows. Ils y sont chiffrés, avec une clé rangée dans le même dossier : elle évite qu’ils se lisent en clair dans un fichier, elle ne les protège pas d’une personne ou d’un programme qui a accès à votre session. Sans cette option, la source n’est gardée qu’en mémoire et disparaît à la fermeture. La liste du fournisseur, ou la copie d’une playlist importée, est gardée chiffrée de la même façon pour s’ouvrir sans attendre. Les URL d’une playlist peuvent elles-mêmes contenir des identifiants.

## Lecture et personnalisation

Les choix de langue, les filtres, les recherches récentes, les favoris, le dock, les profils et les réglages sont conservés sur l’ordinateur. L’historique de lecture conserve l’identifiant du titre, sa position, sa durée, la date de lecture et son état de visionnage. Il garde au plus les 1 000 entrées les plus récentes. Le diagnostic garde les mesures des huit dernières lectures, sans titre, sans adresse et sans identifiant ; un diagnostic exporté ne va que dans le fichier que vous choisissez. L’éditeur ne reçoit rien de tout cela.

## Qui reçoit les requêtes de lecture

Votre fournisseur reçoit les requêtes de catalogue, d’identification et de lecture nécessaires au service choisi. Les serveurs auxquels renvoient la playlist et le catalogue peuvent aussi fournir les flux, jaquettes, images et aperçus. Comme lors de toute connexion Internet, chacun des serveurs contactés reçoit votre adresse IP et les renseignements techniques nécessaires à la réponse. Leur conservation dépend du responsable du serveur.

## Jaquettes et fiches gardées sur l’ordinateur

Pour ne pas redemander ce qu’elle a déjà reçu, l’application garde les images affichées, jaquettes et logos, et ce que votre fournisseur dit d’un titre : résumé, distribution, saisons, épisodes. Les images restent dans la place choisie dans Réglages › Bibliothèque, les plus anciennes partant les premières ; chacune est un fichier nommé par une empreinte de son adresse. Les fiches sont chiffrées comme les identifiants et rangées sous le numéro du titre, sans son nom.

Avec « Préparer à l’avance », l’application demande aussi, quand elle est au repos, les fiches et les jaquettes de vos titres et des derniers ajoutés ; si vous choisissez « Toute la bibliothèque », celles des autres titres de vos langues et de vos pays aussi, sauf ceux des catégories pour adultes. Une playlist M3U ne donne pas de fiche : seules ses jaquettes sont demandées. Ces demandes vont aux mêmes serveurs que celles de l’affichage, jamais pendant une lecture. Elles se font aussi sur une connexion limitée : « Non » les arrête. « Vider » efface les jaquettes et les fiches gardées ; supprimer une source efface ses fiches.

## Guide des programmes

Lorsque vous ouvrez le Guide TV, regardez une chaîne ou en choisissez une sur l’écran d’accueil, l’application demande ses programmes à votre fournisseur Xtream avec vos identifiants, ou télécharge le guide XMLTV que la playlist M3U annonce. Le serveur du guide reçoit votre adresse IP et les paramètres de l’adresse demandée. Les programmes ne sont gardés qu’en mémoire, jusqu’à la fermeture.

## Portraits et logos

Un portrait de distribution manquant peut être recherché auprès de TVmaze avec le nom de la personne créditée. Le compte du fournisseur et le nom du film ne font pas partie de cette recherche. [Confidentialité de TVmaze](https://www.tvmaze.com/site/privacy)

Pour une chaîne dont le fournisseur n’a pas donné d’image, l’application peut afficher le logo public de cette chaîne. L’adresse de ce logo est calculée sur l’ordinateur à partir du nom de la chaîne et de son pays ; seule cette adresse est demandée au dépôt public tv-logo/tv-logos (raw.githubusercontent.com). Les logos introuvables sont mémorisés pour ne pas reposer la question. [Dépôt tv-logo/tv-logos](https://github.com/tv-logo/tv-logos)

« Afficher les jaquettes », dans Réglages › Apparence, arrête l’affichage de toutes ces images et la recherche des portraits.

## Bandes-annonces

Lorsque « Chercher les bandes-annonces en ligne » est activé dans Réglages › Apparence, ouvrir la fiche d’un film ou d’une série peut déclencher quelques recherches. Le nom du titre, son année et ses numéros publics sont envoyés à Wikidata (wikidata.org), à Internet Archive (archive.org), à l’API de recherche de l’iTunes Store d’Apple (itunes.apple.com) et à KinoCheck (api.kinocheck.com). L’identifiant d’une vidéo trouvée est envoyé à youtube.com pour vérifier qu’elle est en ligne. Le compte du fournisseur, l’adresse de la source et l’historique de lecture n’en font pas partie. La réponse est gardée trente jours au plus, pour 300 titres au plus.

Une bande-annonce se lit dans la fiche, depuis le serveur qui la donne ou dans le lecteur incrusté de YouTube, qui communique alors avec ce service selon sa propre politique. [Confidentialité de Google](https://policies.google.com/privacy) · [Conditions et confidentialité d’Internet Archive](https://archive.org/about/terms.php) · [Confidentialité de Wikidata](https://foundation.wikimedia.org/wiki/Policy:Privacy_policy) · [Confidentialité d’Apple](https://www.apple.com/legal/privacy/fr-ww/) · [Conditions d’usage de l’API KinoCheck](https://kinocheck.com/api-terms-of-use)

## Fiches complétées

Lorsque « Compléter les fiches avec des sources extérieures » est activé dans Réglages › Apparence, ouvrir la fiche d’un titre auquel le fournisseur ne donne pas de résumé ou d’images déclenche quelques recherches. Le titre et son année sont envoyés à Wikidata, puis l’article est lu sur Wikipédia (wikipedia.org) dans la langue de l’interface. Pour une série, son numéro public IMDb, ou à défaut son nom, est envoyé à TVmaze (api.tvmaze.com) pour les images de ses épisodes. La réponse est gardée trente jours au plus, pour 300 titres au plus.

Si vous saisissez une clé gratuite de The Movie Database, elle reste sur l’ordinateur ; le nom du titre, son année et son numéro public sont alors envoyés avec elle à api.themoviedb.org. Sans clé, rien n’est demandé à The Movie Database. [Confidentialité de The Movie Database](https://www.themoviedb.org/privacy-policy)

## Mises à jour

L’application consulte la dernière version publiée sur flux.estrasse.fr. Une mise à jour n’est téléchargée et installée que lorsque vous la demandez, et sa signature est vérifiée.

## Conservation et effacement

Les sources et les réglages restent sur l’ordinateur jusqu’à leur modification ou leur suppression. Dans Réglages › Sources, supprimer une source efface ses identifiants, sa liste et ses fiches. Dans Réglages › Bibliothèque, « Effacer l’historique » efface les positions de lecture et les mesures du diagnostic. Supprimer le dossier de l’application n’efface pas ses données : elles sont dans le dossier « Dock IPTV » des données d’applications de votre session (%APPDATA%). Toute demande concernant les journaux d’un fournisseur doit être adressée directement à ce fournisseur.

## Contacter le projet

Pour une question sur le fonctionnement de Dock IPTV, utilisez le suivi public du projet GitHub. Les messages qui y sont publiés sont visibles de tous. Gardez privés votre playlist, votre adresse de flux, vos identifiants et vos journaux non expurgés. [Questions sur Dock IPTV](https://github.com/M4D135/FluxIPTV/issues)
