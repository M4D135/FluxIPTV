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
    if (!hls || video.canPlayType("application/vnd.apple.mpegurl"))
      list.push({ url, method: "native" });
    if (hls || ts) list.push({ url, method: hls ? "hls" : "ts" });
  }
  return list;
}

export function createPlayer(video, message, timeoutSeconds = () => 20) {
  let generation = 0,
    engine,
    timer;
  const initialRemotePlayback = video.disableRemotePlayback;
  function reset() {
    generation++;
    clearTimeout(timer);
    video.onerror = video.onloadeddata = null;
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
  function stop() {
    reset();
    delete video.dataset.failed;
    video.hidden = true;
  }
  function play(address, autoplay = true, alternatives = []) {
    stop();
    video.hidden = false;
    const queue = attempts(video, [address, ...alternatives]);
    const failures = new Map();
    function next() {
      reset();
      const current = generation;
      const attempt = queue.shift();
      if (!attempt) {
        video.dataset.failed = "true";
        video.dispatchEvent(new Event("fluxplaystate"));
        const denied = [...failures.values()].some(f => f.status === 511);
        message(denied ? "Le serveur répond HTTP 511. Vérifiez l’accès réseau et les connexions actives de votre abonnement, puis réessayez." :
          failures.size ? "Lecture impossible. " + [...failures.values()].map(f => f.text).join(" · ") : "Lecture impossible. Aucune adresse vidéo compatible.",
        );
        return;
      }
      message("");
      const { url, method } = attempt;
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
      video.onloadeddata = () => {
        if (current === generation) {
          clearTimeout(timer);
          message("");
        }
      };
      if (autoplay)
        timer = setTimeout(() => {
          if (current === generation && video.readyState < 2)
            failed("Le serveur vidéo ne fournit aucune image.");
        }, 1000 * Math.min(90, Math.max(5, Number(timeoutSeconds()) || 20)));
      if (method === "native") {
        video.src = url.href;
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
            { type: "mpegts", isLive: true, url: url.href },
            { enableWorker: false },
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
          engine = new Hls({ maxBufferLength: 30, loader: ProviderLoader });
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
          engine.loadSource(url.href);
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
  return { stop, play, tracks, selectTrack };
}
