import { t as uiText, interfaceLocale } from "./interface-language.mjs";
import { onHold, el, button, icon, namedButton, renameKey, showDialog } from "./desktop.mjs";
export function playbackTime(n) {
  n = Math.max(0, Math.floor(n) || 0);
  const h = Math.floor(n / 3600),
    m = Math.floor(n / 60) % 60,
    s = String(n % 60).padStart(2, "0");
  return h ? h + ":" + String(m).padStart(2, "0") + ":" + s : m + ":" + s;
}

export function mountControls(
  dialog,
  video,
  controller,
  { favorites, quickFavorite, settings, channels, guide, changeChannel, skipSeconds, episodes, adjacent, changeEpisode, hasEpisodes = () => false, remote = false, timer:openTimer, timerLabel, archive, recoveryVersion, canChangeVersion, canArchive, seekPreview },
) {
  const head = dialog.querySelector(".player-head");
  const native = globalThis.dockWindows;
  head.querySelector("#player-fav").remove();
  const full = namedButton(
    uiText("Plein écran"),
    () => {
      if (native) return native.toggleFullscreen();
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else if (dialog.requestFullscreen)
        dialog.requestFullscreen().catch(() => {});
      else video.webkitEnterFullscreen?.();
    },
    native ? "expand" : "layout",
  );
  function labelFull(active) {
    const label = active ? uiText("Quitter le plein écran") : uiText("Plein écran");
    full.title = label + (native ? " (F11)" : "");
    full.setAttribute("aria-label", label);
    if (native) full.replaceChildren(icon(active ? "contract" : "expand"));
  }
  if (native) {
    document.documentElement.classList.add("windows-desktop");
    full.setAttribute("aria-keyshortcuts", "F11 Control+Shift+F");
    native.onFullscreen(active => {
      dialog.classList.toggle("native-fullscreen", active);
      labelFull(active);
    });
  }
  const time = el("span", null, "pill");
  const programmes=native ? namedButton(uiText("Programmes"),()=>canArchive?.() ? archive?.() : guide?.(),"stack","player-programmes") : null;
  if (native) head.append(programmes, full);
  else head.append(full,time);
  const foot = el("div", null, "play-tray glass"),
    progress = el("div", null, "play-progress"),
    actions = el("div", null, "play-actions");
  const first = el("small", "0:00"),
    end = el("small", "");
  const scrub = el("input");
  scrub.type = "range";
  scrub.min = "0";
  scrub.max = "1000";
  scrub.value = "0";
  scrub.setAttribute("aria-label", uiText("Position de lecture"));
  let dragRange, pendingSeek, previewHideTimer;
  function clock() { return pendingSeek?.time ?? video.currentTime; }
  function applySeek(target, range) {
    if (!range) return;
    const time = Math.max(range[0], Math.min(range[1], target));
    if (Math.abs(time - video.currentTime) < 0.05 && !video.seeking) return;
    // A real seek can lower readyState to HAVE_METADATA until the decoder
    // produces the first picture. Keep the known range for repeated presses.
    pendingSeek = { time, range, deadline: performance.now() + 5000 };
    video.currentTime = time;
    refresh();
  }
  video.addEventListener("seeked", () => {
    if (!video.seeking) pendingSeek = null;
    refresh();
  });
  video.addEventListener("loadstart", () => { pendingSeek = null; dragRange = null; });
  function seekRange() {
    if (video.dataset.kind === "live") return controller.liveRange() || pendingSeek?.range;
    return Number.isFinite(video.duration) && video.duration > 0 ? [0, video.duration] : null;
  }
  function refresh() {
    if (pendingSeek && pendingSeek.deadline < performance.now()) pendingSeek = null;
    const live = video.dataset.kind === "live";
    const range = dragRange || seekRange();
    const shown = dragRange ? dragRange[0] + Number(scrub.value) * (dragRange[1] - dragRange[0]) / 1000 : clock();
    progress.hidden = live && !range;
    channelList.hidden = !live;
    if (guideButton) guideButton.hidden = !live;
    if (programmes) {
      programmes.hidden=!live && !canArchive?.();
      renameKey(programmes, uiText(live ? "Programmes" : "Revenir au direct"));
    }
    episodeList.hidden = live || !hasEpisodes();
    previous.hidden = !live && !(native && adjacent?.(-1));
    next.hidden = !live && !(native && adjacent?.(1));
    if (native) {
      renameKey(previous, live ? uiText("Précédente") : uiText("Précédent"));
      renameKey(next, live ? uiText("Suivante") : uiText("Suivant"));
      dialog.querySelector("#player-next").hidden = true;
    }
    rewind.hidden = forward.hidden = live && !range;
    if (native && live) forward.hidden = true;
    direct.hidden = !live || !range;
    archiveButton.hidden=!!native || !canArchive?.();fallbackButton.hidden=!failedVersion();
    if(timerButton && timerLabel) renameKey(timerButton, timerLabel());
    renameKey(rewind, "−" + skipSeconds() + " s");
    renameKey(forward, "+" + skipSeconds() + " s");
    for (const key of [rewind, forward]) key.querySelector(".skip-seconds").textContent = skipSeconds();
    first.textContent = live && range ? "−" + playbackTime(range[1] - range[0]) : playbackTime(shown);
    const lag = range ? range[1] - shown : 0;
    end.textContent = live && lag > 2 ? "−" + playbackTime(lag) + " · " + uiText("Direct") : live || !range ? uiText("Direct") : playbackTime(range[1]);
    scrub.disabled = !range;
    if (range && !dragRange) scrub.value = String(Math.round(1000 * (shown - range[0]) / (range[1] - range[0])));
    if (native) scrub.style.setProperty("--at", Number(scrub.value) / 10 + "%");
    const failed = video.dataset.failed === "true";
    renameKey(playback, failed ? uiText("Réessayer") : video.paused ? uiText("Lecture") : uiText("Pause"));
    if (native) {
      sign(playback, failed ? "refresh" : video.paused ? "play" : "pause");
      sign(sound, video.muted ? "mute" : "loud");
    } else playback.firstChild.textContent = failed ? "↻" : video.paused ? "▶" : "Ⅱ";
    renameKey(sound, video.muted ? uiText("Muet") : uiText("Son"));
    if (!native) time.textContent = new Intl.DateTimeFormat(interfaceLocale, {
      hour: "2-digit",
      minute: "2-digit",
    }).format(new Date());
  }
  /** Windows draws the signs of the Mac: a key changes its own only when its state does. */
  function sign(key, name) {
    if (key.dataset.sign === name) return;
    key.dataset.sign = name;
    key.firstChild.replaceWith(icon(name));
  }
  function seek(delta) {
    const range = seekRange();
    if (!range) return;
    const target=Math.max(range[0],Math.min(range[1],clock()+delta));
    applySeek(target,range);
    showThumbnail(target);
    clearTimeout(previewHideTimer);
    previewHideTimer=setTimeout(clearThumbnail,1100);
  }
  function toggle() {
    if (video.dataset.failed === "true") controller.retry();
    else if (video.paused) video.play().catch(() => {});
    else video.pause();
  }
  const controlLabels = new Map();
  // The round keys wear their sign without a name under it (19/12): the name is their title, and the
  // bubble of a key chosen by the remote.
  function control(label, glyph, fn) {
    const b = namedButton(uiText(label), fn);
    b.append(typeof glyph === "string" ? el("b", glyph) : glyph);
    actions.append(b);
    controlLabels.set(b, label);
    return b;
  }
  function seekButton(label, glyph, direction) {
    let timer, repeated = false;
    function jump() { seek(direction * skipSeconds()); wake(); }
    const key = control(label, glyph, () => {
      if (!repeated) jump();
      repeated = false;
    });
    function stop() { clearTimeout(timer); timer = undefined; }
    function start() {
      stop();
      repeated = false;
      const repeat = () => {
        if (!dialog.open || key.hidden) { stop(); return; }
        repeated = true;
        jump();
        timer = setTimeout(repeat, 250);
      };
      timer = setTimeout(repeat, 450);
    }
    key.addEventListener("pointerdown", event => {
      if (!event.isPrimary || event.button !== 0) return;
      key.setPointerCapture(event.pointerId);
      start();
    });
    for (const type of ["pointerup", "pointercancel", "lostpointercapture", "blur"])
      key.addEventListener(type, stop);
    key.addEventListener("keydown", event => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      if (!event.repeat && timer === undefined) start();
    });
    key.addEventListener("keyup", event => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      if (timer !== undefined && !repeated) jump();
      stop();
      repeated = false;
    });
    dialog.addEventListener("close", stop);
    window.addEventListener("blur", stop);
    return key;
  }
  const listSign = native ? "bullets" : "list";
  const channelList = control("Chaînes", icon(listSign), channels);
  const guideButton = native ? control("Guide TV", icon("guide"),guide) : null;
  const episodeList = control("Épisodes", icon(listSign), () => episodes?.());
  const step = direction => video.dataset.kind === "live" ? changeChannel(direction) : changeEpisode?.(direction);
  const previous = control("Précédente", "◀", () => step(-1));
  const rewind = seekButton("−15 s", "↶", -1);
  const playback = control("Lecture", "▶", toggle);
  const next = control("Suivante", "▶", () => step(1));
  const forward = seekButton("+15 s", "↷", 1);
  // The seconds of a jump are written inside its sign.
  for (const [key, name] of [[rewind, "back15"], [forward, "ahead15"]]) {
    sign(key, name);
    key.firstChild.append(el("small", String(skipSeconds()), "skip-seconds"));
  }
  const direct = control("Revenir au direct", "●", () => {
    const range = controller.liveRange();
    if (range) { applySeek(range[1], range); video.play().catch(() => {}); }
  });
  const favorite=control("Favori", icon("star"), favorites);
  onHold(favorite, quickFavorite);
  if (native) {
    actions.insertBefore(next,favorite);
    previous.classList.add("new-group");
    playback.classList.add("play-toggle");
    sign(previous,"previous");
    sign(next,"following");
    sign(direct,"onair");
    favorite.classList.add("new-group");
    favorite.classList.add("player-star");
    favorite.firstChild.replaceWith(icon("staroutline"),icon("star"));
  }
  const tracks=control("Langues", icon(native ? "captions" : "list"), () => {
    const d = document.querySelector("#message-dialog"),
      box = document.querySelector("#message-body");
    const groups = controller.tracks();
    const heading = el("h2", uiText(native ? "Audio et sous-titres" : "Langues et sous-titres"));
    if (native) heading.prepend(icon("captionsfull"));
    box.replaceChildren(heading);
    const columns=native ? el("div",null,"player-tracks") : box;
    if (native) box.append(columns);
    for (const [kind, arr] of Object.entries(groups)) {
      if (!arr.length && !native) continue;
      const column=native ? el("section") : columns;
      if (native) columns.append(column);
      column.append(el("h3", kind==="audio" ? uiText("Audio") : uiText("Sous-titres"), "eyebrow"));
      if (!arr.length) column.append(el("p", uiText(kind==="audio" ? "Ce flux n’annonce pas ses pistes audio." : "Ce flux n’annonce aucun sous-titre.")));
      for (const track of arr) {
        const key=button(track.id===-1 ? uiText("Désactivés") : track.label,()=>{
          controller.selectTrack(kind,track.id);
          d.close();
        },track.selected ? (native ? "checkedfull" : "check") : native ? "circle" : null,"assign-row");
        if (native) key.setAttribute("aria-pressed",String(track.selected));
        column.append(key);
      }
    }
    if (!native && !groups.audio.length && !groups.subtitles.length)
      box.append(el("p", uiText("Le flux ne fournit pas de pistes supplémentaires.")));
    if (native) columns.onkeydown=event=>{
      const key=event.target.closest("button");
      if (!key || !event.key.startsWith("Arrow")) return;
      const column=key.parentNode;
      const rtl=document.documentElement.dir==="rtl";
      let focus;
      if (event.key==="ArrowUp") focus=key.previousElementSibling;
      else if (event.key==="ArrowDown") focus=key.nextElementSibling;
      else {
        const other=(event.key==="ArrowLeft")!==rtl ? column.previousElementSibling : column.nextElementSibling;
        const list=other?.querySelectorAll("button");
        if (list?.length) focus=list[Math.min(list.length-1,Array.from(column.querySelectorAll("button")).indexOf(key))];
      }
      if (!focus?.matches("button")) return;
      event.preventDefault();event.stopPropagation();focus.focus();
    };
    if (native) heading.append(namedButton(uiText("Fermer"), () => d.close(), "close"));
    else box.append(namedButton(uiText("Fermer"), () => d.close(), "close"));
    showDialog(d);
    if (native) columns.querySelector('[aria-pressed="true"]')?.focus();
  });
  const failedVersion=()=>video.dataset.failed==="true" && canChangeVersion?.();
  const fallbackButton=control("Autre version",icon("list"),()=>recoveryVersion?.());
  const archiveButton=control("Guide et replay",icon("clock"),()=>archive?.());
  const timerButton=openTimer && !native ? control("Minuterie",icon("clock"),openTimer) : null;
  control("Réglages", icon(native ? "gearoutline" : "gear"), settings);
  const sound = control("Son", icon("audio"), () => {
    video.muted = !video.muted;
    refresh();
  });
  const thumbnail=el("div",null,"seek-thumbnail");thumbnail.hidden=true;
  const clearThumbnail=()=>{clearTimeout(previewHideTimer);thumbnail.hidden=true;thumbnail.replaceChildren();};
  function showThumbnail(time) {
    if(video.dataset.kind==="live") return;
    const frame=seekPreview?.(time);
    thumbnail.replaceChildren();
    if(frame) {thumbnail.append(frame.canvas);frame.canvas.setAttribute("aria-label",uiText("Aperçu à %@",playbackTime(frame.seconds)));}
    thumbnail.append(el("span",playbackTime(time)+(frame ? "" : " · "+uiText("Aperçu indisponible"))));thumbnail.hidden=false;
  }
  video.addEventListener("loadstart",clearThumbnail);dialog.addEventListener("close",clearThumbnail);scrub.addEventListener("blur",clearThumbnail);
  scrub.oninput = () => {
    clearTimeout(previewHideTimer);
    if (!dragRange) dragRange = seekRange();
    if(dragRange) showThumbnail(dragRange[0]+Number(scrub.value)*(dragRange[1]-dragRange[0])/1000);
    refresh();
  };
  scrub.onchange = () => {
    const range = dragRange || seekRange();
    const fraction = Number(scrub.value) / 1000;
    dragRange = null;clearThumbnail();
    if (range) applySeek(range[0] + fraction * (range[1] - range[0]), seekRange());
    refresh();
  };
  scrub.addEventListener("pointercancel", () => { dragRange = null; refresh(); });
  progress.append(first, scrub, end,thumbnail);
  foot.append(progress, actions);
  dialog.append(foot);
  let timer;
  function wake() {
    clearTimeout(timer);
    dialog.classList.remove("hide-controls");
    if (!video.paused)
      timer = setTimeout(() => {
        if (
          dialog.open &&
          (native || remote || !foot.matches(":focus-within")) &&
          !dialog.querySelector("#play-status")?.textContent
        )
          dialog.classList.add("hide-controls");
      }, 3800);
  }
  // A television shows its picture alone. The remote is always on one command or another: the
  // commands leave all the same, and the first press brings them back without doing more.
  // The remote starts on Pause, where OK is expected to act, rather than on Back.
  if (remote) {
    let seated = false;
    dialog.addEventListener("close", () => { seated = false; });
    video.addEventListener("loadstart", () => {
      if (seated || !dialog.open) return;
      seated = true;
      playback.focus({ preventScroll: true });
    });
    // A command that leaves with the remote on it gives it to the same one.
    dialog.remoteEntry = () => playback;
    dialog.addEventListener("keydown", event => {
      if (!dialog.classList.contains("hide-controls")) return;
      // Visible episode controls still own their first key while the transport bar is hidden.
      if (event.target.closest("#episode-panel, #next-episode, #episode-offer")) return;
      if (event.key !== "Enter" && event.key !== " " && !event.key.startsWith("Arrow")) return;
      event.preventDefault();
      event.stopPropagation();
      wake();
    }, true);
  }
  document.addEventListener("flux-language-change", () => {
    for (const [node, key] of controlLabels) renameKey(node, uiText(key));
    labelFull(dialog.classList.contains("native-fullscreen"));
    scrub.setAttribute("aria-label", uiText("Position de lecture"));
    refresh();
  });
  video.controls = false;
  if (native) episodeList.addEventListener("focus", wake);
  video.addEventListener("click", event => {
    if (!native) { wake(); toggle(); return; }
    if (event.detail > 1) return;
    if (dialog.querySelector("#episode-panel:not([hidden])")) { episodes(); wake(); return; }
    if (dialog.classList.contains("hide-controls")) wake();
    else { clearTimeout(timer); dialog.classList.add("hide-controls"); }
  });
  if (native) video.addEventListener("dblclick", () => {
    wake();
    native.toggleFullscreen();
  });
  const feedback=el("output",null,"play-feedback");
  let feedbackTimer;
  if (native) {
    feedback.hidden=true;
    dialog.append(feedback);
  }
  function volume(direction) {
    if (direction===0) sound.click();
    else {
      video.muted=false;
      video.volume=Math.max(0,Math.min(1,Math.round((video.volume+direction*.1)*100)/100));
    }
    feedback.textContent=video.muted ? uiText("Muet") : uiText("Volume")+" · "+Math.round(video.volume*100)+" %";
    feedback.hidden=false;
    clearTimeout(feedbackTimer);
    feedbackTimer=setTimeout(()=>feedback.hidden=true,1200);
  }
  if (native) dialog.addEventListener("keydown", event => {
    if (event.defaultPrevented || event.isComposing || event.altKey || event.ctrlKey || event.metaKey ||
        event.target.closest("input,select,textarea,#episode-panel,#episode-offer,#next-episode")) return;
    const navigating=event.target.closest("button:focus-visible") && !dialog.classList.contains("hide-controls");
    switch (event.key) {
      case " ": case "MediaPlayPause": if (!event.repeat) toggle(); break;
      case "m": case "M": if (!event.repeat) volume(0); break;
      case "+": case "=": volume(1); break;
      case "-": volume(-1); break;
      case "ArrowUp": case "ArrowDown":
        if (navigating) return;
        if (video.dataset.kind==="live") {
          if (!event.repeat) step(event.key==="ArrowUp" ? -1 : 1);
        } else volume(event.key==="ArrowUp" ? 1 : -1);
        break;
      case "PageUp": case "MediaTrackPrevious": if (!event.repeat) step(-1); break;
      case "PageDown": case "MediaTrackNext": if (!event.repeat) step(1); break;
      case "l": case "L": if (!event.repeat) tracks.click(); break;
      case "o": case "O": if (!event.repeat) settings(); break;
      case "ArrowLeft": case "ArrowRight":
        if (navigating) return;
        seek((event.key==="ArrowLeft" ? -1 : 1)*skipSeconds()); break;
      default: return;
    }
    event.preventDefault(); event.stopPropagation(); wake();
  });
  dialog.addEventListener("pointermove", wake);
  dialog.addEventListener("keydown", wake);
  for (const ev of [
    "loadstart",
    "play",
    "pause",
    "fluxplaystate",
    "loadedmetadata",
    "timeupdate",
    "progress",
    "durationchange",
    "volumechange",
  ])
    video.addEventListener(ev, () => {
      refresh();
      if (ev === "pause" || ev === "play") wake();
    });
  dialog.addEventListener("close", () => {
    clearTimeout(timer);
    clearTimeout(feedbackTimer);feedback.hidden=true;
    dragRange = null; pendingSeek = null;
    dialog.classList.remove("hide-controls");
  });
  refresh();
}
