import test from "node:test";
import assert from "node:assert/strict";
import { loadXtream, accountOf } from "../../web/catalogue.mjs";
import { filmMetadata, rating, seasonDetails, streamTechnical, ownSeasonName } from "../../web/metadata.mjs";
import { maskedKey, tmdbDetails, tmdbFacts, tmdbKey, tmdbMatch, tmdbSearch, tmdbTrailers } from "../../web/tmdb.mjs";
import { choose, filmOf } from "../../web/trailers.mjs";

const key = "0123456789abcdef0123456789ABCDEF";

test("la clé TMDB : 32 chiffres hexadécimaux, montrée par ses quatre derniers seulement", () => {
  assert.equal(tmdbKey(" " + key + " "), key.toLowerCase());
  for (const wrong of ["", "abc", key + "0", key.replace("a", "g"), null]) assert.equal(tmdbKey(wrong), null);
  assert.equal(maskedKey(tmdbKey(key)), "•••• •••• cdef");
  assert.equal(maskedKey(null), "");
  // Nothing is asked without a key.
  assert.equal(tmdbSearch(false, "Inception", 2010, "", "fr"), null);
  assert.equal(tmdbDetails(true, "1396", "pas une clé", "fr"), null);
  assert.equal(tmdbDetails(false, "abc", key, "fr"), null);
});

test("TMDB : recherche par nom et année, fiche avec ses vidéos en français, en anglais et sans langue", () => {
  const film = new URL(tmdbSearch(false, "Inception", 2010, key, "fr"));
  assert.equal(film.pathname, "/3/search/movie");
  assert.equal(film.searchParams.get("year"), "2010");
  assert.equal(film.searchParams.get("language"), "fr");
  const series = new URL(tmdbSearch(true, "Breaking Bad", 2008, key, "fr"));
  assert.equal(series.pathname, "/3/search/tv");
  assert.equal(series.searchParams.get("first_air_date_year"), "2008");
  const details = new URL(tmdbDetails(true, "1396", key, "fr"));
  assert.equal(details.pathname, "/3/tv/1396");
  assert.equal(details.searchParams.get("append_to_response"), "videos");
  assert.equal(details.searchParams.get("include_video_language"), "fr,en,null");
});

test("TMDB : le titre se reconnaît à son nom et à son année ; deux homonymes sans année, aucun", () => {
  const answer = { results: [
    { id: 27205, title: "Inception", release_date: "2010-07-15" },
    { id: 999, title: "Inception", release_date: "2014-01-01" },
  ] };
  assert.equal(tmdbMatch(answer, ["Inception"], 2010), "27205");
  assert.equal(tmdbMatch(answer, ["Inception"], 2014), "999");
  assert.equal(tmdbMatch(answer, ["Inception"], 1990), null);
  assert.equal(tmdbMatch(answer, ["Inception"]), null);
  assert.equal(tmdbMatch({ results: [{ id: 1396, name: "Breaking Bad", first_air_date: "2008-01-20" }] }, ["breaking bad"]), "1396");
  assert.equal(tmdbMatch(undefined, ["x"], 2000), null);
});

test("TMDB : bandes-annonces YouTube seulement, la langue de l’interface puis celle du titre, jamais une troisième", () => {
  const details = { original_language: "en", videos: { results: [
    { site: "YouTube", key: "aaaaaaaaaaa", type: "Teaser", iso_639_1: "fr" },
    { site: "YouTube", key: "bbbbbbbbbbb", type: "Trailer", iso_639_1: "en" },
    { site: "YouTube", key: "ccccccccccc", type: "Trailer", iso_639_1: "fr" },
    { site: "YouTube", key: "ddddddddddd", type: "Trailer", iso_639_1: "de" },
    { site: "Vimeo", key: "123", type: "Trailer", iso_639_1: "fr" },
    { site: "YouTube", key: "eeeeeeeeeee", type: "Featurette", iso_639_1: "fr" },
    { site: "YouTube", key: "ccccccccccc", type: "Trailer", iso_639_1: "fr" },
  ] } };
  const { language, found } = tmdbTrailers(details, "fr");
  assert.equal(language, "en");
  assert.deepEqual(found.map(one => one.youtube), ["ccccccccccc", "bbbbbbbbbbb", "aaaaaaaaaaa"]);
  assert.deepEqual(found[0].speech, { spoken: "fr" });
  assert.deepEqual(tmdbTrailers({}, "fr").found, []);
});

