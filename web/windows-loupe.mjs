// Windows desktop only: the numbers of the dock of the Mac application — its measures
// (FluxDockMetrics), its magnifier (FluxDockMagnifier), its springs and what it keeps when the
// room runs out (DockArrangement.fitted). Nothing here touches the page.
const within = (low, value, high) => Math.max(low, Math.min(high, value));

/** What a zoom adds to the largest size of an icon. */
export const zooms = { off: 0, light: 1, normal: 1.55, strong: 2.1, maximum: 2.7 };
export const largest = (zoom, base) => 1 + (base - 1) * (zooms[zoom] ?? zooms.normal);

/** `tv`: a point of the 1920 drawing on this window; `hero`: the size of the home bar, in the same
    points; `shrink`: what a long bar gives up under the other screens. */
export function measures({ tv, hero = 0, shrink = 1 }) {
  const k = hero ? within(.6 * tv, hero, 1.62 * tv) : 1.35 * tv * within(.82, shrink, 1);
  const name = Math.max((hero ? 15.5 : 11) * k, 18 * tv);
  const [width, height, spacing, pad, tile, glyph, corner, nameGap, radius, gap, growth, base] = hero
    ? [138 * k, 150 * k, 10, 20, 96, 44, 27, 11, 46, 22, 62, 1.36]
    : [74 * k, 72 * k + 8 * tv, 4, 9, 50, 25, 15, 5, 28, 12, 40, 1.42];
  const m = { hero: Boolean(hero), tv, k, name, width, height, base, spacing: spacing * k, pad: pad * k, tile: tile * k,
    glyph: glyph * k, corner: corner * k, nameGap: nameGap * k, radius: radius * k, gap: gap * k, growth: growth * k,
    rule: Math.max(1.5, 1.5 * k), edge: 10 * tv };
  m.tileCenter = (height - (m.tile + m.nameGap + name * 1.2)) / 2 + m.tile / 2;
  m.side = m.tile * .82;
  m.sideGap = Math.max(name * .72, m.side * .17);
  m.clearance = m.pad + Math.max(name, m.tile * .16);
  return m;
}
/** How long a bar is, its ends included. */
export function length(m, count, breaks, vertical) {
  return count * (vertical ? m.height : m.width) + Math.max(0, count - 1) * m.spacing + breaks * m.gap + m.pad * 2;
}
/** How many icons a bar holds at its smallest. */
export function capacity(tv, room, breaks, vertical) {
  const m = measures({ tv, shrink: .82 });
  return Math.max(0, Math.floor((room - m.pad * 2 - breaks * m.gap + m.spacing) / ((vertical ? m.height : m.width) + m.spacing)));
}
export function shrink(tv, room, count, breaks, vertical) {
  return within(.82, room / Math.max(1, length(measures({ tv }), count, breaks, vertical)), 1);
}
/** Under the name of the home screen: how far the icons rise at their largest, from the top of
    the room kept for them. */
export function nameBottom(m, zoom) {
  const reached = m.growth + m.pad + m.height - (m.height - (m.tileCenter - m.tile / 2)) * largest(zoom, m.base);
  return Math.min(m.growth - 18 * m.k, reached - 14 * m.k);
}
/** The size of the home bar: what `width` and `height` leave it, between .6 and 1.2. */
export function heroScale({ tv, count, breaks, width, height, zoom }) {
  const own = measures({ tv, hero: tv }), rise = (own.growth - 18 * own.k - nameBottom(own, zoom)) / tv;
  const natural = count * 138 + Math.max(0, count - 1) * 10 + breaks * 22 + 40;
  return tv * within(.6, Math.min((width / tv - 96) / (natural + 128), (height / tv - 120) / (620 + rise)), 1.2);
}
/** How many icons the home bar shows: twelve, and more when more recent titles were asked for. */
export function heroLimit({ tv, width, total, more }) {
  const row = scale => Math.max(6, Math.floor(((width / tv - 96) / scale - 128 - 40 - 44 + 10) / 148));
  const usual = Math.min(12, row(.88));
  return more ? Math.max(usual, Math.min(total, row(.66))) : usual;
}

