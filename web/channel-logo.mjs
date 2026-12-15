import { namesStream } from "./stream-policy.mjs";

// The logo of a channel its provider gave no picture to: one image, computed from the name of the
// channel and its country, in the public repository of logos tv-logo/tv-logos (« trouve vraiment
// des sources fiables pour jaquettes et bandes annonces … il faut faire du fiable », David, 10/12).
// Nothing is asked for a whole list, and never for a country that is not known: in doubt, no logo
// rather than a wrong one — « Canal+ Sport 2 » keeps its number and gets nothing. Pure, for the tests.

// The base was seen answering (probe of 10/12, claude-qa/release-0.9.64/sources): a PNG per file,
// named <name>-<country>.png inside countries/<folder>/. An index of several MB on an old box is
// out; one image per visible tile without a logo is not.
const BASE = "https://raw.githubusercontent.com/tv-logo/tv-logos/main/countries/";

// The codes of the lists (the iptv-org ones, and the ISO ones the country filter reads) to the
// folder and to the file suffix of the repository. A code that is not here asks nothing: it would
// be a logo of another country. The nordic countries share one folder and one suffix.
const COUNTRIES = new Map([
  ["fr", ["france", "fr"]], ["uk", ["united-kingdom", "uk"]], ["gb", ["united-kingdom", "uk"]],
  ["us", ["united-states", "us"]], ["ca", ["canada", "ca"]], ["de", ["germany", "de"]],
  ["it", ["italy", "it"]], ["es", ["spain", "es"]], ["pt", ["portugal", "pt"]],
  ["nl", ["netherlands", "nl"]], ["be", ["belgium", "be"]], ["ch", ["switzerland", "ch"]],
  ["at", ["austria", "at"]], ["pl", ["poland", "pl"]], ["cz", ["czech-republic", "cz"]],
  ["sk", ["slovakia", "sk"]], ["hu", ["hungary", "hu"]], ["ro", ["romania", "ro"]],
  ["bg", ["bulgaria", "bg"]], ["gr", ["greece", "gr"]], ["tr", ["turkey", "tr"]],
  ["ru", ["russia", "ru"]], ["ua", ["ukraine", "ua"]], ["hr", ["croatia", "hr"]],
  ["rs", ["serbia", "rs"]], ["al", ["albania", "al"]], ["ie", ["ireland", "ie"]],
  ["no", ["nordic", "nordic"]], ["dk", ["nordic", "nordic"]], ["fi", ["nordic", "nordic"]],
  ["se", ["nordic", "nordic"]], ["is", ["nordic", "nordic"]], ["mx", ["mexico", "mx"]],
  ["br", ["brazil", "br"]], ["ar", ["argentina", "ar"]], ["cl", ["chile", "cl"]],
  ["au", ["australia", "au"]], ["nz", ["new-zealand", "nz"]], ["in", ["india", "in"]],
  ["id", ["indonesia", "id"]], ["my", ["malaysia", "my"]], ["sg", ["singapore", "sg"]],
  ["ph", ["philippines", "ph"]], ["hk", ["hong-kong", "hk"]], ["az", ["azerbaijan", "az"]],
  ["za", ["south-africa", "za"]], ["ae", ["united-arab-emirates", "ae"]],
  ["lb", ["lebanon", "lb"]], ["il", ["israel", "il"]], ["lt", ["lithuania", "lt"]],
  ["lu", ["luxembourg", "lu"]], ["mt", ["malta", "mt"]], ["cr", ["costa-rica", "cr"]],
  ["int", ["international", "int"]],
]);

// The words a list adds to a name for its picture or its format, never for its identity.
const FORMAT = new Set("hd fhd sd uhd 2k 4k 8k qhd hevc h264 h265 avc x264 x265 mpeg".split(" "));

const unaccent = text => text.normalize("NFD").replace(/\p{M}/gu, "");
const isLower = c => c >= "a" && c <= "z";
const isUpper = c => c >= "A" && c <= "Z";
const isDigit = c => c >= "0" && c <= "9";

/** The words of a glued identifier, as the repository reads them: « SerieClub » in two words,
    « CNews » in « C » and « News », « TF1SeriesFilms » in three, « France2 » and « ITV3 » with
    their number apart, and « TF1 », « M6 », « 6ter » kept as they are — the run of letters
    before a number is split only from three letters on, so a number of a name never vanishes.
    Read on the name as it was written, before it goes down. */
function glued(word) {
  const parts = [];
  let current = "";
  for (let i = 0; i < word.length; i++) {
    const c = word[i], before = word[i - 1], after = word[i + 1];
    let apart = false;
    if (isUpper(c) && current) {
      // A word starts at an upper case that follows a lower case, or an upper case of a word
      // that ends in a lower case (« CNews », « TMCPlus »), or one that follows a number.
      apart = (before && isLower(before)) || (before && isUpper(before) && after && isLower(after)) ||
        (before && isDigit(before) && after && isLower(after));
    } else if (isDigit(c) && current && !isDigit(before)) {
      let run = 0;
      for (let j = current.length - 1; j >= 0 && (isLower(current[j]) || isUpper(current[j])); j--) run++;
      apart = run >= 3;
    }
    if (apart) { parts.push(current); current = ""; }
    current += c;
  }
  if (current) parts.push(current);
  return parts;
}

