import assert from "node:assert/strict";
import test from "node:test";
import { createPlayer } from "../../web/player.mjs";

// "son mais pas image, image pop et repart, bref canage sur android" (David, 2/12): the player
// that fills the screen hands its streams to the player of the device, and the commands of the
// page read on their video element what that player says.
class Video extends EventTarget {
  dataset = { kind: "movie" };
  muted = false;
  playbackRate = 1;
  play() { return Promise.resolve(); }
  pause() {}
  load() {}
  canPlayType() { return ""; }
  removeAttribute(key) { delete this[key]; }
}

// Android, as the page sees it: one player, which says its state when asked.
function android(t, { media = { ok: false } } = {}) {
  const commands = [], native = { state: "idle" };
  let clock = 1000;
  t.mock.timers.enable({ apis: ["setInterval", "setTimeout"] });
  t.mock.method(performance, "now", () => clock);
  globalThis.location = new URL("https://appassets.androidplatform.net/index.html");
  globalThis.window = { prompt(name, payload) {
    const command = JSON.parse(payload);
    if (name === "flux-android-media-v1") {
      commands.push(["media", command.action, command.url]);
      return JSON.stringify(media);
    }
    assert.equal(name, "flux-android-player-v1");
    if (command.action !== "state") commands.push(command);
    if (command.action === "open") Object.assign(native, { state: native.refuse ? "failed" : "preparing", position: undefined,
      duration: undefined, rendered: false, seeking: false, refused: native.refuse === "local" });
    if (command.action === "close") native.state = "idle";
    if (command.action === "pause" && native.state === "playing") native.state = "paused";
    if (command.action === "play" && native.state === "paused") native.state = "playing";
    if (command.action === "seek") Object.assign(native, { seeking: true, position: command.position });
    const { refuse, ...report } = native;
    return JSON.stringify({ ok: true, ...report, ...(command.tracks ? { audio: native.audio, subtitles: native.subtitles } : {}) });
  } };
  t.after(() => { delete globalThis.location; delete globalThis.window; });
  return { commands, native, pass(milliseconds = 250) { clock += milliseconds; t.mock.timers.tick(milliseconds); } };
}

function heard(video) {
  const events = [];
  for (const name of ["loadstart", "loadedmetadata", "durationchange", "loadeddata", "playing", "play", "pause",
    "timeupdate", "seeked", "ended"]) video.addEventListener(name, () => events.push(name));
  return events;
}

test("a film is played by the player of the device, and the page reads it on its video", t => {
  const { commands, native, pass } = android(t);
  const video = new Video(), events = heard(video), said = [];
  const player = createPlayer(video, text => said.push(text), () => 20, () => 15, () => true);
  const film = "http://provider.invalid:8080/movie/u/p/7.mkv";
  player.play(film, true, [], 120);
  assert.deepEqual(commands, [{ action: "open", engine: "device", url: film, position: 120, autoplay: true, muted: false, caching: 3000 }]);
  // Nothing of the page's own players was asked for.
  assert.equal(video.src, undefined);
  assert.equal(video.paused, false);
  assert.equal(video.currentSrc, film);
  assert.ok(Number.isNaN(video.duration));
  assert.equal(video.dataset.positioning, "true");
  // Android has the film, goes to where it was left, and shows its first picture.
  Object.assign(native, { state: "playing", position: 120, duration: 5400, seeking: true, width: 1920, height: 1080 });
  pass();
  assert.equal(video.dataset.positioning, "true", "the place of a film is not written while it is being found");
  Object.assign(native, { position: 120.4, seeking: false, rendered: true });
  pass();
  assert.deepEqual(events, ["play", "loadstart", "loadedmetadata", "durationchange", "timeupdate", "loadeddata", "playing"]);
  assert.equal(video.dataset.positioning, undefined);
  assert.deepEqual([video.currentTime, video.duration, video.videoWidth, video.readyState, video.ended], [120.4, 5400, 1920, 4, false]);
  assert.equal(said.at(-1), "");
  assert.equal(player.liveRange(), null);
  // The commands of the page: pause, a place in the film, the sound, the pace, a language.
  events.length = 0;
  video.pause();
  assert.equal(video.paused, true);
  video.play();
  assert.equal(video.paused, false);
  video.currentTime = 600;
  assert.deepEqual([video.seeking, video.currentTime], [true, 600]);
  native.position = 600.2; native.seeking = false;
  pass();
  assert.deepEqual([video.seeking, video.currentTime], [false, 600.2]);
  assert.deepEqual(events, ["pause", "play", "seeked"]);
  video.muted = true;
  video.dispatchEvent(new Event("volumechange"));
  video.playbackRate = 1.5;
  video.dispatchEvent(new Event("ratechange"));
  native.audio = [{ id: 1, language: "fra", selected: true }, { id: 2, language: "", selected: false }];
  const { audio, subtitles } = player.tracks();
  assert.deepEqual(audio.map(track => [track.id, track.selected]), [[1, true], [2, false]]);
  assert.match(audio[0].label, /fran/i);
  assert.equal(audio[1].label, "Piste 2");
  assert.deepEqual(subtitles, []);
  player.selectTrack("audio", 2);
  assert.deepEqual(commands.slice(1), [{ action: "pause" }, { action: "play" }, { action: "seek", position: 600 },
    { action: "mute", muted: true }, { action: "rate", rate: 1.5 }, { action: "select", kind: "audio", track: 2 }]);
  // Its end is the end of the film for the page too.
  // Android may say it is back at the start: the page is told the film is at its end.
  native.state = "ended"; native.position = 0.1;
  pass();
  assert.deepEqual([video.ended, video.paused, video.currentTime], [true, true, 5400]);
  assert.deepEqual(events.slice(3), ["timeupdate", "pause", "ended"]);
  // Leaving gives the picture back to Android and the video back to the page.
  player.stop();
  assert.deepEqual(commands.at(-1), { action: "close" });
  assert.equal(Object.hasOwn(video, "currentTime"), false);
  assert.equal(Object.hasOwn(video, "play"), false);
  const count = commands.length;
  pass(1000);
  video.dispatchEvent(new Event("volumechange"));
  assert.equal(commands.length, count, "a player that was left asks nothing more of Android");
});

