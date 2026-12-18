import test from "node:test";
import assert from "node:assert/strict";
import { breaksOf, capacity, fitted, heroLimit, heroScale, largest, length, magnifier, measures, shrink, spring } from "../../web/windows-loupe.mjs";
import { pixelCells } from "../../web/windows-pixels.mjs";

const tv = 768 / 1080, near = (value, wanted, by = .05) => assert(Math.abs(value - wanted) < by, `${value} ≠ ${wanted}`);

test("the dock of Windows has the measures of the Mac", () => {
  const m = measures({ tv });
  near(m.k, 1.35 * tv); near(m.tile, 50 * m.k); near(m.width, 74 * m.k); near(m.name, 18 * tv);
  near(length(m, 6, 0, false), (6 * 74 + 5 * 4 + 18) * m.k);
  const home = measures({ tv, hero: tv });
  near(home.tile, 96 * tv); near(home.width, 138 * tv); near(home.height, 150 * tv);
  assert.equal(largest("off", 1.42), 1); near(largest("normal", 1.42), 1 + .42 * 1.55); near(largest("maximum", 1.36), 1 + .36 * 2.7);
});

test("the magnifier holds the point under the pointer", () => {
  const bar = magnifier({ count: 8, cell: 70, spacing: 4, breaks: [6], gap: 12, maximum: 1.65 });
  near(bar.length, 8 * 70 + 7 * 4 + 12);
  assert.deepEqual(bar.layout(100, 0).scales, Array(8).fill(1));
  for (const pointer of [10, 35, 72, 111, 300, 455, 560]) {
    const { scales, offsets, leading, trailing } = bar.layout(pointer, 1), index = bar.index(pointer);
    assert(Math.max(...scales) <= 1.65 + 1e-9);
    near(trailing - leading, scales.reduce((sum, scale) => sum + 70 * (scale - 1), 0));
    // The cells never overlap, whatever their size.
    for (let n = 1; n < 8; n++) assert(bar.center(n) + offsets[n] - 35 * scales[n] >= bar.center(n - 1) + offsets[n - 1] + 35 * scales[n - 1] + 4 - 1e-6);
    if (pointer >= bar.start(index) && pointer <= bar.start(index) + 70) near(bar.center(index) + offsets[index] + (pointer - bar.center(index)) * scales[index], pointer);
  }
  assert.equal(bar.index(NaN), -1); assert.equal(bar.index(-20), 0); assert.equal(bar.index(9999), 7);
  assert.equal(bar.index(6 * 74 + 2), 5, "the room of the divider belongs to the icon before");
});

test("a spring reaches its target and rests there", () => {
  const s = spring(1, .3, .8); s.to(1.6);
  for (let n = 0; n < 240 && !s.still; n++) s.step(1 / 120);
  assert(s.still); assert.equal(s.value, 1.6);
  // One long step or many short ones: the same place.
  const a = spring(0, .4, .7), b = spring(0, .4, .7); a.to(1); b.to(1); a.step(.1); for (let n = 0; n < 10; n++) b.step(.01);
  near(a.value, b.value, 1e-6);
});

test("a full dock folds its shortcuts first, then its recent titles", () => {
  const make = (kind, count) => Array.from({ length: count }, (_, n) => ({ kind, n }));
  const groups = [make("destination", 6), [...make("recent", 3), ...make("shortcut", 8)], make("list", 2)];
  assert.deepEqual(fitted(groups, 30), { groups, hidden: [] });
  const tight = fitted(groups, 12);
  assert(tight.groups.flat().length <= 12);
  assert.equal(tight.groups[0].length, 6); assert.equal(tight.groups.flat().filter(entry => entry.kind === "more").length, 1);
  assert(tight.hidden.length && tight.hidden.every(entry => entry.kind === "shortcut"));
  assert.equal(tight.groups.flat().filter(entry => entry.kind === "recent").length, 0);
  const spared = fitted(groups, 12, true);
  assert.equal(spared.groups.flat().filter(entry => entry.kind === "recent").length, 3);
  assert.equal(spared.hidden.length + spared.groups.flat().length - 1, 19);
  assert.deepEqual(breaksOf(groups), [6, 17]); assert.deepEqual(breaksOf([[], make("list", 2), make("recent", 1)]), [2]);
});

test("the bar never outgrows its window", () => {
  for (const [width, height] of [[900, 560], [1000, 620], [1366, 768], [1920, 1080], [2560, 1080], [3840, 2160]]) {
    const tv = Math.min(width / 1920, height / 1080), room = width - 56 * tv;
    for (const breaks of [0, 2]) {
      const most = capacity(tv, room, breaks, false);
      for (const count of [6, 9, most]) assert(length(measures({ tv, shrink: shrink(tv, room, count, breaks, false) }), count, breaks, false) <= room + .01 || count > most);
      for (const zoom of ["off", "normal", "maximum"]) for (const count of [6, 9, 12]) {
        const m = measures({ tv, hero: heroScale({ tv, count, breaks, width: room, height: height - 44 * tv, zoom }) });
        if (m.k > .601 * tv) assert(length(m, count, breaks, false) <= room);
      }
    }
    assert(heroLimit({ tv, width: room, total: 20, more: false }) <= 12);
  }
});

test("the pixel pictures are sixteen points a side", () => {
  for (const name of ["live", "movie", "series", "search", "favorites", "settings", "folder"]) {
    const cells = pixelCells(name);
    assert.equal(cells.length, 256); assert(cells.some(Boolean) && cells.every(cell => cell <= 5), name);
  }
});
