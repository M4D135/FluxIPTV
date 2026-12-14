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
  return text.replace(/^(?:[\[(|][^\])|]{1,14}[\])|]\s*)+(?=\S)/, "")
    .replace(/^[\p{Lu}\p{N}+/ ]{2,14}?\s*(?:[|:]\s+|\s[-–—]\s+)(?=\S)/u, "") || text;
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
export function yearIn(text) {
  for (const word of words(text)) if (/^(19|20)\d\d$/.test(word)) return Number(word);
  return null;
}
/** The name as people write it, accents and punctuation included. None for an address: a list that
    names a stream by its own address carries the account in it, and this name is asked of other sites. */
export function readableName(name) {
  if (String(name || "").includes("://")) return "";
  const parts = split(bareTitle(name)).outside.split(/\s+/).filter(Boolean);
  const noise = part => words(part).every(word => marks.has(word));
  while (parts.length > 1 && noise(parts.at(-1))) parts.pop();
  while (parts.length > 1 && noise(parts[0])) parts.shift();
  return parts.join(" ");
}
/** The year a catalogue writes between brackets after the name. */
export function bracketedYear(name) {
  return split(name).parts.map(yearIn).filter(Boolean).at(-1) ?? null;
}
/** Two names are the same: folded, without their leading article nor the word "and". */
export function comparable(name) {
  return withoutArticle(words(String(name || "").replaceAll("&", " ")).filter(word => !conjunctions.has(word))).join(" ");
}
export const isMark = word => marks.has(word);
/** The words of the name of a film as a catalogue writes it. */
export function nameWords(name) {
  const all = words(split(bareTitle(name)).outside);
  while (all.length > 1 && marks.has(all.at(-1))) all.pop();
  while (all.length > 1 && marks.has(all[0])) all.shift();
  return withoutArticle(all);
}
