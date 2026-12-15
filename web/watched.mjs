// The marks « vu » and « non vu » of a title, as the page keeps them (`viewed`). Pure, for the tests.

/** The badge of an episode, « S2 · E5 », only when the list gives both numbers: a list without
    them made « S1 · Eundefined » (audit of 0.9.61, finding 5). */
export function episodeCode(item) {
  const number = value => typeof value === "number" ? value :
    typeof value === "string" && /^\d+$/.test(value.trim()) ? Number(value) : NaN;
  const season = number(item?.season), episode = number(item?.episode);
  return Number.isInteger(season) && season >= 0 && season <= 10000 &&
    Number.isInteger(episode) && episode > 0 && episode <= 100000
    ? "S" + season + " · E" + episode : undefined;
}

// The progress map and the viewing history are written separately under quota.
export function positionFromHistory(entry) {
  if (!entry?.resumable || !Number.isFinite(entry.duration) || entry.duration > 604800 ||
      !Number.isFinite(entry.fraction) || entry.fraction <= 0 || entry.fraction >= 0.95) return;
  const seconds = Math.floor(entry.duration * entry.fraction + 1e-8);
  if (seconds >= 30 && entry.duration - seconds >= 30) return seconds;
}

/** What a title marked « vu » keeps: seen to its end, nothing to resume, and the place it was being
    watched at (`kept`), for « non vu » to give it back — one mark made by mistake destroyed it
    (audit of 0.9.61, finding 4). `legacy` is the place an older version kept apart, in seconds. */
export function watchedEntry(before, { code, seriesKey, legacy } = {}) {
  const seconds = Number(legacy ?? positionFromHistory(before));
  const oldSeconds = Number(before?.time);
  const kept = seconds >= 30 && seconds <= 604800 ? { time: seconds, ...(before?.fraction != null ? { fraction: before.fraction } : {}) }
    : before?.resumable && oldSeconds >= 30 && oldSeconds <= 604800 ? { time: oldSeconds, fraction: before.fraction }
    : before?.kept;
  return { ...before, seriesKey: seriesKey ?? before?.seriesKey, code: code || before?.code, completed: true, resumable: false,
    fraction: 1, time: before?.time || 0, ...(kept ? { kept } : {}) };
}

/** What a title marked « non vu » becomes: to resume where it was, when a place was kept; else nothing. */
export function unwatchedEntry(before) {
  if (!(before?.kept?.time >= 30)) return undefined;
  const { kept, ...rest } = before;
  return { ...rest, completed: false, resumable: true, time: kept.time, fraction: kept.fraction ?? 0 };
}

/** What the device keeps of the marks (audit of 0.9.61, finding 7): the ones written last, at
    most `limit` — a map that is never bounded grows for years, and a box that runs out of
    storage then stops keeping marks without saying so. Under the bound the map itself comes
    back, so a caller can tell that nothing was let go. */
export function keptMarks(marks, limit) {
  const source = marks && typeof marks === "object" ? marks : {};
  const keys = Object.keys(source);
  if (keys.length <= limit) return source;
  const kept = {};
  for (const key of keys.slice(keys.length - limit)) kept[key] = source[key];
  return kept;
}

// Portable history can exceed the normal 1,000 marks. Keep the existing capacity of
// this profile (up to the backup limit), without growing it on each new playback.
export function trimHistory(viewed, progress, previousSize) {
  const limit = Math.min(10000, Math.max(1000, previousSize));
  const keys = Object.keys(viewed), removed = [];
  if (keys.length > limit) {
    // An imported history may be ordered by title ID instead of viewing date.
    const time = id => Number(viewed[id]?.time) || 0;
    keys.sort((a, b) => time(a) - time(b));
    for (let i = 0; i < keys.length - limit; i++) {
      removed.push(keys[i]);
      delete viewed[keys[i]];
      delete progress[keys[i]];
    }
  }
  // Older clients also saved positions without a viewing mark.
  const positions = Object.keys(progress);
  for (let i = 0; i < positions.length - limit; i++) delete progress[positions[i]];
  return removed;
}

// The catalogue contains series only. Keep the provider reference even for an
// episode marked by hand before it was ever played.
export function rememberEpisodes(refs, scope, items, keys) {
  const capacity = Math.min(10000, Math.max(1000, refs.size));
  let changed = false;
  items.forEach((item, index) => {
    if (!item.seriesKey || !/^episode-[a-z0-9_-]+$/i.test(item.id)) return;
    const key = keys[index], ref = scope + ":" + item.id;
    if (ref.length > 256 || refs.get(key) === ref) return;
    refs.set(key, ref);
    changed = true;
  });
  if (changed) {
    const oldest = refs.keys();
    while (refs.size > capacity) refs.delete(oldest.next().value);
  }
  return changed;
}

export function importedReferences(absent, viewed) {
  const marks = Object.keys(viewed), capacity = Math.min(10000, Math.max(1000, marks.length));
  const refs = new Map();
  // Missing favourites are visited first by the importer. Reserve room for history.
  for (const key of marks) if (absent[key]) refs.set(key, absent[key]);
  for (const key of Object.keys(absent)) {
    if (refs.size >= capacity) break;
    refs.set(key, absent[key]);
  }
  return Object.fromEntries(refs);
}

// Key derivation may go through the device crypto queue. Let Back and profile changes
// stop the next batch, even when all of the current promises were cached.
export async function historyKeys(items, keyFor, current, pause) {
  const keys = [];
  for (let at = 0; at < items.length; at += 128) {
    if (at) await pause();
    if (!current()) return null;
    const batch = await Promise.all(items.slice(at, at + 128).map(keyFor));
    if (!current()) return null;
    keys.push(...batch);
  }
  return keys;
}

export function firstEpisode(ordered, state) {
  let resume, unwatched, latest;
  for (const ep of ordered) {
    const entry = state(ep);
    if (!unwatched && !entry.completed) unwatched = ep;
    if (entry.resumable && (!resume || (entry.time || 0) > latest)) {
      resume = ep;
      latest = entry.time || 0;
    }
  }
  return resume || unwatched || ordered[0];
}
