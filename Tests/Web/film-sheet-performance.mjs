import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve,extname,sep } from "node:path";
import { fileURLToPath } from "node:url";
import { fixtureBrowser } from "./remote-browser-smoke.mjs";
// FLUX_BASE_WEB points to the baseline's web/ folder, FLUX_CHROMIUM to the
// Chromium executable. Both checkouts run in fresh intercepted browser contexts.
if (!process.env.FLUX_BASE_WEB) throw new Error("FLUX_BASE_WEB must contain the baseline web directory");
const quality=process.env.FLUX_QUALITY_PRESET || "balanced";
if (!["fluid","balanced","quality"].includes(quality)) throw new Error("FLUX_QUALITY_PRESET must be fluid, balanced or quality");
const browser=await fixtureBrowser();
const roots={base:resolve(process.env.FLUX_BASE_WEB),branche:resolve(fileURLToPath(new URL("../../web",import.meta.url)))};
const n=Number(process.env.FLUX_CATALOG_SIZE || 60000), openings=Number(process.env.FLUX_SHEET_OPENINGS || 40);
const rows=JSON.stringify(Array.from({length:n},(_,i)=>({name:"Banc "+String(i+1).padStart(6,"0"),stream_id:i+1,container_extension:"mp4",category_id:"1",stream_icon:"https://dock.test/assets/demo/film-0.png"})));
const types={mjs:"text/javascript",js:"text/javascript",html:"text/html",css:"text/css",json:"application/json",svg:"image/svg+xml",png:"image/png"};
const pause=ms=>new Promise(r=>setTimeout(r,ms));
try{
  for(const [pass,mode] of (process.env.FLUX_SHEET_MODES || "base,branche,branche,base").split(",").entries()) {
    const context=await browser.newContext({locale:"fr-FR",viewport:{width:1280,height:720}});
    const root=roots[mode], page=await context.newPage(), requests={details:0}, errors=[];
    page.setDefaultTimeout(90000);page.on("pageerror",error=>errors.push(error.message));let heapAfterFirst,heapAfter20,challenging=false;
    await page.addInitScript(quality=>localStorage.setItem("flux.web.preferences",JSON.stringify({quality,ficheFacts:"off",trailers:"off",preview:"off"})),quality);
    await page.route("**/*",async route=>{
      const u=new URL(route.request().url()),action=u.searchParams.get("action");
      if(u.hostname==="media.test") {
        let body;
        if(!action) body=JSON.stringify({user_info:{auth:1,status:"Active"}});
        else if(action==="get_vod_streams") body=rows;
        else if(action.endsWith("_categories")) body=JSON.stringify([{category_id:"1",category_name:"Cinéma"}]);
        else if(action==="get_vod_info"){requests.details++;await pause(challenging && u.searchParams.get("vod_id")==="1" ? 160 : 20);body=JSON.stringify({info:{plot:"Synopsis synthétique "+u.searchParams.get("vod_id"),genre:"Fiction"}});}
        else body="[]";
        return route.fulfill({contentType:"application/json",headers:{"access-control-allow-origin":"*"},body}).catch(()=>{});
      }
      if(u.hostname!=="dock.test") return route.abort();
      const f=resolve(root,"."+decodeURIComponent(u.pathname==="/" ? "/index.html":u.pathname));if(!f.startsWith(root+sep)) return route.abort();
      try{return await route.fulfill({body:await readFile(f),contentType:types[extname(f).slice(1)] || "application/octet-stream"});}catch{return route.fulfill({status:404,body:""}).catch(()=>{});}
    });
    try {
      await page.goto("https://dock.test/?platform=web");await page.locator(".welcome-load").click();
      await page.locator('[data-format="xtream"]').click();
      await page.locator("#server").fill("https://media.test");await page.locator("#username").fill("fixture");await page.locator("#password").fill("fixture");
      await page.locator("#connect").click();await page.locator(".home-name").waitFor();
      await page.evaluate(()=>location.hash="films");await page.locator(".media-item").first().waitFor();
      await page.waitForFunction(()=>document.querySelectorAll(".media-item").length>=10);
      const graphics=await page.locator("body").evaluate(({dataset})=>({quality:dataset.quality,glass:dataset.glass,motion:dataset.motion}));
      const switchState=quality==="fluid" ? "off" : "on";
      assert.deepEqual(graphics,{quality,glass:switchState,motion:switchState});
      const summary=await page.locator(".title-block small").innerText();
      assert.equal(Number(summary.replace(/[\s\u00a0\u202f]/g,"").match(/^([0-9]+)/)?.[1]),n,summary);
      await page.waitForTimeout(500);
      const cdp=await context.newCDPSession(page);
      const heap=async()=>{await cdp.send("HeapProfiler.collectGarbage");return (await cdp.send("Runtime.getHeapUsage")).usedSize/1048576;};
      const h0=await heap(), data=[];
      for(let j=0;j<openings;j++){
        const index=j<3 ? 0 : (j%2 ? 1:0);
        const timing=await page.evaluate(async index=>{
          const raf=()=>new Promise(r=>requestAnimationFrame(r));
          const tile=document.querySelectorAll(".media-item")[index],expected=tile.getAttribute("aria-label") || tile.textContent.trim();
          const t0=performance.now();tile.click();
          const dialog=document.querySelector("#detail-dialog");let first=null,enriched=null,wrong=false;
          const id=Number(expected.match(/Banc\s+(\d+)/)?.[1]);
          for(let t=0;t<240 && (first===null || enriched===null);t++){
            await raf(); await raf();
            const title=dialog.querySelector(".detail-copy h1")?.textContent;
            if(title && title!==expected) wrong=true;
            const pic=dialog.querySelector(".detail-poster img");
            if(first===null && title===expected && pic?.complete && pic.naturalWidth>0) first=performance.now()-t0;
            const text=dialog.querySelector(".film-synopsis p")?.textContent || "";
            if(text && text!=="Synopsis synthétique "+id) wrong=true;
            if(enriched===null && text==="Synopsis synthétique "+id) enriched=performance.now()-t0;
          }
          if(first===null || enriched===null) throw Error("Fiche incomplète "+JSON.stringify({expected,first,enriched,title:dialog.querySelector("h1")?.textContent,synopsis:dialog.querySelector(".film-synopsis")?.textContent}));
          const tc=performance.now();dialog.querySelector(".detail-top button").click();await raf();await raf();
          return {first,enriched,close:performance.now()-tc,wrong};
        },index);
        data.push(timing);assert.equal(timing.wrong,false);
        if(j===0) heapAfterFirst=await heap();
        if(j===19) heapAfter20=await heap();
      }
      const hEnd=await heap();assert.deepEqual(errors,[]);
      const detailsInTimedPass=requests.details;
      challenging=true;
      await Promise.all([
        page.waitForRequest(request=>new URL(request.url()).searchParams.get("vod_id")==="1"),
        page.locator(".media-item").first().evaluate(tile=>tile.click())
      ]);
      await page.locator("#detail-dialog .detail-top button").first().evaluate(b=>b.click());
      await page.locator(".media-item").nth(1).evaluate(tile=>tile.click());
      await page.waitForTimeout(210);
      assert.equal(await page.locator("#detail-dialog .detail-copy h1").textContent(),"Banc 000002");
      assert.equal(await page.locator("#detail-dialog .film-synopsis p").textContent(),"Synopsis synthétique 2");
      await page.locator("#detail-dialog .detail-top button").first().evaluate(b=>b.click());
      const med=list=>[...list].sort((a,b)=>a-b)[Math.floor(list.length/2)];
      const result={mode,graphics,n,openings,pass:pass+1,cold:data[0],hot:data[1],alternate:Object.fromEntries(["first","enriched","close"].map(k=>[k,med(data.slice(3).map(v=>v[k]))])),heapBeforeMiB:h0,heapFirstMiB:heapAfterFirst,heap20MiB:heapAfter20,heapEndMiB:hEnd,detailsInTimedPass,correctAfterDelayedPreviousReply:true,errors};
      console.log(JSON.stringify(result));
    } catch (e) { console.error(mode,"main",(await page.locator("main").textContent()).slice(0,240),"dialogs",(await page.locator("dialog[open]").allTextContents()).map(s=>s.slice(0,180)), errors);throw e; }
    finally {await context.close();}
  }
}finally{await browser.close();}
