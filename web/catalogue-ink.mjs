// Selected artwork only. Query the actual line boxes, not an estimate of
// the number of characters per line. Keep each grapheme (accents, emoji)
// together, including when a word straddles a light/dark edge.
const edge = [[0,.92],[.175,.92],[.198,0]];
const bands = [[0,.89],[.08,.89],[.135,.12],[.40,.12],[.57,.70],[.88,.89],[1,.89]];
const stops = list => list.map(([at,a]) => "rgba(18,23,32,"+a+") "+at*100+"%").join(",");
const shade = "linear-gradient(90deg,"+stops(edge)+"),linear-gradient(180deg,"+stops(bands)+")";
const linear = Array.from({length:256}, (_,i) => {
  const c = i/255;
  return c <= .04045 ? c/12.92 : ((c+.055)/1.055)**2.4;
});

// Draw the same centre crop and the same two veils as #wall, once per
// picture and viewport. Never read or copy the screen or the video.
function sampler(art, rect, rtl) {
  const board = document.createElement("canvas");
  const w = board.width = Math.min(800, Math.round(rect.width));
  const h = board.height = Math.max(1, Math.round(w * rect.height / rect.width));
  const ctx = board.getContext("2d", {willReadFrequently:true});
  const iw = art.naturalWidth || art.width, ih = art.naturalHeight || art.height;
  const scale = Math.max(w/iw,h/ih), dw = iw*scale, dh = ih*scale;
  ctx.fillStyle = "#11151a";
  ctx.fillRect(0,0,w,h);
  ctx.drawImage(art, (w-dw)/2, (h-dh)/2, dw, dh);
  ctx.globalCompositeOperation = "darken";
  for (const [gradient,list] of [[ctx.createLinearGradient(rtl?w:0,0,rtl?0:w,0),edge],
                                 [ctx.createLinearGradient(0,0,0,h),bands]]) {
    for (const [at,alpha] of list) gradient.addColorStop(at,"rgba(18,23,32,"+alpha+")");
    ctx.fillStyle = gradient;
    ctx.fillRect(0,0,w,h);
  }
  const pixels = ctx.getImageData(0,0,w,h).data;
  function light(x,y) {
    const i = 4*(Math.min(h-1,Math.max(0,Math.floor(y)))*w + Math.min(w-1,Math.max(0,Math.floor(x))));
    return .2126*linear[pixels[i]]+.7152*linear[pixels[i+1]]+.0722*linear[pixels[i+2]];
  }
  return box => {
    const x = (box.left+box.width/2-rect.left)*w/rect.width;
    const y = (box.top+box.height/2-rect.top)*h/rect.height;
    const dx = box.width*.27*w/rect.width, dy = box.height*.24*h/rect.height;
    const average = (light(x-dx,y-dy)+light(x+dx,y-dy)+light(x-dx,y+dy)+light(x+dx,y+dy)+2*light(x,y))/6;
    return average > .179; // Same black/white contrast crossover as SelectionInk.
  };
}

let segmenter;
function* letters(text) {
  if (typeof Intl.Segmenter === "function") {
    segmenter ||= new Intl.Segmenter(undefined,{granularity:"grapheme"});
    for (const entry of segmenter.segment(text)) yield entry.segment;
  } else {
    yield* text;
  }
}
function colour(banner, dark) {
  const mask = banner.getBoundingClientRect();
  const walker = document.createTreeWalker(banner,NodeFilter.SHOW_TEXT);
  const probe = document.createRange(), ranges = [];
  for (let node=walker.nextNode(); node; node=walker.nextNode()) {
    if (node.parentElement.closest(".symbol,.note,svg")) continue;
    const line = node.parentElement.getBoundingClientRect();
    if (line.bottom < mask.top || line.top > mask.bottom) continue;
    let offset = 0, active;
    for (const letter of letters(node.data)) {
      const start = offset;
      offset += letter.length;
      probe.setStart(node,start);
      probe.setEnd(node,offset);
      const box = probe.getBoundingClientRect();
      if (box.top >= mask.bottom) break;
      if (!box.width || box.bottom < mask.top || box.left > mask.right || box.right < mask.left) continue;
      if (dark(box)) {
        if (!active) {
          active = probe.cloneRange();
          ranges.push(active);
        } else active.setEnd(node,offset);
      } else active = null;
    }
  }
  // Highlights change only the ink. No layout changes or extra flex items.
  if (globalThis.CSS?.highlights && globalThis.Highlight) {
    CSS.highlights.set("catalog-ink",new Highlight(...ranges));
  } else {
    // Older Android WebViews: wrap just the contiguous dark runs.
    for (const range of ranges.reverse()) {
      const span = document.createElement("span");
      span.className = "dark-ink";
      range.surroundContents(span);
    }
  }
}
let cached, watched, observed, queued;
function updateInk() {
  queued = 0;
  const wall = document.querySelector("#wall"), art = wall.lastElementChild;
  const banner = document.querySelector(".catalog-banner");
  globalThis.CSS?.highlights?.delete("catalog-ink");
  if (banner) {
    for (const span of banner.querySelectorAll(".dark-ink")) {
      const parent = span.parentNode;
      span.replaceWith(span.firstChild);
      parent.normalize();
    }
  }
  if (watched !== banner) {
    observed?.disconnect();
    watched = banner;
    if (banner && globalThis.ResizeObserver) {
      observed = new ResizeObserver(schedule);
      observed.observe(banner);
    }
  }
  if (!banner || banner.hidden || !wall.classList.contains("title-wall") || wall.childElementCount !== 1 ||
      !art.matches("canvas,img") || (art.tagName==="IMG" && !art.naturalWidth)) {
    cached = null;
    wall.classList.remove("letter-ink");
    return;
  }
  const rect = wall.getBoundingClientRect(), rtl = document.documentElement.dir === "rtl";
  if (!rect.width || !rect.height) return;
  if (cached?.art !== art || cached.w !== rect.width || cached.h !== rect.height || cached.rtl !== rtl) {
    let dark;
    try { dark = sampler(art,rect,rtl); }
    catch { /* An opaque provider image keeps the protected white-on-dark fallback. */ }
    cached = {art, w:rect.width, h:rect.height, rtl, dark};
  }
  if (cached.dark) colour(banner,cached.dark);
  wall.classList.toggle("letter-ink",!!cached.dark);
}
function schedule() {
  if (!queued) queued = requestAnimationFrame(updateInk);
}
let watching = false;
export function watchCatalogueInk(wall) {
  if (!watching) {
    watching = true;
    wall.style.setProperty("--catalogue-shade",shade);
    // Windows replaces the canvas after a dwell and again at the end of the fade.
    new MutationObserver(schedule).observe(wall,{childList:true});
    wall.addEventListener("load",schedule,true);
    window.addEventListener("resize",schedule);
    document.addEventListener("scroll",event=>{
      if (event.target === watched) schedule();
    },true);
    document.fonts?.addEventListener?.("loadingdone",schedule);
  }
  schedule();
}