test("TMDB : ce qu’il dit d’un titre, pour ce que le fournisseur laisse vide", () => {
  assert.deepEqual(tmdbFacts({ overview: " Un rêve. ", poster_path: "/p.jpg", backdrop_path: "/b.jpg", release_date: "2010-07-15",
    genres: [{ name: "Action" }, { name: "Science-Fiction" }], vote_average: 8.369, vote_count: 35000 }), {
    synopsis: "Un rêve.", art: "https://image.tmdb.org/t/p/w500/p.jpg", backdrop: "https://image.tmdb.org/t/p/w1280/b.jpg",
    year: "2010", genre: "Action, Science-Fiction", rating: "8.4" });
  assert.deepEqual(tmdbFacts({ poster_path: "../x", vote_average: 9, vote_count: 3 }), {});
  assert.deepEqual(tmdbFacts(null), {});
});

test("le fournisseur : image et son du flux, sobrement, sans rien deviner", () => {
  assert.deepEqual(streamTechnical({ video: { codec_name: "hevc", width: 3840, height: 2160, color_transfer: "smpte2084" },
    audio: { codec_name: "eac3", channels: 6, profile: "Dolby Digital Plus + Dolby Atmos" } }), ["4K", "HDR10", "HEVC", "Dolby Digital Plus Atmos", "5.1"]);
  assert.deepEqual(streamTechnical({ video: { codec_name: "h264", width: 1920, height: 1080 }, audio: { codec_name: "aac", channels: 2 } }),
    ["1080p", "H.264", "AAC", "2.0"]);
  assert.deepEqual(streamTechnical({ video: { height: 576 }, audio: { codec_name: "truehd", channels: 8 } }), ["SD", "Dolby TrueHD", "7.1"]);
  assert.deepEqual(streamTechnical({ video: { color_transfer: "arib-std-b67", height: 2160 } }), ["4K", "HLG"]);
  for (const nothing of [{}, null, { video: "x", audio: [] }, { video: { codec_name: "inconnu" } }]) assert.deepEqual(streamTechnical(nothing), []);
});

test("le fournisseur : note sur dix, pays, date de sortie, saisons ; un champ vide ou d’un autre type ne casse rien", () => {
  assert.equal(rating({ rating: "7.35" }), "7.4");
  assert.equal(rating({ rating: 0, rating_5based: 4.1 }), "8.2");
  for (const wrong of [{}, { rating: "abc" }, { rating: 11 }, { rating_5based: 9 }, null]) assert.equal(rating(wrong), undefined);
  const film = filmMetadata({ country: "France", releasedate: "2011-11-02", rating: "8.5", video: { height: 1080 }, audio: { codec_name: "ac3", channels: 6 } });
  assert.equal(film.country, "France");
  assert.equal(film.released, "2011-11-02");
  assert.equal(film.year, "2011");
  assert.equal(film.rating, "8.5");
  assert.deepEqual(film.technical, ["1080p", "Dolby Digital", "5.1"]);
  assert.equal(filmMetadata({ releaseDate: "2008-01-20" }).year, "2008");
  assert.deepEqual(filmMetadata({ video: null, audio: 3, country: 4, releasedate: {} }), {});
  const seasons = seasonDetails([
    { season_number: 1, name: "Saison 1", overview: "Le début.", cover_big: "https://x.invalid/s1.jpg", air_date: "2008-01-20" },
    { season_number: "2", name: "null", cover: "" },
    { season_number: -1, name: "faux" }, "rien", null,
  ], url => "relayé:" + url);
  assert.deepEqual([...seasons.keys()], [1, 2]);
  assert.deepEqual(seasons.get(1), { name: "Saison 1", synopsis: "Le début.", art: "relayé:https://x.invalid/s1.jpg", released: "2008-01-20" });
  assert.deepEqual(seasons.get(2), {});
  assert.equal(seasonDetails(undefined).size, 0);
});

