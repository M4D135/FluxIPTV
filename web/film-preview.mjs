import { t as uiText } from "./interface-language.mjs";
import { el, namedButton, renameKey } from "./desktop.mjs";
import { createPlayer } from "./player.mjs";
import { followTrailers } from "./trailers.mjs";

const youtube = "https://www.youtube-nocookie.com";
let youtubePage;
/** Where the player of YouTube is framed. The page of the application on Windows and Linux,
    flux://app, has no web address to give it, and YouTube answers « erreur 153 » there (19/12): the
    application serves a page of its own on this computer that passes the messages both ways
    (ports/desktop/trailer-page.cjs). Android TV and the web frame the player directly. */
function framePage() {
  if (location.protocol === "https:") return Promise.resolve(null);
  youtubePage ??= fetch("-/trailer-page").then(answer => answer.ok ? answer.text() : "")
    .then(address => /^http:\/\/127\.0\.0\.1:\d+\/[\w.-]+$/.test(address) ? address : null, () => null);
  // Only a page found is kept: the next trailer asks again.
  return youtubePage.then(address => address || (youtubePage = undefined, null));
}

/** The trailer of a film inside its sheet, never the film itself: "extrait du film tu démarres le
    film c nase, on avait dit bande annonce youtube, fallback autre site" (David, 3/12). */
