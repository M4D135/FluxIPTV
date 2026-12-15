// The marks « vu » and « non vu » of a title, as the page keeps them (`viewed`). Pure, for the tests.

/** The badge of an episode, « S2 · E5 », only when the list gives both numbers: a list without
    them made « S1 · Eundefined » (audit of 0.9.61, finding 5). */
export function episodeCode(item) {
  const season = Number(item?.season), episode = Number(item?.episode);
  return item?.season != null && item?.episode != null && item?.season !== "" && item?.episode !== "" &&
    Number.isInteger(season) && Number.isInteger(episode) && season >= 0 && episode > 0
    ? "S" + season + " · E" + episode : undefined;
}

/** What a title marked « vu » keeps: seen to its end, nothing to resume, and the place it was being
    watched at (`kept`), for « non vu » to give it back — one mark made by mistake destroyed it
    (audit of 0.9.61, finding 4). `legacy` is the place an older version kept apart, in seconds. */
export function watchedEntry(before, { code, seriesKey, legacy } = {}) {
  const seconds = Number(legacy);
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
