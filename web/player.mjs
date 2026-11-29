let library;
function loadHLS() {
  if (!library) {
    library = new Promise((resolve, reject) => {
      const script = document.createElement("script");
      script.src = new URL("./vendor/hls-1.7.4.min.js", import.meta.url).href;
      script.onload = () => resolve(window.Hls);
      script.onerror = () => {
        library = null;
        reject(new Error("Le module de lecture HLS est indisponible."));
      };
      document.head.append(script);
    });
  }
  return library;
}

export function createPlayer(video, message) {
  let generation = 0;
  let engine;
  function stop() {
    generation++;
    video.onerror = null;
    engine?.destroy();
    engine = null;
    video.pause();
    video.removeAttribute("src");
    video.load();
    video.hidden = true;
  }
  async function play(address, autoplay = true) {
    stop();
    const current = generation;
    let url;
    try {
      url = new URL(address);
    } catch {
      message("Adresse de lecture invalide.");
      return;
    }
    if (
      !["https:", "http:"].includes(url.protocol) ||
      (location.protocol === "https:" && url.protocol !== "https:")
    ) {
      message(
        "Ce flux nécessite une adresse HTTPS pour être lu depuis ce site.",
      );
      return;
    }
    video.hidden = false;
    message("");
    const failed = () => {
      if (current === generation)
        message(
          "Lecture impossible. Vérifiez le format, la disponibilité du flux et les autorisations du fournisseur.",
        );
    };
    video.onerror = failed;
    const start = () => {
      if (!autoplay) return;
      if (current !== generation) return;
      video.play().catch((e) => {
        if (current !== generation || e.name === "AbortError") return;
        if (e.name === "NotAllowedError")
          message("Appuyez sur Lecture dans le lecteur.");
        else failed();
      });
    };
    const hls =
      /\.m3u8(?:$|[?#])/i.test(url.href) ||
      /^(m3u8|hls)$/i.test(url.searchParams.get("output") || "");
    if (hls && !video.canPlayType("application/vnd.apple.mpegurl")) {
      try {
        const Hls = await loadHLS();
        if (current !== generation) return;
        if (!Hls.isSupported()) {
          failed();
          return;
        }
        engine = new Hls({ maxBufferLength: 30 });
        engine.on(Hls.Events.ERROR, (_event, error) => {
          if (error.fatal) failed();
        });
        engine.on(Hls.Events.MANIFEST_PARSED, start);
        engine.loadSource(url.href);
        engine.attachMedia(video);
      } catch {
        failed();
      }
    } else {
      video.src = url.href;
      start();
    }
  }
  function tracks() {
    const audio = engine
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
      if (engine) engine.audioTrack = id;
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
