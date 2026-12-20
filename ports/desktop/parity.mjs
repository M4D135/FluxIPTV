// Compare the packaged Windows app with the same demo used by CatalogUISmoke.swift.
// Use an isolated profile. No subscriber data or provider network requests are needed.
import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

export async function desktopParity(page, directory) {
  await mkdir(directory,{recursive:true});
  const errors=[];
  page.on("pageerror",error=>errors.push(error.message.slice(0,120)));
  const sizes={};
  const frame=async locator=>{
    const rect=await locator.boundingBox();
    assert.ok(rect,"expected visible frame");
    return [rect.x,rect.y,rect.width,rect.height].map(n=>Math.round(n*10)/10);
  };
  async function capture(name) {
    await page.mouse.move(0,0);
    await page.evaluate(async()=>{
      await document.fonts.ready;
      await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
    });
    await page.screenshot({path:path.join(directory,name+".png"),animations:"disabled"});
  }
  const first=page.locator('.media-grid [data-catalog-index="0"]');
  async function pick(options) {
    // As on the Mac, the right click of a title leads to the display of the catalogue.
    await first.click({button:"right"});
    await page.locator("#lists-dialog .catalog-presentation").click();
    for(const [key,value] of Object.entries(options)) {
      const row=page.locator('#message-dialog [data-choice="'+key+'"]');
      const control=row.getByRole("button",{name:new RegExp(" · "+value+"$")});
      await control.click();
      assert.equal(await control.getAttribute("aria-pressed"),"true");
    }
    await page.keyboard.press("Escape");
    await page.locator("#message-dialog").waitFor({state:"hidden"});
    await first.waitFor();
  }
  await page.setViewportSize({width:1366,height:768});
  await page.locator(".room-home .home-tile").first().waitFor();
  await capture("home");
  sizes.home=await frame(page.locator(".home-tile .sleeve").first());
  await page.locator("#dock [data-room=films]").click();
  await first.waitFor();
  await capture("catalog-dvd-vhs");
  sizes.film=await frame(first);
  await first.click();
  const cover=page.locator("#details .detail-poster .sleeve");
  await cover.waitFor();
  await capture("movie-detail");
  sizes.movieBox=await frame(cover);
  await page.getByRole("button",{name:"Retour au catalogue",exact:true}).click();
  for (const [look,label] of [["large","Grandes jaquettes"],["wide","Cartes larges"],["list","Liste"]]) {
    await pick({catalogLook:label});
    const grid=page.locator('.media-grid[data-look="'+look+'"]');
    await grid.waitFor();
    if (look!=="large") await first.locator(".poster-info").waitFor();
    sizes[look]=await frame(first);
    await capture("catalog-look-"+look);
  }
  await pick({catalogLook:"Jaquettes",sleeveNames:"Affichés",catalogSpacing:"Normal",catalogGrouping:"Année de sortie",catalogOrder:"Année de sortie"});
  await first.locator(".poster-info").waitFor();
  await capture("catalog-grouping-year");
  await page.locator('.sidebar .side-row').filter({hasText:"1994"}).click();
  await first.waitFor();
  // The name alone stands under a cover of the Mac: its year is read in the text above the grid.
  assert.ok(await first.locator(".poster-info").textContent().then(s=>s.includes("1994")));
  await pick({catalogGrouping:"Catégories du fournisseur",catalogOrder:"Liste du fournisseur",catalogSpacing:"Serré",sleeveNames:"Masqués"});
  await page.evaluate(()=>location.hash="series");
  await page.locator('.media-grid[data-look=sleeves] .media-item').first().waitFor();
  await capture("series");
  await first.click();
  const episodes=page.locator(".episode-list > button");
  await episodes.first().waitFor();
  await capture("series-seasons");
  sizes.seriesBox=await frame(page.locator("#details .series-cover"));
  // The player uses the sheet's thumbnails at the foot of the video, as on Mac and Apple TV.
  await episodes.first().click();
  const player=page.locator("#play-dialog"), banner=player.locator("#episode-panel");
  await page.waitForFunction(()=>document.getElementById("player").currentTime>0);
  await player.locator("#player").evaluate(video=>video.pause());
  const list=player.getByRole("button",{name:"Épisodes",exact:true});
  await list.click();
  const cards=banner.locator(".episode-card");
  await banner.locator(".episode-card[aria-current=true]:focus").waitFor();
  await page.keyboard.press("ArrowRight");
  assert.ok(await cards.nth(1).evaluate(card=>card===document.activeElement));
  await cards.first().locator("img").evaluate(img=>img.decode());
  const [x,y,w,h]=await frame(cards.first().locator(".episode-art"));
  assert.ok(Math.abs(x-57)<1 && Math.abs(y-537)<1 && Math.abs(w-238.5)<1 && Math.abs(h-134)<1,
    "Mac episode frame at 1366 × 768: "+[x,y,w,h]);
  await capture("keys-episode-banner");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowRight");
  await banner.locator('[data-season="2"][aria-pressed=true]').waitFor();
  await page.keyboard.press("ArrowDown");
  assert.ok(await cards.first().evaluate(card=>card===document.activeElement));
  await page.keyboard.press("Escape");
  assert.ok(await list.evaluate(button=>button===document.activeElement));
  assert.ok(await banner.isHidden() && await player.isVisible());
  // Another Escape leaves native fullscreen on Windows. Return closes playback.
  const previousCard = await episodes.first().elementHandle();
  await player.locator("[data-dismiss]").first().click();
  await player.waitFor({state:"hidden"});
  // The dialog's close event redraws the sheet on the next frame. Don't send
  // navigation keys to the previous season controls during that redraw.
  await page.waitForFunction(card => !card.isConnected, previousCard);
  await previousCard.dispose();
  await episodes.first().focus();
  await page.keyboard.press("ArrowRight");
  await page.locator(".episode-list > button:nth-child(2):focus").waitFor();
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Enter");
  await page.locator(".series-seasons [data-season='2'][aria-pressed=true]").waitFor();
  await page.keyboard.press("End");
  await page.locator(".episode-list > button:last-child:focus").waitFor();
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await page.locator(".series-preview button:focus").waitFor();
  await page.getByRole("button",{name:"Retour au catalogue",exact:true}).click();
  await page.evaluate(()=>location.hash="direct");
  await page.locator(".channels [data-catalog-index='14']").waitFor();
  await capture("catalog-tv");
  sizes.tv=await frame(first);
  const openGuide=page.locator(".open-guide"), guide=page.locator(".desktop-guide");
  const heldChannel=page.locator('.guide-row .guide-channel[aria-current="true"]:focus');
  await openGuide.focus();
  await page.keyboard.press("Enter");
  await heldChannel.waitFor();
  await capture("guide-tv");
  // From the name of a channel, the left arrow goes back to the column.
  await page.keyboard.press("ArrowLeft");
  await guide.waitFor({state:"detached"});
  await page.locator(".open-guide:focus").waitFor();
  // Measured by AppKit at 1366 × 768 with a bottom dock and vertical scrolling.
  const mac={tv:[280.5,101,207,148.5],movieBox:[740,27,377,528],seriesBox:[850,31,323.5,453.5]};
  console.log("Dock geometry "+JSON.stringify(sizes));
  for (const [name,box] of Object.entries(mac))
    assert.ok(sizes[name].every((v,n)=>Math.abs(v-box[n])<1),name+" "+JSON.stringify(sizes[name]));
  await first.focus();
  await page.keyboard.press("ArrowDown");
  await page.locator('[data-catalog-index="5"]:focus').waitFor();
  await page.keyboard.press("End");
  await page.locator('[data-catalog-index="23"]:focus').waitFor();
  await page.keyboard.press("g");
  await heldChannel.waitFor();
  await page.keyboard.press("ArrowUp");
  await page.waitForFunction(()=>document.activeElement?.matches(".guide-channel:not([aria-current=true])"));
  await page.keyboard.press("Escape");
  await guide.waitFor({state:"detached"});
  await page.locator('[data-catalog-index="23"]:focus').waitFor();
  for(const [width,height] of [[1024,640],[1920,1080],[1366,768]]) {
    await page.setViewportSize({width,height});
    await page.waitForFunction(()=>{
      const focus=document.querySelector(".media-item:focus");
      if (!focus) return false;
      const r=focus.getBoundingClientRect(), grid=focus.parentNode.getBoundingClientRect();
      return r.width>0 && r.left>=grid.left-1 && r.right<=grid.right+1 && r.bottom<=grid.bottom+1 && r.top>=grid.top-1;
    });
  }
  await page.locator(".catalog-axis").click();
  await page.locator('.media-grid[data-scroll-axis=horizontal]').waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Home");
  await page.locator('.media-grid [data-catalog-index="0"]:focus').waitFor();
  await page.locator(".catalog-axis").click();
  await first.click();
  await page.waitForFunction(()=>document.getElementById("player").currentTime>0.15);
  await capture("player-live");
  await page.locator(".play-actions").getByRole("button",{name:"Chaînes",exact:true}).click();
  await page.locator(".zapping-panel [aria-current]").waitFor();
  await capture("player-zapping");
  await page.keyboard.press("Escape");
  await page.locator("#player").focus();
  await page.keyboard.press("-");
  assert.equal(await page.locator("#player").evaluate(v=>v.volume),.9);
  await page.keyboard.press("m");
  assert.ok(await page.locator("#player").evaluate(v=>v.muted));
  await page.keyboard.press("PageDown");
  await page.waitForFunction(()=>document.querySelector("#play-title").textContent.includes("Panorama"));
  assert.ok(await page.locator("#player").evaluate(v=>v.muted));
  await page.keyboard.press("l");
  await page.locator(".player-tracks").waitFor({state:"attached"});
  await page.keyboard.press("Escape");
  await page.keyboard.press("o");
  await page.locator(".player-settings").waitFor();
  await capture("player-settings");
  await page.locator(".player-settings .sidebar").getByRole("button",{name:"Diagnostic",exact:true}).click();
  await page.locator(".player-settings .settings-panel").locator(".player-measures").waitFor();
  await capture("player-diagnostic");
  await page.keyboard.press("Escape");
  await page.locator("#play-dialog [data-dismiss]").first().click();
  await page.evaluate(()=>location.hash="reglages");
  await page.locator(".add-source").waitFor();
  await capture("settings-sources");
  await page.locator(".settings .sidebar").getByRole("button",{name:"Apparence",exact:true}).click();
  await page.locator('.settings [data-choice=catalogLook]').waitFor();
  await capture("settings-appearance");
  await page.locator(".settings .sidebar").getByRole("button",{name:"Bibliothèque",exact:true}).click();
  await capture("settings-library");
  await page.locator(".settings .sidebar").getByRole("button",{name:"Réseau",exact:true}).click();
  await page.locator(".network-profiles").getByRole("button",{name:"Connexion instable"}).click();
  await page.locator(".network-profiles [aria-pressed=true]").waitFor();
  await capture("settings-network");
  const prefs=await page.evaluate(()=>JSON.parse(localStorage.getItem("flux.web.preferences")));
  assert.deepEqual([prefs.cacheMS,prefs.timeout,prefs.stallTimeout,prefs.retries],[5000,40,30,3]);
  await writeFile(path.join(directory,"frames.json"),JSON.stringify(sizes,null,2));
  assert.deepEqual(errors,[]);
  console.log("Dock Windows: display, grouping, keyboard, resize, player and overlays passed");
}

