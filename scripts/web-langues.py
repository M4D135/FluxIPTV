"""Écrit web/langues/<code>.json (texte français → texte traduit) depuis web/Localizable.xcstrings.

Android TV et le bureau (Windows, Linux) ne lisent que le fichier de la langue affichée.
À relancer après chaque changement du catalogue ; Tests/Web/interface-language.test.mjs vérifie qu'ils concordent.
"""
import json
from pathlib import Path

racine = Path(__file__).resolve().parent.parent
catalogue = json.loads((racine / "web/Localizable.xcstrings").read_text())["strings"]
dossier = racine / "web/langues"
dossier.mkdir(exist_ok=True)
codes = sorted({code for entree in catalogue.values() for code in entree.get("localizations", {})} - {"fr"})
for ancien in dossier.glob("*.json"):
    if ancien.stem not in codes:
        ancien.unlink()
for code in codes:
    textes = {cle: entree["localizations"][code]["stringUnit"]["value"]
              for cle, entree in sorted(catalogue.items()) if code in entree.get("localizations", {})}
    (dossier / f"{code}.json").write_text(json.dumps(textes, ensure_ascii=False, separators=(",", ":")) + "\n")
print(len(codes), "langues écrites dans", dossier.relative_to(racine))
