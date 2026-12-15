import test from "node:test";
import assert from "node:assert/strict";
import {
  remoteProfiles, remoteActions, defaultBindings, normalizeRemoteState,
  actionForKey, assignRemoteKey, keyToken, describeRemoteKey, editingControl, installRemoteControls } from "../../web/remote-controls.mjs";

test("les cinq profils gardent des affectations indépendantes après un aller-retour JSON", () => {
  let state = normalizeRemoteState(null, "android-basic");
  assert.deepEqual(remoteProfiles.map(([id]) => id), ["apple-touch", "apple-clickpad", "android-basic", "multimedia", "keyboard"]);
  assert.deepEqual(state.profiles["android-basic"].movies, []);
  state = assignRemoteKey(state, "movies", "ColorF0Red").state;
  state.profile = "keyboard";
  state = assignRemoteKey(state, "movies", "Letter:m").state;
  state = normalizeRemoteState(JSON.parse(JSON.stringify(state)));
  assert.equal(actionForKey(state, "Letter:m"), "movies");
  assert.equal(actionForKey(state, "Letter:f"), null);
  state.profile = "android-basic";
  assert.equal(actionForKey(state, "ColorF0Red"), "movies");
  assert.equal(actionForKey(state, "Letter:m"), null);
  assert.deepEqual(state.profiles.multimedia.movies, []);
});

test("un conflit ne modifie rien sans confirmation et le remplacement enlève uniquement la touche concernée", () => {
  const before = normalizeRemoteState(null);
  const snapshot = JSON.stringify(before);
  assert.deepEqual(assignRemoteKey(before, "movies", "ArrowDown"), {conflict:"down"});
  assert.equal(JSON.stringify(before), snapshot);
  const state = assignRemoteKey(before, "movies", "ArrowDown", true).state;
  assert.equal(actionForKey(state, "ArrowDown"), "movies");
  assert.deepEqual(state.profiles.keyboard.down, []);
  assert.equal(actionForKey(state, "Letter:f"), null);
  assert.deepEqual(state.profiles["apple-touch"], before.profiles["apple-touch"]);
});

test("Retour et Échap restent disponibles pendant la réaffectation ou après des préférences corrompues", () => {
  let state = normalizeRemoteState({version:1,profile:"keyboard",profiles:{keyboard:{up:["Escape"],back:[]}}});
  assert.equal(actionForKey(state, "Escape"), "back");
  assert.equal(actionForKey(state, "BrowserBack"), "back");
  assert.deepEqual(assignRemoteKey(state, "movies", "Escape", true), {error:"reserved"});
  state = assignRemoteKey(state, "back", "Letter:b").state;
  assert.equal(actionForKey(state, "Letter:b"), "back");
  assert.equal(actionForKey(state, "Escape"), "back");
  state = assignRemoteKey(state, "back", null).state;
  assert.equal(actionForKey(state, "BrowserBack"), "back");
});

test("le reset d’un profil préserve les quatre autres profils et leurs touches", () => {
  const state = assignRemoteKey(normalizeRemoteState(null), "movies", "Letter:m").state;
  state.profile = "multimedia";
  const multimedia = assignRemoteKey(state, "movies", "ColorF0Red").state;
  multimedia.profiles.multimedia = defaultBindings("multimedia");
  const result = normalizeRemoteState(multimedia);
  assert.deepEqual(result.profiles.multimedia, defaultBindings("multimedia"));
  assert.deepEqual(result.profiles.keyboard.movies, ["Letter:m"]);
});

test("les codes des télécommandes de télévision (HbbTV) et les événements médias normalisés désignent la même touche", () => {
  for (const [keyCode, key] of [[461,"BrowserBack"],[403,"ColorF0Red"],[415,"MediaPlay"],[19,"MediaPause"],[413,"MediaStop"],[417,"MediaFastForward"]]) {
    assert.equal(keyToken({key:"Unidentified",keyCode}), key);
    assert.equal(keyToken({key}), key);
  }
  assert.equal(keyToken({key:"GoBack"}), "BrowserBack");
  assert.equal(keyToken({key:"NumpadEnter"}), "Enter");
  assert.equal(keyToken({key:" ",code:"Space"}), "Space");
});

test("les raccourcis système et la composition de texte ne sont jamais capturés", () => {
  for (const key of ["F5","F11","F12","Tab","Power","BrowserHome","AudioVolumeUp","AudioVolumeMute"]) {
    assert.equal(keyToken({key}), null, key);
    assert.deepEqual(assignRemoteKey(normalizeRemoteState(null), "movies", key), {error:"reserved"});
  }
  for (const flags of [{ctrlKey:true},{metaKey:true},{altKey:true},{shiftKey:true},{isComposing:true},{keyCode:229}])
    assert.equal(keyToken({key:"m",...flags}), null);
  assert.equal(keyToken({key:"Unidentified",keyCode:175}), null);
  assert.equal(keyToken({key:"Dead",keyCode:192}), null);
  assert.equal(keyToken({key:"Unidentified",keyCode:0}), null);
  assert.equal(keyToken({key:"Unidentified",keyCode:9999}), "Code:9999");
  assert.equal(describeRemoteKey("Code:9999"), "#9999");
});

test("les libellés suivent la disposition du clavier et les fonctions absentes ne sont pas proposées", () => {
  assert.equal(keyToken({key:"m",code:"Semicolon"}), "Letter:m");
  assert.equal(keyToken({key:"/",code:"Slash"}), "Character:/");
  assert.equal(describeRemoteKey("Letter:m"), "M");
  assert.equal(describeRemoteKey("Character:/"), "/");
  assert.equal(remoteActions.some(([id]) => id === "pointer"), false);
  assert.deepEqual(assignRemoteKey(normalizeRemoteState(null), "pointer", "Letter:p"), {error:"reserved"});
});