test("a channel whose provider hangs up is asked for again, then given up", t => {
  const { commands, native, pass } = android(t);
  const video = new Video(), said = [];
  video.dataset.kind = "live";
  const player = createPlayer(video, text => said.push(text), () => 20, () => 15, () => true);
  const channel = "http://provider.invalid:8080/live/u/p/1.ts";
  player.play(channel, true);
  const opened = () => commands.filter(command => command.action === "open").length;
  // Android does not say when the first picture comes: a second of a stream that runs is one.
  Object.assign(native, { state: "playing", position: 0 });
  pass();
  assert.equal(video.readyState, 1);
  native.position = 1.2;
  pass();
  assert.equal(video.readyState, 4);
  assert.equal(video.duration, Infinity);
  // The provider hangs up: three times the channel is asked for again, at once then after a breath,
  // its buffer growing after the second cut (stream-policy.mjs, 10/12).
  for (const wait of [0, 1500, 3000]) {
    const before = opened();
    native.state = "ended";
    pass();
    assert.equal(said.at(-1), "Reconnexion…");
    assert.equal(video.paused, false, "a channel asked for again is not a channel on pause");
    if (wait) {
      pass(wait - 250);
      assert.equal(opened(), before);
      pass(250);
    }
    assert.equal(opened(), before + 1);
    assert.deepEqual(commands.at(-1), { action: "open", engine: "device", url: channel, position: 0, autoplay: true, muted: false,
      caching: { 0: 1500, 1500: 3000, 3000: 3000 }[wait] });
    Object.assign(native, { state: "playing", position: 0, rendered: true });
    pass();
    assert.equal(said.at(-1), "");
  }
  // The fourth time in a row is a stream this player does not hold: the players of the page are
  // tried; a channel that played is then asked for again from the start, ever more spaced, as long
  // as its viewer stays on it, and nothing says it failed (« pallier à certains defauts du flux »).
  const heardBefore = said.length, before = opened();
  native.state = "ended";
  pass();
  assert.ok(said.slice(heardBefore).includes("Reconnexion…"));
  assert.notEqual(video.dataset.failed, "true");
  assert.equal(opened(), before + 1, "a new round begins at once with the player of the device");
  player.stop();
});

test("a channel that held for a while is given its three chances again, and one that freezes is asked for again", t => {
  const { commands, native, pass } = android(t);
  const video = new Video();
  video.dataset.kind = "live";
  const player = createPlayer(video, () => {}, () => 5, () => 15, () => true);
  player.play("http://provider.invalid/live/u/p/2.ts", true);
  const opened = () => commands.filter(command => command.action === "open").length;
  for (let round = 0; round < 5; round++) {
    Object.assign(native, { state: "playing", position: 0, rendered: true });
    pass();
    // Thirty seconds of a channel that runs.
    for (let second = 1; second <= 31; second++) { native.position = second; pass(1000); }
    native.state = "failed";
    pass();
    pass();
    assert.equal(opened(), round + 2);
  }
  // No word from Android, no picture that moves: after the patience set in the settings, the channel is asked for again.
  Object.assign(native, { state: "playing", position: 0, rendered: true });
  pass();
  native.position = 3;
  pass();
  const before = opened();
  pass(4750);
  assert.equal(opened(), before);
  pass(500);
  // The channel had just been asked for again: this time after a breath.
  pass(1500);
  assert.equal(opened(), before + 1);
  player.stop();
});

