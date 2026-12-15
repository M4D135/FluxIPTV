import assert from "node:assert/strict";
import { test } from "node:test";
import { episodeFacts, episodeOf, ficheFacts, lookupAddress, searchAddress, showFromSearch,
  sitelinkTitle, summaryAddress, synopsisFrom, episodesAddress } from "../../web/fiche-facts.mjs";
import { choose } from "../../web/trailers.mjs";

test("le résumé de Wikipédia : l'API de résumé de la langue de l'interface, rien d'autre", () => {
  assert.equal(summaryAddress("fr", "Les Choristes"), "https://fr.wikipedia.org/api/rest_v1/page/summary/Les_Choristes");
  assert.equal(summaryAddress("en-US", "Inception"), "https://en.wikipedia.org/api/rest_v1/page/summary/Inception");
  for (const wrong of [["", "Inception"], ["fr", ""], ["fr", "x"], ["klingon", "Inception"], ["fr", "y".repeat(201)]])
    assert.equal(summaryAddress(...wrong), null);
});

test("le sitelink : le site de la langue exacte seulement — pas d'anglais sur une interface française", () => {
  const sitelinks = { frwiki: { title: "Intouchables (film)" }, enwiki: { title: "The Intouchables" }, dewiki: { title: "Intouchables" } };
  assert.equal(sitelinkTitle(sitelinks, "fr"), "Intouchables (film)");
  assert.equal(sitelinkTitle(sitelinks, "fr-FR"), "Intouchables (film)");
  assert.equal(sitelinkTitle(sitelinks, "en"), "The Intouchables");
  assert.equal(sitelinkTitle(sitelinks, "de"), "Intouchables");
  assert.equal(sitelinkTitle({ enwiki: { title: "Inception" } }, "fr"), null, "la règle la plus simple : rien plutôt qu'une autre langue");
  assert.equal(sitelinkTitle(null, "fr"), null);
  assert.equal(sitelinkTitle({ frwiki: { title: "x" } }, "fr"), null);
});

test("le résumé : les pages standard seulement, jamais une homonymie ni un bout trop court", () => {
  const long = "y".repeat(120);
  assert.equal(synopsisFrom({ type: "standard", extract: long }), long);
  assert.equal(synopsisFrom({ type: "disambiguation", extract: long }), null);
  assert.equal(synopsisFrom({ type: "standard", extract: "court" }), null);
  assert.equal(synopsisFrom(null), null);
});

test("TVmaze : les adresses, le numéro IMDb, la recherche par nom, les épisodes", () => {
  assert.equal(lookupAddress("tt0903747"), "https://api.tvmaze.com/lookup/shows?imdb=tt0903747");
  assert.equal(lookupAddress("abc"), null);
  assert.equal(searchAddress("Breaking Bad"), "https://api.tvmaze.com/search/shows?q=Breaking%20Bad");
  assert.equal(searchAddress("x"), null);
  assert.equal(episodesAddress(169), "https://api.tvmaze.com/shows/169/episodes");
  assert.equal(episodesAddress("abc"), null);
});

test("la série d'une recherche : son nom et son année give or take un, jamais deux sans année", () => {
  const answer = [{ show: { id: 526, name: "The Office", premiered: "2005-03-24" } },
    { show: { id: 7, name: "The Office", premiered: "2001-09-23" } }, { show: { id: 9, name: "Lost", premiered: "2004-09-22" } }];
  assert.equal(showFromSearch(answer, ["The Office"], 2005).id, 526);
  assert.equal(showFromSearch(answer, ["The Office"], 2001).id, 7);
  assert.equal(showFromSearch(answer, ["The Office"], 2010), null, "année trop loin des deux");
  assert.equal(showFromSearch(answer, ["The Office"], null), null, "deux réponses partagent le nom, sans année : rien");
  assert.equal(showFromSearch(answer, ["Breaking Bad"], 2008), null);
  assert.equal(showFromSearch(null, ["The Office"], 2005), null);
});

