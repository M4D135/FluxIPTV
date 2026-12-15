import assert from "node:assert/strict";
import test from "node:test";
import { choiceOf, digest, formOf, liveFailure, liveMemory, liveOrder, picturePatience, silencePatience, startPatience } from "../../web/live-opening.mjs";
import { createPlayer } from "../../web/player.mjs";

// "certaines chaines tv sont très longues a arriver, ecran noir pendant 1 min puis image. ou
// alors ecran noir infini" (David, 3/12).
const at = (address, method = "device", player = "vlc") => ({ url: new URL(address), method, ...(method === "device" ? { player } : {}) });

test("each form is tried with its first reader before any with a second one", () => {
  const hls = "http://p.invalid/live/u/p/1.m3u8", ts = "http://p.invalid/live/u/p/1.ts";
  const plan = liveOrder([at(hls, "hls"), at(hls, "native"), at(ts, "ts"), at(ts, "native")]);
  assert.deepEqual(plan.map(choiceOf), ["hls/hls/", "ts/ts/", "hls/native/", "ts/native/"]);
  assert.deepEqual(liveOrder(plan, "ts/native/").map(choiceOf), ["ts/native/", "hls/hls/", "ts/ts/", "hls/native/"]);
  assert.deepEqual(liveOrder(plan, "other/device/vlc"), plan);
  assert.deepEqual([formOf(new URL("http://p.invalid/get?output=hls")), formOf(new URL("http://p.invalid/x")), formOf(new URL(ts))], ["hls", "other", "ts"]);
});

test("a silent form is left in seconds, the last one has all its time", () => {
  assert.equal(silencePatience(20, "hls", false), 7);
  assert.equal(silencePatience(20, "ts", false), 10);
  assert.equal(silencePatience(20, "hls", false, 8), 8);
  assert.equal(silencePatience(20, "hls", true), 20);
  assert.equal(silencePatience(5, "hls", false), 4);
  assert.equal(startPatience(20, true), 10);
  assert.equal(startPatience(20, false), 20);
  assert.deepEqual([picturePatience(true, true), picturePatience(false, true), picturePatience(false, false)], [8, 4, 12]);
});

test("the reason is said in words its viewer can use", () => {
  assert.match(liveFailure([{ status: 404 }, { status: 410 }]), /n’existe plus/);
  assert.match(liveFailure([{ status: 403 }, { silent: true }]), /refuse/);
  assert.match(liveFailure([{ status: 503 }]), /en panne/);
  assert.match(liveFailure([{ silent: true }, { silent: true }]), /n’envoie rien/);
  assert.match(liveFailure([{ silent: true }, { pictureless: true }]), /pas d’image/);
  assert.match(liveFailure([{ silent: false }]), /n’a pas pu être lue/);
});

test("a channel is remembered with its category, and without its name", () => {
  let kept = null;
  const memory = liveMemory(() => kept, value => { kept = JSON.parse(JSON.stringify(value)); }, 3);
  const one = { source: "s", id: "http://p.invalid/live/u/p/1", group: "Sport" };
  assert.equal(memory.choice(one), null);
  assert.equal(memory.remember(one, "ts/device/vlc"), true);
  assert.equal(memory.remember(one, "ts/device/vlc"), false);
  assert.equal(memory.choice({ ...one, id: "2" }), "ts/device/vlc");
  assert.equal(memory.choice({ ...one, id: "2", group: "Cinéma" }), null);
  assert.equal(memory.choice({ ...one, source: "t" }), null);
  assert.ok(!JSON.stringify(kept).includes("invalid") && !JSON.stringify(kept).includes("Sport"));
  assert.equal(liveMemory(() => kept).choice(one), "ts/device/vlc");
  for (let n = 0; n < 9; n++) memory.remember({ source: "s", id: "c" + n, group: "g" + n }, "hls/hls/");
  assert.equal(kept.channels.length, 3);
  assert.notEqual(digest("a"), digest("b"));
});