test("what the player of the device refuses is played by the page, every address tried first", t => {
  const { commands, native, pass } = android(t, { media: { ok: true, url: "https://test.flux-media.invalid/video", session: "fixture" } });
  const video = new Video();
  const player = createPlayer(video, () => {}, () => 20, () => 15, () => true);
  native.refuse = "local";
  const first = "http://192.168.1.20/films/a.mp4", second = "http://192.168.1.20/films/b.mp4";
  player.play(first, true, [second], 42);
  pass();
  pass();
  assert.deepEqual(commands.map(command => command.action || command.join(" ")), ["open", "close", "open", "close", "media open " + first]);
  assert.equal(video.src, "https://test.flux-media.invalid/video");
  assert.equal(Object.hasOwn(video, "paused"), false);
  player.stop();
});

test("a film that Android loses is taken up by the page where it stopped", t => {
  const { commands, native, pass } = android(t, { media: { ok: true, url: "https://test.flux-media.invalid/video", session: "fixture" } });
  const video = new Video();
  const player = createPlayer(video, () => {}, () => 20, () => 15, () => true);
  player.play("https://provider.invalid/movie/u/p/9.mp4", true);
  Object.assign(native, { state: "playing", position: 0, duration: 6000, rendered: true });
  pass();
  for (let again = 0; again < 4; again++) {
    native.position = 900 + again;
    pass();
    native.state = "failed";
    pass();
    if (again === 3) break;
    pass(1500 * again);
    assert.deepEqual(commands.at(-1), { action: "open", engine: "device", url: "https://provider.invalid/movie/u/p/9.mp4",
      position: 900 + again, autoplay: true, muted: false, caching: [3000, 5000, 5000][again] });
    Object.assign(native, { state: "playing", position: 900 + again, duration: 6000, rendered: true });
    pass();
  }
  assert.equal(video.src, "https://test.flux-media.invalid/video");
  assert.equal(video.dataset.positioning, "true", "the page goes to where the film was");
  player.stop();
});

test("a preview in a sheet, and an application without that player, keep the players of the page", t => {
  const { commands } = android(t, { media: { ok: true, url: "https://test.flux-media.invalid/video", session: "fixture" } });
  const preview = new Video();
  createPlayer(preview, () => {}).play("http://provider.invalid/movie/u/p/7.mp4", true);
  assert.deepEqual(commands, [["media", "open", "http://provider.invalid/movie/u/p/7.mp4"]]);
  // Elsewhere than in the application of Android nothing is asked of a player that is not there.
  globalThis.location = new URL("https://flux.example/");
  globalThis.window.prompt = () => { throw new Error("a question put to the user"); };
  const video = new Video();
  createPlayer(video, () => {}, () => 20, () => 15, () => true).play("https://provider.invalid/movie/u/p/7.mp4", false);
  assert.equal(video.src, "https://provider.invalid/movie/u/p/7.mp4");
});

test("the player of the page stays one setting away", t => {
  const { commands } = android(t, { media: { ok: true, url: "https://test.flux-media.invalid/video", session: "fixture" } });
  const video = new Video();
  let wanted = false;
  const player = createPlayer(video, () => {}, () => 20, () => 15, () => wanted);
  const film = "http://provider.invalid/movie/u/p/7.mp4";
  player.play(film, false);
  assert.deepEqual(commands, [["media", "open", film]]);
  // The setting is read at each title: no restart of the application between the two players.
  wanted = true;
  player.play(film, false);
  assert.deepEqual(commands.at(-1), { action: "open", engine: "device", url: film, position: 0, autoplay: false, muted: false, caching: 3000 });
  player.stop();
});

// "Je veux comme tvos, il marche bien" (David, 3/12): the application of Android has VLC too,
// the player Apple TV has, and tries it before the player Android is delivered with.
test("VLC is tried first for every address, then the player of Android, then the page", t => {
  const { commands, native, pass } = android(t, { media: { ok: true, url: "https://test.flux-media.invalid/video", session: "fixture" } });
  native.engines = ["vlc", "device"];
  native.refuse = "broken";
  const video = new Video();
  const player = createPlayer(video, () => {}, () => 20, () => 15, () => ["vlc", "device"]);
  const first = "http://provider.invalid/live/u/p/1.ts", second = "http://backup.invalid/live/u/p/1.ts";
  player.play(first, true, [second]);
  for (let turn = 0; turn < 4; turn++) pass();
  assert.deepEqual(commands.filter(command => command.action === "open").map(command => [command.engine, command.url]),
    [["vlc", first], ["vlc", second], ["device", first], ["device", second]]);
  assert.deepEqual(commands.at(-1), ["media", "open", first]);
  player.stop();
});

