import assert from "node:assert/strict";
import test from "node:test";
import { androidUpdater, offeredLately, shouldOfferRelease, updateFailureText, updateStatusText } from "../../web/platform-update.mjs";

test("compares release numbers numerically, including rebuilds", () => {
  const installed = {version: "0.9.30", build: 72};
  for (const latest of [{version:"0.10.0", build:1}, {version:"1", build:0}, {version:"0.9.30", build:73}])
    assert.ok(shouldOfferRelease(installed, latest));
  for (const latest of [installed, {version:"0.9.30", build:71}, {version:"0.9.3", build:999}])
    assert.equal(shouldOfferRelease(installed, latest), false);
});

test("offers each release once, even on an application restart", () => {
  const installed = {version:"1", build:8};
  assert.equal(shouldOfferRelease(installed, {version:"1.0", build:9}, "1.0.0.9"), false);
  assert.ok(shouldOfferRelease(installed, {version:"1.0", build:10}, "1.0.0.9"));
});

test("ignores invalid manifests and invalid installed metadata", () => {
  const installed = {version:"0.9.30", build:72};
  for (const invalid of [null, {}, {version:"2.bad", build:1}, {version:"1..0", build:1},
    {version:"2", build:"1"}, {version:"2", build:-1}, {version:"2", build:1.5}, {version:"1234567890", build:2}]) {
    assert.equal(shouldOfferRelease(installed, invalid), false);
    assert.equal(shouldOfferRelease(invalid, installed), false);
  }
});

test("asks the Android application to update itself only where it listens", () => {
  const asked = [];
  const listening = androidUpdater((name, value) => {
    asked.push([name, JSON.parse(value)]);
    return JSON.stringify(JSON.parse(value).action === "status" ? {ok: true, state: "idle", received: 0, size: 0} : {ok: true});
  });
  assert.equal(typeof listening, "function");
  assert.deepEqual(listening({action: "start", version: "0.9.42", build: 84}), {ok: true});
  assert.deepEqual(asked, [["flux-android-update-v1", {action: "status"}],
    ["flux-android-update-v1", {action: "start", version: "0.9.42", build: 84}]]);
  // An edition for a store, an older application, a browser: the page keeps its link.
  for (const answer of ['{"ok":false}', "", null, "not json", "[]", '"ok"'])
    assert.equal(androidUpdater(() => answer), null);
  assert.equal(androidUpdater(() => { throw new Error("no prompt"); }), null);
});

test("says where the update of the Android application stands", () => {
  const downloading = "Téléchargement de la mise à jour…";
  assert.equal(updateStatusText({ok: true, state: "downloading", received: 0, size: 0}), downloading);
  assert.equal(updateStatusText({ok: true, state: "downloading"}), downloading);
  assert.match(updateStatusText({ok: true, state: "downloading", received: 21, size: 50}), /^Téléchargement de la mise à jour… 42\s?%$/);
  assert.match(updateStatusText({ok: true, state: "downloading", received: 80, size: 50}), /100\s?%$/);
  assert.match(updateStatusText({ok: true, state: "installing"}), /^Installation de la mise à jour… Dock IPTV se ferme/);
  assert.equal(updateStatusText({ok: true, state: "confirming"}), "Confirmez l’installation à l’écran.");
  assert.equal(updateStatusText({ok: true, state: "idle"}), "");
  for (const failed of [null, {}, {ok: false, state: "downloading"}, {ok: true, state: "failed"}, {ok: true, state: "else"}])
    assert.equal(updateStatusText(failed), "La mise à jour n’a pas pu être installée.");
});

test("after a question of Android, says to press the key again", () => {
  // The first time, Android asks whether the application may install applications: answering ends that
  // installation, and the page said it "could not be installed" to someone who had just allowed it.
  for (const failed of [null, {ok: true, state: "failed"}, {ok: false}])
    assert.match(updateStatusText(failed, true), /^La mise à jour n’est pas installée\. Si Android vient de vous demander .* pressez de nouveau « Mettre à jour »\.$/);
  // While it goes on, the page says where it stands, question or not.
  assert.equal(updateStatusText({ok: true, state: "confirming"}, true), "Confirmez l’installation à l’écran.");
  assert.match(updateStatusText({ok: true, state: "installing"}, true), /^Installation de la mise à jour…/);
  assert.equal(updateStatusText({ok: true, state: "idle"}, true), "");
});

