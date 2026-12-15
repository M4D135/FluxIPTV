import { interfaceLocale, t } from "./interface-language.mjs";
import { countryNames, languageNames as languageNameRows, likely as likelyRows, countryDisplay,
  languageDisplay, regions as regionCodes } from "./locale-names.mjs";
// Match the provider labels used by LiveCountry and MediaLanguage on Apple platforms. The names
// come from the static table (scripts/web-locaux.mjs), never from the Intl data of the device:
// the Android box of David has no complete CLDR, so its country filter listed no country and
// names showed as « FR (FR) » (« ils sont ou les pays ? », 5/12). The code list is the one of
// LiveCountry.swift, and the parity test (Tests/fixtures/pays.json) holds the two to the same
// countries.
const regions = new Set(regionCodes.split(" "));
const ignored = new Set("4K 8K 2K UHD FHD QHD HD SD HDR HDR10 DV HEVC H264 H265 X264 X265 3D 1080P 720P 2160P 480P 60FPS VIP NEW TOP VOD IPTV PPV RAW ULTRA PREMIUM PLUS AMAZON AMZ PRIME NETFLIX NF DISNEY DSNP APPLE ATVP HBO PARAMOUNT HULU CANAL OCS PEACOCK STARZ SHOWTIME SKY".split(" "));
const plain = new Set("FR EN UK US DE ES IT PT NL TR AR RU PL GR AL RO BR DK FI JP KR CN".split(" "));
const aliases = { EN: "en", UK: "en", AR: "ar", VO: "vo", VF: "fr", KU: "ku", FA: "fa", HI: "hi", UR: "ur", USA: "en", ENG: "en", FRA: "fr", FRE: "fr", VFF: "fr", VFQ: "fr", TRUEFRENCH: "fr", DEU: "de", GER: "de", ESP: "es", SPA: "es", LAT: "es", LATINO: "es", LATAM: "es", ITA: "it", POR: "pt", RUS: "ru", TUR: "tr", NLD: "nl", DUT: "nl", POL: "pl", ARA: "ar", ARAB: "ar", JPN: "ja", KOR: "ko", CHN: "zh", CHI: "zh", IND: "hi", BOLLYWOOD: "hi", VOST: "vo", VOSTFR: "vo", VOSTEN: "vo", MULTI: "mul", MULTILANGUE: "mul" };
const normalize = text => text.normalize("NFD").replace(/\p{M}/gu, "").toUpperCase();
// Keep the longest-name-first order within each prefix.
const countries = new Map();
for (const row of countryNames) {
  const prefix = row[0].slice(0, 2);
  if (!countries.has(prefix)) countries.set(prefix, []);
  countries.get(prefix).push(row);
}
const languageNames = new Map(languageNameRows);
languageNames.set("FRANCAISE", "fr");
const nameLengths = new Map();
for (const name of languageNames.keys()) {
  const parts = name.split(" ");
  nameLengths.set(parts[0], Math.max(nameLengths.get(parts[0]) || 0, parts.length));
}
const likely = new Map(Object.entries(likelyRows));

