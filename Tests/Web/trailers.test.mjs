import assert from "node:assert/strict";
import { test } from "node:test";
globalThis.document ??= { querySelector() {} };
const { archiveSearch, archiveStream, choose, dailymotionSearchURL, dailymotionTrailers, filmOf, followTrailers, identifiers,
  kinocheckAsked, kinocheckLanguage, kinocheckTrailers, kinocheckURL, orderTrailers, rankArchive, readSpeech,
  storeCountry, storeExcerpt, storeItems, storeQueries, storeSearchURL, trailerSearch } =
  await import("../../web/trailers.mjs");
const { bareTitle, bracketedYear, comparable, readableName } = await import("../../web/film-names.mjs");

test("the name of a film is read without what a provider writes around it", () => {
  assert.equal(readableName("FR - Le Comte de Monte-Cristo (2024) 4K MULTI"), "Le Comte de Monte-Cristo");
  assert.equal(readableName("|EN| Blade Runner 2049"), "Blade Runner 2049");
  assert.equal(bareTitle("Mission : Impossible"), "Mission : Impossible");
  assert.equal(readableName("Alien: Romulus"), "Alien: Romulus");
  // An address carries the account of its user: it is the name of nothing.
  assert.equal(readableName("http://p.invalid:8080/movie/user/pass/42.mp4"), "");
  assert.equal(bracketedYear("Dune (2021) [4K]"), 2021);
  assert.equal(comparable("The Fast & the Furious"), comparable("Fast and the Furious"));
});
test("what a trailer speaks is read in its name", () => {
  assert.deepEqual(readSpeech("DUNE Bande Annonce VF (2021)"), { spoken: "fr" });
  assert.deepEqual(readSpeech("Dune - Bande-annonce VOST"), { subtitled: "fr" });
  assert.deepEqual(readSpeech("Dune Trailer German Deutsch"), { spoken: "de" });
  assert.deepEqual(readSpeech("Dune | Official Trailer"), {});
});
test("the language of the interface comes first, then that of the film", () => {
  const result = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: {} }, { youtube: "aaaaaaaaaaa", speech: { spoken: "fr" } }, { youtube: "bbbbbbbbbbb", speech: { spoken: "de" } }] };
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { speech: {} }, result, "fr"),
    [{ youtube: "aaaaaaaaaaa" }, { youtube: "ccccccccccc" }, { url: "https://archive.org/download/a/a.mp4" }]);
  assert.deepEqual(orderTrailers({ youtube: "ccccccccccc" }, { gone: true }, null, "fr"), []);
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, null, "fr"), [{ url: "https://p.example/t.mp4" }]);
});
test("a provider stream of unknown language comes after a trailer of the interface", () => {
  const result = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: { spoken: "fr" } },
    { url: "https://archive.org/download/b/b.mp4", speech: {} }] };
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, result, "fr"),
    [{ url: "https://archive.org/download/a/a.mp4" }, { url: "https://p.example/t.mp4" }, { url: "https://archive.org/download/b/b.mp4" }]);
  // Nothing speaks the interface: the provider stream stays first.
  const english = { language: "en", found: [{ url: "https://archive.org/download/a/a.mp4", speech: { spoken: "en" } }] };
  assert.deepEqual(orderTrailers({ url: "https://p.example/t.mp4" }, null, english, "fr"),
    [{ url: "https://p.example/t.mp4" }, { url: "https://archive.org/download/a/a.mp4" }]);
});
test("the trailer of another film is refused", () => {
  const candidates = [{ identifier: "a", title: "Dune: Part Two Trailer (2024)", year: 2024 }, { identifier: "b", title: "Dune Official Trailer (1984)", year: 1984 },
    { identifier: "c", title: "Dune - Official Trailer", year: 2020 }, { identifier: "d", title: "Dune explained", year: 2021 }];
  assert.deepEqual(rankArchive(candidates, ["Dune"], 2021, "fr", "en").map(one => one.identifier), ["c"]);
  assert.match(decodeURIComponent(archiveSearch(["Le Roi Lion", "The Lion King"])), /title:\(roi\+lion\)\+OR\+title:\(lion\+king\)/);
});
test("a file every device plays is chosen", () => {
  const answer = { result: [{ name: "x.mov", format: "QuickTime", size: "9000000" }, { name: "x x265.mp4", format: "MPEG4", size: "9000000" },
    { name: "x.ia.mp4", format: "h.264 IA", size: "9000000", height: "480" }, { name: "x.mp4", format: "h.264", size: "9000000", height: "720" }] };
  assert.equal(archiveStream(answer, "id"), "https://archive.org/download/id/x.ia.mp4");
});
test("the film is the one of its name and year", () => {
  const claims = year => ({ P57: [{}], P577: [{ mainsnak: { datavalue: { value: { time: "+" + year + "-01-01T00:00:00Z" } } } }] });
  const answer = { entities: { Q1: { labels: { fr: { value: "Dune" } }, claims: claims(1984) }, Q2: { labels: { fr: { value: "Dune" } }, claims: claims(2021) } } };
  assert.deepEqual(identifiers({ search: [{ id: "Q1" }, { id: "P3" }] }), ["Q1"]);
  assert.ok(choose(answer, ["Q1", "Q2"], ["Dune"], 2021).sure);
  assert.equal(choose(answer, ["Q1", "Q2"], ["Dune"], null), null);
});
test("only the name, the year and the number of the film are asked about", async () => {
  const asked = [];
  const result = await trailerSearch(async address => { asked.push(address); return { status: 200, data: {} }; })
    .search(filmOf({ title: "FR - Dune (2021)", url: "http://secret.example/user/pass/1.mkv", tmdb: "438631" }), "fr");
  assert.deepEqual(result, { language: undefined, found: [] });
  assert.ok(asked.every(address => /^https:\/\/(www\.wikidata\.org|archive\.org|itunes\.apple\.com|api\.kinocheck\.com|api\.dailymotion\.com)\//.test(address) && !/secret|user|pass/.test(address)));
});
test("the iTunes Store answers beside the archive, and only the film of its name and year is kept", async () => {
  const store = { resultCount: 2, results: [
    { kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/x.m4v" },
    { kind: "tv-episode", trackName: "Dune", releaseDate: "2024-01-01T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/y.m4v" }] };
  const asked = [];
  const result = await trailerSearch(async address => {
    asked.push(address);
    return address.includes("itunes.apple.com") ? { status: 200, data: store } : { status: 200, data: {} };
  }).search(filmOf({ title: "Dune (2021)" }), "fr");
  // The store of the country of the interface keeps the trailer of that
  // country: its excerpt is ranked as spoken in the language of the interface.
  assert.deepEqual(result, { language: undefined, found: [{ url: "https://video-ssl.itunes.apple.com/x.m4v", speech: { spoken: "fr" } }] });
  assert.ok(asked.some(address => address.includes("country=FR") && address.includes("term=Dune")));
  assert.ok(asked.every(address => !/secret|user|pass/.test(address)));
});
test("the US store answers the version of the film when the local store keeps none", async () => {
  const result = await trailerSearch(async address => address.includes("country=FR")
    ? { status: 200, data: { results: [] } }
    : address.includes("itunes.apple.com")
      ? { status: 200, data: { results: [{ kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://video-ssl.itunes.apple.com/us.m4v" }] } }
      : { status: 200, data: {} }).search(filmOf({ title: "Dune (2021)" }), "fr");
  // No language of the interface is claimed for the version of the film.
  assert.deepEqual(result, { language: undefined, found: [{ url: "https://video-ssl.itunes.apple.com/us.m4v", speech: {} }] });
});
test("the store of a language, its answers and its strict matching", () => {
  assert.equal(storeCountry("fr"), "FR");
  assert.equal(storeCountry("pt-BR"), "BR");
  assert.equal(storeCountry("zh-Hant"), "TW");
  assert.equal(storeCountry("zh-Hans"), "US");
  assert.equal(storeCountry("ru"), "US");
  assert.equal(storeCountry("en"), "US");
  const url = storeSearchURL("Dune", "FR");
  assert.ok(url.startsWith("https://itunes.apple.com/search?") && url.includes("country=FR") && url.includes("term=Dune") && !url.includes("media="));
  assert.equal(storeSearchURL("D", "FR"), null);
  const items = storeItems({ results: [
    { kind: "feature-movie", trackName: "Dune", releaseDate: "2021-08-20T00:00:00Z", previewUrl: "https://v.example/x.m4v" },
    { kind: "feature-movie", trackName: "Dune", releaseDate: "1984-11-01T00:00:00Z", previewUrl: "https://v.example/w.m4v" },
    { kind: "feature-movie", trackName: "Dune: Part Two", releaseDate: "2024-02-01T00:00:00Z", previewUrl: "https://v.example/y.m4v" },
    { kind: "tv-episode", trackName: "Dune", releaseDate: "2024-01-01T00:00:00Z", previewUrl: "https://v.example/z.m4v" },
    { kind: "feature-movie", trackName: "Dune: The Real Story", releaseDate: "2026-01-01T00:00:00Z" }] });
  assert.deepEqual(items.map(one => one.title), ["Dune", "Dune", "Dune: Part Two"]);
  assert.equal(items[0].year, 2021);
  assert.equal(storeExcerpt(items, ["Dune"], 2021).previewURL, "https://v.example/x.m4v");
  assert.equal(storeExcerpt(items, ["Dune"], 1999), null);
  assert.equal(storeExcerpt(items, ["Dune"], 2024), null, "The suite is not the first film.");
  assert.equal(storeExcerpt(items, ["Dune: Part Two"], 2024).previewURL, "https://v.example/y.m4v");
  assert.equal(storeExcerpt(items, ["Dune"], null), null, "Two films of the same name: none can be chosen.");
  assert.deepEqual(storeQueries(filmOf({ title: "Dune : Deuxième Partie", originalTitle: "Dune: Part Two" })),
    ["Dune : Deuxième Partie", "Dune: Part Two", "Dune"]);
});
test("nothing is asked when the provider gives a stream, and what it names plays when the network is silent", async () => {
  const said = [];
  await followTrailers({ title: "Dune", trailer: "https://p.example/t.mp4" }, "fr", new AbortController().signal, routes => said.push(routes), () => assert.fail());
  assert.deepEqual(said, [[{ url: "https://p.example/t.mp4" }]]);
  const named = [];
  await followTrailers({ title: "Dune", trailer: "ccccccccccc" }, "fr", new AbortController().signal, routes => named.push(routes), async () => null);
  assert.deepEqual(named.at(-1), [{ youtube: "ccccccccccc" }]);
});
test("KinoCheck is asked in the language of the interface or of the film, and keeps only its echo", () => {
  assert.equal(kinocheckLanguage("fr-FR", "en"), "en");
  assert.equal(kinocheckLanguage("de-DE", "en"), "de");
  assert.equal(kinocheckLanguage("en"), "en");
  assert.equal(kinocheckLanguage("fr", "de"), "de");
  assert.equal(kinocheckLanguage("fr", "fr"), null, "a third language is never asked");
  assert.equal(kinocheckLanguage("es", "it"), null);
  assert.deepEqual(kinocheckAsked({ imdb: "tt1136608" }, {}), { imdb: "tt1136608" });
  assert.deepEqual(kinocheckAsked({ tmdbMovie: "438631" }, filmOf({ title: "Dune (2021)" })), { tmdb: "438631" });
  assert.deepEqual(kinocheckAsked({ tmdbShow: "1234" }, { series: true }), { tmdb: "1234" });
  assert.equal(kinocheckAsked({ imdb: "tt123" }, {}), null);
  assert.equal(kinocheckAsked({}, {}), null);
  assert.equal(kinocheckURL({ imdb: "tt1136608" }, false, "en"), "https://api.kinocheck.com/movies?imdb_id=tt1136608&language=en");
  assert.equal(kinocheckURL({ tmdb: "1234" }, true, "de"), "https://api.kinocheck.com/shows?tmdb_id=1234&language=de");
  assert.equal(kinocheckURL(null, false, "en"), null);
  assert.equal(kinocheckURL({ imdb: "tt1136608" }, false, null), null);
  const asked = { imdb: "tt1136608" };
  const answer = { imdb_id: "tt1136608", release_year: 2009,
    trailer: { youtube_video_id: "AAAAAAAAAAA", language: "en", categories: ["Trailer"] },
    videos: [ { youtube_video_id: "BBBBBBBBBBB", language: "de", categories: ["Teaser Trailer"] },
      { youtube_video_id: "CCCCCCCCCCC", categories: ["Original"] }, { youtube_video_id: "nope", categories: ["Trailer"] } ] };
  assert.deepEqual(kinocheckTrailers(answer, asked, 2009),
    [{ id: "AAAAAAAAAAA", language: "en" }, { id: "BBBBBBBBBBB", language: "de" }]);
  assert.deepEqual(kinocheckTrailers({ ...answer, imdb_id: "tt0000000" }, asked, 2009), [], "another film is nothing");
  assert.deepEqual(kinocheckTrailers({ ...answer, release_year: 2021 }, asked, 2009), [], "another year is nothing");
  assert.equal(kinocheckTrailers({ ...answer, release_year: 2008 }, asked, 2009).length, 2);
  assert.deepEqual(kinocheckTrailers(null, asked, 2009), []);
});
test("Dailymotion keeps only a verified, embeddable trailer of the film and its year", () => {
  const url = dailymotionSearchURL("Dune");
  assert.ok(url.startsWith("https://api.dailymotion.com/videos?") && url.includes("search=Dune+bande+annonce") && url.includes("language=fr"));
  assert.equal(dailymotionSearchURL("A"), null);
  const good = { id: "x123456", title: "Dune (2021) Bande annonce VF", description: "Extrait officiel", duration: 120,
    "owner.verified": true, allow_embed: true, uploaded_time: 1619827200 };
  const list = { list: [ good,
    { ...good, id: "x654321", title: "Dune 2 Bande annonce VF" },
    { ...good, id: "x111111", "owner.verified": false },
    { ...good, id: "x222222", allow_embed: false },
    { ...good, id: "x333333", duration: 15 },
    { ...good, id: "x444444", duration: 600 },
    { ...good, id: "x555555", title: "Rencontre (2021) Bande annonce VF" },
    { ...good, id: "x777777", title: "Dune Bande annonce", description: "Sortie au cinéma en 1984", duration: 100, uploaded_time: 0 } ] };
  assert.deepEqual(dailymotionTrailers(list, ["Dune"], 2021), [{ dailymotion: "x123456", speech: { spoken: "fr" } }]);
  // The year can be told by the description or stamped at the upload.
  assert.deepEqual(dailymotionTrailers({ list: [{ ...good, id: "x888888", title: "Dune Bande annonce", description: "", duration: 90, uploaded_time: 1619827200 }] },
    ["Dune"], 2021), [{ dailymotion: "x888888", speech: { spoken: "fr" } }]);
  assert.deepEqual(dailymotionTrailers(list, ["Dune"], null), [], "without a year nothing is kept");
  assert.equal(dailymotionTrailers({ list: [ good, { ...good, id: "x999999", title: "Dune Bande annonce VF" },
    { ...good, id: "x000000", title: "Dune Trailer" } ] }, ["Dune"], 2021).length, 2, "at most two");
});
test("KinoCheck answers after the identification, and a video is asked once at YouTube", async () => {
  const asked = [];
  const entity = { labels: { en: { value: "Dune" }, fr: { value: "Dune" } }, claims: {
    P57: [{}],
    P345: [{ mainsnak: { datavalue: { value: "tt1136608" } } }],
    P364: [{ mainsnak: { datavalue: { value: { id: "Q1860" } } } }],
    P577: [{ mainsnak: { datavalue: { value: { time: "+2021-08-15T00:00:00Z" } } } }],
    P1651: [{ mainsnak: { datavalue: { value: "AAAAAAAAAAA" } } }] } };
  const result = await trailerSearch(async address => {
    asked.push(address);
    if (address.includes("action=wbsearchentities")) return { status: 200, data: { search: [{ id: "Q49576" }] } };
    if (address.includes("action=wbgetentities")) return { status: 200, data: { entities: { Q49576: entity } } };
    if (address.includes("api.kinocheck.com")) return { status: 200, data: { imdb_id: "tt1136608",
      videos: [ { youtube_video_id: "AAAAAAAAAAA", categories: ["Trailer"] }, { youtube_video_id: "BBBBBBBBBBB", categories: ["Teaser Trailer"] } ] } };
    if (address.includes("AAAAAAAAAAA")) return { status: 200, data: { title: "Dune | Official Trailer" } };
    if (address.includes("BBBBBBBBBBB")) return { status: 200, data: { title: "Dune Bande Annonce VF" } };
    return { status: 200, data: {} };
  }).search(filmOf({ title: "Dune (2021)" }), "en", null);
  assert.deepEqual(result.found, [{ youtube: "AAAAAAAAAAA", speech: {} }, { youtube: "BBBBBBBBBBB", speech: { spoken: "fr" } }]);
  assert.ok(asked.some(address => address === "https://api.kinocheck.com/movies?imdb_id=tt1136608&language=en"));
  assert.equal(asked.filter(address => address.includes("oembed") && address.includes("AAAAAAAAAAA")).length, 1, "a video asked once");
  assert.ok(!asked.some(address => address.includes("dailymotion")), "an English interface does not ask Dailymotion");
  assert.ok(asked.every(address => /^https:\/\/(www\.wikidata\.org|archive\.org|itunes\.apple\.com|api\.kinocheck\.com|www\.youtube\.com)\//.test(address)));
});
test("on a French interface, Dailymotion answers with its verified trailers", async () => {
  const asked = [];
  const result = await trailerSearch(async address => {
    asked.push(address);
    if (address.includes("api.dailymotion.com")) return { status: 200, data: { list: [
      { id: "x123456", title: "Dune (2021) Bande annonce VF", description: "Extrait officiel", duration: 120, "owner.verified": true, allow_embed: true, uploaded_time: 1619827200 },
      { id: "x654321", title: "Dune 2 Bande annonce VF", description: "Extrait officiel", duration: 120, "owner.verified": true, allow_embed: true, uploaded_time: 1619827200 } ] } };
    return { status: 200, data: {} };
  }).search(filmOf({ title: "Dune (2021)" }), "fr", null);
  assert.ok(asked.some(address => address.startsWith("https://api.dailymotion.com/videos?") && address.includes("search=Dune+bande+annonce") && address.includes("language=fr")));
  assert.deepEqual(result.found, [{ dailymotion: "x123456", speech: { spoken: "fr" } }], "the suite is not the first film");
});
test("an embed of Dailymotion comes last of the embeds, and a video once", () => {
  const result = { language: "fr", found: [
    { youtube: "aaaaaaaaaaa", speech: { spoken: "fr" } },
    { dailymotion: "x123456", speech: { spoken: "fr" } },
    { url: "https://archive.org/download/a/a.mp4", speech: { spoken: "fr" } },
    { youtube: "aaaaaaaaaaa", speech: { spoken: "fr" } } ] };
  assert.deepEqual(orderTrailers(null, null, result, "fr"),
    [{ youtube: "aaaaaaaaaaa" }, { url: "https://archive.org/download/a/a.mp4" }, { dailymotion: "x123456" }]);
});

test("quitter la fiche coupe les recherches de la bande-annonce et empêche les replis tardifs", async t => {
  const calls = [], job = new AbortController(), said = [];
  t.mock.method(globalThis, "fetch", async (url,{signal}) => {
    calls.push({url,signal});
    return new Promise(resolve => {
      const finish = () => resolve(new Response("{}", {status:200}));
      signal.addEventListener("abort",finish);
      calls.at(-1).finish = finish;
    });
  });
  const result = followTrailers({title:"Essai annulation",trailer:"AAAAAAAAAAA"},"fr",job.signal,x=>said.push(x));
  assert.equal(calls.length,2);
  job.abort();
  const stopped = calls.every(c=>c.signal.aborted);
  for (const c of calls) c.finish();
  assert.ok(stopped);
  await result;
  assert.equal(calls.length,2);
  assert.equal(said.length,1);
  await followTrailers({title:"Jamais"},"fr",job.signal,()=>assert.fail("fiche fermée"));
});

test("une recherche commune reste active tant qu’une fiche la consulte", async t => {
  const a=new AbortController(), b=new AbortController(), signals=[];
  const item={kind:"series",title:"Essai partage"};
  let resume;
  const gate=new Promise(resolve=>{resume=resolve;});
  t.mock.method(globalThis,"fetch",async (_url,{signal}) => {
    signals.push(signal);
    await gate;
    return new Response("{}");
  });
  let first=0, second=0;
  const readA=followTrailers(item,"en",a.signal,()=>first++);
  const readB=followTrailers(item,"en",b.signal,()=>second++);
  a.abort();
  assert.equal(signals.length,1);
  assert.equal(signals[0].aborted,false);
  resume();
  await Promise.all([readA,readB]);
  assert.equal(first,1);
  assert.equal(second,2);
  assert.equal(signals.length,2);
});

test("un titre original qui est une adresse ne figure dans aucune recherche publique", async () => {
  const calls=[];
  await trailerSearch(async url=>{calls.push(decodeURIComponent(url));return {status:200,data:{}};})
    .search(filmOf({title:"Essai (2024)",originalTitle:"https://provider.invalid/channel/1234"}),"fr");
  assert.ok(calls.some(url=>url.includes("archive.org")));
  assert.ok(calls.every(url=>!url.includes("provider")));
});

test("un titre raccourci de recherche ne suffit pas pour choisir la bande-annonce du premier volet", async () => {
  const film=filmOf({title:"Orbite : La suite", originalTitle:"Orbit: The sequel",year:2021});
  const found=await trailerSearch(async url=>({status:200,data:url.includes("itunes.apple.com") ? {results:[
    {kind:"feature-movie",trackName:"Orbite",releaseDate:"2020-06-11",previewUrl:"https://media.invalid/first.mp4"}
  ]} : {}})).search(film,"fr");
  assert.deepEqual(found.found,[]);
});

test("une suite ou la mise en ligne récente d’un ancien film ne valide pas une bande-annonce", () => {
  const daily=title=>({title, id:"x123456",duration:90,"owner.verified":true,allow_embed:true,uploaded_time:1619827200});
  const list=["Dune (1984) Bande annonce","Dune : Deuxième partie - Bande annonce","Dune Part 2 Trailer",
    "Dune Bande annonce"].map(daily);
  list[3].description="Sortie au cinéma en 1984";
  assert.deepEqual(dailymotionTrailers({list},["Dune"],2021),[]);
  assert.deepEqual(dailymotionTrailers({list:[daily("Lune et ciel - Bande annonce")]},["Ciel Lune"],2021),[]);
  const candidates=["Dune 2 Trailer","Dune Official Trailer 2"].map(title=>({title,year:2021}));
  assert.deepEqual(rankArchive(candidates,["Dune"],2021,"fr","en"),[candidates[1]]);
});

test("le cache refuse les entrées abîmées et distingue deux titres originaux homonymes", async t => {
  let data=JSON.stringify({"essai|2021||fr||":{asked:Date.now(),result:null},invalid:null});
  globalThis.localStorage = {getItem:()=>data,setItem:(_,text)=>{data=text;}};
  t.after(()=>{delete globalThis.localStorage;});
  let asks=0;
  async function read(originalTitle) {
    let last;
    await followTrailers({title:"Essai",year:2021,originalTitle},"fr",new AbortController().signal,r=>{last=r;}, async url=>{
      asks++;
      const results = [{kind:"feature-movie",trackName:originalTitle || "Essai",releaseDate:"2021-08-20",previewUrl:"https://media.invalid/"+(originalTitle || "Essai")+".mp4"}];
      return {status:200,data:url.includes("itunes.apple.com") ? {results} : {}};
    });
    return last[0].url;
  }
  assert.equal(await read(),"https://media.invalid/Essai.mp4");
  assert.equal(await read("Summer"),"https://media.invalid/Summer.mp4");
  const count=asks;
  assert.equal(await read("Summer"),"https://media.invalid/Summer.mp4");
  assert.equal(asks,count);
  assert.equal(await read("Spring"),"https://media.invalid/Spring.mp4");
  data=JSON.stringify(Object.fromEntries(Object.keys(JSON.parse(data)).map(k=>[k,{asked:Date.now(),result:{found:[null]}}])));
  assert.equal(await read("Spring"),"https://media.invalid/Spring.mp4");
});

test("une réponse de recherche partielle conserve les autres sources valides", async () => {
  const valid = {kind:"feature-movie",trackName:"Essai",releaseDate:"2021-08-20",previewUrl:"https://media.invalid/trailer.mp4"};
  const result = await trailerSearch(async url=>{
    const data = url.includes("itunes.apple.com") ? {results:[null,{...valid,previewUrl:42},valid]}
      : url.includes("archive.org") ? {response:{docs:{}}}
      : {search:[null,{id:"Q1"}],entities:{Q1:{labels:{fr:null},claims:{P57:[{}],P31:[null]}}}};
    return {status:200,data};
  }).search(filmOf({title:"Essai (2021)"}),"fr");
  assert.deepEqual(result.found,[{url:valid.previewUrl,speech:{spoken:"fr"}}]);
  assert.deepEqual(identifiers({query:{search:42}}),[]);
  assert.equal(archiveStream({result:[null,{}]},"test"),null);
});

test("une recherche dont le magasin n’a pas répondu ne garde pas trois jours un résultat vide", async t => {
  let data=null, available=false;
  globalThis.localStorage={getItem:()=>data,setItem:(_,text)=>{data=text;}};
  t.after(()=>{delete globalThis.localStorage;});
  let last;
  const read=()=>followTrailers({title:"Essai temporaire",year:"2021"},"en",new AbortController().signal,r=>{last=r;}, async url=>{
    if (url.includes("itunes.apple.com")) return available ? {status:200,data:{results:[
      {kind:"feature-movie",trackName:"Essai temporaire",releaseDate:"2021-08-20",previewUrl:"https://media.invalid/trailer.mp4"}
    ]}} : {status:503};
    return {status:200,data:{}};
  });
  await read();
  assert.deepEqual(last,[]);
  available=true;
  await read();
  assert.deepEqual(last,[{url:"https://media.invalid/trailer.mp4"}]);
});

test("KinoCheck peut répéter le trailer principal sans épuiser les quatre vérifications YouTube",async()=>{
  const trailer={youtube_video_id:"AAAAAAAAAAA",language:"en",categories:["Trailer"]}, reads=[];
  const result=await trailerSearch(async url=>{
    if(url.includes("kinocheck.com")) return {status:200,data:{tmdb_id:42,trailer,videos:[
      trailer,trailer,trailer,{...trailer,youtube_video_id:"BBBBBBBBBBB"}
    ]}};
    if(url.includes("oembed")) {
      reads.push(url);
      return url.includes("BBBBBBBBBBB") ? {status:200,data:{title:"Essai trailer"}} : {status:404};
    }
    return {status:200,data:{}};
  }).search(filmOf({title:"Essai (2021)",tmdb:"42"}),"en");
  assert.equal(reads.length,2);
  assert.deepEqual(result.found.map(one=>one.youtube),["BBBBBBBBBBB"]);
});

test("aucune adresse du film ne démarre en guise de bande-annonce, même dans les replis", async t=>{
  const item={title:"Extrait unique",year:"2021",url:"https://media.invalid/film.mp4",alternatives:["https://media.invalid/autre.mp4"]};
  for (const trailer of [item.url+"#t=15","https://MEDIA.invalid:443/autre.mp4"]) {
    const seen=[];
    await followTrailers({...item,trailer},"fr",new AbortController().signal,r=>seen.push(...r),null);
    assert.deepEqual(seen,[]);
  }
  let data;
  globalThis.localStorage={getItem:()=>data,setItem:(_,s)=>{data=s;}};
  t.after(()=>delete globalThis.localStorage);
  const routes=[];
  const find=async url=>({status:200,data:url.includes("itunes.apple.com") ? {results:[
    {kind:"feature-movie",trackName:item.title,releaseDate:"2021",previewUrl:item.url}
  ]} : {}});
  for (const lookup of [find,null]) await followTrailers(item,"fr",new AbortController().signal,r=>routes.push(...r),lookup);
  assert.deepEqual(routes,[]);
  await followTrailers({...item,trailer:item.url+"?part=trailer"},"fr",new AbortController().signal,r=>routes.push(...r),null);
  assert.deepEqual(routes,[{url:item.url+"?part=trailer"}]);
});

test("une adresse partielle ou encodée deux fois ne sert pas de titre de recherche",()=>{
  for (const title of ["/movie/demo/7.mp4","/series/demo/7","https%253A%252F%252Ftv.invalid/2","http:\\\\tv.invalid\\4","https:/tv.invalid/4"]) {
    const film=filmOf({title,originalTitle:title});
    assert.equal(film.name,"");
    assert.equal(film.originalTitle,"");
  }
  assert.equal(filmOf({title:"Vol 7 / Paris"}).name,"Vol 7 / Paris");
});

test("le cache ne réintroduit pas une vidéo YouTube dont le fournisseur vient de confirmer la disparition",async t=>{
  const id="AAAAAAAAAAA",other="BBBBBBBBBBB";
  const result={language:"fr",found:[id,other].map(youtube=>({youtube,speech:{spoken:"fr"}}))};
  globalThis.localStorage={getItem:()=>JSON.stringify({"essai|2021||fr||":{asked:Date.now(),result}})};
  t.after(()=>delete globalThis.localStorage);
  const routes=[];
  await followTrailers({title:"Essai",year:2021,trailer:id},"fr",new AbortController().signal,r=>routes.push(r),
    async()=>({status:404}));
  assert.deepEqual(routes.at(-1),[{youtube:other}]);
  assert.deepEqual(orderTrailers({youtube:id},null,result,"fr"),[{youtube:id},{youtube:other}]);
});

test("une recherche expirée ou sans objet JSON ne vaut pas absence de bande-annonce",async t=>{
  let saved=null;
  globalThis.localStorage={getItem:()=>saved,setItem:(_,s)=>{saved=s;}};
  t.after(()=>delete globalThis.localStorage);
  for(const failure of [{status:408},{status:200,data:null},{status:200,data:[]}]) {
    saved=null;
    let reads=0;
    const search=()=>followTrailers({title:"Essai temporaire",year:"2021"},"en",new AbortController().signal,()=>{},async url=>{
      if(url.includes("itunes.apple.com") && ++reads===1) return failure;
      return {status:200,data:{results:[]}};
    });
    await search();
    await search();
    assert.equal(reads,2);
    await search();
    assert.equal(reads,2,"une réponse vide confirmée est mémorisée");
  }
});

test("TMDB et KinoCheck partagent une vérification YouTube par recherche",async()=>{
  let reads=0;
  const id="AAAAAAAAAAA", film=filmOf({title:"Essai (2021)",tmdb:"42"});
  const lookup=trailerSearch(async url=>{
    if(url.includes("kinocheck.com")) return {status:200,data:{tmdb_id:42,trailer:{
      youtube_video_id:id,language:"en",categories:["Trailer"]
    }}};
    if(url.includes("themoviedb.org")) return {status:200,data:{original_language:"en",videos:{
      results:[{site:"YouTube",key:id,type:"Trailer",iso_639_1:"en"}]
    }}};
    if(url.includes("oembed")) { reads++; return {status:200,data:{title:"Essai Trailer"}}; }
    return {status:200,data:{}};
  });
  for (let n=1;n<=2;n++) {
    const result=await lookup.search(film,"en","0".repeat(32));
    assert.deepEqual(orderTrailers(null,null,result,"en"),[{youtube:id}]);
    assert.equal(reads,n);
  }
});

test("un préfixe de langue ne rend pas public un chemin relatif du catalogue",async()=>{
  for (const title of ["FR - movie/demo/7.mp4","[VF]series/demo/2","get.php%3Fusername%3Ddemo"]) {
    let calls=0;
    await followTrailers({title},"fr",new AbortController().signal,()=>{},async()=>{calls++;return null;});
    assert.equal(calls,0);
    assert.equal(filmOf({title:"Essai",originalTitle:title}).originalTitle,"");
  }
});
