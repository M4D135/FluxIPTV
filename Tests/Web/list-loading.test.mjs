import assert from "node:assert/strict";
import test from "node:test";
import { advanceList, beginList, listFraction, listStatus, listSteps } from "../../web/list-loading.mjs";
import { loadXtream } from "../../web/catalogue.mjs";
import { openPlaylist } from "../../web/sources.mjs";

// « je veux voir les etapes, logo tv film serie guide et status de chacun en live pendant loading
// liste » (David, 4/12).
const say = (list, step) => { const { text, count } = listStatus(list, step); return count ?? text; };
const told = list => listSteps.map(step => say(list, step));
const run = (events, list = beginList()) => events.reduce(advanceList, list);

test("the steps of an account are told one by one", () => {
  let list = run([{ type: "account" }]);
  assert.deepEqual(listSteps, ["live", "movie", "series", "guide"]);
  assert.deepEqual(told(list), ["Chargement…", "Chargement…", "Chargement…", "En attente"], "something moves at once");
  assert.equal(listFraction(list), null, "nothing can be told before the provider answers");
  list = run([{ type: "signed" }, ...["live", "movie", "series"].map(kind => ({ type: "part", kind, state: "loading" }))], list);
  assert.deepEqual(told(list), ["Chargement…", "Chargement…", "Chargement…", "En attente"]);
  assert.equal(listFraction(list), 1 / 4);
  list = run([{ type: "part", kind: "live", state: "done", count: 24665 }, { type: "part", kind: "series", state: "failed" }], list);
  assert.deepEqual(told(list), [24665, "Chargement…", "Indisponible", "En attente"]);
  assert.equal(listFraction(list), 3 / 4);
  list = run([{ type: "part", kind: "movie", state: "done", count: 0 }], list);
  assert.deepEqual(told(list), [24665, 0, "Indisponible", "En attente"]);
  assert.equal(listFraction(list), 1);
  assert.deepEqual(told(run([{ type: "installed" }], list)), [24665, 0, "Indisponible", "À la demande"]);
});

test("the guide follows its setting at any moment, and nothing received is lost with it", () => {
  let list = run([{ type: "account" }, { type: "signed" }, { type: "part", kind: "live", state: "done", count: 12 }], beginList({ guide: false }));
  assert.equal(say(list, "guide"), "Sans guide");
  list = advanceList(list, { type: "guide", on: true });
  assert.equal(say(list, "guide"), "En attente");
  assert.equal(say(list, "live"), 12);
  list = run([{ type: "guide", on: false }, { type: "installed" }], list);
  assert.equal(say(list, "guide"), "Sans guide");
  assert.equal(say(advanceList(list, { type: "guide", on: true }), "guide"), "À la demande");
});

test("a playlist comes in one piece, its kinds are known once it is read and it has no guide", () => {
  let list = run([{ type: "list" }]);
  assert.deepEqual(told(list), ["Chargement…", "Chargement…", "Chargement…", "Indisponible"]);
  assert.equal(listFraction(list), null);
  list = run(["live", "movie", "series"].map((kind, n) => ({ type: "part", kind, state: "done", count: n })), list);
  assert.deepEqual(told(list), [0, 1, 2, "Indisponible"]);
  assert.equal(listFraction(list), 1);
  // The box answers here too: without the guide, the step says so whatever the source.
  list = advanceList(list, { type: "guide", on: false });
  assert.equal(say(list, "guide"), "Sans guide");
  assert.equal(say(advanceList(list, { type: "installed" }), "guide"), "Sans guide");
  list = advanceList(list, { type: "guide", on: true });
  assert.equal(say(list, "guide"), "Indisponible");
  assert.equal(say(advanceList(list, { type: "installed" }), "guide"), "Indisponible");
});

test("an account that cannot be read gives its place to the playlist of its link", () => {
  const list = run([{ type: "account" }, { type: "signed" }, { type: "part", kind: "live", state: "failed" }, { type: "list" }]);
  assert.deepEqual(told(list), ["Chargement…", "Chargement…", "Chargement…", "Indisponible"]);
  assert.equal(listFraction(list), null);
  assert.deepEqual(run([{ type: "part", kind: "guide", state: "done" }, { type: "unknown" }], list), list);
});