function prefixName(parts, names) {
  for (let n = parts.length; n > 0; n--) {
    const code = names.get(parts.slice(0, n).join(" "));
    if (code) return code;
  }
}
// The country of a live category, read exactly as LiveCountry.detectCode(in:) reads it on Apple
// platforms: a flag, then a complete name from the static table, then a bare code.
function countryCode(group) {
  const prefix = group.replace(/^[^\p{L}\p{N}\p{Regional_Indicator}]+/u, "");
  if (!prefix) return null;
  const first = prefix.codePointAt(0);
  if (first >= 0x1f1e6 && first <= 0x1f1ff) {
    const second = prefix.codePointAt(2);
    if (!(second >= 0x1f1e6 && second <= 0x1f1ff)) return null;
    const code = String.fromCharCode(first - 0x1f1e6 + 65, second - 0x1f1e6 + 65);
    return regions.has(code) ? code : null;
  }
  const text = normalize(prefix);
  // Longer names precede shorter ones, so « LA REUNION » is never read as the Laos code « LA ».
  for (const [name, code] of countries.get(text.slice(0, 2)) || []) {
    if (text.startsWith(name) && !/[\p{L}\p{N}]/u.test(text.slice(name.length, name.length + 1)))
      return code;
  }
  const token = /^[\p{L}\p{N}]*/u.exec(text)[0];
  if (!token) return null;
  if (token === "UK") return "GB";
  if (token === "USA") return "US";
  // These are overwhelmingly technical labels in TV playlists; Tuvalu and Sudan stay
  // identifiable by name or flag.
  if (token === "TV" || token === "SD") return null;
  return regions.has(token) ? token : null;
}
function languageCode(label) {
  const text = normalize(label);
  const words = [], pattern = /[\p{L}\p{N}]+/gu;
  let index, token, limit = 1, prefix;
  while (words.length < limit && (token = pattern.exec(text))) {
    if (!words.length) {
      // NEW can be a tag or the start of New Caledonia / New Zealand.
      if (prefix) {
        const code = languageNames.get(prefix + " " + token[0]);
        if (code) return code;
      }
      if (ignored.has(token[0]) || /^\d+$/.test(token[0])) {
        prefix = nameLengths.has(token[0]) ? token[0] : undefined;
        continue;
      }
      index = token.index;
      limit = nameLengths.get(token[0]) || 1;
    }
    words.push(token[0]);
  }
  if (!words.length) return null;
  const named = prefixName(words, languageNames);
  if (named) return named;
  const word = words[0];
  if (word.length === 2) {
    const after = text.slice(index + 2).trimStart();
    if (after && !/^[-|:\])/•·_,;]/.test(after) && !["[","("].includes(text[index - 1]) && !plain.has(word)) return null;
  }
  return aliases[word] || likely.get(word);
}
let cache = new WeakMap();
// Thousands of titles share a few hundred categories: a text is read once per list. Opening Films
// read the category of 30 000 titles again (20 ms of the 38 ms of JS on the Mac, ten to twenty
// times more on an old box; « rapide doit etre vraiment rapide », David, 10/12).
const countryOf = new Map(), languageOf = new Map();
function once(table, text, read) {
  if (!table.has(text)) {
    if (table.size >= 4096) table.clear();
    table.set(text, read(text) || null);
  }
  return table.get(text);
}
/** A new list may name its categories otherwise: the texts already read are dropped. */
export function forgetLocales() {
  cache = new WeakMap();
  countryOf.clear();
  languageOf.clear();
}
export function languagePrefix(title) {
  const label = /^(.{1,14}?) +[-|:–—] |^([\p{Lu}\p{N}+-]{2,14})[|:] +/u.exec(title);
  if (label) {
    const code = once(languageOf, label[1] || label[2], languageCode);
    if (code) return { code, length: label[0].length };
  }
  const tags = /^(?:[\[(|][^\])|]{1,14}[\])|]\s*){1,3}(?=\S)/.exec(title);
  if (!tags) return;
  const code = once(languageOf, tags[0], languageCode);
  if (code) return { code, length: tags[0].length };
}
export function localeFor(item) {
  if (cache.has(item)) return cache.get(item);
  const group = typeof item.group === "string" ? item.group : "";
  const code = (item.kind === "live" ? once(countryOf, group, countryCode) :
    languagePrefix(item.title || "")?.code || once(languageOf, group, languageCode)) || "unclassified";
  cache.set(item, code);
  return code;
}
// The names shown come from the static table: French or English, the two interface languages
// (David, 10/12 : « on va rester sur français anglais »), and the code itself for what the
// table does not know, as the device Intl data used to answer.
const shownIn = { fr: 0 };
const shown = names => names?.[shownIn[interfaceLocale] ?? 1] || names?.[1] || names?.[0] || null;
export function localeName(code, kind) {
  if (code === "unclassified") return t(kind === "live" ? "Pays non identifié" : "Langue non identifiée");
  if (kind === "live") return (shown(countryDisplay[code]) || code) + " (" + code + ")";
  if (code === "vo") return t("Version originale");
  if (code === "mul") return t("Multilingue");
  const name = shown(languageDisplay[code]) || code;
  return name[0].toUpperCase() + name.slice(1) + " (" + code.toUpperCase() + ")";
}
