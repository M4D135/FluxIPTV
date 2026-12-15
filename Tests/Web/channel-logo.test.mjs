import test from "node:test";
import assert from "node:assert/strict";
import { channelSlug, countryInName, logoAddress, rememberMiss } from "../../web/channel-logo.mjs";
import { parseM3U } from "../../web/catalogue.mjs";

const BASE = "https://raw.githubusercontent.com/tv-logo/tv-logos/main/countries/";
// A channel with no category to read a country from: only its name and its guide can say it.
const fr = item => logoAddress(item, () => "unclassified");

// Thirty-three names of the shape the lists give (« FR: TF1 FHD », « |FR| TF1 HEVC », « TF1 4K »,
// « TF1 +1 »), invented for the tests: the slug of each, as the repository tv-logo/tv-logos names
// its files (probed 10/12, claude-qa/release-0.9.64/sources).
const NAMES = [
  ["FR: TF1 FHD", "tf1"],
  ["|FR| TF1 HEVC", "tf1"],
  ["TF1 4K", "tf1"],
  ["TF1 +1", "tf1-plus"],
  ["TMC +1", "tmc-plus"],
  ["ITV 1 +1", "itv-1-plus"],
  ["🇫🇷 M6", "m6"],
  ["France 2", "france-2"],
  ["France 3 HD", "france-3"],
  ["M6", "m6"],
  ["M6 Music", "m6-music"],
  ["6ter", "6ter"],
  ["C8", "c8"],
  ["CNews", "c-news"],
  ["CStar", "c-star"],
  ["CNews Prime", "c-news-prime"],
  ["W9", "w9"],
  ["LCI", "lci"],
  ["Gulli", "gulli"],
  ["HD1", "hd1"],
  ["Téva", "teva"],
  ["Chérie 25", "cherie-25"],
  ["TF1 Séries Films", "tf1-series-films"],
  ["Ciné+ Classic", "cine-plus-classic"],
  ["Canal+ Sport", "canal-plus-sport"],
  ["Canal+ Sport 2", "canal-plus-sport-2"],
  ["Canal+ Top 14 Rugby", "canal-plus-top-14-rugby"],
  ["Paramount Channel Décalé", "paramount-channel-decale"],
  ["Public Sénat", "public-senat"],
  ["13ème Rue", "13eme-rue"],
  ["BFM TV", "bfm-tv"],
  ["TV5Monde", "tv5-monde"],
  ["Nickelodeon Junior", "nickelodeon-junior"],
  ["Serie Club", "serie-club"],
  ["BBC One", "bbc-one"],
  ["Channel 4", "channel-4"],
  ["Film4", "film-4"],
  ["ITV3", "itv-3"],
  ["Sky One", "sky-one"],
  ["3SAT", "3sat"],
  ["NRK 1", "nrk-1"],
  ["ABC Spark HD", "abc-spark"],
  ["CNN", "cnn"],
];

test("le nom d’une chaîne prend la forme que le dépôt de logos donne à ses fichiers", () => {
  const slugOf = name => { const said = countryInName(name); return channelSlug(said ? said.rest : name); };
  for (const [name, slug] of NAMES) assert.equal(slugOf(name), slug, name);
});

test("le « & » s’écrit dans la langue du pays que le dépôt écrit, sinon il tombe", () => {
  assert.equal(channelSlug("Chasse & Pêche", "et"), "chasse-et-peche");
  assert.equal(channelSlug("A & E", "and"), "a-and-e");
  assert.equal(channelSlug("Chasse & Pêche"), "chasse-peche", "sans pays connu, le « & » tombe");
  assert.equal(fr({ kind: "live", title: "FR: Chasse & Pêche" }), BASE + "france/chasse-et-peche-fr.png");
  assert.equal(fr({ kind: "live", title: "A & E", guide: "A&E.us" }), BASE + "united-states/a-and-e-us.png");
});