test("one player alone is tried when its user chose it, and a device without VLC keeps the player of Android", t => {
  const { commands, native } = android(t);
  native.engines = ["vlc", "device"];
  const film = "http://provider.invalid/movie/u/p/7.mkv";
  const opened = () => commands.filter(command => command.action === "open").map(command => command.engine);
  let chosen = ["vlc"];
  const player = createPlayer(new Video(), () => {}, () => 20, () => 15, () => chosen);
  player.play(film, true);
  assert.deepEqual(opened(), ["vlc"]);
  chosen = ["device"];
  player.play(film, true);
  assert.deepEqual(opened(), ["vlc", "device"]);
  // The processor of this device has no VLC in the package: what is asked first is not there.
  native.engines = ["device"];
  chosen = ["vlc", "device"];
  player.play(film, true);
  assert.deepEqual(opened(), ["vlc", "device", "device"]);
  // An application whose player says nothing of the others has the one of Android.
  delete native.engines;
  player.play(film, true);
  assert.deepEqual(opened(), ["vlc", "device", "device", "device"]);
  player.stop();
});

// "son mais pas image" (David, 2/12): VLC says a stream has a picture, and when one was shown.
test("a stream whose sound runs without its picture is given to the next player", t => {
  const { commands, native, pass } = android(t);
  native.engines = ["vlc", "device"];
  const video = new Video(), said = [];
  video.dataset.kind = "live";
  const player = createPlayer(video, text => said.push(text), () => 5, () => 15, () => ["vlc", "device"]);
  player.play("http://provider.invalid/live/u/p/1.ts", true);
  const opened = () => commands.filter(command => command.action === "open").map(command => command.engine);
  // The sound runs for seconds: the stream has a picture, and none is shown.
  Object.assign(native, { state: "playing", position: 0, picture: true, rendered: false });
  pass();
  for (let second = 1; second <= 4; second++) { native.position = second; pass(1000); }
  assert.equal(video.readyState, 1, "a stream without its picture is not a stream that plays");
  assert.equal(said.at(-1), "Chargement…");
  assert.deepEqual(opened(), ["vlc"]);
  // After the patience set in the settings, the player Android is delivered with takes it.
  pass(1000);
  assert.deepEqual(opened(), ["vlc", "device"]);
  // The few seconds a provider lists of a channel are not the length of a film.
  player.play("http://provider.invalid/live/u/p/1.m3u8", true);
  Object.assign(native, { state: "playing", position: 4, duration: 10, picture: true, rendered: true });
  pass();
  assert.deepEqual([video.readyState, video.duration], [4, Infinity]);
  // A radio has no picture to wait for: a second of its sound is a stream that plays.
  player.play("http://provider.invalid/live/u/p/radio.ts", true);
  Object.assign(native, { state: "playing", position: 0, picture: false, rendered: false });
  pass();
  native.position = 1.5;
  pass();
  assert.equal(video.readyState, 4);
  player.stop();
});

test("VLC gives the languages and the subtitles of a stream, and the page chooses among them", t => {
  const { commands, native, pass } = android(t);
  native.engines = ["vlc", "device"];
  const video = new Video();
  const player = createPlayer(video, () => {}, () => 20, () => 15, () => ["vlc", "device"]);
  player.play("http://provider.invalid/movie/u/p/7.mkv", true);
  Object.assign(native, { state: "playing", position: 1, duration: 5400, rendered: true });
  pass();
  native.audio = [{ id: 1, language: "fra", name: "Piste 1 - [Français]", selected: true },
    { id: 2, language: "qaa", name: "Version originale", selected: false }];
  native.subtitles = [{ id: 3, language: "fra", name: "", selected: false }, { id: 4, language: "", name: "", selected: true }];
  const { audio, subtitles } = player.tracks();
  assert.match(audio[0].label, /fran/i);
  // A language the device cannot name: the name the stream gives its track.
  assert.equal(audio[1].label, "Version originale");
  assert.deepEqual(subtitles.map(track => [track.id, track.selected]), [[-1, false], [3, false], [4, true]]);
  assert.equal(subtitles[0].label, "Désactivés");
  assert.match(subtitles[1].label, /fran/i);
  assert.equal(subtitles[2].label, "Piste 2");
  player.selectTrack("subtitles", 3);
  player.selectTrack("subtitles", -1);
  player.selectTrack("audio", 2);
  assert.deepEqual(commands.slice(-3), [{ action: "select", kind: "subtitles", track: 3 },
    { action: "select", kind: "subtitles", track: -1 }, { action: "select", kind: "audio", track: 2 }]);
  player.stop();
});

