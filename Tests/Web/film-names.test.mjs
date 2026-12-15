import test from "node:test";
import assert from "node:assert/strict";
import { comparable, nameWords, readableName } from "../../web/film-names.mjs";
import { summaryAddress } from "../../web/fiche-facts.mjs";

test("les anciennes WebView comparent les titres et ouvrent les résumés sans replaceAll", () => {
  const descriptor = Object.getOwnPropertyDescriptor(String.prototype, "replaceAll");
  try {
    delete String.prototype.replaceAll;
    assert.equal(comparable("The Fast & The Furious"), "fast the furious");
    assert.equal(summaryAddress("fr", "Un long titre"), "https://fr.wikipedia.org/api/rest_v1/page/summary/Un_long_titre");
  } finally { Object.defineProperty(String.prototype, "replaceAll", descriptor); }
});

test("English et French restent dans le nom du film sauf étiquette technique", () => {
  for (const [raw, name] of [
    ["FR - Johnny English (2003) 1080p", "Johnny English"],
    ["French Connection (1971)", "French Connection"],
    ["JOHNNY ENGLISH (2003)", "JOHNNY ENGLISH"],
    ["Dune FRENCH (2021)", "Dune"],
    ["Dune | English (2021)", "Dune"],
  ]) {
    assert.equal(readableName(raw), name);
    assert.deepEqual(nameWords(raw), name.toLowerCase().split(" "));
  }
});

test("la recherche et le filtre reconnaissent les étiquettes sans tronquer un titre en capitales", async () => {
  const { localeFor } = await import("../../web/media-locale.mjs");
  for (const [title, name, language] of [
    ["ROCKY - BALBOA (2006)", "ROCKY - BALBOA", "unclassified"],
    ["STAR WARS : L’épisode (2002)", "STAR WARS : L’épisode", "unclassified"],
    ["4K-FR - Dune", "Dune", "fr"], ["[VF] Dune", "Dune", "fr"],
    ["|EN| Dune", "Dune", "en"], ["FR: Dune", "Dune", "fr"],
    ["[HD] [VOSTFR] Dune", "Dune", "vo"], ["[4K] FR - Dune", "Dune", "fr"],
  ]) {
    assert.equal(readableName(title), name, title);
    assert.equal(localeFor({ kind: "movie", title }), language, title);
  }
});
