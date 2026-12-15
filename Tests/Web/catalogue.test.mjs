import assert from "node:assert/strict";
import { test } from "node:test";
import { probeXtreamHTTPS } from "../../web/sources.mjs";
import { parseM3U, loadXtream, artworkURL } from "../../web/catalogue.mjs";

test("un M3U conserve les noms, les URL relatives et les identifiants stables", () => {
  const base = "https://fixture.invalid/catalogues/fr.m3u";
  const text =
    '\uFEFF#EXTM3U\r\n#EXTINF:-1 tvg-name="Nom" group-title="TV, France",Chaîne, une\r\n../live/one.m3u8\r\n#EXTINF:-1,Un film\nhttps://fixture.invalid/movie/10.mp4\n#EXTINF:-1,Série\nhttps://fixture.invalid/series/11.mp4\n#EXTINF:-1,Interdit\njavascript:alert(1)\n#EXTINF:-1,Doublon\n../live/one.m3u8';
  const rows = parseM3U(text, base);
  assert.deepEqual(
    rows.map((r) => r.kind),
    ["live", "movie", "series"],
  );
  assert.equal(rows[0].title, "Chaîne, une");
  assert.equal(rows[0].group, "TV, France");
  assert.equal(rows[0].url, "https://fixture.invalid/live/one.m3u8");
  assert.deepEqual(
    rows.map((r) => r.id),
    parseM3U(text, base).map((r) => r.id),
  );
  assert.equal(new Set(rows.map((r) => r.id)).size, 3);
  assert(rows.every((r) => !r.id.includes("fixture.invalid")));
});

test("Xtream garde le préfixe du fournisseur, encode les chemins et retrouve les épisodes", async (t) => {
  const seen = new Set();
  const login = {
    server: "https://fixture.invalid/abo/test/",
    username: "nom/a",
    password: "exemple ?#",
  };
  const fixture = {
    get_live_categories: {
      data: [
        {
          category_id: "2",
          category_name: "Direct",
          icon: "https://fixture.invalid/logo.png",
        },
      ],
    },
    get_live_streams: [{ stream_id: 12, name: "Chaîne", category_id: "2" }],
    get_vod_categories: [],
    get_vod_streams: [],
    get_series_categories: [],
    get_series: [{ series_id: 18, name: "Série" }],
    get_series_info: {
      episodes: {
        2: [
          {
            id: "9",
            season: 2,
            episode_num: 3,
            title: "Un épisode",
            container_extension: "mp4",
          },
        ],
      },
    },
  };
  t.mock.method(globalThis, "fetch", async (url, options) => {
    const u = new URL(url);
    assert.equal(u.pathname, "/abo/test/player_api.php");
    assert.equal(u.searchParams.get("username"), login.username);
    assert.equal(u.searchParams.get("password"), login.password);
    assert.equal(options.credentials, "omit");
    assert.equal(options.cache, "no-store");
    assert.equal(options.referrerPolicy, "no-referrer");
    const action = u.searchParams.get("action");
    seen.add(action);
    return Response.json(
      action ? fixture[action] : { user_info: { auth: 1, status: "Active" } },
    );
  });
  const catalog = await loadXtream(login, new AbortController().signal);
  const channel = catalog.items.find((r) => r.kind === "live"),
    series = catalog.items.find((r) => r.kind === "series");
  assert.equal(channel.group, "Direct");
  assert.equal(channel.art, "https://fixture.invalid/logo.png");
  assert.equal(channel.title, "Chaîne");
  assert(
    new URL(channel.url).pathname.startsWith(
      "/abo/test/live/nom%2Fa/exemple%20%3F%23/",
    ),
  );
  assert(!channel.id.includes("exemple"));
  assert(!series.id.includes("nom/a"));
  const episodes = await catalog.episodes(
    series.id,
    new AbortController().signal,
  );
  assert.equal(episodes.length, 1);
  assert.equal(episodes[0].season, 2);
  assert.equal(episodes[0].episode, 3);
  assert(new URL(episodes[0].url).pathname.endsWith("/9.mp4"));
  assert(seen.has("get_series_info"));
});