test("les préférences invalides sont bornées, assainies et ne créent pas d’action en double", () => {
  const state = normalizeRemoteState({version:1,profile:"invalid",profiles:{keyboard:{
    up:["Letter:m","Letter:m","F5","ArrowUp"],down:["Letter:m"],movies:["invalid:token", "x".repeat(200)],
  }}});
  assert.equal(state.profile, "keyboard");
  const bindings = Object.values(state.profiles.keyboard).flat();
  assert.equal(bindings.length, new Set(bindings).size);
  assert.equal(bindings.includes("F5"), false);
  assert.equal(actionForKey(state, "Letter:m"), "up");
  assert.equal(Object.keys(state.profiles).length, 5);
});

test("la saisie et les contrôles natifs restent à leur propriétaire", () => {
  assert.equal(editingControl({closest: selector => selector.includes("contenteditable") ? {} : null}), true);
  assert.equal(editingControl({closest: () => null}), false);
  assert.equal(editingControl(null), false);
});

test("une touche que le téléviseur ne nomme pas arrive nommée aux écrans", () => {
  class Key extends Event {
    constructor(type, { key, keyCode = 0, repeat = false }) {
      super(type, { bubbles: true, cancelable: true });
      Object.assign(this, { key, keyCode, repeat });
    }
  }
  const doc = new EventTarget(), win = new EventTarget(), got = [];
  Object.assign(win, { KeyboardEvent: Key, Event });
  Object.assign(doc, { defaultView: win, querySelector: () => doc.settings || null, closest: () => null, matches: () => false });
  const remote = installRemoteControls({ document: doc, read: () => null, write: () => true, execute: () => true });
  for (const type of ["keydown", "keyup"]) doc.addEventListener(type, event => got.push([type, event.key]));
  const press = init => { doc.dispatchEvent(new Key("keydown", init)); doc.dispatchEvent(new Key("keyup", init)); return got.splice(0); };
  const right = [["keydown", "ArrowRight"], ["keyup", "ArrowRight"]];
  assert.deepEqual(press({ key: "ArrowRight", keyCode: 39 }), right);
  assert.deepEqual(press({ key: "Unidentified", keyCode: 39 }), right);
  // The page that sets the keys too: without its arrows nobody leaves it.
  doc.settings = {};
  assert.deepEqual(press({ key: "Unidentified", keyCode: 39 }), right);
  remote.dispose();
});

function remoteFixture(t, execute) {
  class Key extends Event {
    constructor(type, {key, code, repeat, shiftKey}) {
      super(type, {bubbles:true, cancelable:true});
      Object.assign(this, {key, code, repeat, shiftKey});
    }
  }
  const doc = new EventTarget(), win = new EventTarget();
  Object.assign(win, {KeyboardEvent:Key, Event});
  Object.assign(doc, {defaultView:win, querySelector:()=>null, closest:()=>null, matches:()=>true,
    isConnected:true, activeElement:doc, clicks:0, click:()=>doc.clicks++});
  const remote = installRemoteControls({document:doc, read:()=>null, write:()=>true, execute});
  t.after(() => remote.dispose());
  return {doc, remote, send:(type,key,flags={})=>doc.dispatchEvent(new Key(type,{key,...flags}))};
}

test("un OK réaffecté qui réveille seulement les commandes ne clique pas au relâchement", t => {
  const {doc, remote, send} = remoteFixture(t, ()=>true);
  assert.ok(remote.assign("select", "F2").saved);
  doc.addEventListener("keydown", event => { if (event.key === "Enter") event.preventDefault(); }, {once:true});
  send("keydown","F2");
  send("keyup","F2");
  assert.equal(doc.clicks, 0);
  send("keydown","F2");
  send("keyup","F2");
  assert.equal(doc.clicks, 1);
});

test("une touche relâchée sous Majuscule ne fait pas perdre l’appui suivant", t => {
  const actions = [];
  const {send} = remoteFixture(t, action=>{actions.push(action); return true;});
  send("keydown", "f", {code:"KeyF"});
  send("keyup", "F", {code:"KeyF", shiftKey:true});
  send("keydown", "f", {code:"KeyF"});
  send("keyup", "f", {code:"KeyF"});
  assert.deepEqual(actions, ["movies","movies"]);
});

test("maintenir Recherche ne remplit pas le champ qui vient de recevoir le focus", t => {
  const calls = [];
  const {doc,send} = remoteFixture(t, action=>{calls.push(action);return true;});
  assert.equal(send("keydown","/"),false);
  doc.closest = ()=>doc;
  assert.equal(send("keydown","/",{repeat:true}),false);
  assert.equal(send("keyup","/"),false);
  assert.equal(send("keydown","/"),true);
  assert.equal(send("keydown","/",{repeat:true}),true);
  assert.deepEqual(calls,["search"]);
});

test("une touche maintenue après détection ne valide pas le nouveau dialogue", t => {
  const {remote,send} = remoteFixture(t, ()=>true);
  const detected = [];
  remote.capture(event=>detected.push(event.token));
  assert.equal(send("keydown","Enter"),false);
  assert.equal(send("keydown","Enter",{repeat:true}),false);
  assert.equal(send("keyup","Enter"),false);
  assert.equal(send("keydown","Enter"),true);
  assert.deepEqual(detected,["Enter"]);
});
