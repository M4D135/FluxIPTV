// Windows desktop only: what the sheet of styles cannot draw alone. boot.js loads this file
// before the application when the Electron bridge exists; Android TV and Linux never do.
import "./windows-symbols.mjs";
import "./windows-dock.mjs";
import { deskStudio } from "./windows-studio.mjs";
import { coloursOf, rgb, scoped, shadeOf } from "./windows-colours.mjs";

const composed = new Map();
const wanted = new WeakMap();

function canvas(width, height) {
  const board = document.createElement("canvas");
  board.width = width; board.height = height;
  const draw = board.getContext("2d");
  draw.imageSmoothingEnabled = true;
  draw.imageSmoothingQuality = "high";
  return [board, draw];
}
/** A picture filling a box, centred across and from the top: faces are seldom at its foot. */
function fill(draw, art, x, y, w, h) {
  const width = art.naturalWidth || art.width, height = art.naturalHeight || art.height;
  const scale = Math.max(w / width, h / height);
  draw.drawImage(art, x + (w - width * scale) / 2, y, width * scale, height * scale);
}
/** The mean colour, halved down to one pixel. It is drawn and never read: a provider rarely
    lets a page read its pictures. */
function mean(art, keep) {
  let side = 64, [last, draw] = canvas(side, side);
  draw.drawImage(art, 0, 0, side, side);
  while (side > 1) {
    side /= 2;
    const [next, pen] = canvas(side, side);
    pen.drawImage(last, 0, 0, side, side);
    last = next; draw = pen;
  }
  draw.fillStyle = "rgba(0,0,0," + (1 - keep) + ")";
  draw.fillRect(0, 0, 1, 1);
  draw.globalCompositeOperation = "lighter";
  draw.fillStyle = "rgb(3,3,4)";
  draw.fillRect(0, 0, 1, 1);
  return last;
}
const svg = (name, set, ...inside) => {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name);
  for (const [key, value] of Object.entries(set)) node.setAttribute(key, value);
  node.append(...inside);
  return node;
};
const filters = new Map();
/** A filter that turns the brightness of a pixel into the opacity of the black laid over it. */
function darkness(name, part, rule) {
  const id = "shade-" + name + "-" + part;
  if (!filters.has(id)) {
    const steps = Array.from({ length: 65 }, (_, n) => rule(n / 64).toFixed(4)).join(" ");
    const art = svg("svg", { width: 0, height: 0, "aria-hidden": "true" }, svg("filter", { id, "color-interpolation-filters": "sRGB", x: 0, y: 0, width: 1, height: 1 },
      svg("feColorMatrix", { type: "matrix", values: "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 .2126 .7152 .0722 0 0" }),
      svg("feComponentTransfer", {}, svg("feFuncA", { type: "table", tableValues: steps }))));
    art.style.position = "absolute";
    document.body.append(art);
    filters.set(id, "url(#" + id + ")");
  }
  return filters.get(id);
}
/** The black of a part of the screen, as one pixel: from the mean of a few points of what is drawn
    there, raised halfway to the brightest of them. Drawn and never read, as the mean colour. */
function veil(board, [x, y, w, h], filter) {
  const [points, draw] = canvas(12, 6);
  draw.imageSmoothingQuality = "low";
  draw.drawImage(board, x, y, w, h, 0, 0, 12, 6);
  const [brightest, top] = canvas(1, 1), [light, pen] = canvas(1, 1);
  top.globalCompositeOperation = "lighten";
  for (let n = 0; n < 72; n++) top.drawImage(points, n % 12, Math.floor(n / 12), 1, 1, 0, 0, 1, 1);
  pen.drawImage(points, 0, 0, 1, 1);
  pen.globalAlpha = .5;
  pen.drawImage(brightest, 0, 0);
  const [black, last] = canvas(1, 1);
  last.filter = filter;
  last.drawImage(light, 0, 0);
  return black;
}
/** A veil laid over the whole board, then let go along a line. */
function lay(draw, w, h, black, [x0, y0, x1, y1], stops) {
  const [layer, pen] = canvas(w / 4, h / 4), fade = pen.createLinearGradient(x0 / 4, y0 / 4, x1 / 4, y1 / 4);
  if (black) pen.drawImage(black, 0, 0, layer.width, layer.height);
  for (const [at, part] of stops) fade.addColorStop(at, "rgba(0,0,0," + part + ")");
  pen.globalCompositeOperation = black ? "destination-in" : "source-over";
  pen.fillStyle = fade;
  pen.fillRect(0, 0, layer.width, layer.height);
  draw.drawImage(layer, 0, 0, w, h);
}
/** SelectionBackdropComposer.draw of the Mac application, darkened under what is read on it as the
    settings ask (« Image du titre »). */
