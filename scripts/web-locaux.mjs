// La table statique des noms de pays et de langues, écrite dans web/locale-names.mjs :
// « une table statique (…) tirée du CLDR au build […] sert à la détection ET à l'affichage,
// sans jamais dépendre des données Intl de l'appareil » (consigne, 6/12). La boîte Android de
// David n'a pas les données CLDR complètes : sans table, le filtre Pays ne listait aucun pays
// et l'affichage donnait « FR (FR) » (« ils sont ou les pays ? », 5/12).
//
//    node scripts/web-locaux.mjs > web/locale-names.mjs
//
// La liste des codes est celle de LiveCountry.swift, pour que la page web et l'application
// Apple rendent les mêmes pays (test de parité, Tests/fixtures/pays.json) :
//
//    Locale.Region.isoRegions.filter { $0.subRegions.isEmpty }.map(\.identifier)
//        .filter { $0.utf8.count == 2 && $0.utf8.allSatisfy { (65...90).contains($0) } }
//
// Les noms de pays viennent du CLDR de Foundation (scripts/web-locaux-noms.swift), le même que
// LiveCountry.swift lit sur les machines Apple ; les autres viennent du CLDR de Node. Un nom
// qui différerait se corrige ici, dans la table, jamais dans l'appareil.
const regions = ("AC AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ " +
  "BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CP CQ CR CU CV CW CX CY CZ DE DG DJ " +
  "DK DM DO DZ EA EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ " +
  "GR GS GT GU GW GY HK HM HN HR HT HU IC ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI " +
  "KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP " +
  "MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM " +
  "PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX " +
  "SY SZ TA TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN " +
  "VU WF WS XK YE YT ZA ZM ZW").split(" ");

// Les valeurs de `aliases` dans web/media-locale.mjs, à tenir à jour : elles décident quelles
// langues la table doit couvrir.
const aliasLanguages = ["en", "ar", "vo", "fr", "ku", "fa", "hi", "ur", "mul", "de", "es", "it",
  "pt", "ru", "tr", "nl", "pl", "ja", "ko", "zh"];

// Les noms communs des listes de chaînes, ceux de LiveCountry.swift : des orthographes et
// endonymes courants qui diffèrent des noms localisés (« DEUTSCHLAND », « ETATS UNIS »…).
const common = [
  ["ESPANA", "ES"], ["DEUTSCHLAND", "DE"], ["ITALIA", "IT"], ["BRASIL", "BR"],
  ["NEDERLAND", "NL"], ["OSTERREICH", "AT"], ["TURKIYE", "TR"], ["TURKEY", "TR"],
  ["BELGIQUE", "BE"], ["ETATS UNIS", "US"], ["UNITED STATES OF AMERICA", "US"],
  ["ROYAUME UNI", "GB"], ["UNITED KINGDOM", "GB"], ["LA REUNION", "RE"], ["REUNION", "RE"],
];

const normalize = text => text.normalize("NFD").replace(/\p{M}/gu, "").toUpperCase();
const words = text => normalize(text).match(/[\p{L}\p{N}]+/gu) || [];
const region = (locale, type) => new Intl.DisplayNames([locale], { type });

const french = region("fr", "region"), english = region("en", "region");
const frenchLanguage = region("fr", "language"), englishLanguage = region("en", "language");

const likely = new Map();
for (const code of regions) {
  const lang = new Intl.Locale("und-" + code).maximize().language?.replace(/^(nb|nn)$/, "no");
  if (lang && lang !== "und") likely.set(code, lang);
}

// Les noms de pays, comme LiveCountry.swift : le nom complet normalisé (les tirets restent,
// « ETATS-UNI »), du plus long au plus court, pour qu'un préfixe complet soit seul accepté.
// Ils sont lus par le CLDR de Foundation, via scripts/web-locaux-noms.swift, et non par celui
// de Node : les deux CLDR diffèrent (« China mainland » sur macOS contre « China » dans Node),
// et la page web doit rendre les mêmes pays que LiveCountry.detectCode(in:).
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
const swiftNames = execFileSync("swift", [fileURLToPath(new URL("./web-locaux-noms.swift", import.meta.url))],
  { input: regions.join("\n") + "\n", encoding: "utf8" }).replace(/\r?\n$/, "").split(/\r?\n/);
if (swiftNames.length !== regions.length || swiftNames.some(line => !line.includes("\t"))) {
  throw new Error("Incomplete region list from Foundation");
}
const countryNames = new Map();
regions.forEach((code, index) => {
  const [frName, enName] = (swiftNames[index] || "").split("\t");
  if (frName?.length > 2) countryNames.set(frName, code);
  if (enName?.length > 2) countryNames.set(enName, code);
});
for (const [name, code] of common) countryNames.set(name, code);