/** The name of a channel in the form the repository names its files: without its accents, without
    the marks of its format, its « + » in « plus », and « TF1 +1 » in « tf1-plus » as the
    repository does (« tf1-plus-fr.png », « itv-1-plus-uk.png »). The « & » goes to `amp` when the
    country writes it (« chasse-et-peche », « a-and-e »), else it is dropped. Null when nothing
    safe comes of it. */
export function channelSlug(name, amp = "") {
  // A playlist may use the stream address as a display name or guide ID.
  if (namesStream(name)) return null;
  const text = unaccent(String(name ?? "")).replace(/\+/g, " plus ").replace(/&/g, amp ? " " + amp + " " : " ");
  const words = [];
  for (const token of text.split(/[^a-zA-Z0-9]+/)) {
    if (!token) continue;
    for (const part of glued(token)) if (part && !FORMAT.has(part.toLowerCase())) words.push(part.toLowerCase());
  }
  // The number of a « +1 » time shift goes with the shift; any other number stays: it is of the
  // name (« Canal+ Sport 2 » is not « Canal+ Sport », and gets no logo of either).
  const kept = words.filter((word, index) => !(word === "1" && words[index - 1] === "plus"));
  const slug = kept.join("-");
  return /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(slug) && slug.length <= 64 && kept.length <= 8 ? slug : null;
}

/** The country a name says of itself at its head or in its tail — « FR: TF1 FHD », « |FR| TF1
    HEVC », « TF1 (FR) », « 🇫🇷 TF1 » — and the name without it. Only a whole two-letter code at
    a boundary: « France 2 » is a name, not a country and a « 2 ». */
export function countryInName(name) {
  const text = String(name ?? "");
  const head = text.replace(/^[^\p{L}\p{N}\p{Regional_Indicator}]+/u, "");
  const offset = text.length - head.length;
  if (head) {
    const first = head.codePointAt(0);
    if (first >= 0x1f1e6 && first <= 0x1f1ff) {
      const pair = Array.from(head).slice(0, 2).map(character => character.codePointAt(0));
      if (pair.length === 2 && pair.every(point => point >= 0x1f1e6 && point <= 0x1f1ff)) {
        const code = pair.map(point => String.fromCharCode(point - 0x1f1e6 + 65)).join("").toLowerCase();
        // Two flags are four UTF-16 units.
        if (COUNTRIES.has(code)) return { code, rest: text.slice(offset + 4) };
      }
    }
    const token = /^([A-Za-z]{2})(?=$|[^\p{L}\p{N}])/u.exec(head);
    if (token && COUNTRIES.has(token[1].toLowerCase()))
      return { code: token[1].toLowerCase(), rest: text.slice(offset + 2) };
  }
  const tail = /\(\s*([A-Za-z]{2})\s*\)\s*$|\|\s*([A-Za-z]{2})\s*\|\s*$|[|:]\s*([A-Za-z]{2})\s*$/.exec(text);
  if (tail) {
    const code = (tail[1] || tail[2] || tail[3]).toLowerCase();
    if (COUNTRIES.has(code)) return { code, rest: text.slice(0, tail.index) };
  }
  return null;
}

/** The address of the logo of a channel, or null: the item is a channel, the provider gave it no
    picture (`item.art` — unless `ignoreArt`, when its picture failed to load), and its country is
    known — from its guide identifier (« TF1.fr »), from its name (« FR: TF1 FHD »), or from its
    category, read by `countryOfCategory` as the country filter reads it. Only the name of the
    channel goes to the repository, never an address of the provider. */
export function logoAddress(item, countryOfCategory, ignoreArt = false) {
  if (!item || item.kind !== "live" || (item.art && !ignoreArt)) return null;
  let code = null, name = "";
  const guide = /^([^\s.]{1,40})\.([A-Za-z]{2})$/.exec(String(item.guide ?? "").trim());
  if (guide) { code = guide[2].toLowerCase(); name = guide[1]; }
  if (!code) {
    if (namesStream(item.title)) return null;
    const said = countryInName(item.title);
    if (said) { code = said.code; name = said.rest; }
    else name = String(item.title ?? "");
  }
  if (!code && typeof countryOfCategory === "function") {
    const category = countryOfCategory(item);
    if (category && category !== "unclassified") code = String(category).toLowerCase();
  }
  const place = code ? COUNTRIES.get(code) : null;
  // The repository writes the « & » of a name in the language of its country: « chasse-et-peche »
  // in France, « a-and-e » in the United States. Elsewhere it is dropped: a miss, not a wrong.
  const amp = { fr: "et", uk: "and", gb: "and", us: "and" }[code ?? ""] ?? "";
  const slug = place ? channelSlug(name, amp) : null;
  return place && slug ? BASE + place[0] + "/" + slug + "-" + place[1] + ".png" : null;
}

/** The channels whose logo was asked for and never came, kept so a scroll does not ask again:
    the oldest go first, the list never grows past `limit` (a bounded cache, like the others). */
export function rememberMiss(kept, address, limit = 300) {
  if (limit <= 0) return [];
  const recent = new Set([address]);
  if (Array.isArray(kept)) for (let n = kept.length-1; n >= 0 && recent.size < limit; n--)
    if (typeof kept[n] === "string") recent.add(kept[n]);
  return [...recent].reverse();
}