test("saisons de la fiche : le nom propre près de son numéro, jamais celui qui ne redit que le numéro", () => {
  // Un nom qui dit autre chose que le numéro est montré, tel quel.
  for (const named of ["Livre Deux", "Winter Is Coming", "Chapitre 2 : les livres", "Specials", "24 heures"]) {
    assert.equal(ownSeasonName(named), named);
  }
  // Un nom préfixé de son propre étiquette ne garde que ce que l'étiquette ne dit pas.
  assert.equal(ownSeasonName("Saison 2 : Le début"), "Le début");
  assert.equal(ownSeasonName("Season 01 - Pilot"), "Pilot");
  assert.equal(ownSeasonName("Saison 2 – Le trône de fer"), "Le trône de fer");
  assert.equal(ownSeasonName("S2ème : L'intégrale"), "L'intégrale");
  // Un nom qui ne redit que le numéro n'est jamais montré, dans quelque langue que ce soit.
  for (const restating of ["Saison 1", "saison 01", "Season 01", "S1", "s 2", "SAISON II", "Season 2",
    "Season 1st", "Saison 2e", "Saison 2ère", "Staffel 3", "Stagione 1", "Temporada 4", "Seizoen 2",
    "Saison III", "II", "2", "S#2", "Saison", "Saison 3"]) {
    assert.equal(ownSeasonName(restating), undefined, restating);
  }
  // Rien de bizarre : vide, non texte, trop long pour un titre de saison.
  for (const nothing of ["", "   ", null, undefined, 42, {}, "Saison très très longue ".repeat(6)]) {
    assert.equal(ownSeasonName(nothing), undefined);
  }
});

test("l’abonnement gardé : sa fin, ses écrans, un essai — jamais un nom ni un mot de passe", () => {
  assert.deepEqual(accountOf({ expires: 1893456000000, connections: 2, trial: true, username: "x", password: "y" }),
    { expires: 1893456000000, connections: 2, trial: true });
  assert.deepEqual(accountOf({ expires: NaN, connections: "deux" }), {});
  assert.deepEqual(accountOf(undefined), {});
});

