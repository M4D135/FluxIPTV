import { chooseTrack, recoveryDelay } from "./playback-experience.mjs";
import { isPackagedAsset } from "./desktop.mjs";
import { choiceOf, digest, formOf, isRadio, liveFailure, liveOrder, picturePatience, silencePatience, soundOnlyNote, startPatience,
  toldAfter, waitingNote } from "./live-opening.mjs";
import { languageDisplay } from "./locale-names.mjs";
import { interfaceLocale } from "./interface-language.mjs";
import { bestAudio, hlsSettings, keptCuts, reconnectDelay, streamBuffer } from "./stream-policy.mjs";

// The code HttpSource answers a playlist that names another provider, so the page can say what it
// does not do instead of a bare status (audit of 0.9.61, finding 3). Kept in step with the Java.
const OTHER_PROVIDER = 421;

const libraries = new Map();
function loadLibrary(name, file) {
  if (!libraries.has(name)) {
    libraries.set(
      name,
      new Promise((resolve, reject) => {
        const script = document.createElement("script");
        script.src = new URL("./vendor/" + file, import.meta.url).href;
        const unavailable = () => {
          script.remove();
          reject(new Error("Module vidéo indisponible."));
        };
        script.onload = () => window[name] ? resolve(window[name]) : unavailable();
        script.onerror = unavailable;
        document.head.append(script);
      }).catch(error => {
        libraries.delete(name);
        throw error;
      }),
    );
  }
  return libraries.get(name);
}

function androidMediaURL(url) {
  return globalThis.location?.origin === "https://appassets.androidplatform.net" &&
    url.origin !== location.origin && ["http:", "https:"].includes(url.protocol);
}

function androidMedia(command) {
  try {
    return JSON.parse(window.prompt("flux-android-media-v1", JSON.stringify(command)) || "{}");
  } catch { return {}; }
}

// The player of the device, where the application has one. The page played channels and films
// itself, with the decoders a browser allows: on a television box that gave sound without a
// picture ("son mais pas image, image pop et repart, bref canage sur android", David, 2/12),
// where every other IPTV application, which hands its streams to Android, was fine. Android
// draws the picture under the page, which keeps its commands and is clear where the picture is.
// The application has two such players: VLC, the one Apple TV has ("Je veux comme tvos, il marche
// bien", David, 3/12), and the one Android is delivered with.
function deviceCommand(command) {
  try {
    const reply = JSON.parse(window.prompt("flux-android-player-v1", JSON.stringify(command)) || "{}");
    return reply && typeof reply === "object" ? reply : {};
  } catch { return {}; }
}

// The players the application has for this device, in the order it would try them.
export function devicePlayers() {
  if (globalThis.location?.origin !== "https://appassets.androidplatform.net") return [];
  const answer = deviceCommand({ action: "state" });
  if (answer.ok !== true) return [];
  return Array.isArray(answer.engines) ? answer.engines.filter(name => typeof name === "string") : ["device"];
}

export function hasDevicePlayer() {
  return devicePlayers().length > 0;
}

// A VLC that ended the application twice in a row is left alone, as on the Mac, until its user
// asks for it again: Réglages → Diagnostic says so.
export function devicePlayerGuarded() {
  return globalThis.location?.origin === "https://appassets.androidplatform.net" &&
    deviceCommand({ action: "state" }).guarded === true;
}

export function trustDevicePlayer() {
  deviceCommand({ action: "trust" });
}

// The first time it starts, VLC reads every font of the device, which takes seconds: where its
// user wants it, it is asked to get ready before the first stream.
export function warmDevicePlayers(wanted, { passthrough = false } = {}) {
  // The sound sent as it is to an amplifier that decodes it, when its user asked for it and the
  // HDMI output says it can: libVLC is made with it, at the start of the application.
  if (wanted.includes("vlc") && devicePlayers().includes("vlc")) deviceCommand({ action: "warm", passthrough });
}

// The language of an audio track, from the static table and never from the Intl data of the
// device: French, English and German, English then French for the other interface languages,
// and the code itself for what the table does not know.
function languageName(code) {
  if (!code) return "";
  const names = languageDisplay[code];
  const lang = globalThis.document?.documentElement?.lang || "fr";
  const shown = names?.[{ fr: 0, de: 2 }[lang] ?? 1] || names?.[1] || names?.[0];
  return shown || code;
}

