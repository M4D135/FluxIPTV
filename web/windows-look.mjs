// Windows desktop only: what the sheet of styles cannot draw alone. boot.js loads this file
// before the application when the Electron bridge exists; Android TV and Linux never do.
import "./windows-symbols.mjs";
import "./windows-dock.mjs";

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
/** A picture filling a box, centred, as `scaledToFill`. */
function fill(draw, art, x, y, w, h) {
  const width = art.naturalWidth || art.width, height = art.naturalHeight || art.height;
  const scale = Math.max(w / width, h / height);
  draw.drawImage(art, x + (w - width * scale) / 2, y + (h - height * scale) / 2, width * scale, height * scale);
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
/** SelectionBackdropComposer.draw of the Mac application, without any shade (« Aucun »). */
function compose(art, wide) {
  const w = wide ? 1600 : 400, h = w * 9 / 16;
  const [board, draw] = canvas(w, h), tint = mean(art, .7);
  if (!wide) {
    const height = Math.max(1, Math.round(12 * art.naturalHeight / art.naturalWidth));
    const [tiny, pen] = canvas(12, height);
    pen.drawImage(art, 0, 0, 12, height);
    fill(draw, tiny, 0, 0, w, h);
    return board;
  }
  draw.drawImage(tint, 0, 0, w, h);
  const x = w * .3, tall = h * .84;
  const [layer, pen] = canvas(Math.round(w * .7), Math.round(tall));
  fill(pen, art, 0, 0, layer.width, layer.height);
  pen.globalCompositeOperation = "destination-in";
  for (const [fade, width, height] of [
    [pen.createLinearGradient(0, 0, w * .36, 0), layer.width, layer.height],
    [pen.createLinearGradient(0, tall, 0, tall - h * .36), layer.width, layer.height]]) {
    fade.addColorStop(0, "transparent"); fade.addColorStop(1, "#000");
    pen.fillStyle = fade;
    pen.fillRect(0, 0, width, height);
  }
  draw.drawImage(layer, x, 0);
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

globalThis.dockLook = {
  /** The picture of the selected title behind its catalogue, once the selection rests. */
  backdrop(wall, src, wide, still) {
    const request = (wanted.get(wall) || 0) + 1, key = (wide ? "wide " : "soft ") + src;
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
        const board = compose(art, wide);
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
