import { t as uiText } from "./interface-language.mjs";
import { button, el, namedButton } from "./desktop.mjs";
import { createPlayer } from "./player.mjs";
import { filmOf, followTrailers, trailerFilter } from "./trailers.mjs";
import { trailerRoute } from "./metadata.mjs";

/** The trailer of a film inside its sheet, never the film itself: "extrait du film tu démarres le
    film c nase, on avait dit bande annonce youtube, fallback autre site" (David, 3/12). */
export function filmPreview(item, dialog, signal, { online = () => true, language = () => "fr", tmdb = () => null, hideWhenNone = false } = {}) {
  // Five seconds, as on the Apple TV: "mets pas 3s extrait film serie, plutot 5s" (David, 2/12).
  const delay = 5000;
  let timer, frame, cancelled = false, overlay, player, mediaSlot, host, routes = [], search, details, searched = false;
  const visible = () => !signal.aborted && dialog.open && !document.hidden &&
    !document.querySelector("dialog[open]:not(#detail-dialog)");
  let releaseEmbed, active;
  // A trailer that does not answer is not tried again in this sheet.
  const failed = new Set(), keyOf = route => route.dailymotion || route.youtube || route.url;
  const left = () => routes.filter(route => !failed.has(keyOf(route)));
  const nav = el("div", null, "preview-toolbar");
  const controls = el("div", null, "preview-actions");
  // The key of the trailer holds its place from the opening of the sheet, as on the Mac: dimmed
  // while the search runs, plain when there is none, and the countdown runs along its foot (David,
  // 4/12 and 6/12). No ✕ key to stay on the sheet: any gesture cancels the countdown.
  const trigger = button("", () => activate(), "play", "trailer-key");
  const triggerText = document.createTextNode(uiText("Bande-annonce"));
  trigger.append(triggerText);
  const indicator = el("span", null, "preview-progress");
  const label = el("span"), bar = el("progress");
  bar.max = delay;
  indicator.hidden = true;
  indicator.append(bar, label);
  trigger.append(indicator);
  controls.append(trigger, nav);

  function name() {
    if (overlay) return uiText("Revoir la jaquette");
    if (left().length) return uiText("Bande-annonce");
    if (routes.length) return uiText("Réessayer");
    if (!searched) return uiText("Bande-annonce");
    return uiText("Pas de bande-annonce");
  }
  function setName() {
    const text = name();
    triggerText.textContent = text;
    trigger.title = text;
    trigger.setAttribute("aria-label", text);
    trigger.disabled = !(overlay || left().length || routes.length);
    // In the sheet of a series the key is there only when a trailer is known: most series have none.
    controls.hidden = hideWhenNone && trigger.disabled;
    trigger.classList.toggle("is-searching", !searched && !routes.length && !overlay);
  }
  function activate() {
    if (overlay) { close(true); return; }
    start(false);
  }
  setName();

  function progress(text, value) {
    label.textContent = text;
    indicator.hidden = !text;
    bar.setAttribute("aria-label", text || uiText("Chargement de l’aperçu"));
    if (value == null) bar.removeAttribute("value");
    else bar.value = value;
  }
  function cancel() {
    cancelled = true;
    clearTimeout(timer);
    clearTimeout(frame);
    timer = undefined;
    if (!overlay) progress("");
  }
  function close(restore) {
    const current = overlay;
    overlay = null;
    active = null;
    releaseEmbed?.();
    releaseEmbed = null;
    player?.stop();
    player = null;
    current?.remove();
    mediaSlot?.classList.remove("is-previewing");
    progress("");
    nav.replaceChildren();
    setName();
    if (restore && visible() && trigger.isConnected) trigger.focus();
  }
  function start(automatic, retry = false) {
    cancel();
    if (!visible() || overlay) return;
    // Asked for by hand, what did not answer is tried once more.
    if (!automatic && !retry && !left().length) failed.clear();
    const trailer = left()[0];
    if (!trailer) return;
    active = trailer;
    const current = overlay = el("section", null, "film-preview");
    current.setAttribute("aria-label", uiText("Bande-annonce"));
    const next = () => {
      if (overlay !== current) return;
      failed.add(keyOf(trailer));
      if (left().length) { close(nav.contains(document.activeElement)); start(automatic, true); return true; }
      return false;
    };
    const screen = el("div", null, "preview-screen");
    current.append(screen);
    mediaSlot.classList.add("is-previewing");
    mediaSlot.append(current);
    setName();
    progress(uiText("Chargement…"));
    if (trailer?.youtube) {
      const embed = el("iframe");
      embed.tabIndex = -1;
      embed.title = uiText("Bande-annonce YouTube");
      embed.allow = "autoplay; encrypted-media; fullscreen";
      embed.allowFullscreen = true;
      embed.referrerPolicy = "origin";
      const origin = "https://www.youtube-nocookie.com";
      let playing, listening = false, muted = automatic;
      const play = button(uiText("Lecture"), () => send({event:"command",func:playing ? "pauseVideo" : "playVideo"}));
      const sound = namedButton(muted ? uiText("Activer le son") : uiText("Couper le son"), () => {
        muted = !muted;
        send({event:"command",func:muted ? "mute" : "unMute"});
        sound.title = muted ? uiText("Activer le son") : uiText("Couper le son");
        sound.setAttribute("aria-label", sound.title);
      }, "audio");
      const fallback = () => {
        if (overlay !== current || next()) return;
        close(nav.contains(document.activeElement));
        progress(uiText("Bande-annonce indisponible."));
      };
      function send(message) { embed.contentWindow?.postMessage(JSON.stringify(message), origin); }
      function receive(event) {
        if (event.origin !== origin || event.source !== embed.contentWindow) return;
        let data;
        try { data = typeof event.data === "string" ? JSON.parse(event.data) : event.data; }
        catch { return; }
        if (data?.event === "onError") { fallback(); return; }
        const state = data?.event === "onStateChange" ? data.info : data?.info?.playerState;
        if (!listening && (data?.event === "onReady" || state === 1 || state === 2)) {
          listening = true;
          clearInterval(handshake);
          for (const name of ["onError", "onStateChange"]) send({event:"command",func:"addEventListener",args:[name]});
        }
        if (state === 0 && playing) { close(nav.contains(document.activeElement)); return; }
        if ((state === 1 || state === 2) && playing !== (state === 1)) {
          playing = state === 1;
          play.textContent = playing ? uiText("Pause") : uiText("Lecture");
          clearTimeout(deadline);
          progress("");
        }
      }
      const deadline = setTimeout(fallback, 15000);
      const handshake = setInterval(() => send({event:"listening",id:"flux-preview"}), 500);
      releaseEmbed = () => { embed.onerror = null; clearTimeout(deadline); clearInterval(handshake); window.removeEventListener("message",receive); };
      window.addEventListener("message", receive);
      embed.onerror = fallback;
      embed.src = "https://www.youtube-nocookie.com/embed/" + trailer.youtube +
        "?enablejsapi=1&origin=" + encodeURIComponent(location.origin) + "&autoplay=1&playsinline=1&mute=" + (automatic ? "1" : "0");
      nav.append(play, sound);
      screen.append(embed);
      if (!automatic) play.focus({preventScroll:true});
      return;
    }
    if (trailer?.dailymotion) {
      // The second embed player, for the French trailers that no other source keeps. Its own
      // controls play it and say when a video is gone; the sheet only waits for the embed and
      // lets it go to the next trailer when the address does not answer.
      const embed = el("iframe");
      embed.tabIndex = -1;
      embed.title = uiText("Bande-annonce");
      embed.allow = "autoplay; encrypted-media; fullscreen";
      embed.allowFullscreen = true;
      embed.referrerPolicy = "origin";
      const fail = () => {
        if (overlay !== current || next()) return;
        close(false);
        progress(uiText("Bande-annonce indisponible."));
      };
      const deadline = setTimeout(fail, 15000);
      releaseEmbed = () => { clearTimeout(deadline); embed.onerror = embed.onload = null; };
      embed.onload = () => {
        if (overlay !== current) return;
        clearTimeout(deadline);
        progress("");
      };
      embed.onerror = fail;
      embed.src = "https://www.dailymotion.com/embed/video/" + encodeURIComponent(trailer.dailymotion) +
        "?autoplay=1&mute=" + (automatic ? "1" : "0");
      screen.append(embed);
      return;
    }
    const video = el("video");
    video.playsInline = true;
    video.muted = automatic;
    const status = el("p", null, "preview-message");
    status.setAttribute("role", "status");
    function load(interactive = !automatic) {
      progress(uiText("Chargement…"));
      play.textContent = uiText("Lecture");
      player.play(trailer.url, true, [], 0, interactive);
    }
    const play = button(uiText("Lecture"), () => {
      if (video.dataset.failed) load(true);
      else if (video.paused) video.play().catch(() => { status.textContent = uiText("Lecture indisponible."); });
      else video.pause();
    });
    const sound = namedButton(video.muted ? uiText("Activer le son") : uiText("Couper le son"), () => {
      video.muted = !video.muted;
      sound.title = video.muted ? uiText("Activer le son") : uiText("Couper le son");
      sound.setAttribute("aria-label", sound.title);
    }, "audio");
    function finish() { close(nav.contains(document.activeElement)); }
    video.onplaying = () => { play.textContent = uiText("Pause"); progress(""); status.textContent = ""; };
    video.onpause = () => { if (!video.dataset.failed) play.textContent = uiText("Lecture"); };
    video.onended = finish;
    releaseEmbed = () => { video.onended = video.onplaying = video.onpause = null; };
    nav.append(play, sound);
    screen.append(video);
    current.append(status);
    if (!automatic) play.focus({preventScroll:true});
    player = createPlayer(video, message => {
      if (overlay !== current) return;
      if (video.dataset.failed) {
        if (next()) return;
        if (automatic) { close(nav.contains(document.activeElement)); return; }
        play.textContent = uiText("Réessayer");
      }
      if (message) progress("");
      status.textContent = message;
    });
    load();
  }
  function update(info, controlHost, slot, ready) {
    if (signal.aborted) return;
    mediaSlot = slot;
    host = controlHost;
    if (controls.parentNode !== host) host.append(controls);
    setName();
    if (!ready) return;
    // The provider may identify the film after the first search has started.
    const film = filmOf(info), previous = details && filmOf(details);
    const changed = previous && Object.keys(film).some(key => film[key] !== previous[key]);
    const provider = trailerRoute(info.trailer), allowed = trailerFilter(info);
    if (details && ((info.trailer || "") !== (details.trailer || "") ||
        (changed && !(provider?.url && allowed(provider))) || !routes.every(allowed) || (active && !allowed(active)))) {
      search?.abort();
      search = null;
      searched = false;
      if (active && (!provider || keyOf(active) !== keyOf(provider) || !allowed(active))) close(nav.contains(document.activeElement));
      routes = [];
    }
    details = info;
    visibility();
  }
  function follow() {
    if (!details || search || searched) return;
    const job = search = new AbortController(), allowed = online();
    void followTrailers(details, language(), job.signal, found => {
      if (job.signal.aborted) return;
      routes = found.filter(trailerFilter(details));
      // What was promised is gone: the countdown stops with it, and the key says so.
      if (!left().length && timer) { clearTimeout(timer); clearTimeout(frame); timer = undefined; progress(""); }
      setName();
      countDown();
    }, allowed ? undefined : null, allowed ? tmdb() : null).catch(() => {}).then(() => {
      if (job.signal.aborted) return;
      search = null;
      searched = true;
      setName();
    });
  }
  function countDown() {
    if (cancelled || timer || overlay || !left().length) return;
    const startTime = performance.now();
    function tick() {
      const elapsed = Math.min(delay, performance.now() - startTime);
      const remaining = Math.ceil((delay - elapsed) / 1000);
      progress(remaining + " s", elapsed);
      if (elapsed < delay) frame = setTimeout(tick, 100);
    }
    tick();
    timer = setTimeout(() => start(true), delay);
  }
  function interaction(e) {
    if (e.type === "keydown" && !["ArrowDown","ArrowUp","ArrowLeft","ArrowRight","Tab","Enter"," ","Escape"].includes(e.key)) return;
    cancel();
  }
  const gestures = ["pointerdown","keydown","wheel","touchstart"];
  for (const type of gestures) dialog.addEventListener(type, interaction, true);
  function stop() {
    search?.abort();
    search = null;
    cancel();
    close(false);
  }
  function visibility() {
    if (!visible()) stop();
    else follow();
  }
  document.addEventListener("visibilitychange", visibility);
  // Older TV WebViews do not dispatch dialog toggle events.
  const observer = new MutationObserver(visibility);
  observer.observe(document.body, {subtree:true, attributes:true, attributeFilter:["open"]});
  signal.addEventListener("abort", () => {
    for (const type of gestures) dialog.removeEventListener(type, interaction, true);
    document.removeEventListener("visibilitychange", visibility);
    observer.disconnect();
    stop();
  }, {once:true});
  return { update, stop };
}
