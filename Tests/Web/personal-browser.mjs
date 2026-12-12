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
await context.route("**/*",async route=>{
  const url=new URL(route.request().url());
  if(url.hostname!=="dock.test") return route.abort();
  const file=resolve(root,"."+decodeURIComponent(url.pathname==="/" ? "/index.html":url.pathname));
  if(!file.startsWith(root.endsWith(sep)?root:root+sep)) return route.abort();
  try {return await route.fulfill({status:200,body:await readFile(file),contentType:types[extname(file).slice(1)] || "application/octet-stream"});}
  catch{return route.fulfill({status:404,body:""});}
});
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
  await modal().getByLabel("Nouveau code parental (6 à 12 chiffres)").fill("318204");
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
  const fixture = ["#EXTM3U",...["HD","4K"].flatMap(quality=>['#EXTINF:-1 tvg-type="movie" group-title="Essais",Parcours (2024) '+quality,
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
  assert.deepEqual(errors,[]);
  console.log("Chrome · correction, dossier intelligent, profils isolés, refus enfant, PIN parent, regroupement des versions et lecture réelle du MP4 synthétique choisi.");

} catch(error) {
  console.error("Page errors",errors,"Location",new URL(page.url()).hash,"Main",(await page.locator("main").textContent()).slice(0,320),"Dialog",await page.locator("dialog[open]").allTextContents());
  throw error;
} finally { await browser.close(); }