// A reload cannot tell us whether the portable application keeps its data
// after exit. Supply a file from memory, then start a second process without it.
export async function desktopRestart(launch) {
  const playlist = '#EXTM3U\n#EXTINF:-1 tvg-type="movie" group-title="Films",Film de reprise\nhttps://fixture.invalid/movie.mp4\n';
  for (const first of [true, false]) {
    const app = await launch();
    try {
      const page = await app.firstWindow();
      page.setDefaultTimeout(15000);
      await page.route(/^https?:/, route => route.abort());
      if (first) {
        await page.locator(".welcome-load").click();
        await page.locator('[data-format="file"]').click();
        const remember = page.locator("#remember-source");
        assert.ok(await remember.isVisible() && await remember.isChecked());
        await page.locator("#playlist").setInputFiles({
          name:"reprise.m3u", mimeType:"audio/x-mpegurl", buffer:Buffer.from(playlist)
        });
        await page.locator("#connect").click();
      }
      await page.locator(".home-name").waitFor();
      if (first) {
        assert.ok(await page.evaluate(async () => {
          const {storePut,storePlayback} = await import("./desktop.mjs");
          return storePut("preferences",{cacheMS:5000, ficheFacts:"off"}) &&
            storePut("collections",{Favoris:["fixture"]}) &&
            storePlayback({fixture:{resumable:true}},{fixture:49});
        }));
      } else {
        assert.deepEqual(await page.evaluate(async () => {
          const {storeGet} = await import("./desktop.mjs");
          return [storeGet("preferences",{}).cacheMS, storeGet("collections",{}).Favoris, storeGet("progress",{}).fixture];
        }), [5000, ["fixture"], 49]);
        await page.locator("#dock [data-room=films]").click();
        await page.locator(".media-item").filter({hasText:"Film de reprise"}).first().waitFor();
      }
    } finally { await app.close(); }
  }
  console.log("Windows: M3U, favourites, settings and playback restored after exit.");
}

