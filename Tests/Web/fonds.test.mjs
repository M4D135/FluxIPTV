import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync, existsSync, readdirSync} from "node:fs";

const assets = new URL("../../web/assets/", import.meta.url);
const source = readFileSync(new URL("../../web/appearance.mjs", import.meta.url), "utf8");
const pictures = [...source.split("const themes")[0].matchAll(/\["([\w-]+)", "[^"]+"(?:, (\d+))?\]/g)]
  .map(([, id, width]) => ({id, width: Number(width || 3840)}));

// The width and the height of a JPEG, read from its first frame header.
function size(url) {
  const bytes = readFileSync(url);
  for (let at = 2; at < bytes.length;) {
    const marker = bytes[at + 1], length = bytes.readUInt16BE(at + 2);
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker))
      return {width: bytes.readUInt16BE(at + 7), height: bytes.readUInt16BE(at + 5)};
    at += 2 + length;
  }
  throw new Error("pas un JPEG : " + url);
}

test("chaque fond a sa petite et sa grande version, à la largeur que la page annonce", () => {
  assert.ok(pictures.length >= 20);
  // A background David left out (10/12) leaves the folders too: no picture weighs without a screen.
  const files = folder => readdirSync(new URL(folder, assets)).filter(name => name.endsWith(".jpg")).map(name => name.slice(0, -4)).sort();
  assert.deepEqual(files("walls/"), pictures.map(picture => picture.id).sort());
  for (const id of files("walls-tv/")) assert.ok(pictures.some(picture => picture.id === id), "walls-tv/" + id);
  for (const {id, width} of pictures) {
    assert.ok(existsSync(new URL(id + ".jpg", assets)), id + " : petite version");
    const large = size(new URL("walls/" + id + ".jpg", assets));
    assert.equal(large.width, width, id + " : largeur de la grande version");
  }
});

test("une télévision a la version 1920 de chaque grand fond, et seulement d'eux (lot 3, 10/12)", () => {
  for (const {id, width} of pictures) {
    const tv = new URL("walls-tv/" + id + ".jpg", assets);
    if (width <= 1920) { assert.ok(!existsSync(tv), id + " : pas de version télé inutile"); continue; }
    const shown = size(tv);
    assert.deepEqual(shown, {width: 1920, height: 1080}, id + " : version télé");
  }
});

test("le paquet Android et le bureau laissent dehors les fichiers du site", () => {
  const unused = readFileSync(new URL("../../ports/hors-paquet.txt", import.meta.url), "utf8").split("\n")
    .map(line => line.trim()).filter(line => line && !line.startsWith("#"));
  for (const name of ["Localizable.xcstrings", "mac-appcast.xml"])
    assert.ok(unused.includes(name), name);
  // The pages of the site have their own folder since the 0.9.73: none goes into a package.
  for (const name of ["applications.html", "applications.css", "introuvable.html", "lg.html", "manifest.webmanifest"])
    assert.ok(!existsSync(new URL("../../web/" + name, import.meta.url)), name);
  // What the application opens itself stays in.
  for (const kept of ["index.html", "tv-compat.js", "tv-compat.css", "langues/en.json", "version.json"])
    assert.ok(!unused.some(name => kept === name || kept.startsWith(name + "/")), kept);
  const index = readFileSync(new URL("../../web/index.html", import.meta.url), "utf8");
  assert.ok(!index.includes('href="./applications.html"'), "le lien du démarrage va au site");
});

test("le studio et l’écran choisissent le fichier présent dans le paquet", async () => {
  const { wallpaper } = await import("../../web/appearance.mjs");
  const path = (id, light, tv) => new URL(wallpaper(id, light, tv).url).pathname.split("/assets/")[1];
  assert.equal(path("cinema", false, true), "walls-tv/cinema.jpg");
  assert.equal(path("cinema", false, false), "walls/cinema.jpg");
  assert.equal(path("cinema", true, true), "cinema.jpg");
  assert.equal(path("direct-stade", false, true), "walls/direct-stade.jpg");
});

test("une durée de diaporama corrompue ne crée pas une boucle de quelques millisecondes", async t => {
  const {showAppearance} = await import("../../web/appearance.mjs");
  const delays = [];
  t.mock.method(globalThis, "setInterval", (_run, delay)=>{delays.push(delay);return 1;});
  t.mock.method(globalThis, "clearInterval", ()=>{});
  const wall = {classList:{toggle(){}},querySelector:()=>null,replaceChildren(){}};
  globalThis.document = {body:{dataset:{theme:"glass"},classList:{contains:()=>true}}, querySelector:()=>wall};
  t.after(() => { delete globalThis.document; });
  const prefs = {art_all:"slides", slides_all:["cinema","direct"]};
  for (const seconds of [-1,"Infinity","0.001",30]) {
    prefs.seconds_all = seconds;
    showAppearance(prefs,"films");
  }
  showAppearance({art_all:"none"},"films");
  assert.deepEqual(delays, [60000,30000]);
});

test("le fondu du diaporama suit la préférence de confort du profil actif", async t => {
  const {showAppearance} = await import("../../web/appearance.mjs");
  let tick, reduced=true, fades=0;
  t.mock.method(globalThis,"setInterval",run=>{tick=run;return 1;});
  t.mock.method(globalThis,"clearInterval",()=>{});
  const wall={classList:{toggle(){}},querySelector:()=>null,replaceChildren(){}};
  globalThis.document={
    body:{dataset:{theme:"glass"},classList:{contains:cls=>cls==="tv-remote" || (cls==="profile-reduce-motion" && reduced)}},
    querySelector:selector=>selector==="#wall img"?{animate:()=>fades++}:selector==="#wall"?wall:null,
  };
  globalThis.matchMedia=()=>({matches:false});
  t.after(()=>{showAppearance({art_all:"none"},"films");delete globalThis.document;delete globalThis.matchMedia;});
  showAppearance({art_all:"slides",slides_all:["cinema","direct"]},"films");
  tick();
  assert.equal(fades,0);
  reduced=false;
  tick();
  assert.equal(fades,1);
});