test("a film played again after the sleep of the device is waited for as the first time", t => {
  const { commands, native, pass } = android(t);
  const video = new Video(), said = [];
  const player = createPlayer(video, text => said.push(text), () => 20, () => 15, () => true);
  const film = "http://provider.invalid:8080/movie/u/p/7.mkv";
  player.play(film, true);
  Object.assign(native, { state: "playing", position: 300, duration: 5400, rendered: true });
  pass();
  assert.equal(said.at(-1), "");
  // The device slept: Android gave the stream up, and opens it anew when it is played.
  native.state = "paused";
  pass();
  assert.equal(video.paused, true);
  const opened = () => commands.filter(command => command.action === "open").length, before = opened();
  video.play();
  Object.assign(native, { state: "preparing", rendered: false });
  for (let n = 0; n < 78; n++) pass();
  assert.equal(opened(), before, "it has the time of a first opening");
  for (let n = 0; n < 4; n++) pass();
  assert.equal(said.at(-1), "Reconnexion…", "a server that says nothing is not a black screen");
  assert.equal(opened(), before + 1);
  assert.equal(commands.at(-1).position, 300, "the film is taken up where it was");
  player.stop();
});

test("une position nulle de préparation ne rembobine pas les tentatives de reprise Android", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/movie.mp4",true,[],210);
  Object.assign(native,{state:"playing",position:248,duration:5400,rendered:true});
  pass();
  native.state="failed"; pass();
  assert.equal(commands.at(-1).position,248);
  Object.assign(native,{state:"preparing",position:0}); pass();
  Object.assign(native,{state:"playing",position:0,seeking:true}); pass();
  native.state="failed"; pass();
  pass(1500);
  assert.equal(commands.at(-1).position,248);
  assert.equal(p.lastPosition,248);
});

test("une recherche terminée en pause fixe aussi la position du bouton Réessayer", t => {
  const {native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/movie.mp4");
  Object.assign(native,{state:"playing",position:40,duration:5400,rendered:true});
  pass(); v.pause();
  v.currentTime=340;
  assert.equal(p.lastPosition,40);
  Object.assign(native,{seeking:false,position:340.4});
  pass();
  assert.equal(p.lastPosition,340.4);
});

test("une réponse Android nulle ne bloque pas le repli vers le lecteur de la page", t => {
  const {commands}=android(t,{media:{ok:true,url:"https://media.invalid/local.mp4",session:"fixture"}});
  const prompt=window.prompt;
  window.prompt=(name,value)=> name==="flux-android-player-v1" ? "null" : prompt(name,value);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  assert.equal(v.src,"https://media.invalid/local.mp4");
  assert.equal(commands.length,1);
});

test("une perte durable des réponses du lecteur Android en marche déclenche la reprise", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  const prompt=window.prompt;
  let missing=true;
  window.prompt=(name,value)=>missing && JSON.parse(value).action==="state" ? '{"ok":false}' : prompt(name,value);
  for(let n=0;n<12;n++) pass();
  missing=false; pass(); missing=true;
  for(let n=0;n<16;n++) pass();
  const opens=()=>commands.filter(c=>c.action==="open");
  assert.equal(opens().length,1);
  for(let n=0;n<6;n++) pass();
  assert.equal(opens().length,2);
  assert.equal(opens()[1].position,107);
});

test("une liste de pistes Android partielle conserve les identifiants utilisables", t => {
  const {native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:1,rendered:true,audio:[null,{name:"x"},{id:7,language:"fr"}],subtitles:{}});
  pass();
  assert.deepEqual(p.tracks().audio.map(a=>a.id),[7]);
  assert.deepEqual(p.tracks().subtitles,[]);
});

test("après perte du lecteur Android le premier décodeur web peut encore passer au suivant", t => {
  const {commands,native,pass}=android(t,{media:{ok:true,url:"https://media.invalid/local.mp4",session:"fixture"}});
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  const first="https://media.invalid/first.mp4",second="https://media.invalid/second.mp4";
  p.play(first,true,[second]);
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  native.refuse="broken";
  Object.assign(native,{state:"failed",extra:-1010});
  pass();
  assert.equal(commands.at(-1)[2],first);
  v.error={code:3};
  v.onerror();
  assert.equal(commands.at(-1)[2],second);
  assert.equal(v.dataset.positioning,"true");
  assert.equal(v.dataset.failed,undefined);
  assert.equal(p.lastPosition,107);
});

