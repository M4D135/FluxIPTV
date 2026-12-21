import { _electron as electron } from "playwright-core";
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import path from "node:path";
import os from "node:os";
import { createServer } from "node:http";
import { remoteSettingsSmoke } from "../../Tests/Web/remote-browser-smoke.mjs";
const profile = await mkdtemp(path.join(os.tmpdir(), "flux-test-"));
const app = await electron.launch({
  chromiumSandbox: process.platform === "linux",
  executablePath: path.resolve(process.argv[2]),
  args: ["--user-data-dir=" + profile, "--autoplay-policy=no-user-gesture-required"]
});
let provider;
try {
  const page = await app.firstWindow();
  await page.locator(".welcome-load").waitFor();
  await page.evaluate(() => localStorage.setItem("flux.web.preferences", JSON.stringify({interfaceLanguage:"fr",ficheFacts:"off",trailers:"off"})));
  await page.reload();
  await page.locator(".welcome-load").waitFor();
  assert.equal(await page.evaluate(() => typeof window.require), "undefined");
  if (process.platform === "win32") {
    assert.equal(await page.evaluate(() => typeof window.dockWindows?.update), "function");
    const stored = await page.evaluate(async () => {
      const {storePut,storeGet,storePlayback} = await import("./desktop.mjs");
      localStorage.setItem("flux.web.progress",JSON.stringify({legacy:48}));
      const legacy = storeGet("progress",{}).legacy;
      const original=Storage.prototype.setItem;
      try {
        Storage.prototype.setItem=()=>{throw new DOMException("Quota","QuotaExceededError");};
        const blocked = !storePut("test-web-quota","refused");
        const kept = storePlayback({legacy:{resumable:true}},{legacy:legacy+5});
        return {legacy,blocked,kept};
      } finally { Storage.prototype.setItem=original; }
    });
    assert.deepEqual(stored,{legacy:48,blocked:true,kept:true});
    await page.reload();
    await page.locator(".welcome-load").waitFor();
    assert.equal(await page.evaluate(async () => (await import("./desktop.mjs")).storeGet("progress",{}).legacy),53);
    await page.evaluate(async () => (await import("./desktop.mjs")).storePlayback({},{}));
    const manifest="https://flux.estrasse.fr/version.json";
    await page.route(manifest,route=>route.fulfill({
      headers:{"access-control-allow-origin":"*"},json:{version:"99.0.0",build:999999}
    }));
    await page.evaluate(async()=>{await (await import("./platform-update.mjs")).checkPlatformUpdate({manual:true});});
    const offer=page.locator("dialog[aria-labelledby=platform-update-title]");
    await offer.getByRole("button",{name:"Mettre à jour",exact:true}).waitFor();
    assert.equal(await offer.locator("a").count(),0);
    await offer.getByRole("button",{name:"Plus tard",exact:true}).click();
    await page.unroute(manifest);
  }
  // Windows wears the dock of the Mac: its glass is a plate of its own behind the icons.
  assert(await page.locator(process.platform==="win32" ? "#dock .dock-plate" : "#dock").evaluate(dock => getComputedStyle(dock).backdropFilter !== "none"));
  if (process.platform==="win32") await page.locator("#dock.dock-bar [data-room=direct][aria-current]").waitFor();
  assert.equal(await page.locator("#wall").evaluate(wall => getComputedStyle(wall).filter), "none");
  assert.equal(await page.locator("body").getAttribute("data-focus-look"), "halo");
  const settingsLink = page.getByRole("link", {name:"Réglages", exact:true});
  assert.equal(await page.getByRole("button", {name:"Réglages", exact:true}).count(), 0);
  assert.equal(await settingsLink.count(), 1);
  await page.locator("#dock [data-room=direct]").focus();
  await page.keyboard.press("End");
  assert(await settingsLink.evaluate(link => document.activeElement === link));
  await page.keyboard.press("Enter");
  await page.getByRole("button", {name:"Dock", exact:true}).click();
  const toggle = page.getByRole("switch", {name:"Afficher le dock sur les écrans"});
  assert.equal(await toggle.isChecked(),process.platform==="win32");
  if (process.platform==="win32") {
    await toggle.uncheck();
    assert.equal(await page.locator("#dock").isVisible(), false);
  }
  await toggle.check();
  assert(await page.locator("#dock").isVisible());
  await page.locator(".dock-positions [data-position=top]").click();
  await page.getByRole("button", {name:"Dock par défaut"}).click();
  assert.equal(await page.locator("#dock").isVisible(),process.platform==="win32");
  await remoteSettingsSmoke(page, {prefix:process.platform});
  await page.evaluate(() => location.hash = "demo");
  await settingsLink.waitFor();
  assert.equal(await settingsLink.count(), 1);
  assert.equal(await page.getByRole("button", {name:"Réglages", exact:true}).count(), 0);
  await page.locator(".room-home #dock [data-room=films]").click();
  if (process.platform === "win32") {
    await page.locator(".sidebar").getByRole("button",{name:/À reprendre/}).waitFor();
    assert.equal(await page.locator(".open-guide").count(),0);
  }
  await page.locator(".media-grid .media-item").first().click();
  const star = page.locator("#detail-dialog .favorite-control");
  const assignment = page.locator("#lists-dialog");
  const favorite = assignment.getByRole("button", {name:"Favoris", exact:true});
  await star.click();
  await favorite.press("Enter");
  assert.equal(await favorite.getAttribute("aria-pressed"), "true");
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem("flux.web.collections")).Favoris.length), 1);
  await page.keyboard.press("Escape");
  await assignment.waitFor({state:"hidden"});
  await star.click();
  assert.equal(await favorite.getAttribute("aria-pressed"), "true");
  await favorite.click();
  const panel = await assignment.boundingBox();
  await page.mouse.click(panel.x / 2, panel.y + panel.height / 2);
  await assignment.waitFor({state:"hidden"});
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem("flux.web.collections")).Favoris.length), 0);
  assert.ok(await page.locator(".preview-actions .trailer-key").isDisabled());
  assert.equal(await page.locator(".film-preview video").count(),0);
  await page.getByRole("button", {name:"Retour au catalogue"}).click();
  await page.locator(".screen-navigation").getByRole("button", {name:"Accueil", exact:true}).click();
  await page.locator("#dock [data-room=direct]").click();
  if (process.platform === "win32") {
    await page.locator(".open-guide").click();
    const days=page.locator(".guide-days [data-day]");
    assert.ok(await days.count()>1);
    await days.nth(1).click();
    assert.equal(await days.nth(1).getAttribute("aria-pressed"),"true");
    assert.ok(await page.locator(".guide-row").count()>4);
    await page.keyboard.press("Escape");
    await page.locator(".desktop-guide").waitFor({state:"detached"});
  }
  await page.locator(".media-grid .media-item").first().click();
  await page.waitForFunction(() => {
    const video = document.querySelector("#player");
    return video?.currentTime > 0.25 && video.videoWidth > 0;
  });
  if (process.platform === "win32") {
    async function checkFull(expected) {
      await page.waitForFunction(value => document.querySelector("#play-dialog").classList.contains("native-fullscreen") === value,expected,{timeout:6000});
      assert.equal(await app.evaluate(({BrowserWindow}) => BrowserWindow.getAllWindows()[0].isFullScreen()),expected);
      assert.ok(await page.locator("#play-dialog").isVisible());
      assert.ok(await page.evaluate(() => {
        const dialog=document.querySelector("#play-dialog"), video=document.querySelector("#player");
        return dialog.clientWidth===innerWidth && dialog.clientHeight===innerHeight &&
          video.clientWidth===innerWidth && video.clientHeight===innerHeight &&
          dialog.scrollHeight===dialog.clientHeight && getComputedStyle(video).objectFit==="contain";
      }));
    }
    await checkFull(true);
    await page.keyboard.press("Escape");
    await checkFull(false);
    await page.locator("#player").focus();
    await page.keyboard.press("F11");
    await checkFull(true);
    await page.mouse.move(158,125);
    await page.getByRole("button",{name:"Quitter le plein écran",exact:true}).click();
    await checkFull(false);
    await page.locator("#player").dblclick();
    await checkFull(true);
    await page.locator(".play-actions").getByRole("button",{name:"Guide TV",exact:true}).click();
    await page.locator(".desktop-guide").waitFor();
    await page.keyboard.press("Escape");
    await page.locator(".desktop-guide").waitFor({state:"detached"});
    await checkFull(true);
    await page.locator("#play-dialog [data-dismiss]").first().click();
    await page.locator("#play-dialog").waitFor({state:"hidden"});
    await page.waitForFunction(() => !document.querySelector("#play-dialog").classList.contains("native-fullscreen"));
    assert.equal(await app.evaluate(({BrowserWindow})=>BrowserWindow.getAllWindows()[0].isFullScreen()),false);
    console.log("Fenêtre native, Échap, F11, bouton, double clic, retour et quota vérifiés");
  }
  if (process.platform === "win32") {
    // The settings of the Mac: the studio, the policy that comes with the application, and its links.
    const settingsPage = name => page.locator(".settings .sidebar").getByRole("button", {name, exact:true}).click();
    await page.evaluate(() => location.hash = "reglages");
    await settingsPage("Apparence");
    await page.locator(".settings .theme-studio").click();
    await page.locator(".desk-studio [data-item^='theme:']").first().waitFor();
    await page.locator(".desk-studio [data-item='shelf:art']").click();
    await page.locator(".desk-studio .studio-wall img").first().waitFor();
    await page.keyboard.press("Escape");
    await page.locator(".desk-studio").waitFor({state:"detached"});
    await app.evaluate(({shell}) => { globalThis.opened = []; shell.openExternal = async address => { globalThis.opened.push(address); }; });
    await page.evaluate(() => { dockWindows.openLink("file:///C:/Windows/System32/calc.exe"); dockWindows.openLink("https://exemple.invalid/"); });
    await settingsPage("Bibliothèque");
    await page.getByRole("button", {name:"Politique de confidentialité", exact:true}).click();
    await page.locator(".desk-policy h3").first().waitFor();
    await page.getByRole("link", {name:"Version en ligne", exact:true}).click();
    await page.keyboard.press("Escape");
    await page.locator(".desk-policy").waitFor({state:"detached"});
    assert.deepEqual(await app.evaluate(() => globalThis.opened), ["https://github.com/M4D135/FluxIPTV/blob/main/docs/CONFIDENTIALITE-WINDOWS.md"]);
  }
  // Serve the provider on the same isolated loopback fixture as the cover.
  // No CORS header on the API. Only the native desktop client can read it.
  const picture = await readFile(new URL("../../web/assets/flux.png", import.meta.url));
  const asked = [];
  let moved = 0;
  provider = createServer((request,response)=>{
    const url=new URL(request.url,"http://127.0.0.1");
    if (url.pathname==="/jaquette.png") return response.writeHead(200, {"content-type":"image/png"}).end(picture);
    if (url.pathname==="/outage/player_api.php")
      return response.writeHead(302,{Location:"/unavailable/player_api.php"}).end();
    if (url.pathname==="/unavailable/player_api.php" || url.pathname==="/partial/player_api.php") {
      if (url.pathname.startsWith("/partial/") && !url.searchParams.has("action"))
        return response.writeHead(200,{"Content-Type":"application/json"}).end(JSON.stringify({user_info:{auth:1}}));
      return response.writeHead(521,{"X-Dock-Redirect":"HTTPS"}).end("private-marker");
    }
    if (url.pathname==="/portal/player_api.php")
      return response.writeHead(302, {Location:"https://other.invalid/new/player_api.php"+url.search}).end();
    if (url.pathname==="/moved/player_api.php") {
      moved++;
      return response.writeHead(302, {Location:"/catalogue/player_api.php"}).end();
    }
    if (url.pathname!=="/catalogue/player_api.php" || request.method!=="GET") return response.writeHead(404).end();
    if (request.headers.cookie || request.headers.referer || url.searchParams.get("username")!=="fixture" ||
        url.searchParams.get("password")!=="fixture") return response.writeHead(403).end();
    asked.push(url.searchParams.get("action") || "account");
    const action=url.searchParams.get("action");
    let json=[];
    if (!action) json={user_info:{auth:1,status:"Active"}};
    else if(action.endsWith("_categories")) json=[{category_id:"1",category_name:"Validation"}];
    else if(action==="get_live_streams" && process.platform==="win32")
      json=[1,2].map(n=>({name:"Essai "+n,stream_id:n,category_id:"1"}));
    else if(action==="get_vod_streams") json=[{name:"Film de validation",stream_id:1,category_id:"1",container_extension:"mp4"}];
    else if(action==="get_vod_info") json={info:{plot:"Film de validation",trailer_url:"https://fixture.invalid/bande-annonce.mp4"}};
    response.writeHead(200, {"Content-Type":"application/json"}).end(JSON.stringify(json));
  });
  await new Promise(resolve => provider.listen(0, "127.0.0.1", resolve));
  const endpoint = `http://127.0.0.1:${provider.address().port}`;
  const address = endpoint + "/jaquette.png";
  if (process.platform === "win32") {
    assert.deepEqual(await page.evaluate(async address => [await dockWindows.pictures.missing([address]), await dockWindows.pictures.ahead(address)], address), [[address], "kept"]);
  }
  // Only a source that supplies a distinct trailer should enable the control.
  const trailer=await readFile(new URL("../../web/assets/series.mp4",import.meta.url));
  await page.route("https://fixture.invalid/bande-annonce.mp4", route=>route.fulfill({
    contentType:"video/mp4",headers:{"access-control-allow-origin":"*"},body:trailer
  }));
  await page.evaluate(()=>location.hash="reglages");
  await page.getByRole("button",{name:"Sources",exact:true}).click();
  await page.locator(".add-source").click();
  await page.locator('[data-format="xtream"]').click();
  await app.evaluate(({dialog})=>{
    globalThis.confirmations = [];
    dialog.showMessageBox = async (_window,options)=>{
      globalThis.confirmations.push([options.defaultId,options.cancelId,options.detail]);
      return {response:0};
    };
  });
  await page.locator("#server").fill(endpoint + "/portal");
  await page.locator("#username").fill("fixture");
  await page.locator("#password").fill("fixture");
  await page.locator("#connect").click();
  await page.locator("#source-result").filter({hasText:"[REDIRECTION]"}).waitFor();
  assert.doesNotMatch(await page.locator("#source-result").innerText(),/fixture|127\.0\.0\.1|player_api/);
  const prompts = await app.evaluate(()=>globalThis.confirmations);
  assert.equal(prompts.length,1);
  assert.deepEqual(prompts[0].slice(0,2),[0,0]);
  assert.ok(prompts[0][2].includes("https://other.invalid"));
  assert.doesNotMatch(prompts[0][2],/fixture|player_api|username=|password=/);
  assert.deepEqual(asked,[]);
  console.log("Diagnostic de redirection Xtream sans adresse ni identifiants vérifié");
  for (const [path, expected] of [
    ["/unavailable", "Vérification du compte impossible. Requête HTTP."],
    ["/outage", "Vérification du compte impossible. Redirection suivie vers HTTP."],
    ["/partial", "Compte vérifié. Catalogue indisponible. Requête HTTP."],
  ]) {
    await page.locator("#server").fill(endpoint + path);
    await page.locator("#connect").click();
    await page.locator("#source-result").filter({hasText:"HTTP 521"}).waitFor();
    assert.equal(await page.locator("#source-result").innerText(), "HTTP 521 · " + expected);
  }
  console.log("HTTP 521 à la vérification, après redirection et après acceptation du compte vérifiés");
  await page.locator("#server").fill(endpoint + "/moved");
  await page.locator("#connect").click();
  // Loading hides the form while the request is still in flight. Its close
  // and the return to Home mark the successful activation of the new source.
  await page.locator("#source-dialog[open]").waitFor({state:"detached"});
  if (process.platform === "win32") {
    // Change channels during playback. A single 521 must end the attempt, even
    // when the catalogue advertises a second format for the same channel.
    const streams = "**/live/fixture/fixture/**";
    const requests = [];
    let blocked = true;
    await page.route(streams, async route => {
      const file = new URL(route.request().url()).pathname.split("/").pop();
      const headers = {"access-control-allow-origin":"*", "cache-control":"no-store"};
      if (/^2\./.test(file)) {
        requests.push(file);
        if (blocked) return route.fulfill({status:521, headers, body:""});
      }
      const manifest = /^[12]\.m3u8$/.test(file);
      if (!manifest && !/^direct-[012]\.ts$/.test(file)) return route.abort();
      const asset = manifest ? "direct.m3u8" : file;
      const body = await readFile(new URL("../../web/assets/" + asset, import.meta.url));
      return route.fulfill({headers, body, contentType:manifest ? "application/vnd.apple.mpegurl" : "video/mp2t"});
    });
    const playing = () => page.waitForFunction(() => {
      const video = document.querySelector("#player");
      return video.currentTime > 0.15 && video.videoWidth > 0 && !video.paused;
    });
    await page.locator(".room-home #dock [data-room=direct]").click();
    await page.locator(".media-grid .media-item").first().click();
    await playing();
    await page.keyboard.press("PageDown");
    await page.locator("#player[data-failed=true]").waitFor({state:"attached",timeout:5000});
    assert.match(await page.locator("#play-status").innerText(), /HTTP 521/);
    assert.deepEqual(requests, ["2.m3u8"]);
    blocked = false;
    await page.locator("#play-dialog").getByRole("button",{name:"Réessayer",exact:true}).evaluate(button=>button.click());
    await playing();
    assert.deepEqual(requests, ["2.m3u8","2.m3u8"]);
    await page.locator("#play-dialog [data-dismiss]").first().click();
    await page.locator("#play-dialog").waitFor({state:"hidden"});
    await page.unroute(streams);
    await page.locator("#dock [data-room=films]").click();
    console.log("Zapping Windows, HTTP 521 affichée, une seule requête et reprise manuelle vérifiés");
  } else {
    await page.locator(".room-home #dock [data-room=films]").click();
  }
  await page.getByRole("option",{name:"Film de validation",exact:true}).click();
  await page.locator(".preview-actions .trailer-key").click();
  await page.waitForFunction(()=>{
    const video=document.querySelector(".film-preview video");
    return video?.currentSrc==="https://fixture.invalid/bande-annonce.mp4" && video.currentTime>0.2 && video.videoWidth>0;
  });
  assert.equal(asked[0],"account");
  assert.equal(moved,1);
  console.log("Redirection Xtream valide suivie une seule fois, adresse finale utilisée pour le catalogue");
  for (const action of ["get_live_streams","get_vod_streams","get_series","get_vod_info"]) assert.ok(asked.includes(action),action);
  provider.closeAllConnections();
  await new Promise(resolve => provider.close(resolve));
  provider = null;
  console.log("Connexion Xtream HTTP et fiche du film sans en-tête CORS vérifiées");
  if (process.platform === "win32") {
    assert.ok(await page.evaluate(async address => {
      const { keptPicture } = await import("./metadata.mjs"), shown = new Image();
      shown.src = keptPicture(address);
      await shown.decode();
      return shown.naturalWidth > 0 && shown.src.startsWith("flux://app/-/picture?u=");
    }, address));
    assert.ok((await page.evaluate(() => dockWindows.pictures.census())).count > 0);
    await page.evaluate(() => dockWindows.pictures.empty());
    assert.equal((await page.evaluate(() => dockWindows.pictures.census())).bytes, 0);
    console.log("Studio, confidentialité, liens et images gardées vérifiés");
  }
  // The player of YouTube plays in a page of this computer (trailer-page.cjs), which the sheet frames:
  // it must load at its address, under the policy of the page and the rules of Chromium on the
  // loopback. What YouTube answers is only told: it may refuse the machines of GitHub.
  const relay = await page.evaluate(() => fetch("-/trailer-page").then(answer => answer.text()));
  assert.match(relay, /^http:\/\/127\.0\.0\.1:\d+\/youtube\.html$/);
  await page.evaluate(address => {
    const frame = document.createElement("iframe");
    frame.id = "relay-test";
    frame.allow = "autoplay; encrypted-media";
    window.relayHeard = [];
    addEventListener("message", event => {
      if (event.source !== frame.contentWindow) return;
      try { const data = JSON.parse(event.data); relayHeard.push(data.event === "infoDelivery" ? "état " + data.info?.playerState : data.event); } catch {}
    });
    window.relayAsk = setInterval(() => frame.contentWindow?.postMessage('{"event":"listening","id":"smoke"}', new URL(address).origin), 500);
    frame.src = address + "?v=aMTvdZBfZf4&mute=1";
    document.body.append(frame);
  }, relay);
  const relayFrame = await (await page.waitForSelector("#relay-test")).contentFrame();
  await relayFrame.waitForFunction(() => document.querySelector("iframe")?.src.startsWith("https://www.youtube-nocookie.com/embed/aMTvdZBfZf4?"));
  assert.equal(relayFrame.url().split("?")[0], relay);
  await page.waitForFunction(() => relayHeard.some(said => said === "état 1" || said === "onError"), null, {timeout:15000}).catch(() => {});
  console.log("Page des bandes-annonces chargée à son adresse ; YouTube a répondu :", await page.evaluate(() => [...new Set(relayHeard)].join(", ") || "rien"));
  await page.evaluate(() => { clearInterval(relayAsk); document.querySelector("#relay-test").remove(); });
  console.log(process.platform, process.arch, "Dock, verre, direct HLS et bande-annonce synthétique distincte du film vérifiés");
} finally {
  provider?.closeAllConnections();
  provider?.close();
  try { await app.close(); } finally { await rm(profile, {recursive:true, force:true, maxRetries:5}); }
}