// What the commands of the page ask of a video, and read on it, is answered by the player of
// the device: the element stays where it was, with no picture of its own.
function deviceSession(video, url, { engine, autoplay, startAt, live, timeout, silence = timeout, start = 0, ready, failed, loading,
  buffer = () => 1500, cut = () => {} }) {
  const page = globalThis.document?.documentElement;
  const under = Array.from(globalThis.document?.querySelectorAll?.("dialog[open]") || []).filter(dialog => !dialog.contains(video));
  let report = {}, wanted = autoplay, prepared = false, shown = false, settled = false, closed = false;
  let seen = false, received = false, moves = false, target = null, origin = null, position = 0, movedAt = 0, reopened = 0;
  let timer, deadline, steadySince, again, missingSince, deferredSeek, resuming = false;
  const emit = name => video.dispatchEvent(new Event(name));
  const states = new Set(["idle","preparing","playing","paused","ended","failed"]);
  const paused = () => !wanted || (!again && !resuming && !!report.state && report.state !== "preparing" && report.state !== "playing");
  const volume = () => { deviceCommand({ action: "mute", muted: !!video.muted }); };
  const speed = () => { deviceCommand({ action: "rate", rate: Number(video.playbackRate) || 1 }); };
  function seek(value) {
    if (!Number.isFinite(value)) return;
    target = Math.max(0, value);
    movedAt = performance.now();
    emit("seeking");
    // VLC discards seeks while reopening a suspended film.
    if (closed || again) return;
    if (engine === "vlc" && (report.state === "preparing" || deferredSeek)) deferredSeek = movedAt + timeout;
    else take(deviceCommand({ action: "seek", position: target }));
  }
  function transport(play) {
    const before = paused();
    wanted = play;
    resuming = play && report.state === "paused";
    if (!play) missingSince = null;
    // VLC can acknowledge pause on a later poll.
    if (paused() !== before) emit(play ? "play" : "pause");
    if (!closed && !again) take(deviceCommand({ action: play ? "play" : "pause" }));
  }
  const shadow = {
    currentTime: { get: () => target ?? position, set: value => seek(Number(value)) },
    duration: { get: () => report.duration ?? (prepared ? Infinity : NaN) },
    paused: { get: paused },
    ended: { get: () => report.state === "ended" },
    seeking: { get: () => target !== null || report.seeking === true },
    readyState: { get: () => shown ? 4 : prepared ? 1 : 0 },
    videoWidth: { get: () => report.width || 0 },
    videoHeight: { get: () => report.height || 0 },
    currentSrc: { get: () => url.href },
    play: { value() { transport(true); return Promise.resolve(); } },
    pause: { value() { transport(false); } },
  };
  // A channel whose provider hangs up, freezes or ends too early is asked for again, and a film
  // takes up where it stopped: at once, then ever more spaced, one connection at a time for a
  // provider that counts them (stream-policy.mjs). Three times in a row is a stream this player
  // does not hold: the players of the page take it up. Each cut lets the buffer of the stream grow
  // (« gère bien le buffering », David, 10/12).
  function lost(next) {
    if (again) return;
    const delay = wanted && seen && reopened < 3 && !next.refused && ![-1007,-1010].includes(Number(next.extra)) && next.state !== "idle" ? reconnectDelay(reopened, live) : null;
    if (delay !== null) {
      cut();
      loading();
      reopened++;
      again = setTimeout(() => { again = null; open(live ? 0 : target ?? position); }, delay);
      return;
    }
    failed(deviceFailure(next), live ? 0 : target ?? position,
      { silent: !received && next.state === "silent", pictureless: received && !seen, seen,
        unanswered: next.state === "silent" && report.received === false });
  }
  function take(next) {
    if (closed || again) return;
    // The old paused state does not acknowledge a new play command.
    if (next?.ok !== true || !states.has(next.state) || (resuming && next.state === "paused")) {
      if (settled && wanted && !paused()) {
        missingSince ??= performance.now();
        if (performance.now() - missingSince >= timeout) lost({ state:"stalled" });
      }
      return;
    }
    missingSince = null;
    // VLC cannot pause until it leaves preparation. Repeat that command once.
    if (!wanted && report.state === "preparing" && next.state === "playing") {
      const answer = deviceCommand({ action: "pause" });
      if (answer.ok === true && answer.state === "paused") next = answer;
    }
    if (deferredSeek && next.state !== "preparing") {
      if (next.state === "ended" || performance.now() >= deferredSeek) deferredSeek = null;
      else if (next.seekable !== false && (next.state === "playing" || next.state === "paused")) {
        deferredSeek = null;
        const answer = deviceCommand({ action: "seek", position: target });
        if (answer.ok === true && states.has(answer.state)) next = answer;
      }
    }
    // A channel has no length: VLC gives one to the few seconds its provider lists of it.
    if (live && next.duration !== undefined) next = { ...next, duration: undefined };
    if (next.state === "failed" || next.state === "idle" || (live && next.state === "ended")) { lost(next); return; }
    const wasPaused = paused(), wasEnded = report.state === "ended", duration = report.duration;
    resuming = false;
    // Played again after the sleep of the device, or from its end, the stream is opened anew: it is
    // waited for as the first time. A server that had gone left a black screen and not a word.
    if (settled && wanted && next.state === "preparing") {
      prepared = shown = settled = moves = received = false;
      origin = null;
      movedAt = performance.now();
      wait(silence);
    } else if (settled && wanted && !shown && next.state === "playing") {
      // Prepared on pause: the first frame is due only once playback starts.
      settled = false;
      wait(start || timeout);
    }
    if (next.state !== "playing" || report.state !== "playing" || (next.buffering && !report.buffering) ||
        (next.seeking && !report.seeking)) movedAt = performance.now();
    report = next;
    // Its server answers: the stream has a little longer to show something.
    if (!received && (next.received || next.state !== "preparing")) {
      received = true;
      if (start && !settled) wait(start);
    }
    // A film that has ended is at its end, whatever Android then says of its place.
    const place = next.state === "ended" && next.duration > 0 ? next.duration : next.position;
    // A native reopen can report zero until preparation and the initial seek finish.
    const positioned = next.state !== "preparing" && !next.seeking && !deferredSeek;
    if (target !== null && positioned) {
      target = null;
      movedAt = performance.now();
      if (Number.isFinite(place)) position = place;
      emit("seeked");
    }
    if (!prepared && next.state !== "preparing") {
      prepared = true;
      emit("loadedmetadata");
      emit("durationchange");
    } else if (prepared && next.duration !== duration) emit("durationchange");
    if (next.state !== "playing" || next.seeking || next.buffering) steadySince = null;
    if (positioned && Number.isFinite(place) && place !== position) {
      position = place;
      movedAt = performance.now();
      if (shown && next.state === "playing") {
        moves = true;
        if (!next.buffering) {
          steadySince ??= movedAt;
          if (movedAt - steadySince >= 30000) reopened = 0;
        }
      }
      emit("timeupdate");
    }
    if (next.state === "playing" && origin === null) origin = position;
    // The first picture, said by the player; where it does not say, a second of a stream that
    // runs. VLC says whether the stream has a picture: one that has and shows none is not shown.
    if (!shown && (next.rendered || (!next.picture && origin !== null && position - origin >= 1))) {
      shown = seen = true;
      movedAt = performance.now();
      emit("loadeddata");
      if (wanted && next.state === "playing") emit("playing");
    }
    if (!settled && prepared && !next.seeking && (shown || next.state === "paused" || next.state === "ended")) {
      settled = true;
      clearTimeout(deadline);
      ready();
    }
    const isPaused = paused();
    if (isPaused !== wasPaused) emit(isPaused ? "pause" : "play");
    if (next.state === "ended" && !wasEnded) emit("ended");
    // A decoder may freeze without reporting buffering, including during a seek.
    if (wanted && settled && (moves || next.buffering || next.seeking || (!live && next.duration > 0 && Number.isFinite(place))) &&
        next.state === "playing" && performance.now() - movedAt > timeout)
      lost({ state: "stalled" });
  }
  function wait(milliseconds) {
    clearTimeout(deadline);
    deadline = setTimeout(() => { if (!settled) lost({ state: "silent" }); }, milliseconds);
  }
  function poll() {
    if (closed || again) return;
    take(deviceCommand({ action: "state" }));
  }
  function open(at) {
    resuming = false;
    steadySince = null;
    missingSince = null;
    report = {};
    prepared = shown = settled = moves = received = false;
    target = origin = deferredSeek = null;
    position = at;
    movedAt = performance.now();
    emit("loadstart");
    wait(silence);
    const first = deviceCommand({ action: "open", engine, url: url.href, position: at, autoplay: wanted, muted: !!video.muted,
      caching: buffer() });
    if (first.ok !== true) { failed("Android n’a pas pu ouvrir cette source vidéo.", live ? 0 : position, {}); return; }
    if (Number(video.playbackRate) > 0 && Number(video.playbackRate) !== 1) speed();
    take(first);
  }
  return {
    // Apart from its making: a stream refused at once gives its place to the next one.
    open() {
      for (const [name, descriptor] of Object.entries(shadow))
        Object.defineProperty(video, name, { configurable: true, ...descriptor });
      video.addEventListener("volumechange", volume);
      video.addEventListener("ratechange", speed);
      page?.classList.add("device-video");
      for (const dialog of under) dialog.classList.add("under-video");
      timer = setInterval(poll, 250);
      // The commands of the page go away from a picture that plays: they are told it does.
      if (wanted) emit("play");
      open(startAt);
    },
    close() {
      if (closed) return;
      closed = true;
      clearInterval(timer);
      clearTimeout(deadline);
      clearTimeout(again);
      video.removeEventListener("volumechange", volume);
      video.removeEventListener("ratechange", speed);
      for (const name of Object.keys(shadow)) delete video[name];
      deviceCommand({ action: "close" });
      page?.classList.remove("device-video");
      for (const dialog of under) dialog.classList.remove("under-video");
    },
    tracks(rich=false) {
      const answer = deviceCommand({ action: "state", tracks: true });
      // A language the device cannot name comes back as its code: the name the stream gives says more.
      const named = (track, index) => {
        const language = languageName(track.language);
        return (language && language !== track.language ? language : track.name || language) || "Piste " + (index + 1);
      };
      const list = tracks => (Array.isArray(tracks) ? tracks : []).filter(track => Number.isInteger(track?.id) && track.id >= 0).map((track, index) => {
        const display = named(track, index);
        // Keep VLC's own name for matching even when the menu displays only the language.
        const name = rich && typeof track.name === "string" && track.name.trim();
        return {id:track.id, label:name || display, selected:track.selected === true,
          ...(rich ? {display,language:track.language,forced:track.forced===true,description:track.description===true} : {})};
      });
      const subtitles = list(answer.subtitles);
      if (subtitles.length)
        subtitles.unshift({ id: -1, label: "Désactivés", selected: !subtitles.some(track => track.selected) });
      return { audio: list(answer.audio), subtitles };
    },
    select(kind, track) { deviceCommand({ action: "select", kind, track }); },
    /** true once a picture was shown, false where its player says there is none, or nothing. */
    rendered() { return report.rendered===true; },
    picture() { return report.rendered || report.width > 0 ? true : report.picture === false ? false : undefined; },
  };
}

