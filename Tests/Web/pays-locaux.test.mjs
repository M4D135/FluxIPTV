import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";

// The Android box of David has no complete CLDR data: a reduced device answers its own code to
// every name asked of it. It is stubbed here before the page is imported, and the page must
// never consult it again — detection and display both come from the static table
// (web/locale-names.mjs, written by scripts/web-locaux.mjs).
Intl.DisplayNames = class {
  of(code) { return code; }
};
const { localeFor, localeName } = await import("../../web/media-locale.mjs");

// The same fixtures, with the answer of LiveCountry.detectCode(in:) on Apple platforms; the
// Swift side reads them too (Tests/FluxIPTVCoreTests/LiveCountryParityTests.swift).
const fixtures = JSON.parse(readFileSync(new URL("../fixtures/pays.json", import.meta.url), "utf8"));

test("la page web rend les mêmes pays que LiveCountry.detectCode(in:) sur les fixtures", () => {
  assert.ok(fixtures.length >= 100, "une centaine de noms de catégories, au moins");
  for (const row of fixtures) {
    assert.equal(localeFor({ kind: "live", group: row.category, title: "" }), row.code ?? "unclassified",
      row.category);
  }
});

test("sans les données CLDR de l'appareil, un pays se détecte et s'affiche quand même", () => {
  assert.equal(localeFor({ kind: "live", group: "FRANCE 2", title: "" }), "FR");
  assert.equal(localeFor({ kind: "live", group: "🇩🇪 MUSIC", title: "" }), "DE");
  assert.equal(localeFor({ kind: "live", group: "FR: CANAL+", title: "" }), "FR");
  assert.equal(localeFor({ kind: "live", group: "UK | News", title: "" }), "GB");
  assert.equal(localeFor({ kind: "live", group: "AFRICA SPORT", title: "" }), "unclassified");
  assert.equal(localeName("FR", "live"), "France (FR)");
  assert.equal(localeName("DE", "live"), "Allemagne (DE)");
  assert.equal(localeName("unclassified", "live"), "Pays non identifié");
});

test("les langues se détectent et s'affichent sans les données de l'appareil", () => {
  assert.equal(localeFor({ kind: "movie", group: "FR - ESSAI 1", title: "" }), "fr");
  assert.equal(localeFor({ kind: "movie", group: "VOSTFR", title: "" }), "vo");
  assert.equal(localeFor({ kind: "series", title: "EN - Dune", group: "" }), "en");
  assert.equal(localeName("fr", "movie"), "Français (FR)");
  assert.equal(localeName("vo", "movie"), "Version originale");
  assert.equal(localeName("mul", "series"), "Multilingue");
  assert.equal(localeName("unclassified", "movie"), "Langue non identifiée");
});
test("une nouvelle liste recalcule les pays, même sur une ligne réutilisée ou incomplète", async () => {
  const { forgetLocales } = await import("../../web/media-locale.mjs");
  const row = { kind: "live", group: "FR | Info" };
  assert.equal(localeFor(row), "FR");
  row.group = "UK | Info";
  forgetLocales();
  assert.equal(localeFor(row), "GB");
  assert.equal(localeFor({ kind: "movie", group: {} }), "unclassified");
  assert.equal(localeFor({ kind: "live", group: ["FR"] }), "unclassified");
  assert.equal(localeFor({ kind: "live", group: "🇫" }), "unclassified");
  assert.equal(localeFor({ kind: "live", group: "🇫🇷" + " info".repeat(10000) }), "FR");
  assert.equal(localeFor({ kind: "series", group: "HD 2024 VOSTFR" + " suite".repeat(10000) }), "vo");
});

test("chaque entrée des tables statiques est reconnue en début de catégorie", async () => {
  const { countryNames, countryDisplay, languageNames, languageDisplay, likely } = await import("../../web/locale-names.mjs");
  for (const [label, code] of countryNames) {
    assert.equal(localeFor({ kind: "live", group: label + " | Sport" }), code, label);
    assert.ok(countryDisplay[code].every(Boolean));
  }
  for (const [label, code] of languageNames) {
    assert.equal(localeFor({ kind: "movie", group: "HD " + label + " - Films" }), code, label);
    assert.ok(languageDisplay[code].every(Boolean));
  }
  for (const code of Object.values(likely)) assert.ok(languageDisplay[code].every(Boolean));
  assert.equal(localeFor({ kind: "movie", group: "NEW HD FR - Films" }), "fr");
});
