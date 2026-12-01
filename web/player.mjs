import { isPackagedAsset } from "./desktop.mjs";

const libraries = new Map();
function loadLibrary(name, file) {
  if (!libraries.has(name)) {
    libraries.set(
      name,
      new Promise((resolve, reject) => {
        const script = document.createElement("script");
        script.src = new URL("./vendor/" + file, import.meta.url).href;
        script.onload = () => resolve(window[name]);
        script.onerror = () => {
          libraries.delete(name);
          script.remove();
          reject(new Error("Module vidéo indisponible."));
        };
        document.head.append(script);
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

function attempts(video, addresses) {
  const list = [];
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
  return list;
}

export function createPlayer(video, message, timeoutSeconds = () => 20, liveBufferMinutes = () => 15) {
  let generation = 0,
    engine,
    timer;
  let joinedAt = null;
  let arrival = null;
  let bufferedLive = false;
  let retention = 900;
  function liveRange() {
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
  const initialRemotePlayback = video.disableRemotePlayback;
  function reset() {
    generation++;
    clearTimeout(timer);
    video.onerror = video.onloadeddata = video.onseeked = null;
    delete video.dataset.positioning;
    joinedAt = null;
    arrival = null;
    bufferedLive = false;
    if (engine) {
      const old = engine;
      engine = null;
      old.destroy();
    }
    video.pause();
    video.removeAttribute("src");
    video.load();
    video.disableRemotePlayback = initialRemotePlayback;
  }
  let mediaSession;
  function closeMediaSession() {
    if (mediaSession?.session) androidMedia({ action: "close", session: mediaSession.session });
    mediaSession = null;
  }
  function stop() {
    reset();
    closeMediaSession();
    delete video.dataset.failed;
    video.hidden = true;
  }
  function play(address, autoplay = true, alternatives = [], startAt = 0, interactive = true) {
    stop();
    video.hidden = false;
    retention = liveBufferMinutes() === 0 ? Infinity : 900;
    const queue = attempts(video, [address, ...alternatives]);
    const failures = new Map();
    function next() {
      reset();
      const current = generation;
      const attempt = queue.shift();
      if (!attempt) {
        closeMediaSession();
        video.dataset.failed = "true";
        video.dispatchEvent(new Event("fluxplaystate"));
        const denied = [...failures.values()].some(f => f.status === 511);
        message(denied ? "Le serveur répond HTTP 511. Vérifiez l’accès réseau et les connexions actives de votre abonnement, puis réessayez." :
          failures.size ? "Lecture impossible. " + [...failures.values()].map(f => f.text).join(" · ") : "Lecture impossible. Aucune adresse vidéo compatible.",
        );
        return;
      }
      message("");
      if (video.dataset.kind === "live") joinedAt = performance.now();
      if (startAt > 0) video.dataset.positioning = "true";
      const { url, method } = attempt;
      bufferedLive = method === "hls" || method === "ts";
      function failed(reason, status) {
        if (current !== generation) return;
        const ext = url.pathname.split(".").pop().toLowerCase();
        const format = method === "hls" || ext === "m3u8" ? "HLS" :
          method === "ts" || ["ts", "m2ts"].includes(ext) ? "MPEG-TS" : "Vidéo";
        const http = Number.isInteger(status) && status >= 400 && status <= 599;
        if (http || !failures.get(format)?.http)
          failures.set(format, { http, status, text: format + " — " + (http ? "HTTP " + status : reason) });
        next();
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
      const start = () => {
        if (!autoplay || current !== generation) return;
        video.play().catch((error) => {
          if (current !== generation || error.name === "AbortError") return;
          if (error.name === "NotAllowedError") {
            clearTimeout(timer);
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
              : "Le navigateur n’a pas pu ouvrir cette vidéo.",
        );
      };
      const timeout = 1000 * Math.min(90, Math.max(5, Number(timeoutSeconds()) || 20));
      const ready = () => {
        if (current !== generation) return;
        clearTimeout(timer);
        delete video.dataset.positioning;
        message("");
      };
      video.onloadeddata = () => {
        if (current !== generation) return;
        if (!(startAt > 0) || !Number.isFinite(video.duration) || startAt >= video.duration - 1) {
          ready();
          return;
        }
        video.onloadeddata = null;
        clearTimeout(timer);
        timer = setTimeout(() => failed("Aucune image après la reprise."), timeout);
        video.onseeked = () => {
          if (current !== generation || Math.abs(video.currentTime - startAt) > 2 || !video.videoWidth) return;
          video.onseeked = null;
          if (autoplay && !video.paused && video.requestVideoFrameCallback) {
            const confirmFrame = (_now, frame) => {
              if (current !== generation) return;
              if (frame.mediaTime >= startAt - 2) ready();
              else video.requestVideoFrameCallback(confirmFrame);
            };
            video.requestVideoFrameCallback(confirmFrame);
          } else ready();
        };
        try { video.currentTime = startAt; }
        catch { failed("La position de reprise est indisponible."); }
      };
      if (autoplay) timer = setTimeout(() => {
        if (current === generation && video.readyState < 2) failed("Le serveur vidéo ne fournit aucune image.");
      }, timeout);
      if (method === "native") {
        if (startAt > 0) video.preload = "auto";
        video.src = playbackURL;
        start();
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
              Number(info?.code ?? info?.status),
            ),
          );
          engine.attachMediaElement(video);
          engine.load();
          start();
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
          engine = new Hls({ maxBufferLength: 30, backBufferLength: video.dataset.kind === "live" ? retention : 90, loader: ProviderLoader });
          engine.on(Hls.Events.ERROR, (_event, error) => {
            if (error.fatal)
              failed(
                error.type === Hls.ErrorTypes.NETWORK_ERROR
                  ? "La playlist HLS ou un segment vidéo est inaccessible depuis ce navigateur."
                  : "Le navigateur ne peut pas décoder ce flux HLS.",
                error.response?.code,
              );
          });
          engine.on(Hls.Events.MANIFEST_PARSED, start);
          engine.loadSource(playbackURL);
          engine.attachMedia(video);
        }
      }
      attach().catch(() =>
        failed("Le module de lecture n’a pas pu ouvrir cette vidéo."),
      );
    }
    next();
  }
  function tracks() {
    const audio = engine?.audioTracks
      ? engine.audioTracks.map((t, id) => ({
          id,
          label: t.name || t.lang || "Piste " + (id + 1),
          selected: engine.audioTrack === id,
        }))
      : Array.from(video.audioTracks || [], (t, id) => ({
          id,
          label: t.label || t.language || "Piste " + (id + 1),
          selected: t.enabled,
        }));
    const subtitles = Array.from(video.textTracks || [], (t, id) => ({
      id,
      label: t.label || t.language || "Piste " + (id + 1),
      selected: t.mode === "showing",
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
    if (kind === "audio") {
      if (engine?.audioTracks) engine.audioTrack = id;
      else
        Array.from(video.audioTracks || []).forEach(
          (t, n) => (t.enabled = n === id),
        );
    } else
      Array.from(video.textTracks || []).forEach(
        (t, n) => (t.mode = n === id ? "showing" : "disabled"),
      );
  }
  return { stop, play, tracks, selectTrack, liveRange };
}