test("le relais web préféré pour une chaîne se ferme avant le repli Android", t => {
  const {commands}=android(t,{media:{ok:true,url:"https://media.invalid/local.mp4",session:"fixture"}});
  const v=new Video();
  v.dataset.kind="live";
  const p=createPlayer(v,()=>{},()=>5,()=>15,()=>true,{choice:()=>"other/native/",remember(){}});
  t.after(()=>p.stop());
  p.play("https://media.invalid/channel.mp4",true,[],0,true,{id:"a"});
  assert.equal(commands[0][0],"media");
  v.error={code:3};
  v.onerror();
  assert.deepEqual(commands.map(c=>c.action || c.slice(0,2).join(" ")),["media open","media close","open"]);
  p.stop();
  assert.equal(commands.filter(c=>c[0]==="media" && c[1]==="close").length,1);
});

test("une fin Android sans première image ne relance pas le film à expiration du délai", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"ended",position:0,duration:1});
  pass(); pass(6000);
  assert.equal(p.report().state,"ended");
  assert.equal(commands.length,1);
});

test("une mise en mémoire tampon Android sans progression reprend le film à sa position", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:72,duration:5400,rendered:true,buffering:true});
  pass(); pass(4000);
  assert.equal(commands.length,1);
  native.position=76;
  pass(); pass(3500);
  assert.equal(commands.length,1);
  pass(1750);
  assert.equal(commands.length,2);
  assert.equal(commands.at(-1).position,76);
});

test("Pause pendant la préparation Android s’applique aussi au prochain moteur", t => {
  const {commands,native,pass}=android(t);
  native.engines=["vlc","device"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>["vlc","device"]);
  t.after(()=>p.stop());
  const events=heard(v);
  p.play("https://media.invalid/example.mp4");
  v.pause();
  assert.ok(v.paused);
  native.state="failed";
  pass();
  const opens=commands.filter(c=>c.action==="open");
  assert.equal(opens.length,2);
  assert.equal(opens[1].autoplay,false);
  assert.equal(events.filter(e=>e==="pause").length,1);
});

test("Lecture sur un direct préparé en pause attend VLC avant de conclure à l’absence d’image", t => {
  const {commands,native,pass}=android(t);
  native.engines=["vlc","device"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>20,()=>15,()=>["vlc","device"]);
  v.dataset.kind="live";
  t.after(()=>p.stop());
  p.play("https://media.invalid/channel.ts",false);
  Object.assign(native,{state:"paused",picture:false});
  pass();
  // VLC reopens a suspended stream on play, before it knows the tracks.
  native.state="preparing";
  v.play();
  for(let n=0;n<20;n++) pass();
  assert.deepEqual(commands.filter(c=>c.action==="open").map(c=>c.engine),["vlc"]);
  Object.assign(native,{state:"playing",position:1,rendered:true,picture:true});
  pass();
  assert.equal(v.readyState,4);
});

test("Lecture sur un film préparé en pause réarme le délai de première image Android", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/film.mp4",false,["https://media.invalid/copy.mp4"]);
  Object.assign(native,{state:"paused",position:0,picture:true});
  pass(); pass(6000);
  assert.equal(commands.length,1);
  v.play();
  for(let n=0;n<21;n++) pass();
  assert.equal(commands.filter(c=>c.action==="open").length,2);
});

test("Pause avant la première image VLC est répétée dès que le moteur peut la recevoir", t => {
  const {native,pass,commands}=android(t);
  native.engines=["vlc","device"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>native.engines);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  v.pause();
  assert.ok(v.paused);
  // VLC ignores pause while preparing and then starts playing.
  Object.assign(native,{state:"playing",rendered:true,position:1});
  pass(); pass(1000);
  assert.equal(native.state,"paused");
  assert.ok(v.paused);
  assert.equal(commands.filter(c=>c.action==="pause").length,2);
  assert.equal(p.report().state,"paused");
  v.play(); pass();
  assert.equal(native.state,"playing");
  assert.equal(v.paused,false);
  p.play("https://media.invalid/second.mp4");
  v.pause(); v.play();
  Object.assign(native,{state:"playing",rendered:true,position:1});
  pass();
  assert.equal(native.state,"playing");
  assert.equal(commands.filter(c=>c.action==="pause").length,3);
});

