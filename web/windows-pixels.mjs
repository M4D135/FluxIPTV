// Windows desktop only: the pictures of the pixel themes of the dock (DockSkins.swift), drawn on
// sixteen points a side and enlarged without smoothing. Cells: ink 1, paper 2, colour 3, light 4, shade 5.
const ink = 1, paper = 2, colour = 3, light = 4, shade = 5;
const beside = (x, y) => [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]].map(([a, b]) => a < 0 || b < 0 || a > 15 || b > 15 ? -1 : b * 16 + a);

function grid() {
  const cells = new Uint8Array(256), set = (x, y, value) => { if (x >= 0 && y >= 0 && x < 16 && y < 16) cells[y * 16 + x] = value; };
  const fill = (x, y, w, h, value) => { for (let b = y; b < y + h; b++) for (let a = x; a < x + w; a++) set(a, b, value); };
  return { cells, set, fill,
    frame(x, y, w, h, value) { fill(x, y, w, 1, value); fill(x, y + h - 1, w, 1, value); fill(x, y, 1, h, value); fill(x + w - 1, y, 1, h, value); },
    line(x0, y0, x1, y1, value) {
      const steps = Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)), round = v => Math.sign(v) * Math.round(Math.abs(v));
      for (let n = 0; n <= steps; n++) set(round(x0 + (x1 - x0) * n / steps), round(y0 + (y1 - y0) * n / steps), value);
    },
    edge(drawn) { for (let n = 0; n < 256; n++) if (drawn[n] && beside(n % 16, n >> 4).some(at => at < 0 || !drawn[at])) cells[n] = ink; } };
}
const pictures = {
  live(c) {
    c.line(4, 0, 7, 3, ink); c.line(11, 0, 8, 3, ink); c.frame(1, 4, 14, 11, ink); c.fill(2, 5, 12, 9, paper); c.frame(3, 6, 8, 7, ink); c.fill(4, 7, 6, 5, colour);
    c.set(4, 7, light); c.set(5, 7, light); c.set(4, 8, light); c.set(12, 7, ink); c.set(12, 9, ink); c.set(12, 11, shade); c.set(12, 12, shade);
    c.fill(3, 15, 2, 1, ink); c.fill(11, 15, 2, 1, ink);
  },
  movie(c) {
    c.frame(1, 1, 14, 4, ink);
    for (let y = 2; y < 4; y++) for (let x = 2; x < 14; x++) c.set(x, y, (x - y + 12) % 6 < 3 ? paper : ink);
    c.fill(1, 5, 2, 1, ink); c.frame(1, 6, 14, 9, ink); c.fill(2, 7, 12, 7, colour); c.fill(3, 8, 10, 1, paper);
    for (const y of [10, 12]) { c.fill(3, y, 4, 1, paper); c.fill(9, y, 4, 1, paper); }
  },
  series(c) {
    c.frame(5, 1, 10, 10, ink); c.fill(6, 2, 8, 8, shade); c.frame(3, 3, 10, 10, ink); c.fill(4, 4, 8, 8, paper); c.frame(1, 5, 10, 10, ink); c.fill(2, 6, 8, 8, colour);
    c.set(2, 6, light); c.set(3, 6, light); c.set(2, 7, light);
    c.set(5, 8, paper); c.fill(5, 9, 2, 1, paper); c.fill(5, 10, 3, 1, paper); c.fill(5, 11, 2, 1, paper); c.set(5, 12, paper);
  },
  search(c) {
    for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) { const d = Math.hypot(x - 6, y - 6); if (d <= 5.3) c.set(x, y, d > 3.9 ? ink : colour); }
    c.set(4, 3, light); c.set(3, 4, light); c.set(4, 4, light); c.set(5, 3, light);
    for (let n = 0; n < 5; n++) { c.set(10 + n, 10 + n, ink); c.set(11 + n, 10 + n, ink); c.set(10 + n, 11 + n, shade); }
  },
  favorites(c) {
    const points = Array.from({ length: 10 }, (_, n) => { const turn = -Math.PI / 2 + n * Math.PI / 5, r = n % 2 ? 3.1 : 7.6; return [7.5 + r * Math.cos(turn), 8.3 + r * Math.sin(turn)]; });
    const within = (x, y) => points.reduce((inside, [ax, ay], n) => { const [bx, by] = points[(n + 9) % 10]; return (ay > y) !== (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax ? !inside : inside; }, false);
    for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) if (within(x + .5, y + .5)) c.set(x, y, colour);
    c.edge(c.cells.slice());
    c.set(6, 6, light); c.set(7, 5, light); c.set(6, 7, light);
  },
  settings(c) {
    for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) {
      const dx = x - 7.5, dy = y - 7.5, d = Math.hypot(dx, dy);
      if (d <= (Math.cos(8 * Math.atan2(dy, dx)) > .25 ? 7.6 : 5.8) && d >= 2.3) c.set(x, y, paper);
    }
    c.edge(c.cells.slice());
    for (let n = 0; n < 256; n++) if (c.cells[n] === paper) { const sum = n % 16 + (n >> 4); if (sum > 17) c.cells[n] = shade; else if (sum < 11) c.cells[n] = light; }
  },
  folder(c) {
    c.frame(1, 3, 6, 3, ink); c.fill(2, 4, 4, 1, colour); c.frame(1, 5, 14, 10, ink); c.fill(2, 6, 12, 8, colour); c.fill(2, 6, 12, 1, light); c.fill(2, 13, 12, 1, shade);
  },
};
export function pixelCells(name) {
  const c = grid();
  pictures[name](c);
  return c.cells;
}
const white = [1, 1, 1], black = [0, 0, 0], mix = (a, b, t) => a.map((v, n) => v + (b[n] - v) * t), dark = (a, t) => mix(a, black, t), pale = (a, t) => mix(a, white, t);
const phosphor = [.25, 1, .42], blue = [0, .33, .67], orange = [1, .53, 0], night = [0, 0, .13];
/** The five colours of a picture in a theme: ink, paper, colour, light and shade. */
export function pixelPalette(theme, name, chosen) {
  if (theme === "phosphor") return chosen ? [black, dark(phosphor, .42), dark(phosphor, .72), pale(phosphor, .5), dark(phosphor, .6)]
    : [phosphor, dark(phosphor, .86), dark(phosphor, .32), pale(phosphor, .62), dark(phosphor, .58)];
  if (theme === "greenDesk") return chosen ? [white, black, white, black, white] : [black, white, black, white, black];
  if (theme === "fourColor") return chosen ? [white, night, blue, night, orange] : [night, white, orange, white, blue];
  if (theme === "eightColor") {
    const own = { movie: [.85, .55, .45], series: [.8, .7, .58], favorites: [.8, .7, .58], folder: [.8, .7, .58], settings: [.75, .75, .75] }[name] || [.4, .53, .73];
    return [black, [.86, .86, .86], own, white, [.48, .48, .48]];
  }
  const own = { live: [0, .5, .5], movie: [.5, 0, 0], series: [.5, 0, .5], search: [0, 1, 1], favorites: [1, 1, 0], folder: [1, 1, 0] }[name] || [.75, .75, .75];
  return [black, white, own, white, [.5, .5, .5]];
}
const drawn = new Map();
/** A picture on its tile: enlarged by whole points, a sixteenth of the side each. */
export function pixelIcon(name, theme, chosen, side) {
  const key = [name, theme, chosen].join();
  if (!drawn.has(key)) {
    const board = document.createElement("canvas"), pen = board.getContext("2d"), picture = pen.createImageData(16, 16), colours = pixelPalette(theme, name, chosen);
    board.width = board.height = 16;
    pixelCells(name).forEach((cell, n) => { if (cell) picture.data.set([...colours[cell - 1].map(v => Math.round(v * 255)), 255], n * 4); });
    pen.putImageData(picture, 0, 0);
    drawn.set(key, board);
  }
  const board = document.createElement("canvas"), dot = Math.max(1, Math.floor(side / 16));
  board.className = "bar-pixels";
  board.width = board.height = 16;
  board.getContext("2d").drawImage(drawn.get(key), 0, 0);
  board.style.width = board.style.height = dot * 16 + "px";
  board.style.setProperty("--dot", dot + "px");
  return board;
}
