import { languagePrefix } from "./media-locale.mjs";

// What a provider writes around the name of a film, as in TrailerTitleMatch (TrailerSearch.swift).
const marks = new Set(("4k uhd fhd hd sd hdr hdr10 dv hevc h264 h265 x264 x265 avc 2160p 1080p 720p 480p bluray bdrip brrip " +
  "webrip webdl web dvdrip hdtv cam ts multi vf vff vfq vo vost vostfr truefrench french english subfrench dual audio " +
  "aac ac3 dts atmos extended remastered imax").split(" "));
const articles = new Set("the a an le la les l un une el los las il lo i gli der die das o os as".split(" "));
const conjunctions = new Set("and et y e und".split(" "));

/** Lowercased words, without accents or punctuation. */
export function words(text) {
  return String(text || "").normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().match(/[\p{L}\p{N}]+/gu) || [];
}
function withoutArticle(all) {
  return all.length > 1 && articles.has(all[0]) ? all.slice(1) : all;
}
/** A name without the label of language that a list puts before it: "FR - ", "|EN| ". */
export function bareTitle(name) {
  const text = String(name || "").trim();
  const title = text.replace(/^(?:[\[(|][^\])|]{1,14}[\])|]\s*)+(?=\S)/, "");
  const prefix = languagePrefix(title);
  const label = prefix && title.slice(0, prefix.length);
  return label && label === label.toUpperCase() ? title.slice(prefix.length).trim() || title : title;
}
/** A text without what it holds between round or square brackets, and those parts. */
export function split(text) {
  let outside = "", inside = "", depth = 0;
  const parts = [];
  for (const character of String(text || "")) {
    if (character === "(" || character === "[") {
      if (++depth === 1) { inside = ""; continue; }
    } else if ((character === ")" || character === "]") && depth > 0) {
      if (--depth === 0) { parts.push(inside); outside += " "; continue; }
    }
    if (depth > 0) inside += character; else outside += character;
  }
  if (depth > 0) outside += " " + inside;
  return { outside, parts };
}
// Exact year first, then the one-year release window used by both providers.
export function matchByYear(matches, year, release) {
  if (!year) return matches.length === 1 ? matches[0] : null;
  let nearby = null;
  for (const match of matches) {
    const when = Number(String(release(match) || "").slice(0, 4));
    if (when === Number(year)) return match;
    if (when && Math.abs(when - year) === 1) nearby ||= match;
  }
  return nearby;
}

export function yearIn(text) {
  for (const word of words(text)) if (/^(19|20)\d\d$/.test(word)) return Number(word);
  return null;
}
/** The name as people write it, accents and punctuation included. None for an address: a list that
    names a stream by its own address carries the account in it, and this name is asked of other sites. */
export function readableName(name) {
  if (String(name || "").includes("://")) return "";
  const title = split(bareTitle(name)).outside;
  const parts = title.split(/\s+/).filter(Boolean);
  const mixed = title !== title.toUpperCase();
  const noise = (at, neighbour) => {
    const part = parts[at];
    // As in the versions index, “Johnny English” is a name, “Dune | English” a label.
    if (/^(english|french)$/i.test(part))
      return /^[|_–—-]+$/.test(parts[neighbour]) || (mixed && part === part.toUpperCase());
    return words(part).every(word => marks.has(word));
  };
  let start = 0, end = parts.length;
  while (end - start > 1 && noise(end - 1, end - 2)) end--;
  while (end - start > 1 && noise(start, start + 1)) start++;
  return parts.slice(start, end).join(" ");
}
/** The year a catalogue writes between brackets after the name. */
export function bracketedYear(name) {
  return split(name).parts.map(yearIn).filter(Boolean).at(-1) ?? null;
}
/** Two names are the same: folded, without their leading article nor the word "and". */
export function comparable(name) {
  return withoutArticle(words(name).filter(word => !conjunctions.has(word))).join(" ");
}
export const isMark = word => marks.has(word);
/** The words of the name of a film as a catalogue writes it. */
export function nameWords(name) {
  const all = words(readableName(name));
  const noise = word => word !== "english" && word !== "french" && marks.has(word);
  let start = 0, end = all.length;
  while (end - start > 1 && noise(all[end - 1])) end--;
  while (end - start > 1 && noise(all[start])) start++;
  return withoutArticle(all.slice(start, end));
}