test("le dernier déplacement effectué pendant la reconnexion Android fixe la reprise", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4",true,[],120);
  const playing=()=>{Object.assign(native,{state:"playing",position:248,duration:5400,rendered:true});pass();};
  playing();
  native.state="failed"; pass();
  playing();
  native.state="failed"; pass();
  assert.equal(p.report().state,"reconnecting");
  v.currentTime=340; v.currentTime=380;
  assert.equal(p.lastPosition,248);
  pass(1500);
  assert.equal(commands.at(-1).position,380);
  assert.equal(commands.filter(c=>c.action==="seek").length,0);
  Object.assign(native,{state:"playing",position:380.5,duration:5400,rendered:true});
  pass();
  assert.equal(p.lastPosition,380.5);
});

test("revenir au début d’un film efface la position initiale pour le moteur suivant", t => {
  const {commands,native,pass}=android(t);
  native.engines=["vlc","device"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>native.engines);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4",true,[],120);
  Object.assign(native,{state:"playing",position:140,duration:5400,rendered:true}); pass();
  v.currentTime=0;
  Object.assign(native,{seeking:false,position:0}); pass();
  assert.equal(p.lastPosition,0);
  Object.assign(native,{state:"failed",extra:-1010}); pass();
  assert.equal(commands.at(-1).engine,"device");
  assert.equal(commands.at(-1).position,0);
  assert.equal(v.dataset.positioning,undefined);
});

for(const seeking of [false,true]) test("un film Android figé sans signal de tampon reprend " +
  (seeking ? "après un déplacement bloqué" : "à la dernière position stable"), t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:35,duration:5400,rendered:true}); pass();
  native.position=56; pass();
  v.pause(); pass(10000); v.play();
  assert.equal(commands.filter(c=>c.action==="open").length,1);
  pass(4250);
  if(seeking) {
    v.currentTime=160; pass(4000);
    v.currentTime=170; pass(4000);
  }
  assert.equal(commands.filter(c=>c.action==="open").length,1);
  for(let n=0;n<6;n++) pass();
  assert.equal(commands.filter(c=>c.action==="open").length,2);
  assert.equal(commands.at(-1).position,seeking ? 170 : 56);
});

test("des images Android immobiles pendant trente secondes ne réinitialisent pas les tentatives", t => {
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>45,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  for (let n=0;n<2;n++) {
    Object.assign(native,{state:"playing",position:35,duration:5400,rendered:true,buffering:true});
    pass(); pass(30000); pass(15500);
  }
  assert.equal(commands.filter(c=>c.action==="open").length,2);
  pass(1500);
  assert.equal(commands.filter(c=>c.action==="open").length,3);
});

test("les pistes VLC de la même langue conservent leur identité pour le profil",t=>{
  const {native,pass,commands}=android(t);
  native.engines=["vlc"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>native.engines);
  t.after(()=>p.stop());
  const policy={audioLanguage:"fr",manual:{}};
  const commentary={id:1,name:"Commentaire du réalisateur",language:"fra",selected:true};
  const plain={id:2,name:"VF 5.1",language:"fra"};
  const open=tracks=>{
    p.play("https://media.invalid/example.mp4",true,[],0,true,null,{policy});
    Object.assign(native,{state:"playing",position:35,duration:5400,rendered:true,audio:tracks});
    pass();
    return commands.at(-1).track;
  };
  assert.equal(open([commentary,plain]),2);
  assert.match(p.tracks().audio[1].label,/fran/i);
  const {label,language}=p.tracks(true).audio[1];
  policy.manual.audio={label,language};
  assert.equal(open([{...commentary,id:3},{...plain,id:4}]),4);
  const special=p.tracks(true).audio[0];
  policy.manual.audio={label:special.label,language:special.language};
  assert.equal(open([{...plain,id:5,selected:true},{...commentary,id:6,selected:false}]),6);
});

test("une sélection de sous-titres VLC enregistrée avec le nom de langue reste valable",t=>{
  const {native,pass,commands}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  const policy={subtitleMode:"off",manual:{}};
  p.play("https://media.invalid/example.mp4",true,[],0,true,null,{policy});
  Object.assign(native,{state:"playing",position:35,duration:5400,rendered:true,
    subtitles:[{id:7,name:"Français normal",language:"fra"}]});
  policy.manual.subtitles={label:p.tracks().subtitles[1].label,language:"fr"};
  pass();
  assert.equal(commands.at(-1).track,7);
});

