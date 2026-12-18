// Run with the Playwright installation of the desktop port. All requests are served from
// the checkout or rejected. No provider, credential, port or personal browser data is used.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { extname, resolve, sep } from "node:path";
const {chromium} = await import(process.env.PLAYWRIGHT_MODULE || "../../ports/desktop/node_modules/playwright-core/index.mjs");
const browser = await chromium.launch({executablePath:process.env.CHROME_BINARY,headless:true});
const context=await browser.newContext({locale:"fr-FR",viewport:{width:1600,height:1000}});
const root=fileURLToPath(new URL("../../web/",import.meta.url));
const types={mjs:"text/javascript",js:"text/javascript",json:"application/json",css:"text/css",html:"text/html",svg:"image/svg+xml",png:"image/png",mp4:"video/mp4"};
// Two real, local cuts with different timelines. Slow the movie and track clocks of
// the packaged silent ISO-BMFF fixture. Sample data and edit-list units are intact.
function timedFixture(source, slowdown) {
  const body=Buffer.from(source);
  function visit(from,to) {
    for(let i=from;i+8<=to;) {
      const length=body.readUInt32BE(i), type=body.toString("ascii",i+4,i+8);
      assert.ok(length>=8 && i+length<=to);
      if (["moov","trak","mdia"].includes(type)) visit(i+8,i+length);
      if (type==="mvhd" || type==="mdhd") {
        assert.equal(body[i+8],0);
        body.writeUInt32BE(Math.round(body.readUInt32BE(i+20)/slowdown),i+20);
      }
      i+=length;
    }
  }
  visit(0,body.length); return body;
}
await context.route("**/*",async route=>{
  const url=new URL(route.request().url());
  if(url.hostname!=="dock.test") return route.abort();
  if(url.pathname==="/qa-guide.xml") {
    const stamp=offset=>new Date(Date.now()+offset).toISOString().slice(0,19).replace(/[-T:]/g,"")+" +0000";
    return route.fulfill({contentType:"application/xml",body:'<tv><programme channel="qa" start="'+stamp(-3600000)+'" stop="'+stamp(-1800000)+'"><title>Émission de test</title></programme></tv>'});
  }
  const file=resolve(root,"."+decodeURIComponent(url.pathname==="/" ? "/index.html":url.pathname));
  if(!file.startsWith(root.endsWith(sep)?root:root+sep)) return route.abort();
  try {
    let body=await readFile(file);
    if(url.pathname==="/assets/cinema.mp4" && url.searchParams.has("edition")) body=timedFixture(body,url.searchParams.get("edition")==="4K" ? 20 : 40);
    if(extname(file)===".mp4") {
      const match=/^bytes=(\d+)-(\d*)$/.exec(route.request().headers().range || "");
      if(match) {
        const first=Number(match[1]),last=Math.min(body.length-1,Number(match[2] || (body.length-1)));
        return await route.fulfill({status:206,body:body.subarray(first,last+1),contentType:"video/mp4",headers:{"accept-ranges":"bytes","content-range":"bytes "+first+"-"+last+"/"+body.length}});
      }
    }
    return await route.fulfill({status:200,body,contentType:types[extname(file).slice(1)] || "application/octet-stream"});}
  catch{return route.fulfill({status:404,body:""});}
});
await context.addInitScript(()=>{ if(!localStorage.getItem("flux.web.preferences")) localStorage.setItem("flux.web.preferences",JSON.stringify({quality:"quality",glass:"on"})); });
const page=await context.newPage(), errors=[];
page.on("pageerror",error=>errors.push(error.message));
page.setDefaultTimeout(7500);
const btn=name=>page.getByRole("button",{name,exact:true}).last();
const modal=()=>page.locator("dialog.personal-dialog[open]").last();
const route=async hash=>{await page.evaluate(hash=>location.hash=hash,hash);};
async function profiles(){await route("reglages"); await btn("Profils").click(); await btn("Gérer les profils").click();}
try {
  await page.goto("https://dock.test/#demo"); await page.locator("body.room-home").waitFor();
  await route("films");
  await page.locator(".media-item").first().waitFor();
  await page.locator(".media-item").first().focus(); await page.keyboard.press("Enter");
  await btn("Options du titre").click();
  await modal().getByLabel("Titre corrigé").fill("Épreuve locale");
  await btn("Appliquer la correction").click();
  await page.getByRole("option",{name:"Épreuve locale",exact:true}).first().waitFor();
  await btn("Filtres de recherche").click();
  await modal().getByLabel("Texte",{exact:true}).fill("epreuve");
  await modal().getByLabel("Nom du dossier intelligent").fill("Un seul film");
  await btn("Enregistrer le dossier").click(); await modal().waitFor({state:"detached"}); await route("accueil");
  await page.getByRole("button",{name:"Un seul film",exact:true}).first().waitFor();
  await profiles();
  await modal().getByLabel("Nom du profil",{exact:true}).fill("Deuxième");
  await btn("Créer le profil").click();
  await modal().getByLabel("Profil",{exact:true}).selectOption({label:"Deuxième"});
  await btn("Ouvrir le profil").click();
  await page.waitForFunction(()=>JSON.parse(localStorage.getItem("dockiptv.personal-library.v1")).activeProfileID!=="principal");
  await page.locator("body.room-home").waitFor(); await route("films");
  await page.locator(".media-item").first().waitFor();
  assert.equal(await page.getByRole("option",{name:"Épreuve locale",exact:true}).count(),0);
  assert.equal(await page.getByRole("button",{name:"Un seul film",exact:true}).count(),0);
  await profiles();
  await modal().getByLabel("Profil",{exact:true}).selectOption({label:"Principal"});
  await btn("Ouvrir le profil").click();
  await page.waitForFunction(()=>JSON.parse(localStorage.getItem("dockiptv.personal-library.v1")).activeProfileID==="principal");
  await page.locator("body.room-home").waitFor(); await route("films");
  await page.getByRole("option",{name:"Épreuve locale",exact:true}).first().waitFor();
  await profiles();
  await modal().getByLabel("Nouveau code parental (4 à 12 chiffres)").fill("318204");
  await btn("Enregistrer le code parental").click();
  await page.waitForFunction(()=>!!localStorage.getItem("dockiptv.personal-library.v1.parent-lock") && !document.querySelector("dialog.personal-dialog[aria-busy]"));
  await modal().getByLabel("Nom du profil",{exact:true}).waitFor();
  await modal().getByLabel("Nom du profil",{exact:true}).fill("Junior");
  await modal().getByLabel("Type de profil",{exact:true}).selectOption("child");
  await btn("Créer le profil").click();
  await modal().getByLabel("Profil",{exact:true}).selectOption({label:"Junior"});
  await btn("Ouvrir le profil").click();
  await page.locator("body.room-home").waitFor(); await route("films");
  await page.getByText("Aucun titre",{exact:true}).waitFor();
  assert.equal(await page.locator(".media-item").count(),0);
  await profiles();
  await modal().getByLabel("Profil",{exact:true}).selectOption({label:"Principal"});
  await modal().getByLabel("Code parental",{exact:true}).fill("123456");
  await btn("Ouvrir le profil").click();
  await modal().getByRole("alert").filter({hasText:"Code parental incorrect."}).waitFor();
  await modal().getByLabel("Code parental",{exact:true}).fill("318204");
  await btn("Ouvrir le profil").click(); await page.locator("body.room-home").waitFor();
  await route("reglages"); await btn("Sources").click(); await page.locator(".add-source").click();
  await page.locator('[data-format="file"]').click();
  const fixture = ['#EXTM3U url-tvg="https://dock.test/qa-guide.xml"','#EXTINF:-1 tvg-type="live" tvg-id="qa" catchup="append" catchup-source="?archive={utc}" catchup-days="3" group-title="Essais",Chaîne de test','https://dock.test/assets/cinema.mp4?view=live',...["HD","4K"].flatMap(quality=>['#EXTINF:-1 tvg-type="movie" group-title="Essais",Parcours (2024) '+quality,
    "https://dock.test/assets/cinema.mp4?edition="+quality])].join("\n");
  await page.locator("#playlist").setInputFiles({name:"local-test.m3u",mimeType:"text/plain",buffer:Buffer.from(fixture)});
  await page.locator("#connect").click();
  await page.locator("#source-dialog").waitFor({state:"hidden"}); await page.locator("body.room-home").waitFor(); await route("films");
  await page.locator(".media-item").first().waitFor();
  assert.equal(await page.locator(".media-item").count(),1);
  await page.locator(".media-item").first().click();
  await btn("Options du titre").click();
  const version=modal().getByLabel("Version",{exact:true});
  const fourK=await version.locator("option").evaluateAll(options=>options.find(o=>o.textContent.includes("4K")).value);
  await version.selectOption(fourK); await btn("Employer cette version").click();
  await btn("Voir le film").click();
  await page.waitForFunction(()=>document.querySelector("#player")?.currentSrc.includes("edition=4K"));
  await page.waitForFunction(()=>document.querySelector("#player")?.currentTime > 0);
  // The bar of the player keeps to playing: « diag de lecture inutile » (David, 18/12).
  assert.equal(await page.locator(".play-actions").getByText("Diagnostic de lecture").count(),0);
  await btn("Minuterie").click();await modal().getByLabel("Durée (minutes)").fill("1");await btn("Arrêter après cette durée").click();
  await page.getByRole("button",{name:/^Minuterie ·/}).waitFor();await page.getByRole("button",{name:/^Minuterie ·/}).click();await btn("Annuler la minuterie").click();
  async function seekTo(seconds) {
    await page.locator("#player").evaluate((video,target)=>{video.pause();video.currentTime=target;},seconds);
    await page.waitForFunction(target=>{const video=document.querySelector("#player");return !video.seeking && Math.abs(video.currentTime-target)<1;},seconds);
  }
  async function chooseHD() {
    await page.locator(".media-item").first().click(); await btn("Options du titre").click();
    const version=modal().getByLabel("Version",{exact:true});
    const hd=await version.locator("option").evaluateAll(options=>options.find(o=>o.textContent.includes(" HD")).value);
    await version.selectOption(hd);await btn("Employer cette version").click();
    await btn("Voir le film").click();
  }
  await seekTo(48);
  // The settings tell the last playback once it is over.
  await route("reglages"); await page.locator(".settings .sidebar").getByRole("button",{name:"Diagnostic",exact:true}).click();
  await btn("Diagnostic de lecture").click();
  await modal().getByText("Résolution · 640 × 360",{exact:false}).or(modal().getByText(/^Résolution · [0-9]/)).first().waitFor();
  const download=page.waitForEvent("download");await btn("Exporter le diagnostic").click();
  const report=JSON.parse(await readFile(await (await download).path(),"utf8"));
  assert.equal(report.engine,"native");assert.ok(report.width>0);assert.ok(!JSON.stringify(report).includes("dock.test"));assert.ok(!JSON.stringify(report).includes("edition="));
  await modal().getByRole("button",{name:"Retour",exact:true}).click();
  await route("direct"); await page.locator(".media-item").first().waitFor();
  await route("films");await chooseHD();
  await page.waitForFunction(()=>{const video=document.querySelector("#player");return video.currentSrc.includes("edition=HD") && video.duration>200 && video.currentTime<5;});
  await seekTo(73);await route("direct"); await page.locator(".media-item").first().waitFor();
  await page.waitForFunction(()=>{
    const progress=Object.entries(JSON.parse(localStorage.getItem("flux.web.progress") || "{}"));
    return progress.some(([key,x])=>key.includes(":version-") && Math.abs(x-73)<2) && progress.some(([key,x])=>!key.includes(":version-") && Math.abs(x-48)<2);
  });
  await route("films");await page.locator(".media-item").first().click(); await btn("Voir le film").click();
  await page.locator("#resume-dialog[open]").getByRole("button",{name:/^Reprendre/}).click();
  await page.waitForFunction(()=>{const video=document.querySelector("#player");return video.currentSrc.includes("edition=HD") && video.currentTime>=72;});
  await route("direct");await page.locator(".media-item").first().click();await btn("Guide et replay").click();
  const glass=await page.evaluate(()=>{
    const surface=selector=>{const style=getComputedStyle(document.querySelector(selector));return {blur:style.backdropFilter,color:style.backgroundColor};};
    return {theme:document.body.dataset.theme,preset:document.body.dataset.quality,guide:surface(".personal-dialog[open]"),tray:surface(".play-tray")};
  });
  assert.equal(glass.theme,"glass");assert.equal(glass.preset,"quality");assert.match(glass.guide.blur,/blur\(/);assert.deepEqual(glass.guide,glass.tray);
  assert.match(glass.guide.color,/rgba\(.+, 0\.[0-9]+\)/);
  await btn("Revoir").click();
  await page.waitForFunction(()=>document.querySelector("#player")?.currentSrc.includes("archive=") && document.querySelector("#player")?.currentTime>0);
  await btn("Guide et replay").click();await page.waitForFunction(()=>document.querySelector("#player")?.currentSrc.includes("view=live") && !document.querySelector("#player").currentSrc.includes("archive="));
  await route("demo");await page.locator("body.room-home").waitFor();await route("series");await page.locator(".media-item").first().click();
  await page.locator(".episode-list button").first().click();await btn("Épisodes").click();
  const episodeButtons = page.locator(".episode-panel-row > button:first-child");
  const playingEpisode = episodeButtons.first();
  const nextEpisode = episodeButtons.nth(1);
  assert.equal(await playingEpisode.getAttribute("aria-current"), "true");
  await playingEpisode.focus();
  await page.keyboard.press("ArrowDown");
  await page.waitForFunction(() => document.querySelectorAll(".episode-panel-row > button:first-child")[1]?.matches(":focus"));
  const selection = await nextEpisode.evaluate(node => {
    const {outlineColor, outlineStyle, outlineWidth} = getComputedStyle(node);
    return {color: outlineColor, style: outlineStyle, width: parseFloat(outlineWidth)};
  });
  assert.equal(selection.color, "rgb(255, 51, 56)");
  assert.equal(selection.style, "solid");
  assert.ok(selection.width >= 2);
  assert.equal(await playingEpisode.getAttribute("aria-current"), "true");
  assert.equal(await nextEpisode.getAttribute("aria-current"), null);
  const marker = await playingEpisode.evaluate(node => ({
    border: getComputedStyle(node).borderTopColor,
    playIcon: getComputedStyle(node, "::after").borderLeftWidth
  }));
  assert.notEqual(marker.border, selection.color);
  assert.ok(parseFloat(marker.playIcon) > 0);
  await btn("Fermer la liste des épisodes").click();await btn("Minuterie").click();await btn("Arrêter après ces épisodes").click();
  await page.locator("#player").evaluate(v=>{v.currentTime=v.duration-.25;return v.play();});
  await page.locator("#play-dialog").waitFor({state:"hidden"});assert.equal(await page.locator("#next-episode:visible").count(),0);
  assert.deepEqual(errors,[]);
  console.log("Chrome · correction, dossier intelligent, profils isolés, refus enfant, PIN parent, regroupement des versions, lecture réelle des deux montages, conservation de leurs positions distinctes et reprise du second, diagnostic exporté, minuterie, replay XMLTV et retour au direct, verre du guide et du lecteur, cadre de focus rouge, arrêt à la fin de l’épisode.");

} catch(error) {
  console.error("Page errors",errors,"Location",new URL(page.url()).hash,"Main",(await page.locator("main").textContent()).slice(0,320),"Dialog",await page.locator("dialog[open]").allTextContents());
  throw error;
} finally { await browser.close(); }