test("Xtream : la liste donne date d’ajout, note, numéro et rattrapage des chaînes, bande-annonce et numéro TMDB des séries", async t => {
  const fixture = {
    get_live_categories: [], get_vod_categories: [], get_series_categories: [],
    get_live_streams: [{ stream_id: 1, name: "TF1", num: 1, tv_archive: 1, tv_archive_duration: "7", added: "1700000000" },
      { stream_id: 2, name: "Autre", num: "x", tv_archive: 0, tv_archive_duration: 3 }],
    get_vod_streams: [{ stream_id: 5, name: "Film", rating: "6.9", added: "1710000000", container_extension: "mkv" }],
    get_series: [{ series_id: 18, name: "Série", youtube_trailer: "dQw4w9WgXcQ", tmdb: "1396", genre: "Drame", releaseDate: "2008-01-20",
      last_modified: "1720000000", rating_5based: 4.5 }],
    get_series_info: { info: { plot: "L’histoire.", youtube_trailer: "dQw4w9WgXcQ", tmdb: "1396", backdrop_path: ["https://x.invalid/b.jpg"] },
      seasons: [{ season_number: 1, name: "Saison 1", overview: "Début." }],
      episodes: { 1: [{ id: "9", episode_num: 1, title: "Un", container_extension: "mp4",
        info: { rating: "9.1", releasedate: "2008-01-20", video: { height: 1080, codec_name: "h264" }, audio: { codec_name: "eac3", channels: 6 } } }] } },
  };
  let asked = 0;
  t.mock.method(globalThis, "fetch", async url => {
    const action = new URL(url).searchParams.get("action");
    if (action === "get_series_info") asked++;
    return Response.json(action ? fixture[action] : { user_info: { auth: 1, status: "Active", exp_date: "1893456000", max_connections: "2" } });
  });
  const catalog = await loadXtream({ server: "https://fixture.invalid/", username: "u", password: "p" }, new AbortController().signal);
  const [tf1, other] = catalog.items.filter(item => item.kind === "live");
  assert.equal(tf1.number, 1);
  assert.equal(tf1.catchup, 7);
  assert.equal(tf1.added, 1700000000000);
  assert.equal(other.number, undefined);
  assert.equal(other.catchup, undefined);
  const film = catalog.items.find(item => item.kind === "movie");
  assert.equal(film.rating, "6.9");
  const series = catalog.items.find(item => item.kind === "series");
  assert.equal(series.trailer, "dQw4w9WgXcQ");
  assert.equal(series.tmdb, "1396");
  assert.equal(series.year, "2008");
  assert.equal(series.rating, "9");
  assert.deepEqual(catalog.account, { endpoints: ["https://fixture.invalid/"], expires: 1893456000000, connections: 2 });
  const episodes = await catalog.episodes(series.id, new AbortController().signal);
  assert.equal(episodes[0].rating, "9.1");
  assert.equal(episodes[0].released, "2008-01-20");
  assert.deepEqual(episodes[0].technical, ["1080p", "H.264", "Dolby Digital Plus", "5.1"]);
  const details = await catalog.seriesDetails(series.id, new AbortController().signal);
  assert.equal(details.synopsis, "L’histoire.");
  assert.equal(details.trailer, "dQw4w9WgXcQ");
  assert.equal(details.backdrop, "https://x.invalid/b.jpg");
  assert.equal(details.seasons.get(1).synopsis, "Début.");
  assert.equal(asked, 1, "la fiche de la série et ses épisodes viennent d’une seule question");
});

test("une série cherche sa bande-annonce comme une série : Wikidata la reconnaît comme telle, jamais un film", () => {
  assert.equal(filmOf({ kind: "series", title: "Breaking Bad", year: "2008" }).series, true);
  assert.equal(filmOf({ kind: "movie", title: "Inception" }).series, false);
  const entity = (kind, years, extra = {}) => ({ labels: { fr: { value: "Breaking Bad" } }, claims: {
    P31: [{ mainsnak: { datavalue: { value: { id: kind } } } }],
    P580: years.map(year => ({ mainsnak: { datavalue: { value: { time: "+" + year + "-01-20T00:00:00Z" } } } })),
    ...extra } });
  const answer = { entities: { Q1079: entity("Q5398426", [2008], { P4983: [{ mainsnak: { datavalue: { value: "1396" } } }] }),
    Q2: entity("Q11424", [2008], { P57: [{ mainsnak: { datavalue: { value: { id: "Q3" } } } }] }) } };
  const series = choose(answer, ["Q2", "Q1079"], ["Breaking Bad"], 2008, false, true);
  assert.equal(series.film.tmdbShow, "1396");
  assert.ok(series.sure);
  const asFilm = choose(answer, ["Q1079"], ["Breaking Bad"], 2008, false, false);
  assert.equal(asFilm, null, "une série n’est pas un film");
  assert.equal(choose(answer, ["Q1079"], ["Breaking Bad"], 2012, false, true), null, "année trop loin");
});