test("les choix automatiques et les pistes déjà actives évitent les commandes Android superflues",t=>{
  const {native,pass,commands}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  const original=window.prompt;
  let reads=0;
  window.prompt=(name,json)=>{
    if (JSON.parse(json).tracks) reads++;
    return original(name,json);
  };
  v.addEventListener("loadedmetadata",()=>p.applyPolicy());
  const policy={audioLanguage:"auto",subtitleMode:"auto",subtitleLanguage:"auto",manual:{}};
  p.play("https://media.invalid/example.mp4",true,[],0,true,null,{policy});
  Object.assign(native,{state:"playing",position:35,duration:5400,rendered:true,
    audio:[{id:2,language:"fr",selected:true}],subtitles:[{id:3,language:"fr",selected:false}]});
  pass();
  assert.equal(reads,0);
  policy.audioLanguage="fr";
  policy.subtitleMode="off";
  p.applyPolicy();
  assert.equal(reads,1);
  assert.equal(commands.filter(c=>c.action==="select").length,0);
  policy.subtitleMode="always";
  p.applyPolicy();
  assert.deepEqual(commands.filter(c=>c.action==="select"),[{action:"select",kind:"subtitles",track:3}]);
});

test("un état Android inconnu ne simule ni Pause ni une nouvelle position du film", t=>{
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  Object.assign(native,{state:"unknown",position:0});
  pass();
  assert.equal(v.paused,false);
  assert.equal(v.currentTime,107);
  for(let n=0;n<22;n++) pass();
  const opens=commands.filter(c=>c.action==="open");
  assert.equal(opens.length,2);
  assert.equal(opens[1].position,107);
});

test("une pause volontaire n’épuise pas le délai de réponse du pont Android", t=>{
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  const prompt=window.prompt;
  window.prompt=(name,value)=>JSON.parse(value).action==="state" ? '{"ok":false}' : prompt(name,value);
  pass();
  v.pause(); pass(10000); v.play();
  pass();pass();
  assert.equal(commands.filter(c=>c.action==="open").length,1);
  for(let n=0;n<22;n++) pass();
  assert.equal(commands.filter(c=>c.action==="open").length,2);
});

for (const missing of [true,false]) test("Lecture après Pause réagit même si Android " +
  (missing ? "ne répond plus" : "reste en pause"),t=>{
  const {commands,native,pass}=android(t);
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>true);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass(); v.pause();
  const prompt=window.prompt;
  window.prompt=(name,value)=>["play","state"].includes(JSON.parse(value).action)
    ? missing ? null : JSON.stringify({ok:true,...native}) : prompt(name,value);
  pass(9000);
  v.play(); pass(4000);
  v.pause(); pass(9000);
  const opens=()=>commands.filter(c=>c.action==="open");
  assert.equal(opens().length,1);
  v.play();
  for(let n=0;n<22;n++) pass();
  assert.equal(opens().length,2);
  assert.equal(opens()[1].position,107);
  assert.equal(opens()[1].autoplay,true);
});

test("VLC reçoit le dernier déplacement effectué pendant le réveil de la box",t=>{
  const {commands,native,pass}=android(t);
  native.engines=["vlc"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>native.engines);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  Object.assign(native,{state:"paused",rendered:false});
  pass();
  // VLC remembers the duration but ignores seeks while reopening.
  native.state="preparing";
  v.play();
  const prompt=window.prompt;
  window.prompt=(name,value)=>native.state==="preparing" && JSON.parse(value).action==="seek"
    ? JSON.stringify({ok:true,...native}) : prompt(name,value);
  v.currentTime=122; v.currentTime=137;
  pass();
  assert.equal(p.lastPosition,107);
  Object.assign(native,{state:"playing",position:107,rendered:true,seekable:true});
  pass();
  assert.deepEqual(commands.filter(c=>c.action==="seek").map(c=>c.position),[137]);
  assert.equal(v.currentTime,137);
  assert.equal(p.lastPosition,107);
  Object.assign(native,{seeking:false,position:137.5});
  pass(); pass();
  assert.equal(p.lastPosition,137.5);
  assert.equal(commands.filter(c=>c.action==="seek").length,1);
});

test("le réveil de VLC peut annoncer la lecture avant la possibilité de se déplacer",t=>{
  const {commands,native,pass}=android(t);
  native.engines=["vlc"];
  const v=new Video(),p=createPlayer(v,()=>{},()=>5,()=>15,()=>native.engines);
  t.after(()=>p.stop());
  p.play("https://media.invalid/example.mp4");
  Object.assign(native,{state:"playing",position:107,duration:5400,rendered:true});
  pass();
  Object.assign(native,{state:"paused",rendered:false}); pass();
  native.state="preparing";
  v.play(); v.currentTime=140;
  Object.assign(native,{state:"playing",position:107,rendered:true,seekable:false});
  pass();
  assert.equal(commands.filter(c=>c.action==="seek").length,0);
  assert.equal(v.currentTime,140);
  native.seekable=true; pass();
  assert.deepEqual(commands.at(-1),{action:"seek",position:140});
  Object.assign(native,{seeking:false,position:140});
  pass();
  assert.equal(p.lastPosition,140);
});
