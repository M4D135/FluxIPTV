import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { keepsOwn, moved, ownPictures, planChanges, planOf, screens, shuffled, slotAt, themeFamilies, themeWords, toggled } from "../../web/windows-backdrops.mjs";
import { findings, journalWith, tells } from "../../web/windows-report.mjs";
import { newestKept, reservePlan } from "../../web/windows-reserve.mjs";
import { surfaceAction } from "../../web/windows-remote.mjs";
import { zoneFrom } from "../../web/windows-zones.mjs";
import { themes } from "../../web/appearance.mjs";
import { followsPreset, presetSettings } from "../../web/device-quality.mjs";

test("une installation neuve donne son image à chaque écran", () => {
  for (const room of screens) {
    assert.ok(keepsOwn({}, "art", room));
    assert.deepEqual(planOf({}, room).shown, [ownPictures[room]]);
  }
  assert.equal(planOf({}, "all").mode, "automatic");
  assert.ok(!keepsOwn({}, "theme", "films"));
});

test("un premier choix pour tous les écrans laisse à chacun l'image qu'il montrait", () => {
  const prefs = { art_films: "follow", art_series: "none" };
  const changes = planChanges(prefs, "all", { ...planOf(prefs, "all"), mode: "plain" });
  assert.equal(changes.art_all, "none");
  assert.equal(changes.art_direct, ownPictures.direct);
  assert.ok(!("art_films" in changes) && !("art_series" in changes));
  const next = { ...prefs, ...changes };
  assert.equal(planOf(next, "films").mode, "plain", "celui qui suivait suit");
  assert.deepEqual(planOf(next, "direct").shown, [ownPictures.direct]);
  assert.deepEqual(planChanges(next, "all", planOf(next, "all")), {}, "rien à récrire");
});

test("les images d'un diaporama se choisissent, se déplacent et se retirent", () => {
  let plan = planOf({ art_films: "default" }, "films");
  assert.deepEqual(plan.shown, []);
  for (const id of ["cinema", "films-2", "series"]) plan = toggled(plan, id);
  assert.deepEqual(plan.kept, ["cinema", "films-2", "series"]);
  assert.deepEqual(moved(plan, 2, -2).kept, ["series", "cinema", "films-2"]);
  assert.deepEqual(moved(plan, 0, -1).kept, plan.kept);
  const prefs = planChanges({}, "films", { ...plan, seconds: 15, order: "shuffle", transition: "cut" });
  assert.deepEqual(planOf(prefs, "films"), { mode: "pictures", kept: plan.kept, shown: plan.kept, seconds: 15, order: "shuffle", transition: "cut" });
  for (const id of plan.kept) plan = toggled(plan, id);
  assert.equal(plan.mode, "automatic");
  assert.deepEqual(planOf({ art_films: "slides", slides_films: ["cinema", "inconnue"], seconds_films: 7 }, "films").shown, ["cinema"]);
});

test("le diaporama suit l'horloge, dans le même ordre que sur le Mac", () => {
  const start = Date.UTC(2001, 0, 1), listed = { seconds: 60, order: "listed" }, mixed = { seconds: 60, order: "shuffle" };
  assert.deepEqual(slotAt(start + 61000, 3, listed), { current: 1, next: 2, change: start + 120000 });
  assert.equal(slotAt(start, 1, listed).change, Infinity);
  for (let round = 1; round < 40; round++) {
    const order = shuffled(round, 5);
    assert.deepEqual([...order].sort(), [0, 1, 2, 3, 4]);
    assert.deepEqual(order.map((_, at) => slotAt(start + (round * 5 + at) * 60000, 5, mixed).current), order);
  }
});

test("chaque thème du dock a sa famille et sa phrase", () => {
  const named = themeFamilies.flatMap(([, names]) => names);
  assert.equal(new Set(named).size, named.length);
  assert.deepEqual([...named].sort(), Object.keys(themeWords).sort());
  for (const name of named) assert.ok(themes[name], name);
});

