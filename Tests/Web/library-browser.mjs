// Verify the rules and spoiler surfaces using the same installed browser as the other smoke tests.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { extname,resolve,sep } from "node:path";
import { fixtureBrowser } from "./remote-browser-smoke.mjs";
const browser=await fixtureBrowser(), context=await browser.newContext({locale:"fr-FR",viewport:{width:1600,height:1000}});
const root=resolve(fileURLToPath(new URL("../../web",import.meta.url)));
const types={mjs:"text/javascript",js:"text/javascript",html:"text/html",css:"text/css",json:"application/json",svg:"image/svg+xml",png:"image/png"};
const legacy=process.env.FLUX_QA_MODE==="androidtv";
if(legacy) await context.addInitScript(()=>{delete Object.hasOwn;});
const verifyGlass=!legacy || process.env.FLUX_QA_QUALITY==="quality";
if (verifyGlass) await context.addInitScript(()=>{
  if(!localStorage.getItem("flux.web.preferences")) localStorage.setItem("flux.web.preferences",JSON.stringify({quality:"quality"}));
});
const page=await context.newPage(),errors=[];
let loadedTVBundle=false;
let films=[1,2];
const episodes=[1,2].map(n=>({id:100+n,title:"Révélation "+n,season:1,episode_num:n,container_extension:"mp4",info:{plot:"Dénouement "+n,movie_image:"https://dock.test/secret-"+n+".png"}}));
await page.route("**/*",async route=>{
  const u=new URL(route.request().url()),action=u.searchParams.get("action");
  if(u.pathname==="/tv-compat.js") loadedTVBundle=true;
  if(u.hostname==="media.test" && u.pathname==="/player_api.php"){
    let data=[];
    if(!action) data={user_info:{auth:1,status:"Active"}};
    else if(action.endsWith("_categories")) data=[{category_id:"1",category_name:"Essai"}];
    else if(action==="get_vod_streams") data=films.map(n=>({stream_id:n,name:"Film "+n,category_id:"1",container_extension:"mp4"}));
    else if(action==="get_series") data=[{series_id:9,name:"Série témoin",category_id:"1"}];
    else if(action==="get_series_info") data={info:{name:"Série témoin"},episodes:{"1":episodes}};
    else if(action==="get_vod_info") data={info:{plot:"Synopsis synthétique"}};
    return route.fulfill({contentType:"application/json",headers:{"access-control-allow-origin":"*"},body:JSON.stringify(data)});
  }
  if(u.hostname==="media.test" && u.pathname.endsWith(".mp4")){
    const body=await readFile(resolve(root,"assets/series.mp4")),headers={"accept-ranges":"bytes","access-control-allow-origin":"*"};
    const range=/^bytes=(\d+)-(\d*)$/.exec(route.request().headers().range || "");
    if(!range) return route.fulfill({body,status:200,contentType:"video/mp4",headers});
    const from=Number(range[1]),to=Math.min(Number(range[2] || (body.length-1)),body.length-1);
    return route.fulfill({body:body.subarray(from,to+1),status:206,contentType:"video/mp4",headers:{...headers,"content-range":"bytes "+from+"-"+to+"/"+body.length}});
  }
  if(u.hostname!=="dock.test") return route.abort();
  const path=u.pathname.startsWith("/secret-") ? "/assets/demo/series.png" : u.pathname;
  const file=resolve(root,"."+decodeURIComponent(path==="/" ? "/index.html":path));
  if(!file.startsWith(root+sep)) return route.abort();
  try{return await route.fulfill({body:await readFile(file),contentType:types[extname(file).slice(1)] || "application/octet-stream"});}
  catch{return route.fulfill({body:"",status:404});}
});
page.on("pageerror",err=>errors.push(err.message));page.setDefaultTimeout(7500);
const btn=name=>page.getByRole("button",{name,exact:true}).last();
const modal=()=>page.locator("dialog.personal-dialog[open]").last();
const go=room=>page.evaluate(room=>location.hash=room,room);
const fan=page.locator(".dock-fan[open]");
let stage="source",fanChecked=false;
const material=element=>element.evaluate(node=>{
  const style=getComputedStyle(node);
  return {blur:style.backdropFilter,tint:style.backgroundColor,sheen:style.backgroundImage,shadow:style.boxShadow};
});
async function assertSolid(element) {
  const style=await material(element);
  assert.equal(style.blur,"none");assert.equal(style.tint,"rgb(16, 19, 26)");assert.equal(style.sheen,"none");
}
async function checkSystemComfort(row) {
  const cdp=await context.newCDPSession(page);
  try{
    for(const [name,value] of [["prefers-contrast","more"],["prefers-reduced-transparency","reduce"]]){
      await cdp.send("Emulation.setEmulatedMedia",{features:[{name,value}]});
      await page.waitForFunction(query=>matchMedia(query).matches && document.body.classList.contains("profile-contrast"),"("+name+": "+value+")");
      await assertSolid(row);await assertSolid(page.locator("#dock"));
      await cdp.send("Emulation.setEmulatedMedia",{features:[]});
      await page.waitForFunction(()=>!document.body.classList.contains("profile-contrast"));
    }
    assert.match((await material(row)).blur,/blur\(/);
  }finally{await cdp.detach();}
}
async function checkStudio() {
  stage="studio";
  await go("reglages"); await btn("Apparence").click(); await btn("Fonds").click();
  const studio=page.getByRole("dialog",{name:"Studio d’apparence"}),tabs=studio.locator(".studio-tabs"),scopes=studio.locator(".studio-scopes");
  const dock=await material(page.locator("#dock"));
  assert.match(dock.blur,/blur\(/);
  for(const control of [tabs,scopes,studio.locator(".studio-actions"),studio.locator('[data-choice="none"]')]){
    const style=await material(control);
    assert.equal(style.blur,dock.blur); assert.equal(style.tint,dock.tint);
    assert.match(style.sheen,/gradient/); assert.notEqual(style.shadow,"none");
  }
  assert.match(await studio.evaluate(node=>getComputedStyle(node).backgroundImage),/url\(/);
  const picture=studio.locator(".studio-choices img").first();
  await picture.evaluate(img=>img.decode()); assert.ok(await picture.evaluate(img=>img.naturalWidth>0));
  const selected=tabs.locator('[aria-pressed="true"]');
  assert.equal((await material(selected)).tint,"rgb(21, 98, 131)");
  const done=studio.getByRole("button",{name:"Terminé"});
  assert.equal((await material(done)).tint,"rgb(183, 231, 200)");
  await done.focus();
  assert.ok(await done.evaluate(node=>node===document.activeElement && getComputedStyle(node).outlineStyle==="solid" && getComputedStyle(node).outlineColor==="rgb(255, 51, 56)"));
  await page.keyboard.press("Enter");
  await studio.waitFor({state:"detached"});
}
async function checkFavorite() {
  stage="favori";
  await go("films");await page.getByRole("option",{name:"Film 1",exact:true}).click();
  const star=page.locator("#detail-dialog .favorite-control");await star.focus();await page.keyboard.down("Enter");
  try{
    const message=page.getByRole("status").filter({hasText:"Ajouté aux favoris"});
    await message.waitFor();
    const [feedback,dock]=await Promise.all([material(message),material(page.locator("#dock"))]);
    assert.equal(feedback.blur,dock.blur);assert.equal(feedback.tint,dock.tint);assert.match(feedback.sheen,/gradient/);
  }finally{await page.keyboard.up("Enter");}
  await btn("Retour au catalogue").click();
}
async function readFolder(expected) {
  stage="ouvrir dossier "+JSON.stringify(expected);
  await go("accueil");await page.locator("body.room-home").waitFor();
  // The dock is drawn again when its lists are read: no hand is faster than that.
  await page.waitForTimeout(200);
  await btn("Films à voir").or(btn("Autres")).first().waitFor();
  if (!await btn("Films à voir").count()) {await btn("Autres").focus();await page.keyboard.press("Enter");}
  await btn("Films à voir").focus();await page.keyboard.press("Enter");
  await fan.locator("button").first().waitFor();
  if(verifyGlass && !fanChecked && expected.length){
    const row=fan.locator(".dock-fan-item").filter({hasText:expected[0]}).first();
    const [tile,dock,background]=await Promise.all([material(row),material(page.locator("#dock")),fan.evaluate(node=>getComputedStyle(node,"::backdrop").backdropFilter)]);
    assert.match(dock.blur,/blur\(/); assert.equal(tile.blur,dock.blur);assert.equal(tile.tint,dock.tint);
    assert.match(tile.sheen,/gradient/);assert.notEqual(tile.shadow,"none");
    assert.equal(background,"none");assert.equal((await material(fan)).blur,"none");
    await row.focus(); assert.ok(await row.evaluate(node=>node===document.activeElement && getComputedStyle(node).outlineStyle==="solid"));
    await checkSystemComfort(row);
    fanChecked=true;
  }
  const members=(await fan.getByRole("button").allTextContents()).filter(s=>s.includes("Film ")).map(s=>s.trim());
  assert.deepEqual(members.sort(),expected); await page.keyboard.press("Escape");
}
async function endVideo(){
  await page.waitForFunction(()=>{const v=document.querySelector("#player");return v.readyState>=2 && v.duration>0;});
  await page.locator("#player").evaluate(v=>{v.currentTime=v.duration-.25;return v.play();});
  await page.waitForFunction(()=>document.querySelector("#player").ended);
}
try {
  await page.goto("https://dock.test/?platform="+(legacy ? "androidtv" : "web"));await page.locator(".welcome-load").click();await page.locator('[data-format="xtream"]').click();
  await page.locator("#server").fill("https://media.test");await page.locator("#username").fill("fixture");await page.locator("#password").fill("fixture");
  await page.locator("#source-options summary").click();await page.locator("#remember-source").check();await page.locator("#connect").click();await page.locator(".home-name").waitFor();
  await go("films");await btn("Filtres de recherche").focus();await page.keyboard.press("Enter");
  await modal().getByLabel("Visionnage",{exact:true}).selectOption("unseen");await modal().getByLabel("Nom du dossier intelligent").fill("Films à voir");
  await btn("Enregistrer le dossier").focus();await page.keyboard.press("Enter");await modal().waitFor({state:"detached"});
  await readFolder(["Film 1","Film 2"]);await page.reload();await page.locator(".home-name").waitFor();await readFolder(["Film 1","Film 2"]);
  await go("films");await btn("Sélection multiple").click();await page.getByRole("option",{name:"Film 1",exact:true}).click();
  await btn("Sélection multiple").click();await btn("Marquer comme vu").click();await modal().waitFor({state:"detached"});await readFolder(["Film 2"]);
  await go("films");await page.getByRole("option",{name:"Film 2",exact:true}).click();await btn("Voir le film").click();
  await endVideo();await page.keyboard.press("Escape");await page.locator("#play-dialog").waitFor({state:"hidden"});await go("accueil");
  await readFolder([]);films.push(3);await go("films");await btn("Actualiser").click();
  await page.getByRole("option",{name:"Film 3",exact:true}).waitFor();await readFolder(["Film 3"]);
  if(verifyGlass){await checkStudio();await checkFavorite();}
  stage="spoilers";
  await go("reglages");await btn("Profils").click();await btn("Gérer les profils").click();
  if(verifyGlass) await modal().getByLabel("Contraste renforcé").selectOption("on");
  await modal().getByLabel("Masquer les spoilers").selectOption("on");await btn("Enregistrer les préférences").click();
  if(verifyGlass){await page.waitForFunction(()=>document.body.classList.contains("profile-contrast"));await assertSolid(modal());}
  await modal().getByLabel("Masquer les spoilers").waitFor();await go("series");await page.locator(".media-item").first().click();
  const detail=page.locator("#detail-dialog"), rows=detail.locator(".episode-list button");
  await rows.nth(1).focus();assert.doesNotMatch(await detail.innerText(),/Révélation|Dénouement/);assert.equal(await detail.locator('img[src*="secret-"]').count(),0);
  await rows.first().focus();await page.keyboard.press("Enter");
  await page.waitForFunction(()=>document.querySelector("#player")?.currentTime>0);await page.locator("#player").evaluate(v=>v.pause());
  await btn("Épisodes").click();
  const panel=page.locator("#episode-panel");await panel.locator(".episode-panel-row button").first().waitFor();
  if(verifyGlass){await assertSolid(panel);await assertSolid(panel.locator(".episode-panel-row button").first());}
  assert.doesNotMatch(await panel.innerText(),/Révélation|Dénouement/);assert.equal(await panel.locator('img[src*="secret-"]').count(),0);
  const second=panel.locator(".episode-panel-row").nth(1);
  if (legacy) {
    const currentEpisode = panel.locator('[aria-current="true"]');
    await currentEpisode.focus();
    await page.locator("#player").evaluate(video => { video.playbackRate = 0.25; return video.play(); });
    await page.locator("#play-dialog.hide-controls").waitFor();
    await page.keyboard.press("ArrowDown");
    assert.ok(await second.locator("button").first().evaluate(button => button.matches(":focus")),
      "Une seule pression sur Bas doit sélectionner l’épisode suivant quand la barre est masquée.");
    assert.ok(await currentEpisode.evaluate(button => !button.matches(":focus")));
    await page.locator("#player").evaluate(video => { video.pause(); video.playbackRate = 1; });
  }
  await second.locator(".episode-panel-mark").click();await second.getByText("Révélation 2",{exact:true}).waitFor();
  assert.ok(await second.locator(".episode-panel-mark").evaluate(b=>b===document.activeElement));
  await second.locator(".episode-panel-mark").click();await second.locator("strong").filter({hasText:"Épisode 2"}).waitFor();
  assert.doesNotMatch(await second.innerText(),/Révélation/);
  await btn("Fermer la liste des épisodes").click();await endVideo();
  await page.locator("#next-episode:not([hidden])").waitFor();assert.equal(await page.locator("#next-episode-title").innerText(),"Épisode 2");
  await page.locator("#next-episode").getByRole("button",{name:"Annuler"}).click();
  await page.keyboard.press("Escape");await page.locator("#play-dialog").waitFor({state:"hidden"});
  await rows.nth(0).focus();await detail.getByRole("heading",{name:"Révélation 1",exact:true}).waitFor();
  await rows.nth(1).focus();
  await btn("Marquer comme vu").click();await detail.getByRole("heading",{name:"Révélation 2",exact:true}).waitFor();
  await btn("Marquer comme non vu").click();await detail.getByRole("heading",{name:"Épisode 2",exact:true}).waitFor();
  await btn("Révéler cet épisode").click();
  await detail.getByRole("heading",{name:"Révélation 2",exact:true}).waitFor();await detail.getByText("Dénouement 2",{exact:true}).waitFor();
  assert.ok(await detail.locator('img[src*="secret-2"]').count()>0);assert.deepEqual(errors,[]);
  assert.equal(loadedTVBundle,legacy);assert.equal(fanChecked,verifyGlass);
  if(verifyGlass) console.log("Qualité/Verre · éventail sans voile, message de favori, commandes et vignettes du studio, aperçu, couleur de validation et focus ; contraste du profil, contraste système et transparence réduite.");
  console.log((legacy ? "Chrome/bundle TV" : "Chrome")+" · dossier intelligent créé, relancé et réévalué après marque manuelle, fin de lecture et nouveau catalogue ; spoilers masqués sur fiche, vignettes, liste du lecteur et épisode suivant ; révélation volontaire vérifiée.");
} catch(error){console.error(stage,error.message?.slice(0,600),errors,await page.locator("#dock").innerText(),await page.evaluate(()=>JSON.parse(localStorage.getItem("dockiptv.personal-library.v1"))?.profiles?.[0]?.smartShelves?.map(x=>x.name)),new URL(page.url()).hash,await page.locator("#source-result").textContent(),(await page.locator("main").textContent()).slice(0,240),(await page.locator("dialog[open]").allTextContents()).map(s=>s.slice(0,380)));throw error;}
finally {await browser.close();}