test("says why Android or the site refused the update", () => {
  // « maj sur android probleme » (David, 9/12): « Application non installée », and no reason on the screen.
  const failed = more => ({ok: true, state: "failed", ...more});
  const megabyte = 1024 * 1024;
  // A device that is nearly full is told what it has and what the update needs.
  const full = updateStatusText(failed({reason: "storage", detail: "", free: 120 * megabyte, needed: 186 * megabyte}));
  assert.match(full, /^Il n’y a pas assez de place sur l’appareil pour installer la mise à jour\. Libérez de l’espace/);
  assert.match(full, /Place libre : 120\s?Mo\. Place nécessaire : environ 186\s?Mo\.$/);
  // Android's own refusal names no need: no figure is made up, and what it said is repeated.
  const android = updateStatusText(failed({reason: "storage", detail: "INSTALL_FAILED_INSUFFICIENT_STORAGE", free: 400 * megabyte}));
  assert.match(android, /^Il n’y a pas assez de place/);
  assert.doesNotMatch(android, /Place libre/);
  assert.match(android, /Détail : INSTALL_FAILED_INSUFFICIENT_STORAGE$/);
  assert.doesNotMatch(updateStatusText(failed({reason: "storage", free: 500 * megabyte, needed: 186 * megabyte})), /Place libre/);
  // Another signature: the same key will never do, the application says what will.
  const conflict = updateStatusText(failed({reason: "conflict", detail: "INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match"}));
  assert.match(conflict, /^Android refuse de remplacer la version installée .* flux\.estrasse\.fr\/tv/);
  assert.match(conflict, /Détail : INSTALL_FAILED_UPDATE_INCOMPATIBLE: signatures do not match$/);
  // The site did not give the package.
  for (const reason of ["network", "proof"])
    assert.match(updateStatusText(failed({reason, detail: "HTTP 404"})), /^Le téléchargement de la mise à jour a échoué\. .* Détail : HTTP 404$/);
  // A reason that has no sentence of its own keeps the plain one, with what was said.
  for (const reason of ["incompatible", "blocked", "invalid", "package", "unknown"])
    assert.equal(updateStatusText(failed({reason, detail: "INSTALL_FAILED_NO_MATCHING_ABIS"})),
      "La mise à jour n’a pas pu être installée. Détail : INSTALL_FAILED_NO_MATCHING_ABIS");
  assert.equal(updateStatusText(failed({reason: "unknown", detail: ""})), "La mise à jour n’a pas pu être installée.");
  // Given up by the owner or by Android (audit of 0.9.61, finding 1): a sentence of its own,
  // which is the advice to press the key again; a plain sentence for the rest.
  assert.match(updateStatusText(failed({reason: "aborted", detail: "INSTALL_FAILED_ABORTED"})),
    /^L’installation a été abandonnée\. Pressez de nouveau « Mettre à jour » pour la relancer\. Détail : INSTALL_FAILED_ABORTED$/);
  for (const reason of ["", "else", 7, undefined])
    assert.equal(updateStatusText(failed({reason, detail: "x"})), "La mise à jour n’a pas pu être installée.");
  // After a question of Android, a named reason still comes first; giving up says its own sentence.
  assert.match(updateStatusText(failed({reason: "storage"}), true), /^Il n’y a pas assez de place/);
  assert.match(updateStatusText(failed({reason: "conflict"}), true), /^Android refuse de remplacer/);
  assert.match(updateStatusText(failed({reason: "aborted", detail: "INSTALL_FAILED_ABORTED"}), true), /^L’installation a été abandonnée\./);
  for (const reason of ["unknown", "blocked"])
    assert.match(updateStatusText(failed({reason, detail: "INSTALL_FAILED_ABORTED"}), true), /^La mise à jour n’est pas installée\. Si Android vient/);
  // The detail is one short line, whatever was handed over.
  const long = updateStatusText(failed({reason: "unknown", detail: "  a\n\tb   " + "c".repeat(400)}));
  assert.match(long, /Détail : a b c+$/);
  assert.ok(long.length < 220);
  assert.equal(updateStatusText(failed({reason: "unknown", detail: {toString() { return "x"; }}})), "La mise à jour n’a pas pu être installée.");
  // Nothing to say of an update that goes on, or of no answer at all.
  for (const status of [null, {}, {ok: true, state: "downloading", reason: "storage"}, {ok: false, state: "failed", reason: "storage"}])
    assert.equal(updateFailureText(status), "");
});