function compose(art, wide, name) {
  const shade = shadeOf(name), w = wide ? 1600 : 400, h = w * 9 / 16;
  const [board, draw] = canvas(w, h), tint = mean(art, shade.tint);
  if (!wide) {
    const height = Math.max(1, Math.round(12 * art.naturalHeight / art.naturalWidth));
    const [tiny, pen] = canvas(12, height);
    pen.drawImage(art, 0, 0, 12, height);
    fill(draw, tiny, 0, 0, w, h);
    draw.globalAlpha = shade.spread;
    if (shade.spread) draw.drawImage(tint, 0, 0, w, h);
    draw.globalAlpha = 1;
  } else {
    draw.drawImage(tint, 0, 0, w, h);
    const tall = h * .84;
    const [layer, pen] = canvas(Math.round(w * .7), Math.round(tall));
    fill(pen, art, 0, 0, layer.width, layer.height);
    pen.globalCompositeOperation = "destination-in";
    for (const fade of [pen.createLinearGradient(0, 0, w * .36, 0), pen.createLinearGradient(0, tall, 0, tall - h * .36)]) {
      fade.addColorStop(0, "transparent"); fade.addColorStop(1, "#000");
      pen.fillStyle = fade;
      pen.fillRect(0, 0, layer.width, layer.height);
    }
    draw.drawImage(layer, w * .3, 0);
  }
  // Optional extra shade. The automatic contrast stays on the wall during fades.
  if (!shade.strength) return board;
  const side = veil(board, [w * .29, h * .17, w * .39, h * .25], darkness(name, "side", shade.side));
  const head = veil(board, [w * .29, h * .03, w * .71, h * .13], darkness(name, "head", shade.head));
  lay(draw, w, h, side, [0, 0, w * .86, 0], [[0, 1], [shade.hold, 1], [1, 0]]);
  lay(draw, w, h, head, [0, 0, 0, h * .26], [[0, 1], [.54, 1], [1, 0]]);
  lay(draw, w, h, null, [0, h, 0, h * .52], [[0, shade.foot], [1, 0]]);
  return board;
}
function show(wall, board, still) {
  if (wall.lastElementChild === board) return;
  const before = wall.lastElementChild;
  board.className = "selection-backdrop";
  wall.append(board);
  if (still || !before) { wall.replaceChildren(board); return; }
  board.animate([{opacity:0}, {opacity:1}], {duration:450, easing:"ease-in-out"}).finished
    .then(() => { if (wall.lastElementChild === board) wall.replaceChildren(board); }, () => {});
}

globalThis.dockStudio = deskStudio;
globalThis.dockLook = {
  /** The kind of title in front, whose colours the screens take; `app.mjs` says it. */
  kind: "live",
  shade: "none",
  /** The colours of the screen and the theme of its dock; gives the theme of its windows. */
  dress(prefs, theme) {
    const [wall, , accent, second] = coloursOf(prefs, this.kind), style = document.body.style, part = scoped(theme, prefs.themeScope);
    for (const [name, colour] of [["--cyan", accent], ["--violet", second], ["--wall", wall.map(value => value * .35)]]) style.setProperty(name, rgb(colour));
    this.shade = prefs.shade || "none";
    document.body.dataset.dockTheme = part.dock;
    document.body.dataset.glint = prefs.panelGlint || "glint";
    return part.windows;
  },
  /** The picture of the selected title behind its catalogue, once the selection rests. */
  backdrop(wall, src, wide, still) {
    const request = (wanted.get(wall) || 0) + 1, shade = this.shade, key = (wide ? "wide " : "soft ") + shade + " " + src;
    if (wall.dataset.backdrop === key) return;
    wall.dataset.backdrop = key;
    wanted.set(wall, request);
    const kept = composed.get(key);
    const first = !wall.querySelector(".selection-backdrop");
    if (kept) { show(wall, kept, still); return; }
    setTimeout(() => {
      if (request !== wanted.get(wall)) return;
      const art = new Image();
      art.referrerPolicy = "no-referrer";
      art.onload = () => {
        if (request !== wanted.get(wall)) return;
        const board = compose(art, wide, shade);
        composed.set(key, board);
        if (composed.size > 8) composed.delete(composed.keys().next().value);
        show(wall, board, still);
      };
      art.src = src;
    }, first ? 0 : 380);
  },
  /** Another picture takes the wall. */
  leave(wall) { wanted.set(wall, (wanted.get(wall) || 0) + 1); delete wall.dataset.backdrop; },
  /** DeskMiniMap: the parts of the screen, the one that holds the keyboard lit. */
  zones(parts) {
    const map = document.createElement("span");
    map.className = "desk-map";
    map.setAttribute("aria-hidden", "true");
    for (const part of parts) {
      const mark = document.createElement("i");
      mark.dataset.part = part;
      map.append(mark);
    }
    const key = document.createElement("b");
    key.textContent = "⇥";
    return [map, key];
  },
};

/** DeskPanelGlint: the column, or the line above the catalogue, shows by a thin edge that it holds the
    keyboard, with a glint that crosses it once as it is entered. The small map of the parts follows it.
    The pointer shows by itself where it is. */
let glint, keys = false, lit = "";
function light() {
  const on = keys ? document.activeElement : null;
  const part = !on ? "" : on.closest("#dock") ? "dock" : !on.closest(".workbench.catalog") ? ""
    : on.closest(".sidebar") ? "column" : on.closest(".catalog-top") ? "top" : on.closest(".grid-stage") ? "content" : "";
  for (const mark of document.querySelectorAll(".catalog-zones .desk-map > i")) mark.classList.toggle("lit", mark.dataset.part === part);
  const panel = part === "column" || part === "top" ? on.closest(".sidebar,.catalog-top") : null;
  if (panel ? glint?.parentElement !== panel : glint) {
    glint?.remove();
    glint = null;
  }
  if (panel && !glint) {
    const { width, height } = panel.getBoundingClientRect();
    glint = document.createElement("span");
    glint.className = "panel-glint";
    glint.dataset.part = part;
    glint.setAttribute("aria-hidden", "true");
    // Drawn again in the part it was in, it does not cross it a second time.
    glint.classList.toggle("entered", part !== lit);
    glint.style.setProperty("--band", Math.max(width, height) * .32 + "px");
    panel.append(glint);
  }
  lit = part;
}
addEventListener("keydown", () => { keys = true; }, true);
addEventListener("pointerdown", () => { keys = false; light(); }, true);
document.addEventListener("focusin", light);
document.addEventListener("focusout", event => { if (!event.relatedTarget) requestAnimationFrame(light); });
