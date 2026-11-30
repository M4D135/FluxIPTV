import { button, el } from "./desktop.mjs";
import { createPlayer } from "./player.mjs";

export function filmPreview(item, dialog, signal) {
  const delay = 3000;
  let movie = item, timer, frame, cancelled = false, overlay, player, mediaSlot;
  const controls = el("div", null, "preview-actions");
  const trigger = button("Extrait du film", () => start(false), "play");
  const label = el("span"), bar = el("progress");
  bar.max = delay;
  const stay = button("Rester sur la fiche", cancel, "pause");
  const countdown = el("div", null, "preview-countdown");
  countdown.append(label, bar, stay);
  controls.append(trigger, countdown);

  function trailerURL() {
    for (const address of [movie.trailer, movie.trailer_url, movie.preview_url]) {
      try {
        const u = new URL(address);
        if (["https:", "http:"].includes(u.protocol) && /\.(mp4|m3u8|mov|m4v|webm)$/i.test(u.pathname))
          return u.href;
      } catch {}
    }
    return null;
  }
  function cancel() {
    cancelled = true;
    clearTimeout(timer);
    cancelAnimationFrame(frame);
    if (document.activeElement === stay) trigger.focus();
    countdown.hidden = true;
  }
  function close(restore) {
    const current = overlay;
    overlay = null;
    if (!current) return;
    player?.stop();
    player = null;
    mediaSlot.classList.remove("is-previewing");
    current.remove();
    trigger.disabled = false;
    if (restore && dialog.open && trigger.isConnected) trigger.focus();
  }
  function start(automatic) {
    cancel();
    if (signal.aborted || !dialog.open || overlay || document.querySelector("dialog[open]:not(#detail-dialog)")) return;
    const trailer = trailerURL(), url = trailer || item.url;
    if (!url) return;
    overlay = el("section", null, "film-preview");
    overlay.setAttribute("aria-label", trailer ? "Bande-annonce" : "Extrait du film");
    const back = button("Revoir la jaquette", () => close(true), "back");
    const nav = el("div", null, "preview-toolbar");
    const video = el("video");
    video.playsInline = true;
    video.muted = automatic;
    const play = button("Lecture", () => {
      if (video.paused) video.play().catch(() => status.textContent = "Lecture indisponible.");
      else video.pause();
    });
    const sound = button(video.muted ? "Activer le son" : "Couper le son", () => {
      video.muted = !video.muted;
      sound.textContent = video.muted ? "Activer le son" : "Couper le son";
    });
    const status = el("p", null, "preview-message");
    status.setAttribute("role", "status");
    const current = overlay;
    function finish() { close(current.contains(document.activeElement)); }
    function load(address, excerpt) {
      const capped = excerpt;
      video.ontimeupdate = () => { if (capped && video.currentTime >= 30) finish(); };
      player = createPlayer(video, message => {
        if (overlay !== current) return;
        if (message && !capped && item.url && (video.error || message.startsWith("Lecture impossible")) && address !== item.url) {
          player.stop();
          load(item.url, true);
          return;
        }
        status.textContent = message;
      });
      player.play(address, true);
    }
    video.onplaying = () => { play.textContent = "Pause"; status.textContent = ""; };
    video.onpause = () => { play.textContent = "Lecture"; };
    video.onended = finish;
    nav.append(play, sound, back);
    overlay.append(video, nav, status);
    mediaSlot.classList.add("is-previewing");
    mediaSlot.append(overlay);
    if (!automatic) play.focus({preventScroll:true});
    trigger.disabled = true;
    load(url, !trailer);
  }
  function update(info, host, slot) {
    mediaSlot = slot;
    movie = info;
    trigger.lastChild.textContent = trailerURL() ? "Bande-annonce" : "Extrait du film";
    controls.hidden = !item.url && !trailerURL();
    if (controls.parentNode !== host) host.append(controls);
    if (cancelled || controls.hidden || timer) return;
    const startTime = performance.now();
    function tick() {
      const elapsed = Math.min(delay, performance.now() - startTime);
      bar.value = elapsed;
      label.textContent = trigger.textContent.trim() + " dans " + Math.ceil((delay - elapsed) / 1000) + " s";
      if (elapsed < delay) frame = requestAnimationFrame(tick);
    }
    countdown.hidden = false;
    tick();
    timer = setTimeout(() => start(true), delay);
  }
  function interaction(e) {
    if (e.type === "keydown" && !["ArrowDown","ArrowUp","ArrowLeft","ArrowRight","Tab","Enter"," ","Escape"].includes(e.key)) return;
    cancel();
  }
  for (const type of ["pointerdown","keydown","wheel","touchstart"])
    dialog.addEventListener(type, interaction, {capture:true, signal});
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) { cancel(); close(false); }
  }, {signal});
  document.addEventListener("toggle", event => {
    if (event.target instanceof HTMLDialogElement && event.target !== dialog && event.target.open) { cancel(); close(false); }
  }, {capture:true, signal});
  signal.addEventListener("abort", () => { cancel(); close(false); }, {once:true});
  return { update, stop() { cancel(); close(false); } };
}