export function filmPreview(item, dialog, signal, { online = () => true, language = () => "fr", tmdb = () => null, hideWhenNone = false } = {}) {
  // Five seconds, as on the Apple TV: "mets pas 3s extrait film serie, plutot 5s" (David, 2/12).
  const delay = 5000;
  let timer, frame, cancelled = false, overlay, player, mediaSlot, host, routes = [], followed = false, searched = false;
  let releaseEmbed;
  // A trailer that does not answer is not tried again in this sheet.
  const failed = new Set(), keyOf = route => route.youtube || route.url;
  const left = () => routes.filter(route => !failed.has(keyOf(route)));
  const nav = el("div", null, "preview-toolbar");
  const controls = el("div", null, "preview-actions");
  // The key of the trailer holds its place from the opening of the sheet, as on the Mac: dimmed
  // while the search runs, plain when there is none, and the countdown runs along its foot (David,
  // 4/12 and 6/12). No ✕ key to stay on the sheet: any gesture cancels the countdown. It wears its
  // sign only, a square while the trailer plays (19/12); what it waits for is written beside it.
  const trigger = namedButton(uiText("Bande-annonce"), () => activate(), "playbox", "trailer-key");
  const indicator = el("span", null, "preview-progress");
  const label = el("span", null, "preview-note"), bar = el("progress");
  bar.max = delay;
  // Nothing found is written beside the grey key, where « Pas de b… » was cut inside it (19/12).
  const none = el("span", uiText("Pas de bande-annonce"), "preview-note");
  indicator.hidden = label.hidden = none.hidden = true;
  indicator.append(bar);
  trigger.append(indicator);
  controls.append(trigger, label, none, nav);
  const sayNone = () => { none.hidden = !label.hidden || !(searched && trigger.disabled); };

  function name() {
    if (overlay) return uiText("Revoir la jaquette");
    if (left().length) return uiText("Bande-annonce");
    if (routes.length) return uiText("Réessayer");
    if (!searched) return uiText("Bande-annonce");
    return uiText("Pas de bande-annonce");
  }
  function setName() {
    renameKey(trigger, name(), overlay ? "stop" : "playbox");
    trigger.disabled = !(overlay || left().length || routes.length);
    // In the sheet of a series the key is there only when a trailer is known: most series have none.
    controls.hidden = hideWhenNone && trigger.disabled;
    trigger.classList.toggle("is-searching", !searched && !routes.length && !overlay);
    sayNone();
  }
  function activate() {
    if (overlay) { close(true); return; }
    start(false);
  }
  setName();

  function progress(text, value, still = false) {
    label.textContent = text;
    label.hidden = !text;
    indicator.hidden = !text || still;
    bar.setAttribute("aria-label", text || uiText("Chargement de l’aperçu"));
    if (value == null) bar.removeAttribute("value");
    else bar.value = value;
    sayNone();
  }
  function cancel() {
    cancelled = true;
    clearTimeout(timer);
    cancelAnimationFrame(frame);
    if (!overlay) progress("");
  }
  function close(restore) {
    const current = overlay;
    overlay = null;
    releaseEmbed?.();
    releaseEmbed = null;
    player?.stop();
    player = null;
    current?.remove();
    mediaSlot?.classList.remove("is-previewing");
    progress("");
    nav.replaceChildren();
    setName();
    if (restore && dialog.open && trigger.isConnected) trigger.focus();
  }
  function start(automatic, retry = false) {
    cancel();
    if (signal.aborted || !dialog.open || overlay || document.querySelector("dialog[open]:not(#detail-dialog)")) return;
    // Asked for by hand, what did not answer is tried once more.
    if (!automatic && !retry && !left().length) failed.clear();
    const trailer = left()[0];
    if (!trailer) return;
    const current = overlay = el("section", null, "film-preview");
    current.setAttribute("aria-label", uiText("Bande-annonce"));
    const next = () => {
      if (overlay !== current) return;
      failed.add(keyOf(trailer));
      if (left().length) { close(false); start(automatic, true); return true; }
      return false;
    };
    // The cover stays until the trailer really plays: the player waits in the sheet, transparent,
    // and a white frame or a black screen is never shown in its place (photo of David, 19/12).
    const reveal = () => {
      if (overlay !== current || current.classList.contains("is-playing")) return;
      current.classList.add("is-playing");
      mediaSlot.classList.add("is-previewing");
      progress("");
    };
    const finish = () => close(nav.contains(document.activeElement));
    const unavailable = () => {
      finish();
      progress(uiText("Bande-annonce indisponible."), null, true);
    };
    const screen = el("div", null, "preview-screen");
    current.append(screen);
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
      let playing = false, muted = automatic, origin = youtube, handshake;
      const play = namedButton(uiText("Lecture"), () => send({event:"command",func:playing ? "pauseVideo" : "playVideo"}), "play");
      const sound = namedButton(muted ? uiText("Activer le son") : uiText("Couper le son"), () => {
        muted = !muted;
        send({event:"command",func:muted ? "mute" : "unMute"});
        renameKey(sound, muted ? uiText("Activer le son") : uiText("Couper le son"), muted ? "mute" : "audio");
      }, muted ? "mute" : "audio");
      const fallback = () => {
        if (overlay !== current || next()) return;
        unavailable();
      };
      function send(message) { embed.contentWindow?.postMessage(JSON.stringify(message), origin); }
      function receive(event) {
        if (event.origin !== origin || event.source !== embed.contentWindow) return;
        let data;
        try { data = typeof event.data === "string" ? JSON.parse(event.data) : event.data; }
        catch { return; }
        if (data?.event === "onError") { fallback(); return; }
        if (data?.event === "onReady") {
          clearInterval(handshake);
          for (const name of ["onError", "onStateChange"]) send({event:"command",func:"addEventListener",args:[name]});
        }
        // 1 plays, 2 is paused, 0 is the end: the sheet closes as after a file.
        const state = data?.event === "onStateChange" ? data.info : data?.info?.playerState;
        if (state === 1 || state === 2) {
          playing = state === 1;
          renameKey(play, playing ? uiText("Pause") : uiText("Lecture"), playing ? "pause" : "play");
        }
        if (state === 1) { clearTimeout(deadline); reveal(); }
        if (state === 0) finish();
      }
      const deadline = setTimeout(fallback, 15000);
      releaseEmbed = () => { clearTimeout(deadline); clearInterval(handshake); window.removeEventListener("message",receive); };
      window.addEventListener("message", receive);
      embed.onerror = fallback;
      nav.append(play, sound);
      screen.append(embed);
      if (!automatic) play.focus({preventScroll:true});
      void framePage().then(page => {
        if (overlay !== current) return;
        if (page) {
          origin = new URL(page).origin;
          embed.src = page + "?" + new URLSearchParams({ v: trailer.youtube, mute: automatic ? "1" : "0" });
        } else embed.src = youtube + "/embed/" + trailer.youtube +
          "?enablejsapi=1&origin=" + encodeURIComponent(location.origin) + "&autoplay=1&playsinline=1&mute=" + (automatic ? "1" : "0");
        handshake = setInterval(() => send({event:"listening",id:"flux-preview"}), 500);
      });
      return;
    }
    const video = el("video");
    video.playsInline = true;
    video.muted = automatic;
    const status = el("p", null, "preview-message");
    status.setAttribute("role", "status");
    function load(interactive = !automatic) {
      progress(uiText("Chargement…"));
      renameKey(play, uiText("Lecture"), "play");
      player.play(trailer.url, true, [], 0, interactive);
    }
    // Before the first image, what the player says is written under the key of the trailer.
    const say = text => { if (current.classList.contains("is-playing")) status.textContent = text; else progress(text || uiText("Chargement…")); };
    const play = namedButton(uiText("Lecture"), () => {
      if (video.dataset.failed) load(true);
      else if (video.paused) video.play().catch(() => say(uiText("Lecture indisponible.")));
      else video.pause();
    }, "play");
    const sound = namedButton(video.muted ? uiText("Activer le son") : uiText("Couper le son"), () => {
      video.muted = !video.muted;
      renameKey(sound, video.muted ? uiText("Activer le son") : uiText("Couper le son"), video.muted ? "mute" : "audio");
    }, video.muted ? "mute" : "audio");
    video.onplaying = () => { renameKey(play, uiText("Pause"), "pause"); reveal(); status.textContent = ""; };
    video.onpause = () => { if (!video.dataset.failed) renameKey(play, uiText("Lecture"), "play"); };
    video.onended = finish;
    nav.append(play, sound);
    screen.append(video);
    current.append(status);
    if (!automatic) play.focus({preventScroll:true});
    player = createPlayer(video, message => {
      if (overlay !== current) return;
      if (video.dataset.failed) {
        if (!next()) unavailable();
        return;
      }
      say(message);
    });
    load();
  }
  function update(info, controlHost, slot, ready) {
    mediaSlot = slot;
    host = controlHost;
    if (controls.parentNode !== host) host.append(controls);
    setName();
    // What the provider names is known once its details are: nothing is asked elsewhere before.
    if (!ready || followed) return;
    followed = true;
    void followTrailers(info, language(), signal, found => {
      if (signal.aborted) return;
      routes = found;
      // What was promised is gone: the countdown stops with it, and the key says so.
      if (!left().length && timer) { clearTimeout(timer); cancelAnimationFrame(frame); timer = undefined; progress(""); }
      setName();
      countDown();
    }, online() ? undefined : async () => null, online() ? tmdb() : null).then(() => {
      if (signal.aborted) return;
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
      if (elapsed < delay) frame = requestAnimationFrame(tick);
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
  function visibility() {
    if (document.hidden) { cancel(); close(false); }
  }
  function otherDialog(event) {
    if (event.target instanceof HTMLDialogElement && event.target !== dialog && event.target.open) { cancel(); close(false); }
  }
  document.addEventListener("visibilitychange", visibility);
  document.addEventListener("toggle", otherDialog, true);
  signal.addEventListener("abort", () => {
    for (const type of gestures) dialog.removeEventListener(type, interaction, true);
    document.removeEventListener("visibilitychange", visibility);
    document.removeEventListener("toggle", otherDialog, true);
    cancel();
    close(false);
  }, {once:true});
  return { update, stop() { cancel(); close(false); } };
}