test("les épisodes : l'image de TVmaze dans toutes les langues, le résumé en anglais seulement", () => {
  const answer = [{ season: 1, number: 1, name: "Pilot", image: { medium: "https://static.tvmaze.com/a.jpg" }, summary: "<p>Une histoire vraie.</p>" },
    { season: 1, number: 2, image: { medium: "https://x.invalid/b.jpg" }, summary: "<p>Autre.</p>" },
    { season: 1, number: 3, name: "Sanson", image: { original: "https://static.tvmaze.com/c.jpg" } }];
  const anglais = episodeFacts(answer, "en");
  assert.equal(anglais.length, 2);
  assert.deepEqual(anglais[0], { season: 1, number: 1, image: "https://static.tvmaze.com/a.jpg", synopsis: "Une histoire vraie.", title: "Pilot" });
  assert.equal(anglais[1].image, "https://static.tvmaze.com/c.jpg");
  const francais = episodeFacts(answer, "fr");
  assert.equal(francais.length, 2);
  assert.equal(francais[0].synopsis, undefined, "pas de résumé anglais sur une interface française");
  assert.equal(francais[0].image, "https://static.tvmaze.com/a.jpg", "l'image sert dans toutes les langues");
  assert.deepEqual(episodeFacts(null, "en"), []);
});

test("l'épisode du fournisseur se retrouve dans ceux de TVmaze : saison et numéro, puis le nom", () => {
  const facts = episodeFacts([{ season: 1, number: 1, name: "Pilot", image: { medium: "https://static.tvmaze.com/a.jpg" } },
    { season: 2, number: 4, name: "Autre nom", image: { medium: "https://static.tvmaze.com/b.jpg" } }], "en");
  assert.equal(episodeOf(facts, { season: 1, episode: 1, title: "Premier" }).number, 1);
  assert.equal(episodeOf(facts, { season: 2, episode: 4, title: "Encore autre" }).number, 4);
  assert.equal(episodeOf(facts, { season: 0, episode: 9, title: "Autre nom" }).number, 4, "le nom après le numéro");
  assert.equal(episodeOf(facts, { season: 3, episode: 1, title: "Perdu" }), null);
  assert.equal(episodeOf(null, { season: 1, episode: 1 }), null);
});

test("Wikidata : le numéro IMDb et les sitelinks voyagent avec le choix", () => {
  const entity = { labels: { fr: { value: "Breaking Bad" } },
    claims: { P31: [{ mainsnak: { datavalue: { value: { id: "Q5398426" } } } }],
      P580: [{ mainsnak: { datavalue: { value: { time: "+2008-01-20T00:00:00Z" } } } }],
      P345: [{ mainsnak: { datavalue: { value: "tt0903747" } } }] },
    sitelinks: { frwiki: { title: "Breaking Bad" }, enwiki: { title: "Breaking Bad" } } };
  const chosen = choose({ entities: { Q1079: entity } }, ["Q1079"], ["Breaking Bad"], 2008, false, true);
  assert.equal(chosen.film.imdb, "tt0903747");
  assert.equal(chosen.id, "Q1079");
  assert.deepEqual(chosen.sitelinks, entity.sitelinks);
});

function fauxFonds(reponses) {
  const asked = [];
  const fetched = async address => {
    asked.push(address);
    for (const [pattern, answer] of Object.entries(reponses))
      if (address.includes(pattern)) return { status: 200, data: answer };
    return { status: 404, data: null };
  };
  return { fetched, asked };
}

const wikidata = (sitelinks, extra = {}) => ({ search: [{ id: "Q1079" }] });
const entities = sitelinks => ({ entities: { Q1079: { labels: { fr: { value: "Breaking Bad" }, en: { value: "Breaking Bad" } },
  claims: { P31: [{ mainsnak: { datavalue: { value: { id: "Q5398426" } } } }],
    P580: [{ mainsnak: { datavalue: { value: { time: "+2008-01-20T00:00:00Z" } } } }],
    P345: [{ mainsnak: { datavalue: { value: "tt0903747" } } }] }, sitelinks } } });
