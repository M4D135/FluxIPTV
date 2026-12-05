# Consigne n° 2 pour ChatGPT — Dock IPTV sur Android TV (5/12/2026, 17 h 45)

Même rôle, mêmes règles que `CONSIGNE.md` (écrire seulement dans `analyses/` de cette branche, rien de secret,
`fichier:ligne` sur `work/fluxiptv-web`, ce qui n'est pas vérifié est dit). Code à lire : branche `work/fluxiptv-web`,
commit `339db0e` (0.9.57 publiée ce jour).

Signalement de David (photo de sa télé, boîtier **Xiaomi TV Box** sous Android TV, appli 0.9.57 ou proche) :
« android souci aperçu et il est assez lent ». Sur la photo, écran Télévision (« 9 819 chaînes en direct ») : toutes
les cartes de chaînes montrent la même icône générique de télévision, aucun logo ni aperçu ; le dock en bas.

## Tâche 3 — `analyses/android.md`
1. **Aperçus et logos.** `ports/android/src/fr/estrasse/flux/FluxActivity.java:66` règle la WebView en
   `MIXED_CONTENT_NEVER_ALLOW`. Les logos et les flux des fournisseurs IPTV sont très souvent en `http://`, la page en
   `https://`. Confirme ou infirme que c'est la cause des cartes sans logo et de l'aperçu qui ne marche pas (trouve
   comment le web charge logos et aperçu en direct, et comment l'appli Android lit les flux). Propose le correctif le
   plus sûr : par exemple, côté natif, servir seulement les images (et l'aperçu si possible) par
   `shouldInterceptRequest` en gardant `NEVER_ALLOW` pour le reste, ou `MIXED_CONTENT_COMPATIBILITY_MODE` avec ce qu'il
   ouvre exactement. Diff complet.
2. **Lenteur sur un boîtier faible** (Xiaomi TV Box : puce Amlogic, GPU Mali, 2 Go). Cherche ce qui coûte dans le port
   web tel qu'Android l'ouvre (`?platform=android`) : `backdrop-filter` (23 dans `web/style.css`), ombres, flous,
   animations, taille du DOM pour ~10 000 chaînes (virtualisation ?), images de fond, travail JS sur le fil principal.
   `web/tv-compat.js` est un paquet minifié : trouve ses sources dans le dépôt et analyse-les. Classe par gain attendu,
   correctif proposé (diff) au même aspect, ou un rendu allégé automatique sous Android TV si l'aspect ne peut pas rester
   identique (le dire), et comment le mesurer (WebView en débogage distant, traces de performance, émulateur Android TV).
3. Si le web et Android TV partagent ces défauts avec d'autres ports (navigateur, Windows, Linux, LG), le dire.

Fin : ajoute à `analyses/FINI.md` une section « Android » de cinq lignes.
