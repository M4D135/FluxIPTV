# Relecture des traductions de Dock IPTV 0.9.57

Dock IPTV est un lecteur IPTV (Apple TV, Mac, iPhone, Android TV, web). L'interface est écrite en français ;
l'anglais en est la version de référence pour traduire.

- `source.json` : chaque texte de l'interface, `{"t0000": {"en": "...", "fr": "..."}}`.
- `brouillons/<langue>.json` : la traduction automatique actuelle, `{"t0000": "..."}`, faite depuis l'anglais.
  Langues : de it nl pl tr uk ko zh-Hant (Taïwan) hi he el sv da nb fi cs sk hu ro hr ca id ms th vi.

Ce qu'on attend, pour une langue : relire chaque brouillon contre l'anglais (le français lève les ambiguïtés) et
corriger ce qui est faux, infidèle (sens ajouté, perdu ou changé), mal orthographié ou inventé, resté en français
ou en anglais, dans un autre alphabet, peu naturel pour un natif, ou nettement plus long qu'il ne faut pour un bouton
de télévision. Terminologie habituelle des apps d'Apple dans la langue. Ne pas toucher à ce qui est déjà juste.

Règles : garder exactement `%@`, `%lld`, `%1$@`, `%2$@`, `%%` (mêmes nombre et ordre, sauf formes numérotées),
les espaces de début et de fin ; ne jamais traduire Dock IPTV, IPTV, Xtream, Xtream Codes, M3U, XMLTV, EPG,
Apple TV, Mac, iPhone, iPad, Android TV, LG, webOS, Windows, Linux, YouTube, TMDB, Wikidata, VLC, AirPlay, Siri,
URL, HTTP, HTTPS, Wi-Fi, VPN, 4K, HD, HDR, Dolby.

Résultat : `corrections/<langue>.json`, `{"t0123": "texte corrigé"}`, seulement les textes corrigés.

## Ajout : six langues plus anciennes

Après `vi`, relire de la même façon `brouillons/es.json`, `pt.json`, `ru.json`, `zh-Hans.json`, `ja.json`, `ar.json`
(traductions antérieures à 0.9.57 ; 14 textes y sont neufs). `pt` = portugais du Brésil : harmoniser (« tela », pas
« ecrã » ; aucun mot espagnol). Résultat : `corrections/<langue>.json`, comme pour les autres.

Contexte : « Two hours earlier » et « Two hours later » sont deux boutons du guide TV qui décalent la grille de deux
heures vers le passé ou vers l'avenir, pas « il y a deux heures » ni « dans deux heures ».
