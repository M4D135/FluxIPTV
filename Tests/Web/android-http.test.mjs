import assert from "node:assert/strict";
import test from "node:test";
import { openPlaylist, reachesHTTPS, titleList, usableURL } from "../../web/sources.mjs";

// "cette erreur avec les adresses http fait chier, ça marche les autres app" (David, 2/12):
// the application of Android reaches an HTTP provider itself, with no detour and no question.
const proxy = "https://0123456789abcdef0123456789abcdef.flux-source.invalid";
const provider = "http://provider.invalid:8123";

function android(t, answer = command => command.action === "restore" ? { ok: false } : { ok: true, proxyOrigin: proxy }) {
  const commands = [];
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  globalThis.window = { prompt(name, payload) {
    assert.equal(name, "flux-android-http-v1");
    const command = JSON.parse(payload);
    commands.push(command);
    return JSON.stringify(answer(command));
  } };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  return commands;
}

const list = '#EXTM3U\n#EXTINF:-1 group-title="TV",Une chaîne\nhttp://streams.invalid:8080/live/u/p/1.ts\n' +
  '#EXTINF:-1 group-title="TV",Une autre\n/live/u/p/2.ts\n';

test("the application of Android reads an HTTP list itself, as its provider sent it", async t => {
  const commands = android(t);
  const request = t.mock.method(globalThis, "fetch", async (url, options) => {
    assert.equal(String(url), proxy + "/lists/tv.m3u?token=a%2Fb");
    assert.equal(options.headers.Accept, titleList);
    assert.equal(options.credentials, "omit");
    assert.equal(options.referrerPolicy, "no-referrer");
    return new Response(list, { status: 200 });
  });
  const { source } = await openPlaylist({ format: "url", name: "", address: provider + "/lists/tv.m3u?token=a%2Fb" },
    new AbortController().signal);
  // Its titles keep the addresses of their provider, the relative ones too.
  assert.deepEqual(source.items.map(item => item.url),
    ["http://streams.invalid:8080/live/u/p/1.ts", provider + "/live/u/p/2.ts"]);
  assert.equal(source.type, "URL M3U");
  assert.equal(source.label, "provider.invalid");
  assert.deepEqual(commands.map(command => [command.action, command.origin]),
    [["restore", provider], ["authorize", provider], ["commit", provider]]);
  assert.equal(request.mock.callCount(), 1);
  // Reading it again goes the same way.
  assert.equal((await source.refresh(new AbortController().signal)).items.length, 2);
  assert.equal(request.mock.callCount(), 2);
});

const logos = '#EXTM3U\n#EXTINF:-1 tvg-logo="http://images.example.org/logo.png",Une chaîne\nhttp://streams.invalid:8080/live/u/p/1.ts\n' +
  '#EXTINF:-1 tvg-logo="/covers/local.png",Une autre\nhttp://streams.invalid:8080/live/u/p/2.ts\n';

test("the images of an HTTP list follow the way its provider was granted", async t => {
  android(t);
  t.mock.method(globalThis, "fetch", async () => new Response(logos, { status: 200 }));
  const { source } = await openPlaylist({ format: "url", name: "", address: provider + "/list.m3u" },
    new AbortController().signal);
  // A logo on another http origin goes through the image relay of the application; the
  // provider's own, and the relative ones, keep the way of the list.
  assert.equal(source.items[0].art, proxy + "/__flux-image/" + encodeURIComponent("http://images.example.org/logo.png"));
  assert.equal(source.items[1].art, proxy + "/covers/local.png");
});

test("a provider already reached lends its way, and a refusal says its number", async t => {
  const commands = android(t);
  t.mock.method(globalThis, "fetch", async url => {
    assert.equal(String(url), proxy + "/get.php?username=abc&password=def&type=m3u_plus&output=ts");
    return new Response(null, { status: 513 });
  });
  await assert.rejects(openPlaylist({ format: "url", name: "",
    address: provider + "/get.php?username=abc&password=def&type=m3u_plus&output=ts" }, new AbortController().signal, proxy),
    /\(HTTP 513\)$/);
  // The form holds the way it was lent: nothing is asked again, nothing is kept or dropped here.
  assert.deepEqual(commands, []);
});