test("la sonde HTTPS accepte le défi Xtream 511 vide sans transmettre de données privées", async (t) => {
  const url = new URL(
    "http://fixture.invalid:8443/abo/get.php?private=fixture#fragment",
  );
  const request = t.mock.method(globalThis, "fetch", async (probe, options) => {
    assert.equal(probe.href, "https://fixture.invalid:8443/abo/player_api.php");
    assert.equal(options.credentials, "omit");
    assert.equal(options.referrerPolicy, "no-referrer");
    assert.equal(options.redirect, "error");
    return new Response(null, {
      status: 511,
      headers: { "Content-Type": "application/json" },
    });
  });
  const endpoint = await probeXtreamHTTPS(url, new AbortController().signal);
  assert.equal(endpoint.href, "https://fixture.invalid:8443/abo/get.php");
  assert.equal(request.mock.callCount(), 1);
});

test("une page HTML de refus ne valide pas une API Xtream", async (t) => {
  t.mock.method(
    globalThis,
    "fetch",
    async () =>
      new Response("Connexion", {
        status: 403,
        headers: { "Content-Type": "text/html" },
      }),
  );
  assert.equal(
    await probeXtreamHTTPS(
      new URL("http://fixture.invalid"),
      new AbortController().signal,
    ),
    null,
  );
});

test("un refus du fournisseur après identification conserve le statut sans réessai", async (t) => {
  const request = t.mock.method(
    globalThis,
    "fetch",
    async () => new Response(null, { status: 511 }),
  );
  await assert.rejects(
    loadXtream({
      server: "https://fixture.invalid",
      username: "fixture",
      password: "fixture",
    }),
    /refusé l’accès .*511/,
  );
  assert.equal(request.mock.callCount(), 1);
});

test("le direct Xtream suit les formats annoncés et les adresses de repli sécurisées", async (t) => {
  let formats = ["ts"];
  t.mock.method(globalThis, "fetch", async (url) => {
    const action = new URL(url).searchParams.get("action");
    if (!action)
      return Response.json({
        user_info: { auth: 1, allowed_output_formats: formats },
      });
    return Response.json(
      action === "get_live_streams"
        ? [
            {
              stream_id: 7,
              name: "Direct",
              direct_source: "http://fixture.invalid/live/simulcast.ts",
            },
            {
              stream_id: 8,
              name: "Autre",
              direct_source: "http://different.invalid/live.ts",
            },
          ]
        : [],
    );
  });
  const login = {
    server: "https://fixture.invalid",
    username: "fixture",
    password: "fixture",
  };
  let catalog = await loadXtream(login);
  assert(catalog.items[0].url.endsWith("/7.ts"));
  assert.deepEqual(catalog.items[0].alternatives, [
    "https://fixture.invalid/live/simulcast.ts",
  ]);
  assert.deepEqual(catalog.items[1].alternatives, []);
  const android = await loadXtream({ ...login, androidMedia: true });
  assert.deepEqual(android.items[1].alternatives, ["http://different.invalid/live.ts"]);
  formats = ["hls", "ts"];
  catalog = await loadXtream({ ...login, tvFormat: "ts" });
  assert(catalog.items[1].url.endsWith("/8.ts"));
  assert(catalog.items[1].alternatives[0].endsWith("/8.m3u8"));
  formats = ["hls"];
  catalog = await loadXtream({ ...login, tvFormat: "ts" });
  assert(catalog.items[1].url.endsWith("/8.m3u8"));
  assert.deepEqual(catalog.items[1].alternatives, []);
});

