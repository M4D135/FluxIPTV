import { interfaceLocale, t } from "./interface-language.mjs";
// Match the provider labels used by LiveCountry and MediaLanguage on Apple platforms.
const regions = new Set("AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW".split(" "));
const ignored = new Set("4K 8K 2K UHD FHD QHD HD SD HDR HDR10 DV HEVC H264 H265 X264 X265 3D 1080P 720P 2160P 480P 60FPS VIP NEW TOP VOD IPTV PPV RAW ULTRA PREMIUM PLUS AMAZON AMZ PRIME NETFLIX NF DISNEY DSNP APPLE ATVP HBO PARAMOUNT HULU CANAL OCS PEACOCK STARZ SHOWTIME SKY".split(" "));
const plain = new Set("FR EN UK US DE ES IT PT NL TR AR RU PL GR AL RO BR DK FI JP KR CN".split(" "));
const aliases = { EN: "en", UK: "en", AR: "ar", VO: "vo", VF: "fr", KU: "ku", FA: "fa", HI: "hi", UR: "ur", USA: "en", ENG: "en", FRA: "fr", FRE: "fr", VFF: "fr", VFQ: "fr", TRUEFRENCH: "fr", DEU: "de", GER: "de", ESP: "es", SPA: "es", LAT: "es", LATINO: "es", LATAM: "es", ITA: "it", POR: "pt", RUS: "ru", TUR: "tr", NLD: "nl", DUT: "nl", POL: "pl", ARA: "ar", ARAB: "ar", JPN: "ja", KOR: "ko", CHN: "zh", CHI: "zh", IND: "hi", BOLLYWOOD: "hi", VOST: "vo", VOSTFR: "vo", VOSTEN: "vo", MULTI: "mul", MULTILANGUE: "mul" };
const normalize = text => text.normalize("NFD").replace(/\p{M}/gu, "").toUpperCase();
const words = text => normalize(text).match(/[\p{L}\p{N}]+/gu) || [];
const regionNames = new Map(), languageNames = new Map(), likely = new Map();
const country = new Intl.DisplayNames(["fr"], {type:"region"});
const language = new Intl.DisplayNames(["fr"], {type:"language"});
const englishCountry = new Intl.DisplayNames(["en"], {type:"region"});
const englishLanguage = new Intl.DisplayNames(["en"], {type:"language"});
for (const code of regions) {
  const lang = new Intl.Locale("und-" + code).maximize().language?.replace(/^(nb|nn)$/, "no");
  if (lang && lang !== "und") likely.set(code, lang);
  for (const display of [country, englishCountry]) {
    const key = words(display.of(code)).join(" ");
    if (key.length > 2) regionNames.set(key, code);
    if (lang && lang !== "und" && key.length > 3) languageNames.set(key, lang);
  }
}
for (const [name, code] of Object.entries({
  ESPANA:"ES", DEUTSCHLAND:"DE", ITALIA:"IT", BRASIL:"BR", NEDERLAND:"NL",
  OSTERREICH:"AT", TURKIYE:"TR", TURKEY:"TR", "LA REUNION":"RE", REUNION:"RE",
  "UNITED STATES OF AMERICA":"US"
})) {
  regionNames.set(name, code);
  languageNames.set(name, likely.get(code));
}
for (const code of new Set([...likely.values(), ...Object.values(aliases)])) {
  for (const display of [language, englishLanguage, new Intl.DisplayNames([code], {type:"language"})]) {
    languageNames.set(words(display.of(code)).join(" "), code);
  }
}
languageNames.set("FRANCAISE", "fr");

function prefixName(parts, names) {
  for (let n = Math.min(parts.length, 5); n > 0; n--) {
    const code = names.get(parts.slice(0, n).join(" "));
    if (code) return code;
  }
}
function countryCode(group) {
  const prefix = group.replace(/^[^\p{L}\p{N}\p{Regional_Indicator}]+/u, "");
  const flag = /^([\p{Regional_Indicator}]{2})/u.exec(prefix);
  if (flag) {
    const code = Array.from(flag[1], c => String.fromCharCode(c.codePointAt(0) - 0x1f1e6 + 65)).join("");
    return regions.has(code) ? code : null;
  }
  const parts = words(prefix), token = parts[0];
  return prefixName(parts, regionNames) || ({UK:"GB", USA:"US"})[token] ||
    (regions.has(token) && token !== "TV" && token !== "SD" ? token : null);
}
function languageCode(label) {
  const text = normalize(label);
  const tokens = [...text.matchAll(/[\p{L}\p{N}]+/gu)];
  const start = tokens.findIndex(([word]) => !ignored.has(word) && !/^\d+$/.test(word));
  if (start < 0) return null;
  const named = prefixName(tokens.slice(start).map(([word]) => word), languageNames);
  if (named) return named;
  const match = tokens[start], word = match[0];
  if (word.length === 2) {
    const after = text.slice(match.index + 2).trimStart();
    if (after && !/^[-|:\])/•·_,;]/.test(after) && !["[","("].includes(text[match.index - 1]) && !plain.has(word)) return null;
  }
  return aliases[word] || likely.get(word);
}
const cache = new WeakMap();
export function localeFor(item) {
  if (cache.has(item)) return cache.get(item);
  const group = item.group || "";
  const label = /^(.{1,14}?) +[-|:–—] /.exec(item.title || "")?.[1];
  const code = (item.kind === "live" ? countryCode(group) :
    (label && languageCode(label)) || languageCode(group)) || "unclassified";
  cache.set(item, code);
  return code;
}
const displayNames = new Map();
export function localeName(code, kind) {
  if (!displayNames.has(interfaceLocale)) displayNames.set(interfaceLocale, {
    language: new Intl.DisplayNames([interfaceLocale], {type: "language"}),
    country: new Intl.DisplayNames([interfaceLocale], {type: "region"}),
  });
  const display = displayNames.get(interfaceLocale);
  if (code === "unclassified") return t(kind === "live" ? "Pays non identifié" : "Langue non identifiée");
  if (kind === "live") return display.country.of(code) + " (" + code + ")";
  if (code === "vo") return t("Version originale");
  if (code === "mul") return t("Multilingue");
  const name = display.language.of(code);
  return name[0].toUpperCase() + name.slice(1) + " (" + code.toUpperCase() + ")";
}
