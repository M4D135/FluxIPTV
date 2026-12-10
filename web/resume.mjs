// The « À reprendre » tile of a series (audit of 0.9.61, finding 9): the series is read at its
// provider to find the episode left unfinished, and the home says what comes of the reading.
// Pure, for the tests — the page brings the episodes and the badge the mark keeps.

import { episodeCode } from "./watched.mjs";

/** How long a series is read for its unfinished episode before the sheet opens in its place. */
export const READING = 8000;

/** The episodes of the series that could be the one left unfinished: the badge « S2 · E5 »
    names it among the others, and digesting the keys of a whole series held a slow box. A mark
    without a badge, or a series that does not hold the marked episode, keeps the whole series. */
export function resumeCandidates(sequence, badge) {
  const marked = [];
  if (badge) for (const episode of sequence) if (episodeCode(episode) === badge) marked.push(episode);
  return marked.length ? marked : sequence;
}

/** What the home says when the reading did not come back in time, or failed: the sheet opens,
    and says why — landing on it without knowing why the resume did not happen was the defect.
    An episode the series does not hold opens its sheet quietly, as before. */
export function resumeSaid(stopped) {
  return stopped ? "La série n’a pas pu être relue à temps ; ouverture de la fiche." : "";
}