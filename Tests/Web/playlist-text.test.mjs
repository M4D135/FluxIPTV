import test from "node:test";
import assert from "node:assert/strict";
import { openPlaylist } from "../../web/sources.mjs";

const config = { format: "url", address: "https://fixture.invalid/lists/one.m3u" };

test("les titres M3U gardent accents et caractères non latins malgré un encodage ancien", async t => {
  let response;
  t.mock.method(globalThis, "fetch", async () => response);
  const title = async (bytes, charset = "") => {
    response = Object.defineProperty(new Response(bytes, { headers: { "Content-Type": "audio/mpegurl" + charset } }),
      "url", { value: config.address });
    return (await openPlaylist(config)).source.items[0].title;
  };
  const entry = name => "#EXTM3U\r\n#EXTINF:-1," + name + "\r\n/one.ts";
  assert.equal(await title(Buffer.from(entry("Été"), "latin1")), "Été");
  assert.equal(await title(Buffer.from(entry("\xcf\xf0\xe8\xe2\xe5\xf2"), "latin1"), "; charset=windows-1251"), "Привет");
  assert.equal(await title(Buffer.from("\uFEFF" + entry("Cinéma"), "utf16le")), "Cinéma");
  assert.equal(await title(Buffer.from(entry("Cinéma 🎬")), "; charset=latin1"), "Cinéma 🎬");
});

test("une réponse sans URL finale utilise celle de la liste pour ses liens relatifs", async t => {
  t.mock.method(globalThis, "fetch", async () => new Response("#EXTM3U\n#EXTINF:-1,Film\nfilm.mp4"));
  const { source } = await openPlaylist(config);
  assert.equal(source.items[0].url, "https://fixture.invalid/lists/film.mp4");
});

test("une apostrophe dans un attribut nu ne masque pas le vrai titre", async () => {
  const { parseM3U } = await import("../../web/catalogue.mjs");
  const input = [
    "#EXTM3U",
    "#EXTINF:-1 tvg-name=L'Équipe group-title=\"FR Sport\",L'Équipe 21",
    "https://fixture.invalid/1.ts",
    String.raw`#EXTINF:-1 group-title="La \"Une\", HD" tvg-id="fr.une",Une`,
    "https://fixture.invalid/2.ts",
  ].join("\n");
  assert.deepEqual(parseM3U(input).map(i => [i.title, i.group]), [["L'Équipe 21", "FR Sport"], ["Une", 'La "Une", HD']]);
});

test("une réponse HTTP 200 coupée après EXTINF ne remplace pas la playlist affichée", async t => {
  const fragment = "#EXTM3U\n#EXTINF:-1,Un\nhttps://fixture.invalid/1.ts\n#EXTINF:-1,Deux\n#EXTGRP:Sport\n";
  let text = fragment + "2.ts\n";
  t.mock.method(globalThis, "fetch", async () => new Response(text));
  const { source } = await openPlaylist(config);
  assert.equal(source.items.length, 2);
  text = fragment;
  await assert.rejects(source.refresh(undefined, undefined, source.items));
  const first = (await openPlaylist(config)).source;
  assert.equal(first.items.length, 1);
  assert.equal(first.partial, true);
  text += "2.ts\n#commentaire";
  const complete = await source.refresh(undefined, undefined, source.items);
  assert.equal(complete.items.length, 2);
  assert.ok(!complete.partial);
  assert.ok(!(await openPlaylist({ format: "file", text: fragment })).source.partial);
});
