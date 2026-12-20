// Feed extreme covers to the normal desktop and TV catalogues. Measure the
// rendered wall, so this also exercises CSS stacking, TV bundling and fades.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { extname,resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { fixtureBrowser } from "./remote-browser-smoke.mjs";
const browser=await fixtureBrowser(), root=fileURLToPath(new URL("../../web/",import.meta.url));
const types={mjs:"text/javascript",js:"text/javascript",html:"text/html",css:"text/css",json:"application/json",
  svg:"image/svg+xml",png:"image/png",jpg:"image/jpeg",woff2:"font/woff2"};
const colours=["ffffff","72ff00","badfff","080808"];
const capture=process.env.FLUX_CAPTURE_DIR;
try {
  for (const platform of ["windows","web","androidtv"]) {
    const page=await browser.newPage({locale:"fr-FR",viewport:{width:1366,height:768}});
    page.setDefaultTimeout(7500);
    await page.addInitScript(platform=>{
      if(platform==="androidtv") delete Object.hasOwn;
      if(platform==="windows") window.dockWindows={history:()=>({}), update:async()=>"aborted",
        onFullscreen(){},playback(){},toggleFullscreen(){},exitFullscreen(){}};
      localStorage.setItem("flux.web.preferences",JSON.stringify({
        quality:"quality",interfaceLanguage:"fr", ficheFacts:"off", trailers:"off",dock:"on"}));
    },platform);
    await page.route("**/*",async route=>{
      const url=new URL(route.request().url());
      if(url.hostname!=="dock.test") return route.abort();
      const colour=/^\/cover-([0-9a-f]{6})\.svg$/.exec(url.pathname)?.[1];
      if(colour) return route.fulfill({contentType:"image/svg+xml",body:
        '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="480"><rect width="100%" height="100%" fill="#'+colour+'"/></svg>'});
      const file=resolve(root,"."+(url.pathname==="/" ? "/index.html":url.pathname));
      if(!file.startsWith(root)) return route.abort();
      try {return await route.fulfill({body:await readFile(file),contentType:types[extname(file).slice(1)]||"application/octet-stream"});}
      catch {return route.fulfill({status:404,body:""});}
    });
    await page.goto("https://dock.test/?platform="+platform);
    await page.locator(".welcome-load").click();
    await page.locator('[data-format="file"]').click();
    const fixture=["#EXTM3U"];
    for(const [i,colour] of colours.entries()) {
      fixture.push('#EXTINF:-1 tvg-type="movie" tvg-logo="https://dock.test/cover-'+colour+'.svg" group-title="Cinéma",Les lumières du port '+(i+1),
        'https://dock.test/assets/cinema.mp4?id='+i);
    }
    await page.locator("#playlist").setInputFiles({name:"test.m3u",mimeType:"text/plain",buffer:Buffer.from(fixture.join("\n"))});
    await page.locator("#connect").click();
    await page.locator(".home-name").waitFor();
    await page.evaluate(()=>location.hash="films");
    for (const [i,colour] of colours.entries()) {
      await page.locator(".media-item").filter({hasText:"Les lumières du port "+(i+1)}).first().focus();
      await page.waitForFunction(colour=>{
        const wall=document.querySelector("#wall.title-wall");
        if(!wall || wall.children.length!==1) return false;
        const img=wall.firstElementChild;
        return img.tagName==="CANVAS" ? wall.dataset.backdrop.endsWith(colour+".svg") &&
          img.getAnimations().length===0 && img.getContext("2d").getImageData(20,20,1,1).data[0]===parseInt(colour.slice(0,2),16) :
          img.src?.endsWith(colour+".svg") && img.complete && img.naturalWidth;
      },colour);
      if(capture) await page.screenshot({path:resolve(capture,platform+"-"+colour+".png")});
      const css=await page.addStyleTag({content:"body > :not(#wall) {visibility:hidden!important}"});
      const png=await page.screenshot();
      await css.evaluate(node=>node.remove());
      const peaks=await page.evaluate(async data=>{
        const img=new Image();
        img.src="data:image/png;base64,"+data;
        await img.decode();
        const canvas=document.createElement("canvas");
        canvas.width=img.width;canvas.height=img.height;
        const pen=canvas.getContext("2d");
        pen.drawImage(img,0,0);
        return [[.1,.55],[.32,.14],[.65,.33],[.93,.08],[.5,.94],[.82,.60]].map(([x,y])=>
          Math.max(...pen.getImageData(x*img.width,y*img.height,1,1).data.slice(0,3)));
      },png.toString("base64"));
      console.log(platform,colour,peaks.join(" "));
      assert.ok(Math.max(...peaks.slice(0,5))<=88 && peaks[5]<=101);
      if(i===3) assert.ok(Math.min(...peaks)>=6);
    }
    await page.close();
  }
} finally { await browser.close(); }
