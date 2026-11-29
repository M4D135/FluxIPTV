import { button, el, showDialog } from "./desktop.mjs";
import { createPlayer } from "./player.mjs";

export function filmPreview(item, dialog, signal) {
  const delay = 3000;
  let movie = item, timer, frame, cancelled = false, overlay, player;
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
    current.close();
    current.remove();
    if (restore && dialog.open && trigger.isConnected) trigger.focus();
  }
  function start(automatic) {
    cancel();
    if (signal.aborted || !dialog.open || overlay || document.querySelector("dialog[open]:not(#detail-dialog)")) return;
    const trailer = trailerURL(), url = trailer || item.url;
    if (!url) return;
    overlay = el("dialog", null, "sheet full film-preview");
    overlay.setAttribute("aria-label", trailer ? "Bande-annonce" : "Extrait du film");
    const back = button("Réduire l’aperçu", () => close(true), "back");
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
    function load(address, excerpt) {
      let capped = excerpt;
      video.ontimeupdate = () => { if (capped && video.currentTime >= 30) close(true); };
      player = createPlayer(video, message => {
        if (overlay !== current) return;
        if (message && !capped && item.url && video.error && address !== item.url) {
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
    video.onended = () => close(true);
    nav.append(back, el("strong", item.title), play, sound);
    overlay.append(nav, video, status);
    overlay.addEventListener("cancel", e => { e.preventDefault(); close(true); });
    overlay.addEventListener("close", () => { if (overlay === current) close(true); }, {once:true});
    document.body.append(overlay);
    showDialog(overlay);
    back.focus();
    load(url, !trailer);
  }
  function update(info, host) {
    movie = info;
    trigger.lastChild.textContent = trailerURL() ? "Bande-annonce" : "Extrait du film";
    controls.hidden = !item.url && !trailerURL();
    host.append(controls);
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
  signal.addEventListener("abort", () => { cancel(); close(false); }, {once:true});
  return update;
}