test("M3U : la catégorie sur sa propre ligne, au-dessus ou au-dessous de la chaîne", async () => {
  const { parseM3U } = await import("../../web/catalogue.mjs");
  const rows = parseM3U(["#EXTM3U", "#EXTINF:-1,Une", "#EXTGRP:Généralistes", "https://x.invalid/1.m3u8",
    '#EXTINF:-1 group-title="Sport",Deux', "#EXTGRP:Autre", "https://x.invalid/2.m3u8",
    "#EXTGRP: Musique", '#EXTINF:-1 group-title="",Trois', "https://x.invalid/3.m3u8"].join("\n"));
  assert.deepEqual(rows.map(row => row.group), ["Généralistes", "Sport", "Musique"]);
});

test("M3U : le rattrapage de l’en-tête vaut pour les chaînes qui n’en disent rien", async () => {
  const { parseM3U } = await import("../../web/catalogue.mjs");
  const rows = parseM3U(['#EXTM3U catchup="append" catchup-days="5" catchup-source="?start={utc}" catchup-correction="-1"',
    "#EXTINF:-1,Une", "https://x.invalid/live/1.m3u8",
    '#EXTINF:-1 catchup="shift" catchup-days="2" catchup-correction="2",Deux', "https://x.invalid/live/2.m3u8",
    '#EXTINF:-1 timeshift="3",Trois', "https://x.invalid/live/3.m3u8"].join("\n"));
  assert.deepEqual(rows.map(row => row.catchup), [5, 2, 3]);
  assert.deepEqual(rows.map(row => row.archive?.mode), ["append", "shift", "shift"]);
  assert.deepEqual(rows.map(row => row.archive?.template), ["?start={utc}", "?utc={utc}&lutc={lutc}", "?utc={utc}&lutc={lutc}"]);
  assert.deepEqual(rows.map(row => row.archive?.correctionSeconds), [-3600, 7200, -3600]);
});

test("M3U : numéro de chaîne et jours de rattrapage quand la liste les donne", async () => {
  const { parseM3U } = await import("../../web/catalogue.mjs");
  const rows = parseM3U('#EXTM3U\n#EXTINF:-1 tvg-chno="5" catchup="default" catchup-days="7" group-title="FR",France 5\n' +
    'https://x.invalid/live/5.m3u8\n#EXTINF:-1 tvg-chno="abc" timeshift="2",Autre\nhttps://x.invalid/live/6.m3u8\n', "https://x.invalid/l.m3u");
  assert.equal(rows[0].number, 5);
  assert.equal(rows[0].catchup, 7);
  assert.equal(rows[1].number, undefined);
  assert.equal(rows[1].catchup, 2);
});

test("le préfixe de saison conserve les premières lettres et les titres non latins", () => {
  for (const [label, expected] of [["Season 1 The Beginning", "The Beginning"], ["Saison 2 En route", "En route"],
    ["Season 3 Strange Days", "Strange Days"], ["Saison 2 東京", "東京"], ["冬の物語", "冬の物語"], ["Six", "Six"],
    ["Season 2nd: The End", "The End"], ["Saison 2ème - Été", "Été"]])
    assert.equal(ownSeasonName(label), expected, label);
});

test("une bande-annonce mal typée ne masque pas les autres résultats TMDB", () => {
  const valid = { site: "YouTube", type: "Trailer", key: "aaaaaaaaaaa", iso_639_1: "FR" };
  const details = { original_language: ["de"], videos: { results: [
    { ...valid, iso_639_1: ["fr"], key: "bbbbbbbbbbb" }, { ...valid, key: ["ccccccccccc"] }, valid,
  ] } };
  const { found, language } = tmdbTrailers(details, "fr");
  assert.equal(language, undefined);
  assert.deepEqual(found, [{ youtube: valid.key, speech: { spoken: "fr" } }]);
  assert.equal(tmdbMatch({ results: [{ id: [4], title: "Test" }, { id: 8, title: "Test" }] }, ["Test"]), "8");
  assert.equal(tmdbMatch({ results: [{ id: 4, title: ["Test"] }] }, ["Test"]), null);
});