test("pays du direct et langue du titre suivent les libellés macOS", async () => {
  const {localeFor} = await import("../../web/media-locale.mjs");
  const cases = [
    ["live", "FR| PRIME", "BE - Titre", "FR"],
    ["live", "[BE] FRANCE HD", "", "BE"],
    ["live", "🇫🇷 TV", "", "FR"],
    ["live", "FRONTIÈRES", "", "unclassified"],
    ["live", "UK-News", "", "GB"],
    ["live", "La Réunion • Direct", "", "RE"],
    ["movie", "UK - Cinéma", "4K-VFQ - Titre", "fr"],
    ["movie", "FRANCE films", "ENG - Film", "en"],
    ["series", "ESPAGNE SÉRIES", "La série", "es"],
    ["movie", "Général", "VOSTFR - Film", "vo"],
    ["movie", "Multilingue", "MULTI - Film", "mul"],
    ["movie", "Aventure", "FRIENDS", "unclassified"],
  ];
  for (const [kind, group, title, code] of cases) assert.equal(localeFor({kind, group, title}), code, group + " " + title);
});

test("les sources vidéo de la fiche complètent celles du catalogue", async t => {
  const {trailerRoute, preferredTrailer} = await import("../../web/metadata.mjs");
  const id = "AbCdefg_123";
  assert.deepEqual(trailerRoute(id), {youtube:id});
  assert.deepEqual(trailerRoute("https://youtu.be/"+id), {youtube:id});
  assert.deepEqual(trailerRoute("https://www.youtube.com/watch?v="+id), {youtube:id});
  assert.equal(trailerRoute("https://www.youtube.com:8080/watch?v="+id), null);
  assert.equal(trailerRoute("https://www.youtube.com/watch?v="+id+"&v="+id), null);
  assert.equal(trailerRoute("https://youtube.com.invalid/embed/"+id), null);
  assert.equal(preferredTrailer({trailer:id, preview_url:"https://fixture.invalid/clip.mp4"}), "https://fixture.invalid/clip.mp4");
  t.mock.method(globalThis, "fetch", async address => {
    const action = new URL(address).searchParams.get("action");
    return Response.json(!action ? {user_info:{auth:1},server_info:{url:"fixture.invalid",https_port:8443}} :
      action === "get_vod_streams" ? [{stream_id:12, name:"Film", container_extension:"mkv", direct_source:"/movie/alternate.mp4"}] :
      action === "get_vod_info" ? {info:{youtube_trailer:id}, movie_data:{container_extension:"m3u8",direct_source:"/movie/direct.mp4"}} :
      action === "get_live_streams" ? [{stream_id:1,name:"Chaîne"}] : []);
  });
  const catalog = await loadXtream({server:"https://fixture.invalid",username:"fixture",password:"fixture"});
  const item = catalog.items.find(x=>x.kind === "movie");
  const channel = catalog.items.find(x=>x.kind === "live");
  assert(channel.alternatives.some(url=>new URL(url).port === "8443"));
  assert(item.alternatives.includes("https://fixture.invalid/movie/alternate.mp4"));
  const details = await catalog.details(item.id);
  assert.equal(details.trailer, id);
  assert(details.url.endsWith("12.m3u8"));
  assert(details.alternatives.includes(item.url));
  assert(details.alternatives.includes("https://fixture.invalid/movie/direct.mp4"));
});

