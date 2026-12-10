# Archive des 33 langues de l'interface — 10/12/2026

David, 10/12/2026 : « les langues c ptet trop, on va rester sur français anglais, le reste garde
de coté dans le github mais vire tout ».

Ce dossier garde une copie exacte, au 10/12/2026 (commit `e7121d9`, étiquette git
`langues-33-20261210`), des catalogues complets à 33 langues de l'interface :

- `Localizable.xcstrings` : la copie de `web/Localizable.xcstrings` avant la reduction à
  français et anglais. C'est le catalogue des textes de l'interface (page web, Android TV,
  LG, bureau et applications Apple : les trois projets Xcode le référencent).
- `InfoPlist.xcstrings` : la copie de `FluxIPTVMac/InfoPlist.xcstrings` avant la reduction
  (textes du plist d'information : nom de l'app, descriptions d'usage).

Ces fichiers ne sont lus par aucune application et n'entrent dans aucun paquet (Android,
Apple, bureau, webOS) : c'est une archive pour le dépôt GitHub, rien d'autre.

## Remettre une langue

1. Reprendre la copie ici avec la langue voulue (par exemple `de`) : chaque entrée a
   `localizations.<code>.stringUnit.value`.
2. Dans `web/Localizable.xcstrings` et `FluxIPTVMac/InfoPlist.xcstrings`, remettre
   l'entrée de la langue dans chaque texte (même mise en forme :
   `json.dumps(indent=1, ensure_ascii=False)` + saut de ligne final).
3. Ajouter le code à `web/interface-language.mjs` (`interfaceLanguages`) et à
   `FluxIPTVMac/InterfaceLanguage.swift` (`options`), et à `knownRegions` des trois
   projets Xcode (`scripts/generate-xcodeproj.py` les régénère).
4. Relancer `python3 scripts/web-langues.py` (écrit `web/langues/<code>.json`) et
   `node scripts/web-locaux.mjs > web/locale-names.mjs` si la table des noms doit
   retrouver une colonne pour cette langue d'interface.
5. Les tests `Tests/Web/interface-language.test.mjs` et
   `Tests/Native/TVRemoteNavigationTests.swift` (réglage › langue) comptent les langues :
   les mettre à jour avec la liste rendue.