test("un nom en doute garde son numéro : « Canal+ Sport 2 » n’est pas « Canal+ Sport »", () => {
  assert.notEqual(channelSlug("Canal+ Sport 2"), channelSlug("Canal+ Sport"));
  assert.equal(channelSlug("Canal+ Sport +24"), "canal-plus-sport-plus-24", "le décalage autre que +1 garde son nombre");
});

test("rien de sûr ne sort d’un nom sans nom", () => {
  for (const junk of ["", "   ", "###", "HD", "FHD 4K", null, undefined]) assert.equal(channelSlug(junk), null, String(junk));
  assert.equal(channelSlug("Une chaîne qui porte un nom beaucoup beaucoup beaucoup trop long pour tenir"), null);
});

test("le pays dit par un nom se lit en tête ou en queue, jamais au milieu d’un nom", () => {
  assert.deepEqual(countryInName("FR: TF1 FHD"), { code: "fr", rest: ": TF1 FHD" });
  assert.deepEqual(countryInName("|FR| TF1 HEVC"), { code: "fr", rest: "| TF1 HEVC" });
  assert.deepEqual(countryInName("TF1 (FR)"), { code: "fr", rest: "TF1 " });
  assert.deepEqual(countryInName("🇫🇷 M6"), { code: "fr", rest: " M6" });
  assert.deepEqual(countryInName("UK: BBC One"), { code: "uk", rest: ": BBC One" });
  assert.equal(countryInName("France 2"), null, "« France 2 » est un nom, pas un pays et un 2");
  assert.equal(countryInName("TF1 Séries Films"), null);
  assert.equal(countryInName("ATV"), null, "les deux lettres ne suffisent pas sans frontière");
  assert.equal(countryInName("TF1 (HD)"), null, "« HD » n’est pas un pays");
});

test("l’adresse d’un logo : la chaîne sans image du fournisseur, son pays connu, son nom seul", () => {
  assert.equal(fr({ kind: "live", title: "FR: TF1 FHD" }), BASE + "france/tf1-fr.png");
  assert.equal(fr({ kind: "live", title: "TF1 4K", guide: "TF1.fr" }), BASE + "france/tf1-fr.png");
  assert.equal(fr({ kind: "live", title: "TF1 BELGIUM", guide: "TF1.be" }), BASE + "belgium/tf1-be.png", "l’identifiant de guide prime sur le nom");
  assert.equal(fr({ kind: "live", title: "BBC One", guide: "BBCOne.uk" }), BASE + "united-kingdom/bbc-one-uk.png");
  assert.equal(fr({ kind: "live", title: "CNN", guide: "CNN.us" }), BASE + "united-states/cnn-us.png");
  assert.equal(fr({ kind: "live", title: "ITV 1 +1", guide: "ITV1Plus.uk" }), BASE + "united-kingdom/itv-1-plus-uk.png");
  // Le pays de la catégorie, lu comme le filtre de pays le lit.
  assert.equal(logoAddress({ kind: "live", title: "TF1 FHD", group: "FR | Généralistes" }, item => "FR"), BASE + "france/tf1-fr.png");
  assert.equal(logoAddress({ kind: "live", title: "TF1 FHD", group: "FR | Généralistes" }, () => "unclassified"), null);
  // Jamais pour un film ou une série, jamais pour une chaîne qui a déjà son image.
  assert.equal(fr({ kind: "movie", title: "FR: TF1 FHD", guide: "TF1.fr" }), null);
  assert.equal(fr({ kind: "series", title: "TF1", guide: "TF1.fr" }), null);
  assert.equal(logoAddress({ kind: "live", title: "TF1", guide: "TF1.fr", art: "https://provider.invalid/logo.png" }), null);
  // Son image en échec : le repli peut se demander à sa place.
  assert.equal(logoAddress({ kind: "live", title: "TF1", guide: "TF1.fr", art: "https://provider.invalid/x.png" }, null, true),
    BASE + "france/tf1-fr.png");
  // Un pays que le dépôt ne connaît pas : rien, plutôt qu’un logo d’ailleurs.
  assert.equal(fr({ kind: "live", title: "Ashaar Radio", guide: "Ashaar.ma" }), null);
  assert.equal(fr({ kind: "live", title: "Chaine sans pays" }), null);
  assert.equal(fr({ kind: "live", title: "", guide: "" }), null);
  assert.equal(logoAddress(null), null);
});

