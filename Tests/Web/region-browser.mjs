// The actual catalogue selector on startup through the module and TV bundle.
// The browser receives synthetic local files through interception only.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { extname,resolve,sep } from "node:path";
import { fileURLToPath } from "node:url";
import { fixtureBrowser } from "./remote-browser-smoke.mjs";
const browser=await fixtureBrowser(), root=fileURLToPath(new URL("../../web/",import.meta.url));
const types={mjs:"text/javascript",js:"text/javascript",html:"text/html",css:"text/css",json:"application/json",svg:"image/svg+xml",png:"image/png"};
const fixture=["#EXTM3U"];
for(const code of ["ES","IT","FR"]) for(const kind of ["movie","live"]) {
  fixture.push('#EXTINF:-1 tvg-type="'+kind+'" group-title="'+code+' - Essai",'+code+" - "+kind);
  fixture.push("https://dock.test/assets/cinema.mp4?id="+code+kind);
}
try {
  for(const platform of (process.env.FLUX_QA_MODE ? [process.env.FLUX_QA_MODE] : ["web","androidtv"])) {
    const context=await browser.newContext({locale:"fr-FR",viewport:{width:1280,height:720}});
    if(platform==="androidtv") await context.addInitScript(()=>{delete Object.hasOwn;});
    const page=await context.newPage(), requests=[], errors=[];
    page.setDefaultTimeout(7500);page.on("pageerror",err=>errors.push(err.message));
    await page.route("**/*",async route=>{
      const url=new URL(route.request().url());if(url.hostname!=="dock.test") return route.abort();
      requests.push(url.pathname);
      const file=resolve(root,"."+decodeURIComponent(url.pathname==="/" ? "/index.html":url.pathname));
      if(!file.startsWith(root.endsWith(sep) ? root : root+sep)) return route.abort();
      try { return await route.fulfill({body:await readFile(file),contentType:types[extname(file).slice(1)] || "application/octet-stream"}); }
      catch {return route.fulfill({status:404,body:""});}
    });
    try {
      await page.goto("https://dock.test/?platform="+platform);
      await page.locator(".welcome-load").click();await page.locator('[data-format="file"]').click();
      await page.locator("#playlist").setInputFiles({name:"langues.m3u",mimeType:"text/plain",buffer:Buffer.from(fixture.join("\n"))});
      await page.locator("#connect").click();await page.locator("#source-dialog").waitFor({state:"hidden"});await page.locator(".home-name").waitFor();
      for(const [room,label,all] of [["films","Rechercher une langue","Toutes les langues"],["direct","Rechercher un pays","Tous les pays"]]) {
        await page.evaluate(room=>location.hash=room,room);
        const region=page.locator("#main .region"), modal=page.locator("#message-dialog[open]"),search=modal.getByRole("searchbox",{name:label});
        if(room==="films") {
          await page.getByRole("option",{name:"ES - movie",exact:true}).focus();await page.keyboard.press("Enter");
          await page.locator("#detail-dialog .favorite-control").focus();await page.keyboard.down("Enter");
          await page.locator("#quick-favorite-status").waitFor();await page.keyboard.up("Enter");
          await page.keyboard.press("Escape");await page.locator("#detail-dialog").waitFor({state:"hidden"});
        }
        for(const [term,expected,final] of [["esp","ES",1],["ita","IT",2]]) {
          await region.focus();await page.keyboard.press("Enter");
          await search.fill(term);
          await page.keyboard.press("Escape");assert.ok(await modal.isVisible());
          const focused=await page.evaluate(()=>document.activeElement?.textContent);
          assert.match(focused,new RegExp("("+expected+"|"+term+")","i"));
          await page.keyboard.press("Enter");
          await modal.locator(".action-confirm").focus();await page.keyboard.press("Enter");
          await page.waitForFunction(count=>document.querySelectorAll(".media-item").length===count && document.activeElement?.classList.contains("region"),final);
        }
        await region.focus();await page.keyboard.press("Enter");
        const selected=modal.locator('[aria-pressed="true"]');
        assert.equal(await selected.count(),2);
        await search.fill("ita");assert.equal(await modal.locator(".assign-row:visible").count(),1);
        await search.fill("esp");await page.keyboard.press("ArrowDown");await page.keyboard.press("Enter");
        await modal.locator(".action-confirm").focus();await page.keyboard.press("Enter");
        await page.waitForFunction(()=>document.querySelectorAll(".media-item").length===1 && document.querySelector(".media-item").getAttribute("aria-label")?.startsWith("IT"));
        if (room==="films") {
          await page.locator(".sidebar .side-row.starred").focus();await page.keyboard.press("Enter");
          await page.getByRole("option",{name:"ES - movie",exact:true}).waitFor();
          await page.locator(".sidebar .side-row").filter({hasText:"Tous les films"}).focus();await page.keyboard.press("Enter");
          await page.getByRole("option",{name:"IT - movie",exact:true}).waitFor();
        }
        await region.focus();await page.keyboard.press("Enter");
        assert.equal(await modal.locator('[aria-pressed="true"]').count(),1);
        await search.fill("");await modal.getByRole("button",{name:all,exact:true}).focus();await page.keyboard.press("Enter");
        await modal.locator(".action-confirm").focus();await page.keyboard.press("Enter");
        await page.waitForFunction(()=>document.querySelectorAll(".media-item").length===3 && document.activeElement?.classList.contains("region"));
      }
      assert.equal(requests.includes("/tv-compat.js"),platform==="androidtv");assert.deepEqual(errors,[]);
      console.log(platform+" · recherche pays et langues, ES, ES+IT et IT seul, favori espagnol sous filtre italien, effacement, réouverture et retour du focus au clavier.");
    } catch (error) {console.error(platform,errors,new URL(page.url()).hash,(await page.locator("main").textContent()).slice(0,350),await page.locator("dialog[open]").allTextContents());throw error;} finally {await context.close();}
  }
} finally { await browser.close(); }
