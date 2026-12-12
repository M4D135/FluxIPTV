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
let stage="source";
async function readFolder(expected) {
  stage="ouvrir dossier "+JSON.stringify(expected);
  await go("accueil");await page.locator("body.room-home").waitFor();
  await btn("Films à voir").or(btn("Autres")).first().waitFor();
  if (!await btn("Films à voir").count()) {await btn("Autres").focus();await page.keyboard.press("Enter");}
  await btn("Films à voir").focus();await page.keyboard.press("Enter");
  await fan.locator("button").first().waitFor();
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
  await page.getByRole("option",{name:"Film 3",exact:true}).waitFor();await readFolder(["Film 3"]);stage="spoilers";
  await go("reglages");await btn("Profils").click();await btn("Gérer les profils").click();
  await modal().getByLabel("Masquer les spoilers").selectOption("on");await btn("Enregistrer les préférences").click();
  await modal().getByLabel("Masquer les spoilers").waitFor();await go("series");await page.locator(".media-item").first().click();
  const detail=page.locator("#detail-dialog"), rows=detail.locator(".episode-list button");
  await rows.nth(1).focus();assert.doesNotMatch(await detail.innerText(),/Révélation|Dénouement/);assert.equal(await detail.locator('img[src*="secret-"]').count(),0);
  await rows.first().focus();await page.keyboard.press("Enter");
  await page.waitForFunction(()=>document.querySelector("#player")?.currentTime>0);await page.locator("#player").evaluate(v=>v.pause());
  await btn("Épisodes").click();
  const panel=page.locator("#episode-panel");await panel.locator(".episode-panel-row button").first().waitFor();
  assert.doesNotMatch(await panel.innerText(),/Révélation|Dénouement/);assert.equal(await panel.locator('img[src*="secret-"]').count(),0);
  const second=panel.locator(".episode-panel-row").nth(1);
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
  assert.equal(loadedTVBundle,legacy);
  console.log((legacy ? "Chrome/bundle TV" : "Chrome")+" · dossier intelligent créé, relancé et réévalué après marque manuelle, fin de lecture et nouveau catalogue ; spoilers masqués sur fiche, vignettes, liste du lecteur et épisode suivant ; révélation volontaire vérifiée.");
} catch(error){console.error(stage,error.message?.slice(0,600),errors,await page.locator("#dock").innerText(),await page.evaluate(()=>JSON.parse(localStorage.getItem("dockiptv.personal-library.v1"))?.profiles?.[0]?.smartShelves?.map(x=>x.name)),new URL(page.url()).hash,await page.locator("#source-result").textContent(),(await page.locator("main").textContent()).slice(0,240),(await page.locator("dialog[open]").allTextContents()).map(s=>s.slice(0,380)));throw error;}
finally {await browser.close();}