test("une fiche Xtream utilise les champs valides derrière les valeurs factices", () => {
  const film = filmMetadata({ tmdb_id: 0, tmdb: 42, year: "null", releasedate: "2011-11-02", plot: " NULL ",
    description: "Résumé", video: { codec_name: "constructor" }, audio: { codec_name: "__proto__" },
    rating: [8], rating_5based: "3,5", director: [{ name: {} }, "Réalisatrice"], backdrop_path: [null, "/art.jpg"] });
  assert.deepEqual(film, { tmdb: "42", year: "2011", released: "2011-11-02", synopsis: "Résumé",
    rating: "7", director: "Réalisatrice", backdrop: "/art.jpg" });
  assert.deepEqual(filmMetadata({ tmdb_id: [42], year: {}, rating: true, rating_5based: ["4"] }), {});
});

test("les crédits Xtream vides laissent la place à une distribution et à une date valides", () => {
  const film = filmMetadata({
    credits: { cast: [null, { name: " " }, "null"], directors: [{ name: "Mila" }], producers: ["Lina"] },
    cast: [], actors: [" Dora ", { name: " Luca ", character: "Rôle" }], director: {}, producer: "null",
    releasedate: "N/A", release_date: "2025-02-29", releaseDate: "2024-02-29",
  });
  assert.equal(film.director, "Mila");
  assert.equal(film.producer, "Lina");
  assert.equal(film.year, "2024");
  assert.equal(film.released, "2024-02-29");
  assert.deepEqual(film.cast.map(person => person.name || person), ["Dora", "Luca"]);
  assert.equal(filmMetadata({ releasedate: "2019-00-00" }).released, undefined);
  const known = seasonDetails([{ season_number: [], season: 2, air_date: "2023-02-29" }, { season_number: false }]);
  assert.deepEqual([...known.keys()], [2]);
  assert.equal(known.get(2).released, undefined);
});

test("TMDB écarte les notes, dates et images mal typées sans perdre les autres faits", () => {
  const film = { overview: "Histoire", release_date: ["2012"], first_air_date: "2014-12-01",
    poster_path: ["/a.jpg"], backdrop_path: ["/b.jpg"], vote_count: 21, vote_average: 11 };
  assert.deepEqual(tmdbFacts(film), { synopsis: "Histoire", year: "2014" });
  for (const [vote_count, vote_average] of [[[45], 7], [45, [7]], [true, 7], [45, true], [20.5, 7]])
    assert.deepEqual(tmdbFacts({ vote_count, vote_average }), {});
  assert.equal(tmdbFacts({ vote_count: "50", vote_average: "7.46" }).rating, "7.5");
  assert.equal(tmdbMatch({ results: [
    { id: 8, title: "Test", release_date: ["2014"] },
    { id: 9, title: "Test", release_date: {}, first_air_date: "2014-12-01" },
  ] }, ["Test"], 2014), "9");
  assert.equal(tmdbDetails(false, [34], key, "fr"), null);
  assert.equal(tmdbKey([key]), null);
});

test("les indices techniques mal formés ne créent pas de 4K ou de son multicanal", () => {
  assert.deepEqual(streamTechnical({
    video: { width: [3840], height: true, codec_name: ["hevc"], color_transfer: ["smpte2084"] },
    audio: { codec_name: ["aac"], channels: [6] },
  }), []);
  assert.deepEqual(streamTechnical({
    video: { width: " 1920 ", height: "1080", codec_name: " H264 ", color_transfer: "smpte2084",
      side_data_list: [{ side_data_type: "DOVI configuration record" }] },
    audio: { codec_name: " eac3 ", channels: "6", profile: ["Atmos"] },
  }), ["1080p", "Dolby Vision", "H.264", "Dolby Digital Plus", "5.1"]);
  const side = JSON.parse("[".repeat(15000) + "]".repeat(15000));
  assert.deepEqual(streamTechnical({ video: { color_transfer: "smpte2084", side_data_list: side } }), ["HDR10"]);
});