const resume = extract => ({ type: "standard", extract });

test("la fiche d'une série : une question à Wikidata sert le résumé, les épisodes et le numéro TMDB", async () => {
  const { fetched, asked } = fauxFonds({
    "wbsearchentities": wikidata(),
    "wbgetentities": entities({ frwiki: { title: "Breaking Bad" }, enwiki: { title: "Breaking Bad" } }),
    "fr.wikipedia.org": resume("y".repeat(120)),
    "api.tvmaze.com/lookup": { id: 169, name: "Breaking Bad", externals: { imdb: "tt0903747" } },
    "api.tvmaze.com/shows/169/episodes": [{ season: 1, number: 1, name: "Pilot", image: { medium: "https://static.tvmaze.com/a.jpg" }, summary: "<p>Pilot.</p>" }],
  });
  const result = await ficheFacts(fetched).fill({ name: "Breaking Bad", series: true, year: 2008 },
    ["Breaking Bad"], "Breaking Bad", "fr", null);
  assert.equal(result.synopsis, "y".repeat(120));
  assert.equal(result.episodes.length, 1);
  assert.equal(result.episodes[0].synopsis, undefined, "interface française : pas de résumé anglais");
  assert.ok(asked.every(address => /^https:\/\/(www\.wikidata\.org|fr\.wikipedia\.org|api\.tvmaze\.com)\//.test(address)),
    "seuls le titre et l'année sortent : " + asked.join(" "));
  assert.ok(!asked.some(address => address.includes("en.wikipedia.org")), "la règle de langue tient");
  assert.ok(!asked.some(address => address.includes("themoviedb")), "sans clé TMDB, rien à TMDB");
  assert.equal(asked.filter(address => address.includes("wbsearchentities")).length, 1, "une seule identification");
});

test("le lookup TVmaze qui répond une autre série est rejeté : la recherche par nom et année prend le relais", async () => {
  const { fetched, asked } = fauxFonds({
    "wbsearchentities": wikidata(),
    "wbgetentities": entities({}),
    "api.tvmaze.com/lookup": { id: 23470, name: "Succession", externals: { imdb: "tt0903747" } },
    "api.tvmaze.com/search/shows": [{ show: { id: 169, name: "Breaking Bad", premiered: "2008-01-20" } }],
    "api.tvmaze.com/shows/169/episodes": [{ season: 1, number: 1, image: { medium: "https://static.tvmaze.com/a.jpg" } }],
  });
  const result = await ficheFacts(fetched).fill({ name: "Breaking Bad", series: true, year: 2008 },
    ["Breaking Bad"], "Breaking Bad", "en", null);
  assert.equal(result.episodes.length, 1);
  assert.equal(result.episodes[0].synopsis, undefined);
  assert.ok(asked.some(address => address.includes("search/shows")), "la recherche a eu lieu");
});

test("avec la clé TMDB, les faits comblient ce que le fournisseur ne donne pas", async () => {
  const key = "0123456789abcdef0123456789abcdef";
  const { fetched, asked } = fauxFonds({
    "wbsearchentities": wikidata(),
    "wbgetentities": entities({}),
    "themoviedb.org/3/search/tv": { results: [{ id: 1396, name: "Breaking Bad", first_air_date: "2008-01-20" }] },
    "themoviedb.org/3/tv/1396": { overview: "Une histoire.", poster_path: "/a.jpg", backdrop_path: "/b.jpg",
      release_date: "2008-01-20", genres: [{ name: "Drame" }], vote_average: 8.9, vote_count: 9000 },
  });
  const result = await ficheFacts(fetched).fill({ name: "Breaking Bad", series: true, year: 2008 },
    ["Breaking Bad"], "Breaking Bad", "fr", key);
  assert.equal(result.synopsis, "Une histoire.", "sans article Wikipédia, le résumé TMDB comble");
  assert.equal(result.art, "https://image.tmdb.org/t/p/w500/a.jpg");
  assert.equal(result.backdrop, "https://image.tmdb.org/t/p/w1280/b.jpg");
  assert.equal(result.year, "2008");
  assert.equal(result.genre, "Drame");
  assert.equal(result.rating, "8.9");
  assert.ok(asked.some(address => address.includes("search/tv")), "la recherche TMDB a eu lieu (pas de numéro donné)");
});
test("une fiche d’épisode ne reprend ni le premier homonyme ni un titre vide", () => {
  const facts = [
    { season: 1, number: 1, title: "Pilot" }, { season: 2, number: 1, title: "Pilot" },
    { season: 2, number: 2 }, { season: 2, number: 3, title: "Le début" },
  ];
  assert.equal(episodeOf(facts, { season: 3, episode: 1, title: "Pilot" }), null);
  assert.equal(episodeOf(facts, { season: 3, episode: 2, title: "..." }), null);
  assert.equal(episodeOf(facts, { season: 2, episode: 1, title: "Pilot" }), facts[1]);
  assert.equal(episodeOf(facts, { season: 0, episode: 0, title: "Début" }), facts[3]);
});

test("les images d’une longue série sont indexées une fois par fiche", () => {
  let visits = 0;
  const facts = Array.from({ length: 2000 }, (_, i) => ({ get season() { visits++; return 1; }, number: i + 1 }));
  for (let n = 1900; n <= 2000; n++) assert.equal(episodeOf(facts, { season: 1, episode: n }), facts[n - 1]);
  assert.ok(visits <= facts.length * 2);
});

test("TVmaze et TMDB préfèrent l’année exacte d’un homonyme à une année voisine", async () => {
  const { tmdbMatch } = await import("../../web/tmdb.mjs");
  const results = [2021, 2020].map((year, i) => ({ id: i + 1, name: "Essai", first_air_date: year + "-01-01", premiered: year + "-01-01" }));
  assert.equal(showFromSearch(results.map(show => ({ show })), ["Essai"], 2020).id, 2);
  assert.equal(tmdbMatch({ results }, ["Essai"], 2020), "2");
  assert.equal(tmdbMatch({ results: [{ ...results[1], id: 0 }, results[1]] }, ["Essai"], 2020), "2");
  assert.equal(tmdbMatch({ results }, ["Essai"], 2019), "2");
});

test("les réponses TVmaze mal typées ne s’attribuent ni une série ni son image", () => {
  const valid = { id: 33, name: "Essai", premiered: "2020-01-01" };
  const names = [ { ...valid, id: [7] }, { ...valid, id: 9, name: ["Essai"] }, valid ];
  assert.equal(showFromSearch(names.map(show => ({ show })), ["Essai"], 2020), valid);
  assert.equal(episodesAddress([42]), null);
  const image = "https://static.tvmaze.com/affiche.jpg";
  const episode = { season: 1, number: 2, image: { original: image } };
  const facts = episodeFacts([{ ...episode, season: true }, { ...episode, number: [2] },
    { ...episode, image: { medium: [image] } }, { ...episode, image: { medium: "invalid", original: image } }], "fr");
  assert.deepEqual(facts.map(f => [f.season, f.number, f.image]), [[1, 2, image]]);
});

test("un numéro d’épisode répété nécessite un titre distinct pour choisir l’image", () => {
  const facts = [
    { season: 1, number: 2, title: "L’arrivée" }, { season: 1, number: 2, title: "Le départ" },
    { season: 2, number: 3, title: "La suite" },
  ];
  assert.equal(episodeOf(facts, { season: 1, episode: 2, title: "Départ" }), facts[1]);
  assert.equal(episodeOf(facts, { season: 1, episode: 2 }), null);
  assert.equal(episodeOf(facts, { season: 1, episode: 2, title: "La suite" }), null);
});
