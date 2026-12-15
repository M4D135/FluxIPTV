import { t as uiText, interfaceLocale } from "./interface-language.mjs";
import { onHold, el, button, icon, namedButton, showDialog } from "./desktop.mjs";
export function playbackTime(n) {
  n = Math.max(0, Math.floor(n) || 0);
  const h = Math.floor(n / 3600),
    m = Math.floor(n / 60) % 60,
    s = String(n % 60).padStart(2, "0");
  return h ? h + ":" + String(m).padStart(2, "0") + ":" + s : m + ":" + s;
}

// A catalogue contains one kind. Keep a single position per live list.
const channelCursor = new WeakMap();
export function adjacentChannel(visible, all, id, step) {
  function position(list) {
    if (list?.[0]?.kind !== "live") return -1;
    const hint = channelCursor.get(list);
    return list[hint]?.id === id ? hint : list.findIndex(item => item.id === id);
  }
  if (id == null) return;
  let list = visible, index = position(list);
  if (index < 0 && list !== all) { list = all; index = position(list); }
  if (index < 0 || list.length < 2) return;
  const next = (index + step + list.length) % list.length;
  channelCursor.set(list, next);
  return list[next];
}

function write(node, key, value) {
  if (node[key] !== value) node[key] = value;
}
let formatter, locale;
export function clockText(time) {
  if (!formatter || locale !== interfaceLocale) {
    locale = interfaceLocale;
    formatter = new Intl.DateTimeFormat(locale, {hour:"2-digit", minute:"2-digit"});
  }
  return formatter.format(time);
}

export function mountControls(
  dialog,
  video,
  controller,
  { favorites, quickFavorite, settings, channels, changeChannel, skipSeconds, episodes, hasEpisodes = () => false, remote = false, timer:openTimer, timerLabel, diagnostic, archive, recoveryVersion, canChangeVersion, canArchive, seekPreview },
) {
  const head = dialog.querySelector(".player-head");
  head.querySelector("#player-fav").remove();
  const full = namedButton(
    uiText("Plein écran"),
    () => {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else if (dialog.requestFullscreen)
        dialog.requestFullscreen().catch(() => {});
      else video.webkitEnterFullscreen?.();
    },
    "layout",
  );
  const time = el("span", null, "pill");
  head.append(full, time);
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
  let dragRange, pendingSeek, previewHideTimer, shownMinute, shownLocale;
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
    // Attribute and text mutations also wake the page's focus observer.
    write(progress, "hidden", live && !range);
    write(channelList, "hidden", !live);
    write(episodeList, "hidden", live || !hasEpisodes());
    write(previous, "hidden", !live);
    write(next, "hidden", !live);
    write(rewind, "hidden", live && !range);
    write(forward, "hidden", live && !range);
    write(direct, "hidden", !live || !range);
    write(archiveButton, "hidden", !canArchive?.());
    write(fallbackButton, "hidden", !failedVersion());
    if (timerButton && timerLabel) {
      const label = timerLabel();
      write(timerButton.lastChild, "textContent", label);
      if (timerButton.getAttribute("aria-label") !== label) timerButton.setAttribute("aria-label", label);
    }
    const skip = skipSeconds() + " s";
    write(rewind.lastChild, "textContent", "−" + skip);
    write(forward.lastChild, "textContent", "+" + skip);
    write(first, "textContent", live && range ? "−" + playbackTime(range[1] - range[0]) : playbackTime(shown));
    const lag = range ? range[1] - shown : 0;
    write(end, "textContent", live && lag > 2 ? "−" + playbackTime(lag) + " · " + uiText("Direct") : live || !range ? uiText("Direct") : playbackTime(range[1]));
    write(scrub, "disabled", !range);
    if (range && !dragRange && range[1] > range[0])
      write(scrub, "value", String(Math.max(0, Math.min(1000, Math.round(1000 * (shown - range[0]) / (range[1] - range[0]))))));
    const failed = video.dataset.failed === "true";
    write(playback.lastChild, "textContent", failed ? uiText("Réessayer") : video.paused ? uiText("Lecture") : uiText("Pause"));
    write(playback.firstChild, "textContent", failed ? "↻" : video.paused ? "▶" : "Ⅱ");
    write(sound.lastChild, "textContent", video.muted ? uiText("Muet") : uiText("Son"));
    const now = Date.now(), minute = Math.floor(now / 60000);
    if (minute !== shownMinute || shownLocale !== interfaceLocale) {
      write(time, "textContent", clockText(now));
      shownMinute = minute;
      shownLocale = interfaceLocale;
    }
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
  function control(label, glyph, fn) {
    const b = button("", fn);
    b.append(
      typeof glyph === "string" ? el("b", glyph) : glyph,
      el("span", uiText(label)),
    );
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
  const channelList = control("Chaînes", icon("list"), channels);
  const episodeList = control("Épisodes", icon("list"), () => episodes?.());
  const previous = control("Précédente", "◀", () => changeChannel(-1));
  const rewind = seekButton("−15 s", "↶", -1);
  const playback = control("Lecture", "▶", toggle);
  const next = control("Suivante", "▶", () => changeChannel(1));
  const forward = seekButton("+15 s", "↷", 1);
  const direct = control("Revenir au direct", "●", () => {
    const range = controller.liveRange();
    if (range) { applySeek(range[1], range); video.play().catch(() => {}); }
  });
  onHold(control("Favori", icon("star"), favorites), quickFavorite);
  control("Langues", icon("list"), () => {
    const d = document.querySelector("#message-dialog"),
      box = document.querySelector("#message-body");
    box.replaceChildren(el("h2", uiText("Langues et sous-titres")));
    const groups = controller.tracks();
    for (const [kind, arr] of Object.entries(groups)) {
      if (!arr.length) continue;
      box.append(
        el("h3", kind === "audio" ? uiText("Audio") : uiText("Sous-titres"), "eyebrow"),
      );
      for (const t of arr)
        box.append(
          button(
            t.label,
            () => {
              controller.selectTrack(kind, t.id);
              d.close();
            },
            t.selected ? "check" : null,
            "assign-row",
          ),
        );
    }
    if (!groups.audio.length && !groups.subtitles.length)
      box.append(el("p", uiText("Le flux ne fournit pas de pistes supplémentaires.")));
    box.append(button(uiText("Fermer"), () => d.close()));
    showDialog(d);
  });
  const failedVersion=()=>video.dataset.failed==="true" && canChangeVersion?.();
  const fallbackButton=control("Autre version",icon("list"),()=>recoveryVersion?.());
  const archiveButton=control("Guide et replay",icon("clock"),()=>archive?.());
  const timerButton=openTimer ? control("Minuterie",icon("clock"),openTimer) : null;
  if (diagnostic) control("Diagnostic de lecture",icon("list"),diagnostic);
  control("Réglages", icon("gear"), settings);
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
          (remote || !foot.matches(":focus-within")) &&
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
    for (const [node, key] of controlLabels) node.lastChild.textContent = uiText(key);
    full.title = uiText("Plein écran");
    full.setAttribute("aria-label", full.title);
    scrub.setAttribute("aria-label", uiText("Position de lecture"));
    refresh();
  });
  video.controls = false;
  video.addEventListener("click", () => {
    wake();
    toggle();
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
    dragRange = null; pendingSeek = null;
    dialog.classList.remove("hide-controls");
  });
  refresh();
}