if (import.meta.main) {
  const { _electron }=await import("playwright-core");
  const { mkdtemp,rm }=await import("node:fs/promises");
  const { tmpdir }=await import("node:os");
  const profile=await mkdtemp(path.join(tmpdir(),"dock-display-"));
  let app;
  try {
    await desktopRestart(() => _electron.launch({executablePath:path.resolve(process.argv[2]),
      args:["--user-data-dir="+path.join(profile,"restart")]}));
    app=await _electron.launch({executablePath:path.resolve(process.argv[2]),
      args:["--user-data-dir="+profile,"--force-device-scale-factor=1","--autoplay-policy=no-user-gesture-required"]});
    const page=await app.firstWindow();
    page.setDefaultTimeout(12000);
    await page.locator(".welcome-load").waitFor();
    await page.evaluate(()=>localStorage.setItem("flux.web.preferences",JSON.stringify({
      interfaceLanguage:"fr",dock:"on",catalogScrollAxis:"vertical",ficheFacts:"off",trailers:"off"})));
    await page.reload();
    await page.locator(".welcome-load").waitFor();
    await page.evaluate(()=>location.hash="demo");
    await desktopParity(page,"out/parity");
  } finally {
    await app?.close();
    await rm(profile,{recursive:true,force:true,maxRetries:5,retryDelay:200});
  }
}