test("routes the authorized HTTP provider's catalog, artwork and playback through the Android transport", async (t) => {
  const provider = "http://iptv.example:8080";
  const proxy = "https://local-test.flux-source.invalid";
  const poster = provider + "/covers/2.jpg";
  const stream = { stream_id: 2, name: "Film", stream_icon: poster, direct_source: provider + "/direct.mp4", container_extension: "mp4" };
  t.mock.method(globalThis, "fetch", async (url) => {
    assert.equal(url.origin, proxy);
    assert.equal(url.pathname, "/catalog/player_api.php");
    assert.equal(url.searchParams.get("password"), "a+b");
    switch (url.searchParams.get("action")) {
      case null: return Response.json({ user_info: { auth: 1 } });
      case "get_vod_streams": return Response.json([stream]);
      case "get_vod_info": return Response.json({ info: { backdrop_path: [poster], trailer_url: "https://media.example/trailer.mp4" } });
      default: return Response.json([]);
    }
  });
  const result = await loadXtream({ server: provider + "/catalog", username: "A/B", password: "a+b", transportOrigin: proxy });
  const [film] = result.items;
  assert.equal(film.art, proxy + "/covers/2.jpg");
  assert.equal(film.url, proxy + "/catalog/movie/A%2FB/a%2Bb/2.mp4");
  assert.ok(film.alternatives.includes(proxy + "/direct.mp4"));
  const details = await result.details(film.id);
  assert.equal(details.backdrop, proxy + "/covers/2.jpg");
  assert.equal(details.trailer, "https://media.example/trailer.mp4");
});

test("artworkURL sends only an image of another http origin to the image relay of the application", () => {
  const base = "http://provider.invalid:8080/";
  const proxy = "https://token.flux-source.invalid";
  assert.equal(artworkURL("http://provider.invalid:8080/covers/2.jpg", base, proxy), proxy + "/covers/2.jpg");
  assert.equal(artworkURL("/covers/3.jpg", base, proxy), proxy + "/covers/3.jpg");
  assert.equal(artworkURL("http://images.example.org/other.jpg", base, proxy),
    proxy + "/__flux-image/" + encodeURIComponent("http://images.example.org/other.jpg"));
  assert.equal(artworkURL("https://media.example.org/x.jpg", base, proxy), "https://media.example.org/x.jpg");
  assert.equal(artworkURL("http://images.example.org/other.jpg", base, ""), "http://images.example.org/other.jpg");
  assert.equal(artworkURL("", base, proxy), "");
  assert.equal(artworkURL("ftp://example.org/x", base, proxy), "");
});

test("an image of another http origin goes through the relay, a trailer never through it", async (t) => {
  const provider = "http://iptv.example:8080";
  const proxy = "https://local-test.flux-source.invalid";
  t.mock.method(globalThis, "fetch", async (url) => {
    switch (new URL(url).searchParams.get("action")) {
      case null: return Response.json({ user_info: { auth: 1 } });
      case "get_vod_streams": return Response.json([
        { stream_id: 2, name: "Film", stream_icon: "https://media.example.org/poster.jpg",
          direct_source: provider + "/direct.mp4", container_extension: "mp4" }]);
      case "get_vod_info": return Response.json({ info: {
          backdrop_path: ["http://images.example.org/backdrop.jpg"],
          trailer_url: "http://media.example.org/trailer.mp4" },
        movie_data: { container_extension: "mp4", direct_source: provider + "/direct.mp4" } });
      default: return Response.json([]);
    }
  });
  const result = await loadXtream({ server: provider + "/catalog", username: "u", password: "p", transportOrigin: proxy });
  const [film] = result.items;
  // An https image needs no relay and stays as it is.
  assert.equal(film.art, "https://media.example.org/poster.jpg");
  const details = await result.details(film.id);
  assert.equal(details.backdrop, proxy + "/__flux-image/" + encodeURIComponent("http://images.example.org/backdrop.jpg"));
  // A trailer is a video: it keeps its own rule, and never goes through the image relay.
  assert.equal(details.trailer, "http://media.example.org/trailer.mp4");
});

