"""Écrit web/langues/<code>.json (texte français → texte traduit) depuis web/Localizable.xcstrings.

Android TV et le bureau (Windows, Linux) ne lisent que le fichier de la langue affichée.
À relancer après chaque changement du catalogue ; Tests/Web/interface-language.test.mjs vérifie qu'ils concordent.
"""
import json
import re
from pathlib import Path
from tempfile import TemporaryDirectory


def unique(pairs):
    values = dict(pairs)
    if len(values) != len(pairs):
        raise ValueError("Clé en double dans le catalogue.")
    return values


def slots(text):
    # Match the position and type checks in interface-language.test.mjs.
    matches = re.findall(r"%(?:([0-9]+)\$)?(lld|@)", text)
    return sorted((position or str(index), kind) for index, (position, kind) in enumerate(matches, 1))


racine = Path(__file__).resolve().parent.parent
catalogue = json.loads((racine / "web/Localizable.xcstrings").read_text(encoding="utf-8"), object_pairs_hook=unique)["strings"]
dossier = racine / "web/langues"
# Only French and English ship (David, 10/12). Validate before replacing any bundle.
if not catalogue:
    raise SystemExit("Catalogue vide.")
textes = {}
for cle, entree in sorted(catalogue.items()):
    langues = entree.get("localizations", {})
    if set(langues) != {"fr", "en"}:
        raise SystemExit(f"Langues inattendues pour {cle!r}.")
    expected = slots(cle)
    for code, traduction in langues.items():
        valeur = traduction.get("stringUnit", {}).get("value")
        if not isinstance(valeur, str) or not valeur.strip():
            raise SystemExit(f"Traduction absente pour {cle!r} ({code}).")
        if slots(valeur) != expected:
            raise SystemExit(f"Paramètres incompatibles pour {cle!r} ({code}).")
    textes[cle] = langues["en"]["stringUnit"]["value"]

dossier.mkdir(exist_ok=True)
sortie = dossier / "en.json"
with TemporaryDirectory(dir=dossier) as travail:
    fichier = Path(travail) / sortie.name
    fichier.write_bytes((json.dumps(textes, ensure_ascii=False, separators=(",", ":")) + "\n").encode())
    fichier.replace(sortie)
for ancien in dossier.glob("*.json"):
    if ancien != sortie:
        ancien.unlink()
print("1 langue écrite dans", dossier.relative_to(racine))
