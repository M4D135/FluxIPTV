// Values of PlaybackSettings.Profile used by the desktop player.
export const networkProfiles = {
  fast:{cacheMS:700,timeout:12,stallTimeout:12,retries:1},
  balanced:{cacheMS:1500,timeout:20,stallTimeout:20,retries:2},
  stable:{cacheMS:5000,timeout:40,stallTimeout:30,retries:3},
};

export function desktopNetwork(prefs) {
  function read(key,min,max,fallback) {
    const n=Number(prefs[key]);
    return Number.isInteger(n) && n>=min && n<=max ? n : fallback;
  }
  return {cacheMS:read("cacheMS",250,15000,1500), stallTimeout:read("stallTimeout",5,90,20),
    bitrateMbps:read("bitrateMbps",0,100,0), retries:read("retries",0,5,2),
    reconnectLive:prefs.reconnectLive!=="off", reconnectOnDemand:prefs.reconnectOnDemand!=="off"};
}

// Automatic quality can use every variant. Only an explicit bitrate limit caps HLS.
export function variantLimit(levels,mbps) {
  if (!mbps || !levels?.length) return -1;
  let best=-1;
  levels.forEach((level,index)=>{
    if (level.bitrate>0 && level.bitrate<=mbps*1000000) best=index;
  });
  return Math.max(0,best);
}

// How the players hold on to a stream that falters, and what they take of it. « gère bien le
// buffering … pallier à certains defauts du flux ou bug temporaires … exploiter tout le flux niveau
// qualité image et son, dolby atmos etc tout exploiter à fond et en toute fluidité » (David, 10/12).
// Pure: the page, the player of Android and the tests share these choices.

// When a stream is asked for again after its provider hung up, froze or ended too early: at once,
// then ever more spaced, one connection at a time for a provider that counts them.
const steps = [0, 1500, 3000, 6000, 12000, 20000, 30000];
/** The wait before the attempt `attempt` (0 for the first), in milliseconds. A channel is asked for
    again as long as its viewer stays on it, every 30 s at most; a film gives up after six tries, its
    place kept. Null: give up and say so. */
export function reconnectDelay(attempt, live) {
  if (!Number.isInteger(attempt) || attempt < 0) return 0;
  if (!live && attempt >= 6) return null;
  return steps[Math.min(attempt, steps.length - 1)];
}

// The buffer of a stream grows after repeated cuts and comes back once it holds: two cuts in ten
// minutes raise it one step, each two more another; a cut older than ten minutes is forgotten.
export const bufferSteps = { live: [1500, 3000, 5000, 8000], film: [3000, 5000, 8000, 12000] };
export const cutMemory = 10 * 60 * 1000;
/** The buffer in milliseconds for a stream whose cuts happened at `cuts` (times in milliseconds). */
export function streamBuffer(cuts, now, live) {
  const ladder = live ? bufferSteps.live : bufferSteps.film;
  const recent = (Array.isArray(cuts) ? cuts : []).filter(time => Number.isFinite(time) && now - time >= 0 && now - time < cutMemory);
  return ladder[Math.min(ladder.length - 1, Math.floor(recent.length / 2))];
}
/** The cuts worth keeping of a stream: the recent ones, a few at most. */
export function keptCuts(cuts, now) {
  return (Array.isArray(cuts) ? cuts : []).filter(time => now - time < cutMemory).slice(-8);
}

/** The settings of hls.js for a channel or a film, with the buffer `buffer` (milliseconds): fragments
    and lists asked for again patiently, a channel kept a little further behind the live edge when it
    falters, and the variant chosen for the size of the screen (`capLevelToPlayerSize`). */
export function hlsSettings(live, buffer, mainDesktopPlayer=false) {
  const seconds = Math.max(1, Math.round(buffer / 1000));
  const patient = { fragLoadingMaxRetry: 6, fragLoadingRetryDelay: 1000, fragLoadingMaxRetryTimeout: 8000,
    manifestLoadingMaxRetry: 4, manifestLoadingRetryDelay: 1000, levelLoadingMaxRetry: 4, levelLoadingRetryDelay: 1000,
    capLevelToPlayerSize: !mainDesktopPlayer, startLevel: -1 };
  if (live) return { ...patient, maxBufferLength: Math.max(12, seconds * 4), liveSyncDurationCount: seconds >= 5 ? 4 : 3,
    liveMaxLatencyDurationCount: 12, nudgeMaxRetry: 5 };
  return { ...patient, maxBufferLength: 30 + seconds * 2, maxMaxBufferLength: 120 };
}

// hls.js retries a manifest inside its loader, before the player learns of the
// HTTP failure. Only change the per-request policy, never the shared defaults.
export function windowsLiveLoadPolicy(policy, network) {
  if (!policy) return policy;
  if (network?.reconnectLive === false || network?.retries === 0)
    return {...policy, errorRetry:null, timeoutRetry:null};
  const retry = policy.errorRetry;
  if (!retry) return policy;
  return {...policy, errorRetry:{...retry, shouldRetry(options, count, timeout, response, fallback) {
    if (response?.code === 521) return false;
    return retry.shouldRetry?.(options, count, timeout, response, fallback) ?? fallback;
  }}};
}

// The richness of a sound format: the more it carries, the higher.
const formats = [[/truehd|mlp/, 6], [/e-?ac-?3|ec-?3|eac3|dolby digital plus|dd\+/, 5], [/dts/, 4], [/\bac-?3\b|dolby digital/, 3],
  [/aac|mp4a|opus|flac/, 2], [/mp3|mp2|mpga/, 1]];
const richness = text => formats.find(([pattern]) => pattern.test(text))?.[1] ?? 0;
/** The track to start with, by its place in `tracks`: the language wanted first (in the order of
    `languages`; none known keeps the first track's language), then the most channels, then the
    richest format, Atmos above the rest; the order of the stream between equals. Each track:
    `{language, channels, codec, name}`, any of them may be missing. */
export function bestAudio(tracks, languages = []) {
  if (!Array.isArray(tracks) || !tracks.length) return -1;
  const code = value => String(value || "").toLowerCase().split(/[-_]/)[0];
  const wanted = languages.map(code).filter(Boolean);
  const own = code(tracks[0]?.language);
  const place = track => {
    const language = code(track?.language);
    const at = wanted.indexOf(language);
    return at >= 0 ? at : language && language === own ? wanted.length : wanted.length + 1;
  };
  const channels = track => {
    const count = Number(track?.channels ?? /(\d)\.(\d)/.exec(String(track?.name || ""))?.slice(1).reduce((a, b) => Number(a) + Number(b), 0));
    return Number.isFinite(count) && count > 0 ? count : 2;
  };
  const text = track => (String(track?.codec || "") + " " + String(track?.name || "")).toLowerCase();
  const score = track => [place(track), -channels(track), -(richness(text(track)) + (/atmos|joc/.test(text(track)) ? 0.5 : 0))];
  let best = 0;
  for (let index = 1; index < tracks.length; index++) {
    const [a, b] = [score(tracks[index]), score(tracks[best])];
    const better = a[0] < b[0] || (a[0] === b[0] && (a[1] < b[1] || (a[1] === b[1] && a[2] < b[2])));
    if (better) best = index;
  }
  return best;
}