/** Cells along an axis, with the room of a divider before those of `breaks`. */
export function magnifier({ count, cell, spacing, breaks = [], gap = 0, maximum = 1 }) {
  const pitch = cell + spacing, radius = pitch * 2.2;
  const start = index => index * pitch + breaks.filter(at => at <= index).length * gap;
  const center = index => start(index) + cell / 2;
  return {
    start, center, pitch,
    length: count ? count * cell + (count - 1) * spacing + breaks.length * gap : 0,
    /** The cell at a place of the bar at rest; between two, the one before. */
    index(at) {
      if (!count || !Number.isFinite(at)) return -1;
      let index = within(0, Math.floor(at / pitch), count - 1);
      while (index > 0 && start(index) > at) index--;
      return index;
    },
    /** The point under the pointer keeps its place: the cells before it move toward the start,
        those after it toward the end. */
    layout(pointer, intensity) {
      const strength = Math.min(1, intensity) * (maximum - 1);
      const scales = [], offsets = [], before = [];
      let total = 0;
      for (let index = 0; index < count; index++) {
        const distance = Math.abs(center(index) - pointer) / radius;
        scales.push(strength > 0 && distance < 1 ? 1 + strength * (Math.cos(distance * Math.PI) + 1) / 2 : 1);
        before.push(total);
        total += cell * (scales[index] - 1);
      }
      let anchor = total;
      for (let index = 0; index < count; index++) {
        if (pointer < start(index)) { anchor = before[index]; break; }
        if (pointer <= start(index) + cell) { anchor = before[index] + cell * (scales[index] - 1) * (pointer - start(index)) / cell; break; }
      }
      for (let index = 0; index < count; index++) offsets.push(before[index] + cell * (scales[index] - 1) / 2 - anchor);
      return { scales, offsets, leading: -anchor, trailing: total - anchor };
    },
  };
}

/** A value that goes to its target as a spring of SwiftUI does (`response`, `dampingFraction`). */
export function spring(value, response, damping) {
  const pull = 2 * Math.PI / response, swing = pull * Math.sqrt(1 - damping * damping), brake = damping * pull;
  let target = value, speed = 0;
  return {
    get value() { return value; },
    get target() { return target; },
    get still() { return value === target && !speed; },
    to(next) { target = next; },
    set(next) { value = target = next; speed = 0; },
    /** Shifts the value alone: its target stays. */
    push(by) { value += by; },
    step(seconds) {
      const away = value - target, fade = Math.exp(-brake * seconds);
      const sine = Math.sin(swing * seconds), cosine = Math.cos(swing * seconds), kick = (speed + brake * away) / swing;
      value = target + fade * (away * cosine + kick * sine);
      speed = fade * ((kick * swing - brake * away) * cosine - (away * swing + brake * kick) * sine);
      if (Math.abs(value - target) < 5e-4 && Math.abs(speed) < 5e-3) { value = target; speed = 0; }
    },
  };
}

/** What stays in a bar of `limit` icons. The destinations always do; the shortcuts fold first,
    then the recent titles, which leave for good unless they are spared. The folded ones are
    behind « Autres », an icon of its own. */
export function fitted(groups, limit, spared = false) {
  const all = groups.flat(), of = kind => all.filter(entry => entry.kind === kind).length;
  const destinations = of("destination"), shortcuts = of("shortcut"), recents = of("recent");
  const room = Math.max(limit, destinations + 1);
  if (all.length <= room) return { groups, hidden: [] };
  const dropped = spared ? 0 : Math.min(recents, all.length - room), overflow = all.length - dropped > room;
  let excess = overflow ? all.length - dropped - room + 1 : 0;
  const foldedShortcuts = Math.min(excess, shortcuts); excess -= foldedShortcuts;
  const foldedRecents = Math.min(excess, recents - dropped); excess -= foldedRecents;
  const keep = { shortcut: shortcuts - foldedShortcuts, recent: recents - dropped - foldedRecents,
    other: all.length - destinations - shortcuts - recents - excess };
  const shown = groups.map(() => []), hidden = [];
  let firstFolded = -1, lastShortcut = -1;
  groups.forEach((group, index) => {
    for (const entry of group) {
      const kind = entry.kind in keep ? entry.kind : "other";
      if (entry.kind === "destination" || keep[kind] > 0) {
        if (entry.kind !== "destination") keep[kind]--;
        if (kind === "shortcut") lastShortcut = index;
        shown[index].push(entry);
      } else if (kind !== "recent" || spared) {
        if (firstFolded < 0) firstFolded = index;
        hidden.push(entry);
      }
    }
  });
  const anchor = lastShortcut < 0 ? firstFolded : lastShortcut;
  if (overflow && anchor >= 0) shown[anchor].push({ kind: "more" });
  return { groups: shown, hidden };
}
/** The first icon of each group but the first: a divider stands before it. */
export function breaksOf(groups) {
  const breaks = [];
  let count = 0;
  for (const group of groups.filter(group => group.length)) { if (count) breaks.push(count); count += group.length; }
  return breaks;
}