class Video extends EventTarget {
  dataset = { kind: "live" };
  muted = false;
  playbackRate = 1;
  play() { return Promise.resolve(); }
  pause() {}
  load() {}
  canPlayType() { return ""; }
  removeAttribute(key) { delete this[key]; }
}
function android(t) {
  const opened = [], native = { state: "idle", engines: ["vlc", "device"] };
  let clock = 1000;
  t.mock.timers.enable({ apis: ["setInterval", "setTimeout"] });
  t.mock.method(performance, "now", () => clock);
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  globalThis.window = { prompt(name, payload) {
    const command = JSON.parse(payload);
    if (name === "flux-android-media-v1") return '{"ok":false}';
    if (command.action === "open") {
      opened.push([command.engine, formOf(new URL(command.url)), Math.round((clock - 1000) / 100) / 10]);
      Object.assign(native, { state: "preparing", position: undefined, rendered: false, received: false, picture: false, ...native.answer?.(command) });
    }
    const { answer, ...report } = native;
    return JSON.stringify({ ok: true, ...report });
  } };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  return { opened, native, pass(seconds) { for (let n = 0; n < seconds * 4; n++) { clock += 250; t.mock.timers.tick(250); } } };
}
const hls = "http://p.invalid/live/u/p/1.m3u8", ts = "http://p.invalid/live/u/p/1.ts";

test("a channel whose first form says nothing opens with the next one, and then at once", t => {
  const { opened, native, pass } = android(t);
  const said = [], memory = liveMemory();
  const channel = { source: "s", id: "1", group: "Sport" };
  native.answer = command => formOf(new URL(command.url)) === "ts" ? { received: true } : {};
  const player = createPlayer(new Video(), text => said.push(text), () => 20, () => 15, () => ["vlc", "device"], memory);
  player.play(hls, true, [ts], 0, true, channel);
  pass(5);
  assert.equal(said.at(-1), "Chargement…");
  pass(1.25);
  assert.equal(said.at(-1), "La chaîne met du temps à répondre…");
  pass(2);
  assert.deepEqual(opened, [["vlc", "hls", 0], ["vlc", "ts", 8]]);
  Object.assign(native, { state: "playing", position: 1, rendered: true, picture: true });
  pass(1);
  assert.equal(said.at(-1), "");
  assert.equal(memory.choice(channel), "ts/device/vlc");
  player.play(hls, true, [ts], 0, true, { ...channel, id: "2" });
  assert.deepEqual(opened.at(-1).slice(0, 2), ["vlc", "ts"]);
  player.stop();
});

test("a channel that sends nothing says so in half a minute, each address asked once", t => {
  const { opened, pass } = android(t);
  const said = [], details = [];
  const video = new Video();
  const player = createPlayer(video, (text, more) => { said.push(text); details.push(more); }, () => 20, () => 15, () => ["vlc", "device"]);
  player.play(hls, true, [ts]);
  pass(27.75);
  assert.equal(said.at(-1), "Toujours rien : dernier essai…");
  pass(0.75);
  assert.deepEqual(opened, [["vlc", "hls", 0], ["vlc", "ts", 8]]);
  assert.equal(video.dataset.failed, "true");
  assert.equal(said.at(-1), "Cette chaîne n’envoie rien pour le moment.");
  assert.match(details.at(-1), /HLS — .* · MPEG-TS — /);
  player.stop();
});

test("a player that does not say what it received leaves its addresses to the others", t => {
  const { opened, native, pass } = android(t);
  native.answer = command => command.engine === "device" ? { received: undefined } : {};
  const player = createPlayer(new Video(), () => {}, () => 20, () => 15, () => ["device", "vlc"]);
  player.play(hls, true, [ts]);
  pass(37);
  assert.deepEqual(opened.map(entry => entry.slice(0, 2)), [["device", "hls"], ["device", "ts"], ["vlc", "hls"], ["vlc", "ts"]]);
  player.stop();
});