test("a release put off is offered again half a day later", () => {
  // "Plus tard" is not never, and a television leaves its applications open (David's box, 2/12).
  const at = Date.UTC(2026, 11, 2, 20, 0), hour = 60 * 60 * 1000;
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 1), true);
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 11 * hour), true);
  assert.equal(offeredLately("0.9.44.86", "0.9.44.86", at, at + 12 * hour), false);
  // Another release, an offer of before this rule, a clock set back: offered now.
  assert.equal(offeredLately("0.9.45.87", "0.9.44.86", at, at + 1), false);
  for (const unknown of [NaN, undefined, null, "", at + hour])
    assert.equal(offeredLately("0.9.44.86", "0.9.44.86", Number(unknown === null || unknown === "" ? NaN : unknown), at), false, String(unknown));
});

test("un manifeste installé invalide ne reste pas en cache", async t => {
  const { installedRelease } = await import("../../web/platform-update.mjs?installed");
  let manifest={version:"bad"};
  const fetch=t.mock.method(globalThis,"fetch",async () => Response.json(manifest));
  await assert.rejects(installedRelease(),/release/);
  manifest={version:"1",build:1};
  assert.deepEqual(await installedRelease(),manifest);
  assert.deepEqual(await installedRelease(),manifest);
  assert.equal(fetch.mock.callCount(),2);
});

test("une vérification interrompue repart au retour et partage la lecture manuelle", async t => {
  const { checkPlatformUpdate } = await import("../../web/platform-update.mjs?return");
  globalThis.location=new URL("flux://app/index.html");
  t.after(()=>delete globalThis.location);
  let latest=null;
  const current={version:"1",build:1};
  const calls=[];
  t.mock.method(globalThis,"fetch",async url => {
    calls.push(url);
    return Response.json(url === "./version.json" ? current : latest);
  });
  await assert.rejects(checkPlatformUpdate(),/release/);
  latest=current;
  assert.equal(await checkPlatformUpdate(),"Dock IPTV est à jour.");
  assert.deepEqual(calls,["./version.json","https://flux.estrasse.fr/version.json","https://flux.estrasse.fr/version.json"]);
  await Promise.all([checkPlatformUpdate({manual:true}),checkPlatformUpdate({manual:true})]);
  assert.equal(calls.length,4);
});

test("une mise à jour retirée pendant la lecture ne réapparaît pas à la fermeture", async t => {
  const { getEventListeners } = await import("node:events");
  const { checkPlatformUpdate } = await import("../../web/platform-update.mjs?waiting");
  const player=Object.assign(new EventTarget(),{querySelector:()=>null});
  globalThis.location=new URL("flux://app/index.html");
  globalThis.document={querySelector:()=>player};
  t.after(()=>{delete globalThis.location;delete globalThis.document;});
  let build=2;
  t.mock.method(globalThis,"fetch",async url=>Response.json({version:"1",build:url==="./version.json"?1:build}));
  const first=checkPlatformUpdate();
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(getEventListeners(player,"close").length,1);
  build=1;
  assert.equal(await checkPlatformUpdate({manual:true}),"Dock IPTV est à jour.");
  assert.equal(getEventListeners(player,"close").length,0);
  assert.equal(await first,undefined);
});