test("le diagnostic ne retient que ce qui a été vu assez longtemps", () => {
  const one = { openedAt: 1, firstFrameMs: 400, openSeconds: 600, freezes: 0, reconnections: 0, droppedFrames: 0, displayedFrames: 15000 };
  assert.ok(tells(one) && !tells({ ...one, openSeconds: 12 }) && !tells({ ...one, firstFrameMs: null }) && !tells(undefined));
  assert.deepEqual(findings(one), []);
  assert.deepEqual(findings({ ...one, freezes: 2, droppedFrames: 400 }), ["waited", "behind"]);
  let journal = [];
  for (let n = 0; n < 12; n++) journal = journalWith(journal, { ...one, openedAt: n });
  assert.deepEqual(journal.map(report => report.openedAt), [11, 10, 9, 8, 7, 6, 5, 4]);
  assert.equal(journalWith(journal, { ...one, openedAt: 11, openSeconds: 700 })[0].openSeconds, 700);
  assert.equal(journalWith(journal, { ...one, openedAt: 11 }).length, 8);
});

test("la réserve prépare d'abord les titres de la personne, jamais une catégorie pour adultes", () => {
  const film = (n, group = "Cinéma") => ({ id: "f" + n, kind: "movie", group, added: n });
  const movie = Array.from({ length: newestKept + 10 }, (_, n) => film(n + 1)).concat(film(9999, "XXX"));
  const series = [{ id: "s1", kind: "series", group: "Séries", added: 5 }], live = [{ id: "c1", kind: "live", group: "TV" }];
  const ask = everything => reservePlan({ own: [movie[0], undefined, movie[0]], byKind: { live, movie, series }, accepts: () => true, adult: group => group === "XXX", everything }).map(item => item.id);
  const mine = ask(false), all = ask(true);
  assert.deepEqual(mine.slice(0, 2), ["f1", "f" + (newestKept + 10)]);
  assert.equal(mine.length, newestKept + 2);
  assert.equal(all.length, newestKept + 12);
  assert.ok(all.includes("c1") && !all.includes("f9999") && new Set(all).size === all.length);
});

test("la surface de la télécommande distingue un glissé, le centre et les bords", () => {
  const press = { dx: 0, dy: 0, rx: 0, ry: 0, seconds: .1, silver: false };
  assert.equal(surfaceAction(press), "select");
  assert.equal(surfaceAction({ ...press, seconds: .7 }), "options");
  assert.equal(surfaceAction({ ...press, rx: .9 }), "right");
  assert.equal(surfaceAction({ ...press, ry: -.9, rx: .2 }), "up");
  assert.equal(surfaceAction({ ...press, dx: -40, dy: 12 }), "left");
  assert.equal(surfaceAction({ ...press, silver: true, rx: .6, ry: .1 }), "right");
});

test("les flèches vont d'une partie de l'écran à l'autre", () => {
  const all = ["top", "column", "content", "dock"];
  assert.equal(zoneFrom("content", "ArrowLeft", all), "column");
  assert.equal(zoneFrom("content", "ArrowDown", all), "dock");
  assert.equal(zoneFrom("dock", "ArrowUp", all), "content");
  assert.equal(zoneFrom("dock", "ArrowRight", all, "left"), "column");
  assert.equal(zoneFrom("top", "ArrowDown", ["top", "column", "dock"]), "column");
  assert.equal(zoneFrom("column", "ArrowLeft", all), "column", "rien de ce côté");
});

test("la qualité graphique de Windows suit aussi l'éclat des panneaux et les fonds", () => {
  const quality = presetSettings("quality", false, true);
  assert.equal(quality.panelGlint, "glint");
  assert.ok(followsPreset(quality, "quality", true));
  assert.ok(!followsPreset({ ...quality, panelGlint: "edge" }, "quality", true));
  assert.ok(!("panelGlint" in presetSettings("quality")), "Linux et Android TV gardent les leurs");
});