function attempts(video, addresses, devices = []) {
  const list = [], first = devices.map(() => []);
  for (const value of new Set(addresses)) {
    let url;
    try {
      url = new URL(value);
    } catch {
      continue;
    }
    if (
      (!["https:", "http:"].includes(url.protocol) && !isPackagedAsset(url)) ||
      url.username ||
      url.password
    )
      continue;
    const output = url.searchParams.get("output");
    const hls =
      /\.m3u8$/i.test(url.pathname) || /^(m3u8|hls)$/i.test(output || "");
    const ts =
      /\.(?:ts|m2ts)$/i.test(url.pathname) || /^ts$/i.test(output || "");
    if (androidMediaURL(url)) {
      // The players of the device first, each for every address: the page plays what they could not.
      devices.forEach((player, rank) => first[rank].push({ url, method: "device", player }));
      // The bundled JS demuxers read segments through Android, including provider CDN redirects.
      if (hls || ts) list.push({ url, method: hls ? "hls" : "ts" });
      list.push({ url, method: "native" });
      if (!hls && !ts && video.dataset.kind === "live") {
        list.push({ url, method: "hls" }, { url, method: "ts" });
      }
      continue;
    }
    // Chromium can play HLS natively while reporting an empty seekable range.
    // Its MediaSource path keeps decoded segments available for live rewind.
    // Retain the native path for codecs (such as HEVC) the JS path cannot open.
    if (hls && video.dataset.kind === "live" && /(?:Chrome|Chromium)\//.test(globalThis.navigator?.userAgent || "") &&
        globalThis.MediaSource?.isTypeSupported?.('video/mp4; codecs="avc1.42E01E"')) {
      list.push({ url, method: "hls" });
      if (video.canPlayType("application/vnd.apple.mpegurl")) list.push({ url, method: "native" });
      continue;
    }
    if (!hls || video.canPlayType("application/vnd.apple.mpegurl"))
      list.push({ url, method: "native" });
    if (hls || ts) list.push({ url, method: hls ? "hls" : "ts" });
  }
  return [...first.flat(), ...list];
}

