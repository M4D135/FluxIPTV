import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { interfaceLanguages, resolveLanguage, setInterfaceLanguage, t } from "../../web/interface-language.mjs";

const catalog = JSON.parse(await readFile(new URL("../../web/Localizable.xcstrings", import.meta.url), "utf8")).strings;
const bundle = async code => JSON.parse(await readFile(new URL(`../../web/langues/${code}.json`, import.meta.url), "utf8"));

test("device locale preference, explicit choice, and fallback", () => {
  assert.equal(resolveLanguage("system", ["eu-ES", "pt-BR", "en-GB"]), "pt");
  assert.equal(resolveLanguage("ja", ["ar-SA"]), "ja");
  assert.equal(resolveLanguage("system", ["de-DE"]), "de");
  assert.equal(resolveLanguage("system", ["zh-Hant-TW"]), "zh-Hant");
  assert.equal(resolveLanguage("system", ["zh-HK"]), "zh-Hant");
  assert.equal(resolveLanguage("system", ["zh-Hans-CN"]), "zh-Hans");
  assert.equal(resolveLanguage("system", ["no-NO"]), "nb");
  assert.equal(resolveLanguage("system", ["iw-IL"]), "he");
  assert.equal(resolveLanguage("system", ["eu-ES"]), "en");
});

test("latest preference wins during an outstanding language download", async () => {
  let finish;
  const first = setInterfaceLanguage("ar", [], () => new Promise(resolve => { finish = resolve; }));
  assert.equal(await setInterfaceLanguage("fr", []), true);
  finish(await bundle("ar"));
  assert.equal(await first, false);
  assert.equal(t("Accueil"), "Accueil");
  await setInterfaceLanguage("ja", [], bundle);
  assert.equal(t("Saison %@", 2), "シーズン 2");
  assert.equal(t("A title supplied by the provider"), "A title supplied by the provider");
});

test("all language bundles preserve every slot for titles, folders and numbers", () => {
  const codes = interfaceLanguages.map(([code]) => code).sort();
  const slots = text => [...text.matchAll(/%(?:(\d+)\$)?(lld|@)/g)]
    .map((match, index) => (match[1] ?? index + 1) + match[2]).sort();
  for (const [key, entry] of Object.entries(catalog)) {
    assert.deepEqual(Object.keys(entry.localizations).sort(), codes, key);
    for (const [code, {stringUnit}] of Object.entries(entry.localizations)) {
      assert.ok(stringUnit.value.trim(), key + " " + code);
      assert.deepEqual(slots(stringUnit.value), slots(key), key + " " + code);
    }
  }
});

test("each language file says what the catalogue says, and only that", async () => {
  for (const [code] of interfaceLanguages.filter(([code]) => code !== "fr")) {
    const expected = Object.fromEntries(Object.entries(catalog).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)
      .map(([key, entry]) => [key, entry.localizations[code].stringUnit.value]));
    assert.deepEqual(await bundle(code), expected, code + " : relancer python3 scripts/web-langues.py");
  }
});