// Les noms de langues, pour la détection des catégories de films et de séries : les noms de
// pays (fr et en) vers la langue probable, les noms des langues en français, en anglais et
// dans leur propre langue.
const languageNames = new Map();
for (const code of regions) {
  const lang = likely.get(code);
  for (const display of [french, english]) {
    const key = words(display.of(code)).join(" ");
    if (lang && key.length > 3) languageNames.set(key, lang);
  }
}
for (const [name, code] of common) if (likely.get(code)) languageNames.set(name, likely.get(code));
const languages = new Set([...likely.values(), ...aliasLanguages]);
for (const code of [...languages].sort()) {
  for (const display of [frenchLanguage, englishLanguage, region(code, "language")]) {
    languageNames.set(words(display.of(code)).join(" "), code);
  }
}

// Les noms affichés, dans les deux langues d'interface (David, 10/12 : « on va rester sur
// français anglais ») ; la colonne allemande des tables d'avant est retombée avec les 31
// langues archivées dans archives/langues-33.
const countryDisplay = {}, languageDisplay = {};
for (const code of regions) countryDisplay[code] = [french.of(code), english.of(code)];
for (const code of [...languages].sort()) {
  languageDisplay[code] = [frenchLanguage.of(code), englishLanguage.of(code)];
}

// Les codes à trois lettres (ISO 639-2) que de vrais flux donnent pour leurs pistes audio et
// leurs sous-titres : la table les porte aussi, résolus ici par le CLDR complet de Node, pour
// que la page n'ait jamais besoin des données Intl de l'appareil. Un code sans nom réel y
// tombe : la page montrera le code, comme l'Intl réduit d'une box le montrerait.
const troisLettres = ["afr", "amh", "ara", "arb", "aze", "azb", "baq", "eus", "cat", "zha", "chi",
  "hrv", "cze", "ces", "dan", "nld", "dut", "eng", "est", "fin", "fre", "fra", "ger", "deu", "gre",
  "ell", "hun", "isl", "ind", "ita", "jpn", "kor", "lat", "lao", "lit", "lav", "mkd", "mac", "msa",
  "may", "mlt", "mon", "nor", "nob", "nno", "pol", "por", "ron", "rum", "rus", "slk", "slv", "spa",
  "swe", "tgl", "tha", "tur", "ukr", "urd", "uzb", "vie", "wel", "cym", "heb", "yid", "fas", "per",
  "hin", "ben", "tam", "tel", "mar", "guj", "kan", "mal", "pan", "ori", "snd", "sin", "nep", "mya",
  "khm", "kat", "geo", "hye", "arm", "swa", "zul", "bos", "bul", "srp", "bel", "kaz", "kir", "tgk",
  "bod", "tib", "uig", "iii", "yor", "ibo", "hau", "tir", "orm", "som", "sot", "tsn", "tso", "ssw",
  "nya", "sna", "kin", "run", "lug", "xho", "nso", "ven", "twi", "ful", "wol", "smo", "ton"];
for (const code of troisLettres) {
  const names = [frenchLanguage.of(code), englishLanguage.of(code)];
  if (names.some(name => name !== code)) languageDisplay[code] = names;
}

const sorted = [...countryNames].sort((a, b) =>
  a[0].length === b[0].length ? (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0) : b[0].length - a[0].length);
const quote = value => JSON.stringify(value);
const line = (key, value) => `  ${quote(key)}:${quote(value)}`;

console.log(`// Table statique des noms de pays et de langues — ne pas éditer à la main.`);
console.log(`// S'écrit avec : node scripts/web-locaux.mjs > web/locale-names.mjs`);
console.log(`// Les noms viennent du CLDR ; la liste des codes est celle de LiveCountry.swift.`);
console.log();
console.log(`export const regions =`);
let remaining = regions.join(" ");
while (remaining.length > 92) {
  const cut = remaining.lastIndexOf(" ", 92);
  console.log(`  ${quote(remaining.slice(0, cut + 1))} +`);
  remaining = remaining.slice(cut + 1);
}
console.log(`  ${quote(remaining)};`);
console.log();
console.log(`// Country names, longest first, as LiveCountry.swift reads them: a complete prefix`);
console.log(`// is accepted, never an occurrence inside a name.`);
console.log(`export const countryNames = [`);
for (const [name, code] of sorted) console.log(`  [${quote(name)}, ${quote(code)}],`);
console.log(`];`);
console.log();
console.log(`// Language names for detection: country names to their likely language, and the`);
console.log(`// names of languages in French, English and their own language.`);
console.log(`export const languageNames = [`);
for (const [name, code] of [...languageNames].sort()) console.log(`  [${quote(name)}, ${quote(code)}],`);
console.log(`];`);
console.log();
console.log(`// The language a country most likely speaks.`);
console.log(`export const likely = {`);
for (const [code, lang] of likely) console.log(`${line(code, lang)},`);
console.log(`};`);
console.log();
console.log(`// Displayed names, [French, English] — the two interface languages (David, 10/12).`);
console.log(`export const countryDisplay = {`);
for (const code of regions) console.log(`${line(code, countryDisplay[code])},`);
console.log(`};`);
console.log();
console.log(`export const languageDisplay = {`);
for (const code of Object.keys(languageDisplay).sort()) console.log(`${line(code, languageDisplay[code])},`);
console.log(`};`);