/** What the page says of a stream the player of the device could not hold. A refusal is the
    device player's own: it does not read the local network addresses of a list its user did not
    type as a provider, and no consent asked here could change that — the page used to promise
    one (« Cette adresse du réseau local demande votre accord. », audit of 0.9.61, finding 10).
    Pure, for the tests. */
export function deviceFailure(next) {
  if (next.refused) return "Le lecteur de l’appareil ne lit pas les adresses du réseau local d’une liste importée.";
  if (next.state === "silent") return "Le serveur vidéo ne fournit aucune image.";
  if (next.state === "stalled") return "Le serveur vidéo ne fournit plus d’image.";
  return "Le lecteur de l’appareil ne peut pas lire ce flux.";
}

// `devicePlayer` is for the player that fills the screen: the picture of the device is under
// the whole page, where a preview in a sheet has no place of its own. It says, at each title,
// whether its user still wants it, and which: true for Android's own, or a list of names.
// `memory` is what each channel was last seen with (live-opening.mjs).
export function createPlayer(video, message, timeoutSeconds = () => 20, liveBufferMinutes = () => 15, devicePlayer = () => false, memory = null) {
  let generation = 0,
    engine,
    session,
    timer, watch, told;
  let joinedAt = null;
  let arrival = null;
  let bufferedLive = false;
  let retention = 900;
  // A track its viewer chose is never changed for a richer one.
  let audioChosen=false, experience, lastReport, policy, lastPosition=0, stopListeners, frameHandle, interrupted;
  function report() {
    if (!experience) return lastReport || null;
    const buffered=video.buffered;
    let ahead=null;
    if (!session && buffered && Number.isFinite(video.currentTime)) for(let n=0;n<buffered.length;n++) {
      if(buffered.start(n)<=video.currentTime && buffered.end(n)>=video.currentTime) {ahead=Math.round((buffered.end(n)-video.currentTime)*10)/10;break;}
    }
    const quality=!session && video.getVideoPlaybackQuality?.();
    return {schemaVersion:1,session:experience.id,engine:experience.engine,state:experience.state,firstFrameMs:experience.firstFrameMs,
      width:video.videoWidth || null,height:video.videoHeight || null,bufferSeconds:ahead,bitrateKbps:experience.bitrateKbps,
      interruptions:experience.interruptions,reconnections:experience.reconnections,droppedFrames:quality && Number.isFinite(quality.droppedVideoFrames) ? quality.droppedVideoFrames : null,hardwareDecoding:null};
  }
  function applyPolicy() {
    if (!policy) return;
    if (!policy.manual?.audio && !policy.manual?.subtitles &&
        (!policy.audioLanguage || policy.audioLanguage === "auto") &&
        (!policy.subtitleLanguage || policy.subtitleLanguage === "auto") &&
        (!policy.subtitleMode || policy.subtitleMode === "auto")) return;
    const available=tracks(true);
    for(const kind of ["audio","subtitles"]) {
      const id=chooseTrack(available[kind],{kind,manual:policy.manual?.[kind],preference:kind==="audio" ? policy.audioLanguage : policy.subtitleLanguage,mode:policy.subtitleMode});
      if (id == null) continue;
      const active = available[kind].every(t => !!t.selected === (t.id === id));
      if (!active || (kind === "subtitles" && id >= 0 && engine?.subtitleDisplay === false)) selectTrack(kind,id);
    }
  }
  // The cuts of each stream while the application runs: its buffer grows after repeated ones and
  // comes back once it holds (stream-policy.mjs).
  const cuts = new Map();
  const noteCut = address => {
    const now = Date.now(), key = digest(address);
    const recent = keptCuts([...(cuts.get(key) || []), now], now);
    cuts.delete(key);
    cuts.set(key, recent);
    if (cuts.size > 500) cuts.delete(cuts.keys().next().value);
  };
  const bufferOf = (address, live) => streamBuffer(cuts.get(digest(address)), Date.now(), live);
  function liveRange() {
    // The player of the device keeps nothing of what a channel has shown.
    if (session) return null;
    if (joinedAt === null || video.dataset.kind !== "live" || video.readyState < 2) return null;
    // A native live playlist can drop segments much sooner than a MediaSource
    // back buffer. For the latter only expose the contiguous media actually held.
    const ranges = bufferedLive ? video.buffered : video.seekable;
    const now = video.currentTime;
    if (!Number.isFinite(now)) return null;
    for (let i = ranges.length - 1; i >= 0; i--) {
      const start = ranges.start(i), end = ranges.end(i);
      if (now < start - 0.5 || now > end + 0.5) continue;
      if (arrival === null || end < arrival) {
        arrival = Math.max(start, now);
        joinedAt = performance.now();
      }
      // The stream may announce a much longer DVR, or present a finite test clip as live.
      const latest = Math.min(end - 0.1, Math.max(now, arrival + (performance.now() - joinedAt) / 1000));
      const earliest = Math.max(start, arrival, latest - retention);
      return latest - earliest >= 30 ? [earliest, latest] : null;
    }
    return null;
  }
  const initialRemotePlayback = video.disableRemotePlayback, initialPreload = video.preload;
  let resumeFrame;
  function clearFrames() {
    if(frameHandle!=null) video.cancelVideoFrameCallback?.(frameHandle);
    if(resumeFrame!=null) video.cancelVideoFrameCallback?.(resumeFrame);
    frameHandle=resumeFrame=null;
  }
  function reset() {
    generation++;
    stopListeners?.();stopListeners=null;
    clearFrames();
    clearTimeout(timer);
    clearInterval(watch);
    video.onerror = video.onloadeddata = video.onseeked = null;
    delete video.dataset.positioning;
    joinedAt = null;
    arrival = null;
    bufferedLive = false;
    if (engine) {
      const old = engine;
      engine = null;
      // Even a partially attached engine must leave the element reusable.
      try { old.destroy(); } catch {}
    }
    if (session) {
      const old = session;
      session = null;
      old.close();
    }
    video.pause();
    video.removeAttribute("src");
    if (video.preload !== initialPreload) video.preload = initialPreload;
    video.load();
    video.disableRemotePlayback = initialRemotePlayback;
  }
  let mediaSession;
  function closeMediaSession() {
    if (mediaSession?.session) androidMedia({ action: "close", session: mediaSession.session });
    mediaSession = null;
  }
  function stop() {
    if(experience) { lastReport=report(); experience=null; }
    clearTimeout(told);
    reset();
    closeMediaSession();
    delete video.dataset.failed;
    video.hidden = true;
  }
  function play(address, autoplay = true, alternatives = [], startAt = 0, interactive = true, channel = null, options={}) {
    stop();
    const live = video.dataset.kind === "live";
    if (live || !Number.isFinite(startAt) || startAt < 0) startAt = 0;
    policy=options.policy;lastPosition=startAt;interrupted=false;
    experience={id:++play.serial,opened:performance.now(),engine:null,state:"opening",firstFrameMs:null,bitrateKbps:null,interruptions:0,reconnections:0};
    video.hidden = false;
    retention = liveBufferMinutes() === 0 ? Infinity : 900;
    const asked = devicePlayer(), named = asked === true ? ["device"] : Array.isArray(asked) ? asked : [];
    const there = named.length ? devicePlayers() : [];
    const addresses = Array.isArray(alternatives) ? [address, ...alternatives] : [address];
    const devices = named.filter(name => there.includes(name));
    let queue = attempts(video, addresses, devices);
    if (live) queue = liveOrder(queue, autoplay ? memory?.choice(channel) : null);
    let pageVodReady=false, recoveryCount=0, wasWanted=autoplay;
    const failures = new Map(), outcomes = [], opened = performance.now();
    // What gave its sound only is played again when nothing gives a picture.
    let audible = null, resigned = false, opening = autoplay, shownOnce = false, last = false, rounds = 0, roundAt = performance.now();
    const note = () => live && opening && performance.now() - opened >= toldAfter * 1000 ? waitingNote(last) : "";
    if (live && autoplay) told = setTimeout(() => { if (opening) message(note()); }, toldAfter * 1000);
    function next(first = false) {
      if (!first) reset();
      audioChosen = false;
      const current = generation;
      if (!queue.length && audible && !resigned) { resigned = true; queue.push(audible); }
      const attempt = queue.shift();
      if (!attempt) {
        opening = false;
        clearTimeout(told);
        closeMediaSession();
        const denied = [...failures.values()].some(f => f.status === 511);
        // A channel that played and then lost every way in is asked for again from the start, ever
        // more spaced, as long as its viewer stays on it; the screen stays usable meanwhile
        // (« pallier à certains defauts du flux ou bug temporaires », David, 10/12).
        if (live && interactive && wasWanted && shownOnce && !denied) {
          if (performance.now() - roundAt > 60000) rounds = 0;
          const wait = reconnectDelay(rounds++, true);
          experience.state = "reconnecting";
          experience.reconnections++;
          message("Reconnexion…");
          told = setTimeout(() => {
            if (current !== generation) return;
            roundAt = performance.now();
            failures.clear();
            queue = attempts(video, addresses, devices);
            queue = liveOrder(queue, memory?.choice(channel));
            next();
          }, wait);
          return;
        }
        experience.state="failed";
        video.dataset.failed = "true";
        video.dispatchEvent(new Event("fluxplaystate"));
        const details = [...failures.values()].map(f => f.text).join(" · ");
        if (live && !denied && !shownOnce && outcomes.length) message(liveFailure(outcomes), details);
        else message(denied ? "Le serveur répond HTTP 511. Vérifiez l’accès réseau et les connexions actives de votre abonnement, puis réessayez." :
          failures.size ? "Lecture impossible. " + details : "Lecture impossible. Aucune adresse vidéo compatible.",
        );
        return;
      }
      // Whatever remains is the same address: its first player is given the whole wait.
      last = queue.every(other => attempt.method === "device" && other.url.href === attempt.url.href);
      message(note());
      if (live) joinedAt = performance.now();
      if (startAt > 0) video.dataset.positioning = "true";
      const { url, method, player } = attempt;
      const radio = live && isRadio(url);
      experience.engine=method==="device" ? (player==="vlc" ? "android-vlc" : "android-device") : method;
      const reading=experience;
      const holdPosition=()=>{
        if (live || reading!==experience || video.seeking || video.dataset.positioning==="true" || !Number.isFinite(video.currentTime) || !video.readyState) return;
        lastPosition=Math.max(0,video.currentTime);
      };
      let settled = false, stall, resumeAt, pendingSeek, earlySeek = false;
      const clearStall = () => { clearTimeout(stall); stall = null; };
      const playing=event=>{
        clearStall();
        if (!wasWanted && !settled && resumeAt == null && method !== "device" && video.readyState < 2) {
          clearTimeout(timer);
          timer = setTimeout(lost, timeout);
        }
        if (!wasWanted && settled && live && (method !== "device" || video.readyState >= 2)) observePicture();
        wasWanted=true;interrupted=false;reading.state="playing";holdPosition();
        if (event.type === "play" && (video.seeking || video.readyState < 3)) monitorStall();
      };
      const paused=()=>{
        if (video.paused && !video.error && !video.ended) {
          clearStall();
          clearInterval(watch);
          if (!settled && method !== "device" && resumeAt == null) {
            clearTimeout(timer);
            clearTimeout(told);
            if (live && opening) message("");
            opening = false;
          }
          wasWanted=false;reading.state="paused";
          // A paused decoder owes us no further frame after a successful seek.
          if (resumeFrame != null && !video.seeking && video.readyState >= 2) {
            video.cancelVideoFrameCallback?.(resumeFrame);
            resumeFrame = null;
            ready();
          }
        }
        holdPosition();
      };
      // Some providers stop sending bytes without ending the stream or raising an error.
      function monitorStall(event) {
        if (!settled || method === "device" || !wasWanted || video.paused || video.ended) return;
        if (event?.type === "waiting" && !video.seeking && !interrupted) { reading.interruptions++; interrupted=true; }
        if (stall != null) return;
        const at = video.currentTime;
        stall = setTimeout(() => {
          stall = null;
          if (current !== generation || !wasWanted || video.paused || video.ended) return;
          if (video.currentTime !== at) {
            if (video.seeking || video.readyState < 3) monitorStall();
            return;
          }
          failed("La connexion au serveur vidéo a été interrompue.", undefined, {network:true});
        }, timeout);
      }
      const ended=()=>{
        clearStall();
        // A channel has no end: its server hung up, and its last picture stayed there for good.
        if (live && method!=="device" && !video.error) {failed("La connexion au serveur vidéo a été interrompue.",undefined,{network:true});return;}
        if (!live && method !== "device") {
          clearFrames();
          video.onseeked = video.onloadeddata = null;
          if (!settled) ready();
          else holdPosition();
        }
        reading.state="ended";wasWanted=false;
      };
      const seeking = () => {
        clearStall();
        if (video.seeking) monitorStall();
        // A remote seek can supersede the bookmark before its first frame.
        if (live || method === "device" || !video.seeking || !video.readyState || !Number.isFinite(video.currentTime)) return;
        if (settled) { pendingSeek = video.currentTime; return; }
        startAt = video.currentTime;
        if (resumeAt != null) {
          if (startAt !== resumeAt) waitForSeek(startAt);
        } else earlySeek = true;
      };
      const seeked = () => {
        if (video.seeking) return;
        pendingSeek = undefined;
        clearStall();
        holdPosition();
        if (video.readyState < 3) monitorStall();
      };
      const listeners={timeupdate:holdPosition,seeked,playing,play:playing,pause:paused,waiting:monitorStall,seeking,ended};
      // Finish a pending seek before the page records the end of the episode.
      const capture = name => name === "ended" && !live && method !== "device";
      for (const [name,fn] of Object.entries(listeners)) video.addEventListener?.(name,fn,{capture:capture(name)});
      stopListeners=()=>{clearStall();for(const [name,fn] of Object.entries(listeners)) video.removeEventListener?.(name,fn,{capture:capture(name)});};
      if(method!=="device" && !radio && video.requestVideoFrameCallback && reading.firstFrameMs===null)
        frameHandle=video.requestVideoFrameCallback(()=>{if(current===generation && reading===experience) reading.firstFrameMs=Math.round(performance.now()-reading.opened);});
      bufferedLive = method === "hls" || method === "ts";
      let received = false;
      function failed(reason, status, outcome = {}) {
        if (current !== generation) return;
        if (settled && outcome.network) noteCut(url.href);
        if (pageVodReady && interactive) {
          holdPosition();
          const transient=outcome.network===true;
          // A pending seek is a retry target, not a confirmed bookmark.
          const retryAt = settled ? pendingSeek ?? lastPosition : startAt;
          const delay=recoveryDelay(recoveryCount,{transient,status,wanted:wasWanted,ended:video.ended,remaining:Number.isFinite(video.duration) ? video.duration-retryAt : null});
          queue=[];
          if (delay!=null) {
            startAt=retryAt;recoveryCount++;reading.reconnections++;if(!interrupted) reading.interruptions++;
            reading.state="reconnecting";reset();closeMediaSession();const retryGeneration=generation;
            message("Reconnexion…");
            told=setTimeout(()=>{if(retryGeneration!==generation || reading!==experience) return;queue=[attempt];next();},delay);
            return;
          }
        }
        if (live && !shownOnce) outcomes.push({ status: Number(status), silent: !received, ...outcome });
        // An address that sent nothing at all says nothing more to another player.
        if (outcome.unanswered) queue = queue.filter(other => other.url.href !== url.href);
        const ext = url.pathname.split(".").pop().toLowerCase();
        const format = method === "hls" || ext === "m3u8" ? "HLS" :
          method === "ts" || ["ts", "m2ts"].includes(ext) ? "MPEG-TS" : "Vidéo";
        const http = Number.isInteger(status) && status >= 400 && status <= 599;
        // A failure the page can name better than a bare status says itself (the relay's 421,
        // audit of 0.9.61, finding 3); any other failure keeps the form it had.
        if (failures.get(format)?.status !== 511 && (http || !failures.get(format)?.http))
          failures.set(format, { http, status, text: format + " — " + (outcome.told || (http ? "HTTP " + status : reason)) });
        next();
      }
      const patience = Math.min(90, Math.max(5, Number(timeoutSeconds()) || 20)), timeout = 1000 * patience;
      // A player of the device opens on its own time: what it is given at the least is longer.
      const silence = live && wasWanted ? 1000 * silencePatience(patience, formOf(url), last, method === "device" ? 8 : 4) : timeout;
      const start = live && wasWanted ? 1000 * startPatience(patience, queue.length > 0) : 0;
      /** The opening is over: a channel still has its picture to show. */
      function settle() {
        settled = true;
        opening = false;
        clearTimeout(told);
        delete video.dataset.positioning;
        message("");
        pageVodReady = !live && method !== "device";
        if (!live) failures.clear();
        reading.state=video.paused ? "paused" : "playing";
        if(method==="device" && session?.rendered() && reading.firstFrameMs===null) reading.firstFrameMs=Math.round(performance.now()-reading.opened);
        applyPolicy();holdPosition();
        // waiting can precede loadeddata and never fire a second time.
        if (video.readyState < 3) monitorStall();
        if (live && wasWanted) observePicture();
      }
      function observePicture() {
        clearInterval(watch);
        const since = performance.now();
        let said = false;
        const look = () => {
          if (current !== generation) return;
          const picture = session ? session.picture() : video.videoWidth === undefined ? undefined : video.videoWidth > 0;
          if (radio || picture) {
            clearInterval(watch);
            failures.clear();
            outcomes.length = 0;
            shownOnce = true;
            if (said) message("");
            memory?.remember(channel, choiceOf(attempt));
            return;
          }
          if (picture === undefined || video.paused) return;
          const waited = (performance.now() - since) / 1000;
          if (!resigned && queue.length && waited >= picturePatience(false, true)) {
            audible ||= attempt;
            opening = true;
            failed("Aucune image.", undefined, { silent: false, pictureless: true });
          } else if (!said && waited >= (resigned ? 0 : picturePatience(false, false))) {
            said = true;
            message(soundOnlyNote);
          }
        };
        if (!radio) watch = setInterval(look, 1000);
        look();
      }
      if (method === "device") {
        closeMediaSession();
        session = deviceSession(video, url, {
          engine: player, autoplay: wasWanted, startAt, timeout, silence, start, live,
          ready() { if (current === generation) settle(); },
          // What follows takes a film up where the player of the device left it.
          failed(reason, position, outcome) {
            if (current !== generation) return;
            if (Number.isFinite(position) && position >= 0) startAt = position;
            if (outcome?.seen) shownOnce = true;
            failed(reason, undefined, outcome);
          },
          loading() { if (current === generation) {reading.reconnections++;reading.interruptions++;reading.state="reconnecting"; message("Reconnexion…");} },
          buffer: () => bufferOf(url.href, live),
          cut: () => noteCut(url.href),
        });
        // Android gathers a few seconds of a stream before it shows it: the wait is said.
        message(note() || "Chargement…");
        session.open();
        return;
      }
      if (mediaSession && mediaSession.original !== url.href) closeMediaSession();
      let playbackURL = url.href;
      if (androidMediaURL(url)) {
        if (!mediaSession) mediaSession = { ...androidMedia({ action: "open", url: url.href, interactive }), original: url.href };
        if (!mediaSession.ok || !mediaSession.url) {
          failed("Android n’a pas pu ouvrir cette source vidéo.");
          return;
        }
        playbackURL = mediaSession.url;
      }
      const begin = () => {
        if (!wasWanted || current !== generation) return;
        video.play().catch((error) => {
          if (current !== generation || error.name === "AbortError") return;
          if (error.name === "NotAllowedError") {
            if (resumeAt == null) clearTimeout(timer);
            clearTimeout(told);
            wasWanted = false;
            reading.state = "paused";
            opening = false;
            message("Appuyez sur Lecture dans le lecteur.");
          } else failed("Ce format vidéo ne démarre pas dans le navigateur.");
        });
      };
      video.onerror = () => {
        if (!video.error) return;
        const code = video.error.code;
        failed(
          code === 3
            ? "Le navigateur ne peut pas décoder cette vidéo."
            : code === 2
              ? "La connexion au serveur vidéo a été interrompue."
              : "Le navigateur n’a pas pu ouvrir cette vidéo.", undefined,{network:code===2},
        );
      };
      const ready = () => {
        if (current !== generation) return;
        resumeAt = undefined;
        clearTimeout(timer);
        settle();
      };
      function waitForSeek(target) {
        resumeAt = target;
        if (resumeFrame != null) video.cancelVideoFrameCallback?.(resumeFrame);
        resumeFrame = null;
        clearTimeout(timer);
        timer = setTimeout(() => failed("Aucune image après la reprise."), timeout);
        video.onseeked = () => {
          if (current !== generation || video.seeking || resumeAt !== target || Math.abs(video.currentTime - target) > 2 || !video.videoWidth) return;
          video.onseeked = null;
          if (wasWanted && !video.paused && video.requestVideoFrameCallback) {
            const confirmFrame = (_now, frame) => {
              if (current !== generation || resumeAt !== target) return;
              resumeFrame = null;
              if (!video.seeking && frame.mediaTime >= target - 2) ready();
              else resumeFrame = video.requestVideoFrameCallback(confirmFrame);
            };
            resumeFrame = video.requestVideoFrameCallback(confirmFrame);
          } else ready();
        };
      }
      video.onloadeddata = () => {
        if (current !== generation) return;
        if (earlySeek) {
          video.onloadeddata = null;
          if (video.seeking) waitForSeek(startAt);
          else ready();
          return;
        }
        if (!(startAt > 0) || !Number.isFinite(video.duration) || startAt >= video.duration - 1) {
          ready();
          return;
        }
        video.onloadeddata = null;
        waitForSeek(startAt);
        try { video.currentTime = startAt; }
        catch { failed("La position de reprise est indisponible."); }
      };
      const lost = () => {
        if (current === generation && video.readyState < 2)
          failed("Le serveur vidéo ne fournit aucune image.", undefined, { network:true,silent: !received && !(video.readyState > 0), pictureless: received || video.readyState > 0 });
      };
      if (wasWanted) timer = setTimeout(() => {
        if (start && (received || video.readyState === 1)) timer = setTimeout(lost, start);
        else lost();
      }, silence);
      if (method === "native") {
        if (startAt > 0) video.preload = "auto";
        video.src = playbackURL;
        begin();
        return;
      }
      async function attach() {
        video.disableRemotePlayback = true;
        if (method === "ts") {
          const ts = await loadLibrary("mpegts", "mpegts-1.8.2.min.js");
          if (current !== generation) return;
          if (!ts.getFeatureList().mseLivePlayback) {
            failed("La lecture MPEG-TS est indisponible dans ce navigateur.");
            return;
          }
          ts.LoggingControl.enableAll = false;
          engine = ts.createPlayer(
            { type: "mpegts", isLive: video.dataset.kind !== "movie" && video.dataset.kind !== "episode", url: playbackURL },
            { enableWorker: false, autoCleanupSourceBuffer: Number.isFinite(retention),
              autoCleanupMaxBackwardDuration: retention + 20, autoCleanupMinBackwardDuration: retention },
          );
          engine.on(ts.Events.ERROR, (type, _detail, info) =>
            failed(
              type === ts.ErrorTypes.NETWORK_ERROR
                ? "Le flux MPEG-TS est inaccessible depuis ce navigateur."
                : "Le navigateur ne peut pas décoder ce flux MPEG-TS.",
              Number(info?.code ?? info?.status), {network:type===ts.ErrorTypes.NETWORK_ERROR},
            ),
          );
          if (ts.Events.MEDIA_INFO) engine.on(ts.Events.MEDIA_INFO, () => { received = true; });
          engine.attachMediaElement(video);
          if (current !== generation) return;
          engine.load();
          begin();
        } else {
          const Hls = await loadLibrary("Hls", "hls-1.7.4.min.js");
          if (current !== generation) return;
          if (!Hls.isSupported()) {
            failed("La lecture HLS est indisponible dans ce navigateur.");
            return;
          }
          // Some HTTPS playlists still spell same-provider segment addresses with http.
          class ProviderLoader extends Hls.DefaultConfig.loader {
            load(context, config, callbacks) {
              const resource = new URL(context.url, url);
              if (
                url.protocol === "https:" &&
                resource.protocol === "http:" &&
                resource.host === url.host
              ) {
                resource.protocol = "https:";
                context.url = resource.href;
              }
              super.load(context, config, callbacks);
            }
          }
          const streaming = video.dataset.kind === "live";
          engine = new Hls({ ...hlsSettings(streaming, bufferOf(url.href, streaming)), backBufferLength: streaming ? retention : 90, loader: ProviderLoader });
          // The richest sound in the preferred language, unless its viewer chose one: the most
          // channels, then the format that carries the most (Atmos, TrueHD, E-AC-3, DTS…).
          engine.on(Hls.Events.MANIFEST_PARSED, () => {
            if (current !== generation) return;
            const list = engine.audioTracks || [];
            const best = bestAudio(list.map(track => ({ language: track.lang, codec: track.audioCodec, name: track.name,
              description: track.audioDescription, channels: Number(String(track.attrs?.CHANNELS || "").split("/")[0]) || undefined })),
              [policy?.audioLanguage, interfaceLocale]);
            if (best >= 0 && best !== engine.audioTrack && !audioChosen) engine.audioTrack = best;
          });
          engine.on(Hls.Events.ERROR, (_event, error) => {
            if (error.fatal) {
              // A playlist served by one provider naming another: the relay does not chase it, and
              // the page says that instead of blaming the browser or hiding behind a status
              // (audit of 0.9.61, finding 3). VLC reads such a playlist; the page does not follow.
              const told = error.response?.code === OTHER_PROVIDER
                ? "La playlist mentionne un autre fournisseur ; la page ne suit que celui qui la sert." : "";
              failed(
                told || (error.type === Hls.ErrorTypes.NETWORK_ERROR
                  ? "La playlist HLS ou un segment vidéo est inaccessible depuis ce navigateur."
                  : "Le navigateur ne peut pas décoder ce flux HLS."),
                error.response?.code,
                { ...(told ? {told} : {}), network:error.type===Hls.ErrorTypes.NETWORK_ERROR },
              );
            }
          });
          if(Hls.Events.FRAG_LOADED) engine.on(Hls.Events.FRAG_LOADED,(_event,data)=>{
            if (generation!==current) return;
            const size=data?.frag?.stats?.loaded, seconds=data?.frag?.duration;
            if(Number.isFinite(size) && size>0 && Number.isFinite(seconds) && seconds>0) reading.bitrateKbps=Math.round(8*size/seconds/1000);
          });
          if (Hls.Events.MANIFEST_LOADED) engine.on(Hls.Events.MANIFEST_LOADED, () => { received = true; });
          engine.on(Hls.Events.MANIFEST_PARSED, begin);
          engine.loadSource(playbackURL);
          if (current !== generation) return;
          engine.attachMedia(video);
        }
      }
      attach().catch(() =>
        failed("Le module de lecture n’a pas pu ouvrir cette vidéo."),
      );
    }
    next(true); // stop() already released the previous stream.
  }
  play.serial=0;
  const nativeSubtitles = () => Array.from(video.textTracks || [])
    .filter(t => t.kind === "captions" || t.kind === "subtitles" || t.kind === "forced");
  function tracks(rich=false) {
    if (session) return session.tracks(rich);
    const audio = engine?.audioTracks
      ? engine.audioTracks.map((t, id) => ({
          id,
          label: t.name || t.lang || "Piste " + (id + 1),
          selected: engine.audioTrack === id, ...(rich ? {language:t.lang,description:!!t.audioDescription} : {}),
        }))
      : Array.from(video.audioTracks || [], (t, id) => ({
          id,
          label: t.label || t.language || "Piste " + (id + 1),
          selected: t.enabled, ...(rich ? {language:t.language,description:t.kind==="descriptions",commentary:t.kind==="commentary"} : {}),
        }));
    const subtitles = engine?.subtitleTracks?.length ? engine.subtitleTracks.map((t,id)=>({id,label:t.name || t.lang || "Piste "+(id+1),selected:engine.subtitleTrack===id,...(rich ? {language:t.lang,forced:t.forced===true} : {})})) : nativeSubtitles().map((t, id) => ({
      id,
      label: t.label || t.language || "Piste " + (id + 1),
      selected: t.mode === "showing", ...(rich ? {language:t.language,forced:t.kind==="forced"} : {}),
    }));
    if (subtitles.length)
      subtitles.unshift({
        id: -1,
        label: "Désactivés",
        selected: !subtitles.some((t) => t.selected),
      });
    return { audio, subtitles };
  }
  function selectTrack(kind, id) {
    if (kind === "audio") audioChosen = true;
    if (session) {
      session.select(kind, id);
      return;
    }
    if (kind === "audio") {
      if (engine?.audioTracks) engine.audioTrack = id;
      else
        Array.from(video.audioTracks || []).forEach(
          (t, n) => (t.enabled = n === id),
        );
    } else if (engine?.subtitleTracks?.length) { engine.subtitleTrack=id; engine.subtitleDisplay=id>=0; } else
      nativeSubtitles().forEach(
        (t, n) => (t.mode = n === id ? "showing" : "disabled"),
      );
  }
  return { stop, play, tracks, selectTrack, liveRange, report, applyPolicy, forgetReport(){lastReport=null;}, get lastPosition(){return lastPosition;} };
}