test("a channel of sound alone is tried everywhere, then heard, and it is said", t => {
  const { opened, native, pass } = android(t);
  native.engines = ["vlc"];
  native.answer = () => ({ state: "playing", position: 0, received: true, picture: false });
  const said = [];
  const player = createPlayer(new Video(), text => said.push(text), () => 20, () => 15, () => ["vlc"]);
  player.play(hls, true, [ts]);
  for (let second = 1; second < 30; second++) { native.position = second; pass(1); }
  assert.deepEqual(opened.map(entry => entry[1]), ["hls", "ts", "hls"]);
  assert.equal(said.at(-1), "Cette chaîne n’envoie que du son pour le moment.");
  player.stop();
});

test("a channel whose server hangs up is asked for again, and the end of a film is its end", t => {
  let clock = 1000;
  t.mock.timers.enable({ apis: ["setInterval", "setTimeout"] });
  t.mock.method(performance, "now", () => clock);
  const pass = seconds => { for (let n = 0; n < seconds * 4; n++) { clock += 250; t.mock.timers.tick(250); } };
  const opened = [];
  class Page extends Video {
    canPlayType() { return "maybe"; }
    set src(value) { opened.push(value); }
    get src() { return opened.at(-1); }
  }
  const play = (kind, address) => {
    const video = new Page(), said = [];
    video.dataset.kind = kind;
    const player = createPlayer(video, text => said.push(text), () => 20, () => 15, () => []);
    player.play(address, true);
    Object.assign(video, { readyState: 4, videoWidth: 1920, currentTime: 5, duration: kind === "live" ? Infinity : 5 });
    video.onloadeddata();
    video.dispatchEvent(new Event("playing"));
    pass(2);
    opened.length = 0;
    video.ended = true;
    video.dispatchEvent(new Event("ended"));
    pass(3);
    return { player, said, video };
  };
  const channel = play("live", "https://p.invalid/live/u/p/1.mp4");
  assert.ok(channel.said.includes("Reconnexion…"));
  assert.ok(opened.length >= 1 && opened.every(url => url === "https://p.invalid/live/u/p/1.mp4"));
  channel.player.stop();
  const film = play("movie", "https://p.invalid/movie/u/p/1.mp4");
  assert.deepEqual(opened, []);
  assert.equal(film.said.includes("Reconnexion…"), false);
  film.player.stop();
});

test("une mémoire de zapping partielle ne bloque pas le démarrage et reste bornée dès la lecture", () => {
  const a = { source:"fixture", id:"1", group:"A" }, b = { ...a, id:"2", group:"B" };
  const key = item => digest(item.source + "\n" + item.id);
  const memory = liveMemory(() => ({ channels: [null, [key(a),"ts/native/"], [key(b),"hls/hls/"]], groups: {} }), undefined, 1);
  assert.equal(memory.choice(a), null);
  assert.equal(memory.choice(b), "hls/hls/");
  assert.ok(memory.remember(a, "ts/ts/"));
  assert.equal(memory.choice(b), null);
  assert.equal(liveMemory(() => ({ channels: "illisible", groups:[null] })).choice(a), null);
});

test("une radio lue par la page se reconnecte après une coupure et retient son lecteur", t=>{
  t.mock.timers.enable({apis:["setTimeout","setInterval"]});
  const v=new Video(), memory=liveMemory(), channel={source:"demo",id:"fm",group:"Radio"};
  const p=createPlayer(v,()=>{},()=>5,()=>15,()=>[],memory);
  t.after(()=>p.stop());
  const address="https://media.invalid/radio.mp3";
  p.play(address,true,[],0,true,channel);
  Object.assign(v,{readyState:4,paused:false,videoWidth:0,currentTime:1,duration:Infinity});
  v.onloadeddata();
  v.dispatchEvent(new Event("playing"));
  v.ended=true;
  v.dispatchEvent(new Event("ended"));
  t.mock.timers.tick(1);
  assert.equal(p.report().reconnections,1);
  assert.equal(v.dataset.failed,undefined);
  assert.equal(v.src,address);
  assert.equal(memory.choice(channel),"other/native/");
});