const provider = (answers, held = {}) => async (url, options) => {
  const action = new URL(url).searchParams.get("action");
  if (held[action]) await new Promise((resolve, reject) => {
    held[action].then(resolve);
    options?.signal?.addEventListener("abort", () => reject(options.signal.reason));
  });
  if (!action) return Response.json({ user_info: { auth: 1, status: "Active" } });
  return answers[action] === null ? new Response(null, { status: 500 }) : Response.json(answers[action] || []);
};
const login = { server: "https://provider.invalid", username: "user", password: "secret" };

test("a provider is read with its steps told as they come", async t => {
  let release;
  const films = new Promise(resolve => { release = resolve; });
  t.mock.method(globalThis, "fetch", provider({ get_live_streams: [{ name: "Une", stream_id: 1 }, { name: "Deux", stream_id: 2 }, { name: "" }],
    get_vod_streams: [{ name: "Film", stream_id: 3 }], get_series: null }, { get_vod_streams: films }));
  const events = [];
  let list = beginList();
  const reading = loadXtream(login, new AbortController().signal, event => { events.push(event); list = advanceList(list, event); });
  while (!events.some(event => event.state === "failed") || !events.some(event => event.state === "done")) await new Promise(resolve => setTimeout(resolve, 1));
  assert.deepEqual(told(list), [2, "Chargement…", "Indisponible", "En attente"], "what is received is told, the film part still comes");
  release();
  const read = await reading;
  assert.deepEqual(told(list), [2, 1, "Indisponible", "En attente"]);
  assert.equal(read.partial, true);
  assert.deepEqual(events.slice(0, 4), [{ type: "signed" }, { type: "part", kind: "live", state: "loading" },
    { type: "part", kind: "movie", state: "loading" }, { type: "part", kind: "series", state: "loading" }]);
  // A list kept on the device has no step to tell.
  events.length = 0;
  await loadXtream(login, new AbortController().signal, event => events.push(event), { items: read.items, account: read.account });
  assert.deepEqual(events, []);
});

test("a loading that is stopped says nothing more", async t => {
  t.mock.method(globalThis, "fetch", provider({}, { get_vod_streams: new Promise(() => {}) }));
  const job = new AbortController(), events = [];
  const reading = loadXtream(login, job.signal, event => events.push(event));
  while (events.length < 6) await new Promise(resolve => setTimeout(resolve, 1));
  job.abort();
  await assert.rejects(reading, { name: "AbortError" });
  assert.equal(events.length, 6);
  assert.equal(events.some(event => event.kind === "movie" && event.state !== "loading"), false);
});

test("a source tells its steps when it is opened and each time it is read again", async t => {
  globalThis.location = new URL("https://flux.example/");
  t.after(() => { delete globalThis.location; });
  const text = "#EXTM3U\n#EXTINF:-1,Une\nhttps://provider.invalid/live/1.ts\n#EXTINF:-1,Film\nhttps://provider.invalid/movie/2.mp4\n" +
    "#EXTINF:-1,Autre\nhttps://provider.invalid/movie/3.mp4\n";
  const events = [];
  const opened = await openPlaylist({ format: "file", name: "Essai", text }, new AbortController().signal, undefined, event => events.push(event));
  const whole = [{ type: "list" }, { type: "part", kind: "live", state: "done", count: 1 },
    { type: "part", kind: "movie", state: "done", count: 2 }, { type: "part", kind: "series", state: "done", count: 0 }];
  assert.deepEqual(events, whole);
  events.length = 0;
  await opened.source.refresh(new AbortController().signal, event => events.push(event));
  assert.deepEqual(events, whole);
  events.length = 0;
  t.mock.method(globalThis, "fetch", provider({ get_live_streams: [{ name: "Une", stream_id: 1 }] }));
  const account = await openPlaylist({ format: "xtream", name: "", ...login }, new AbortController().signal, undefined, event => events.push(event));
  assert.equal(events[0].type, "account");
  assert.equal(events.filter(event => event.state === "done").length, 3);
  events.length = 0;
  await openPlaylist({ format: "xtream", name: "", ...login }, new AbortController().signal, undefined, event => events.push(event),
    { items: account.source.items, account: account.source.account, transportOrigin: "" });
  assert.deepEqual(events, [], "the kept list opens without a step");
});