test("les logos demandés sans réponse se gardent, bornés, les plus anciens partent", () => {
  let kept = rememberMiss([], BASE + "france/tf1-fr.png");
  assert.deepEqual(kept, [BASE + "france/tf1-fr.png"]);
  kept = rememberMiss([7, null, {}, ...kept], BASE + "france/m6-m6.png");
  assert.deepEqual(kept, [BASE + "france/tf1-fr.png", BASE + "france/m6-m6.png"], "le stockage abîmé ne passe pas");
  const many = Array.from({ length: 305 }, (_, n) => BASE + "france/ch" + n + "-fr.png");
  kept = rememberMiss(many, BASE + "france/derniere-fr.png", 300);
  assert.equal(kept.length, 300);
  assert.equal(kept[0], BASE + "france/ch6-fr.png", "les six plus anciens sont partis");
  assert.equal(kept.at(-1), BASE + "france/derniere-fr.png");
});

test("une liste M3U garde l’identifiant de guide de ses chaînes", () => {
  const rows = parseM3U([
    "#EXTINF:-1 tvg-id=\"TF1.fr\" tvg-chno=\"1\" tvg-logo=\"https://x.invalid/tf1.png\" group-title=\"FR | Généralistes\",TF1 FHD",
    "https://provider.invalid/live/u/p/1.ts",
    "#EXTINF:-1 tvg-id=\"France2.fr\" group-title=\"FR\",France 2",
    "https://provider.invalid/live/u/p/2.ts",
    "#EXTINF:-1 group-title=\"Cinéma\",Film",
    "https://provider.invalid/movie/u/p/5.mp4",
  ].join("\n"), "https://provider.invalid/");
  assert.equal(rows[0].guide, "TF1.fr");
  assert.equal(rows[1].guide, "France2.fr");
  assert.equal(rows[2].guide, undefined, "un film n’a pas de guide");
  assert.equal(rows[0].art, "https://x.invalid/tf1.png");
});
test("une adresse fournie comme nom ou identifiant de chaîne ne devient jamais un nom de logo", () => {
  for (const title of ["https://tv.invalid/1","FR: https://tv.invalid/live", "//tv.invalid/media", "FR: https%3A%2F%2Ftv.invalid"]) {
    assert.equal(logoAddress({kind:"live",title},()=>"fr"),null);
  }
  assert.equal(logoAddress({kind:"live",guide:"https://site.fr",title:"Inconnue"},()=>"fr"),null);
});

test("deux tuiles en échec pour le même logo ne chassent pas une autre chaîne du cache", () => {
  const a=BASE+"france/a-fr.png", b=BASE+"france/b-fr.png";
  assert.deepEqual(rememberMiss([a,b],b,2),[a,b]);
  assert.deepEqual(rememberMiss([a,b,b],a,2),[b,a]);
});

test("le code pays apparent d’une adresse de chaîne ne rend pas son chemin public",()=>{
  for (const title of ["//fr.invalid/live/demo/5", "/live/demo/2.ts", "FR: /series/demo/7",
      "https%253A%252F%252Ftv.invalid/2", "http:\\\\tv.invalid\\4", "https:/tv.invalid/4"]) {
    assert.equal(logoAddress({kind:"live",title},()=>"fr"),null);
  }
  assert.equal(logoAddress({kind:"live",title:"//fr.invalid/live/demo/5",guide:"M6.fr"}),BASE+"france/m6-fr.png");
});

test("les chemins relatifs après un pays et les requêtes Xtream ne servent pas de logo",()=>{
  for (const title of ["FR: live/demo/4.ts","|FR| series/demo/1", "FR: get.php?username=demo"]) {
    assert.equal(logoAddress({kind:"live",title},()=>"fr"),null);
  }
  assert.ok(logoAddress({kind:"live",title:"FR: Live / Paris"},()=>"fr"));
});