test("des catégories refusées laissent la liste visible, partielle, et redemandée", async (t) => {
  // « ils sont ou les pays ? » (5/12) : les catégories que le fournisseur refuse sont redemandées,
  // la partie en est avisée, et le catalogue partiel ne sera jamais gardé sur l'appareil.
  const login = { server: "http://fixture.invalid:8080/", username: "essai", password: "essai" };
  let categories = 0;
  t.mock.method(globalThis, "fetch", async (url) => {
    const action = new URL(url).searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1, status: "Active" } });
    if (action === "get_live_categories") { categories++; return new Response(null, { status: 500 }); }
    if (action.endsWith("_categories")) return Response.json({ data: [] });
    return Response.json({ data: action === "get_live_streams"
      ? [{ stream_id: 12, name: "Chaîne", category_id: "2" }] : [] });
  });
  const told = [];
  const catalog = await loadXtream(login, new AbortController().signal, event => told.push(event));
  assert.ok(catalog.partial, "un catalogue dont les catégories manquent est partielle");
  assert.equal(catalog.items.length, 1);
  assert.equal(catalog.items[0].kind, "live");
  assert.equal(catalog.items[0].group, "", "sans catégories, aucun groupe");
  assert.equal(categories, 2, "la liste de catégories refusée a été redemandée une fois");
  assert.ok(told.some(event => event.type === "part" && event.kind === "live" && event.state === "failed"),
    "la partie dont les catégories manquent est avisée");
  assert.ok(!told.some(event => event.type === "part" && event.kind === "movie" && event.state === "failed"),
    "les parties qui répondent ne le sont pas");
});

const account = { server: "https://fixture.invalid/", username: "essai", password: "essai" };
test("les épisodes gardent leur saison, quelle que soit la forme de la réponse", async (t) => {
  let episodes;
  t.mock.method(globalThis, "fetch", async url => {
    const action = new URL(url).searchParams.get("action");
    if (!action) return Response.json({ user_info: { auth: 1, status: "Active" } });
    if (action === "get_series_info") return Response.json({ episodes });
    return Response.json(action === "get_series" ? [{ name: "Série", series_id: 5 }] : []);
  });
  const told = async value => {
    episodes = value;
    const catalog = await loadXtream(account, new AbortController().signal);
    return (await catalog.episodes("series-5", new AbortController().signal)).map(ep => [ep.season, ep.episode]);
  };
  assert.deepEqual(await told({ 2: [{ id: 1, episode_num: 1 }], 3: { id: 2, episode_num: 4 } }), [[2, 1], [3, 4]]);
  assert.deepEqual(await told([[{ id: 1, episode_num: 1 }], [{ id: 2, episode_num: 1 }]]), [[1, 1], [2, 1]]);
});

test("une réponse partagée survit au départ de son premier demandeur, pas à celui du dernier", async (t) => {
  let answer, asked = [];
  t.mock.method(globalThis, "fetch", (url, options) => {
    const action = new URL(url).searchParams.get("action");
    if (!action) return Promise.resolve(Response.json({ user_info: { auth: 1, status: "Active" } }));
    if (action !== "get_series_info") return Promise.resolve(Response.json(action === "get_series" ? [{ name: "Série", series_id: 5 }] : []));
    asked.push(options.signal);
    return new Promise((resolve, reject) => {
      answer = () => resolve(Response.json({ info: {}, episodes: { 1: [{ id: 1, episode_num: 1 }] } }));
      options.signal.addEventListener("abort", () => reject(options.signal.reason));
    });
  });
  const catalog = await loadXtream(account, new AbortController().signal);
  const background = new AbortController(), sheet = new AbortController();
  const first = catalog.episodes("series-5", background.signal), second = catalog.episodes("series-5", sheet.signal);
  background.abort();
  await assert.rejects(first, { name: "AbortError" });
  answer();
  assert.equal((await second).length, 1);
  assert.equal(asked.length, 1);
  // Nobody waits for it any more: it is cancelled, and the next opening asks again.
  const other = await loadXtream(account, new AbortController().signal), alone = new AbortController();
  const left = other.episodes("series-5", alone.signal);
  alone.abort();
  await assert.rejects(left, { name: "AbortError" });
  assert.equal(asked.at(-1).aborted, true);
  const back = other.episodes("series-5", new AbortController().signal);
  answer();
  assert.equal((await back).length, 1);
  assert.equal(asked.length, 3);
});