test("a list a provider refuses leaves no way open behind it", async t => {
  const commands = android(t);
  t.mock.method(globalThis, "fetch", async () => new Response("<html>", { status: 200 }));
  await assert.rejects(openPlaylist({ format: "url", name: "", address: provider + "/list.m3u" }, new AbortController().signal));
  assert.deepEqual(commands.map(command => command.action), ["restore", "authorize", "discard"]);
});

test("an HTTPS list is read by the page, on Android as elsewhere", async t => {
  const commands = android(t);
  t.mock.method(globalThis, "fetch", async (url, options) => {
    assert.equal(String(url), "https://provider.invalid/list.m3u");
    assert.equal(options.headers, undefined);
    return Object.defineProperty(new Response(list, { status: 200 }), "url", { value: "https://provider.invalid/list.m3u" });
  });
  const { source } = await openPlaylist({ format: "url", name: "", address: "https://provider.invalid/list.m3u" },
    new AbortController().signal);
  assert.equal(source.items[1].url, "https://provider.invalid/live/u/p/2.ts");
  assert.deepEqual(commands, []);
});

test("an address typed without its protocol is HTTPS where something answers over TLS", async t => {
  const asked = [];
  let answers = true;
  t.mock.method(globalThis, "fetch", async (url, options) => {
    asked.push([String(url), options.mode, options.credentials]);
    if (!answers) throw new TypeError("net::ERR_SSL_PROTOCOL_ERROR");
    // An answer the page may not read is still an answer.
    return Response.error();
  });
  assert.equal(await reachesHTTPS(new URL("https://provider.invalid:8123/player_api.php"), new AbortController().signal), true);
  answers = false;
  assert.equal(await reachesHTTPS(new URL("https://provider.invalid:8123/player_api.php"), new AbortController().signal), false);
  assert.deepEqual(asked, Array(2).fill(["https://provider.invalid:8123/player_api.php", "no-cors", "omit"]));
  // Giving up is not an answer either way.
  const gone = new AbortController();
  gone.abort();
  await assert.rejects(reachesHTTPS(new URL("https://provider.invalid/player_api.php"), gone.signal));
});

test("the slips of the protocol are read as the address they mean", () => {
  // « http//hôte » and its friends name the http address they mean (David, 5/12).
  assert.equal(usableURL("http//example.org:8000").href, "http://example.org:8000/");
  assert.equal(usableURL("http:/example.org:8000").href, "http://example.org:8000/");
  assert.equal(usableURL("http;//example.org:8000").href, "http://example.org:8000/");
  assert.equal(usableURL("http ://example.org:8000").href, "http://example.org:8000/");
  assert.equal(usableURL("HTTP://example.org:8000").href, "http://example.org:8000/");
  assert.equal(usableURL("https//example.org").href, "https://example.org/");
  assert.equal(usableURL("  example.org:8080  ").href, "https://example.org:8080/");
  // A host named http or https is a slip that went nowhere: an error, never an address.
  assert.throws(() => usableURL("http"));
  assert.throws(() => usableURL("http://http"));
  assert.throws(() => usableURL("https://https"));
  assert.throws(() => usableURL("http/http"));
  assert.throws(() => usableURL("ftp://example.org"));
});

test("une playlist tronquée après une chaîne complète ne remplace pas la liste", async t => {
  android(t);
  const fragment = new Response(list.slice(0, list.lastIndexOf("#EXTINF")), { status: 206 });
  t.mock.method(globalThis, "fetch", async () => fragment);
  await assert.rejects(openPlaylist({ format: "url", name: "", address: provider + "/tv.m3u" },
    new AbortController().signal), /HTTP 206/);
  assert.equal(fragment.bodyUsed, true);
});