const require = createRequire(import.meta.url);
const { pictureStore } = require("../../ports/desktop/pictures.cjs");
const png = size => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), Buffer.alloc(size)]);

test("la réserve d'images garde, sert hors ligne et fait de la place", async t => {
  const dir = path.join(await mkdtemp(path.join(tmpdir(), "flux-images-")), "images");
  t.after(() => rm(path.dirname(dir), { recursive: true, force: true }));
  let asked = 0, offline = false;
  const fetch = async address => {
    asked++;
    if (offline) throw new TypeError("hors ligne");
    if (address.endsWith("page")) return new Response("<html>erreur</html>");
    if (address.endsWith("404")) return new Response(null, { status: 404 });
    if (address.endsWith("429")) return new Response(null, { status: 429 });
    return new Response(png(address.includes("grosse") ? 15e6 : 1000));
  };
  const store = pictureStore(dir, fetch), one = "https://images.test/un.png";
  assert.deepEqual(await store.missing([one, "file:///etc/passwd", "data:image/png,x"]), [one]);
  const [first, second] = await Promise.all([store.answer(one), store.answer(one)]);
  assert.equal(first.headers.get("content-type"), "image/png");
  assert.equal((await second.arrayBuffer()).byteLength, 1008);
  assert.equal(asked, 1, "une seule demande pour deux affichages");
  assert.deepEqual(await store.missing([one]), []);
  assert.equal(await store.ahead("https://images.test/page"), "absent", "une page d'erreur n'est pas une image");
  assert.equal(await store.ahead("https://images.test/404"), "absent");
  assert.equal(await store.ahead("https://images.test/429"), "busy");
  assert.equal((await store.answer("file:///etc/passwd")).status, 400);
  assert.deepEqual((await readdir(dir)).map(name => /^[0-9a-f]{64}$/.test(name)), [true], "aucune adresse dans les noms");

  offline = true;
  await writeFile(path.join(dir, "a".repeat(64) + ".part"), "reste");
  const again = pictureStore(dir, fetch);
  assert.equal((await again.answer(one)).status, 200);
  assert.equal((await again.answer("https://images.test/deux.png")).status, 502);
  assert.equal((await again.census()).count, 1);
  assert.equal((await readdir(dir)).length, 1, "un reste d'écriture s'efface");

  offline = false;
  await again.give(200);
  for (let n = 0; n < 15; n++) await again.ahead("https://images.test/grosse" + n);
  const census = await again.census();
  assert.ok(census.bytes <= 200e6 && census.count < 15, "la place donnée est tenue");
  assert.equal((await again.missing([one])).length, 1, "la plus ancienne part la première");
  await again.give(123);
  await again.give(0);
  assert.equal((await again.census()).count, 0);
  assert.equal(await again.ahead(one), "silent");
});

test("les liens des réglages sont ceux que l'application accepte d'ouvrir", async () => {
  const main = await readFile(new URL("../../ports/desktop/main.cjs", import.meta.url), "utf8");
  const listed = [.../const links = \[([^\]]*)\]/.exec(main)[1].matchAll(/"([^"]+)"/g)].map(([, address]) => "https://" + address);
  const page = await readFile(new URL("../../web/windows-settings.mjs", import.meta.url), "utf8");
  const policy = await readFile(new URL("../../docs/CONFIDENTIALITE-WINDOWS.md", import.meta.url), "utf8");
  const asked = [...page.matchAll(/linkKey\(.*"(https:[^"]{9,})"/g), ...policy.matchAll(/\]\((https:[^)]+)\)/g)].map(([, address]) => address);
  for (const [, address] of page.matchAll(/^ {4}\["[^"]+", .*"([a-z.]+\.[a-z]+[^" ]*)"\],?$/gm)) asked.push("https://" + address);
  assert.ok(asked.length > 14, String(asked.length));
  for (const address of asked) assert.ok(listed.includes(address), address);
});