test("une réponse d’installation Android incomplète rend les boutons et arrête le suivi", async t => {
  const {checkPlatformUpdate}=await import("../../web/platform-update.mjs?bridge");
  t.mock.timers.enable({apis:["setInterval"]});
  class Element extends EventTarget {
    children=[];
    append(...nodes){for(const node of nodes) {node.parentNode=this;this.children.push(node);}}
    setAttribute(k,v){this[k]=v;}
    showModal(){this.open=true;}
    focus(){document.activeElement=this;}
    remove(){this.open=false;}
    close(){this.dispatchEvent(new Event("close"));}
  }
  let started=false, polls=0;
  globalThis.location=new URL("https://appassets.androidplatform.net/index.html");
  globalThis.document={body:new Element(),querySelector:()=>null,createElement:()=>new Element(),createTextNode:textContent=>({textContent})};
  globalThis.window=Object.assign(new EventTarget(),{prompt:(_name,value)=>{
    const {action}=JSON.parse(value);
    if(action==="start") {started=true;return '{"ok":true}';}
    if(!started) return '{"ok":true,"state":"idle"}';
    polls++;
    return '{"ok":true}';
  }});
  t.after(()=>{delete globalThis.window;delete globalThis.location;delete globalThis.document;});
  let published=2;
  t.mock.method(globalThis,"fetch",async url=>Response.json({version:"1",build:url==="./version.json"?1:published}));
  await checkPlatformUpdate();
  const dialog=document.body.children[0], [update,later]=dialog.children[3].children;
  const back=(key,keyCode)=>window.dispatchEvent(Object.assign(
    new Event(key ? "keydown" : "flux-remote-back",{cancelable:true}),{key,keyCode}));
  assert.ok(back());
  assert.equal(dialog.children[5].href,"https://flux.estrasse.fr/tv");
  update.onclick();
  assert.ok(update.hidden && later.hidden);
  assert.equal(back(),false);
  for (const key of ["BrowserBack","GoBack","Escape"]) assert.equal(back(key),false);
  assert.equal(back("Unidentified",461),false);
  assert.ok(back("ArrowDown"));
  assert.equal(dialog.dispatchEvent(new Event("cancel",{cancelable:true})),false);
  t.mock.timers.tick(2000);
  assert.equal(polls,1);
  assert.equal(update.hidden,false);
  assert.equal(later.hidden,false);
  assert.equal(document.activeElement,update);
  assert.ok(back() && back("BrowserBack"));
  dialog.close();
  const {getEventListeners}=await import("node:events");
  for(const name of ["keydown","flux-remote-back"]) assert.equal(getEventListeners(window,name).length,0);
  started=false;
  await checkPlatformUpdate({manual:true});
  const installing=document.body.children[1];
  installing.children[3].children[0].onclick();
  published=1;
  await checkPlatformUpdate({manual:true});
  assert.ok(installing.open);
  t.mock.timers.tick(1000);
  assert.equal(installing.open,false);
  assert.equal(polls,2);
  for(const name of ["keydown","flux-remote-back"]) assert.equal(getEventListeners(window,name).length,0);
});

test("le retour au premier plan remplace une offre affichée et ferme une version retirée",async t=>{
  const {checkPlatformUpdate}=await import("../../web/platform-update.mjs?visible");
  let active,build=2;
  class Element extends EventTarget {
    children=[];
    append(...nodes){for(const node of nodes) {node.parentNode=this;this.children.push(node);}}
    setAttribute(k,v){this[k]=v;}
    showModal(){this.open=true;active=this;}
    querySelector(){return this.children.find(n=>n.id==="platform-update-title");}
    remove(){this.removed=true;}
    close(){this.open=false;active=null;this.dispatchEvent(new Event("close"));}
  }
  globalThis.location=new URL("flux://app/index.html");
  globalThis.document={body:new Element(),querySelector:()=>active,createElement:()=>new Element(),createTextNode:textContent=>({textContent})};
  t.after(()=>{delete globalThis.location;delete globalThis.document;});
  t.mock.method(globalThis,"fetch",async url=>Response.json({version:"1",build:url==="./version.json"?1:build}));
  await checkPlatformUpdate();
  const first=active;
  assert.equal(first.children[3].href,"https://flux.estrasse.fr/applications.html");
  await checkPlatformUpdate({manual:true});
  assert.equal(active,first);
  build=3;
  await checkPlatformUpdate({manual:true});
  assert.ok(first.removed && active.open);
  assert.equal(active.children[1].textContent,"Dock IPTV 1 (3)");
  build=1;
  assert.equal(await checkPlatformUpdate({manual:true}),"Dock IPTV est à jour.");
  assert.equal(active,null);
});
