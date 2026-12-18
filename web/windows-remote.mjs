// The remote drawn beside the catalogue (RemotePad.swift on the Mac): black with a touch surface,
// or aluminium with its ring. Drawn, no picture is loaded. What it holds keeps the focus: a press on
// it acts on the title that is selected.
import { t } from "./interface-language.mjs";
import { el, icon, button } from "./desktop.mjs";

export const remoteLooks = [["black", "Noire tactile"], ["silver", "Aluminium"]];
const names = { up: "Haut", down: "Bas", left: "Gauche", right: "Droite", select: "Sélection", options: "Options", back: "Retour", home: "Accueil", search: "Recherche",
  playPause: "Lecture / pause", rewind: "Reculer 15 s", forward: "Avancer 15 s", previous: "Précédent", next: "Suivant", fullscreen: "Plein écran",
  volumeUp: "Volume +", volumeDown: "Volume −", mute: "Sourdine" };

/** The width left to the screens: the remote stands beside them, never over them. */
export const deskWidth = () => innerWidth - (document.body.classList.contains("remote-beside") ? 215 : 0);

/** A press or a glide on the surface: RemoteNavigation.touch and .clickpad. `dx` and `dy` are the way
    the finger went, `rx` and `ry` where it began, from the middle (0) to the edge (1). */
export function surfaceAction({ dx, dy, rx, ry, seconds, silver }) {
  if (Math.max(Math.abs(dx), Math.abs(dy)) >= 24) return Math.abs(dx) >= Math.abs(dy) ? dx > 0 ? "right" : "left" : dy > 0 ? "down" : "up";
  const rest = seconds >= .65 ? "options" : "select";
  if (!silver && Math.abs(rx) <= .63 && Math.abs(ry) <= .63) return rest;
  if (Math.hypot(rx, ry) <= .57) return rest;
  return Math.abs(rx) >= Math.abs(ry) ? rx >= 0 ? "right" : "left" : ry >= 0 ? "down" : "up";
}

/** `send(action)`; `look()` and `wear(look)`; `video` is the player, for its volume. */
export function remotePad({ send, look, wear, close, video }) {
  const pad = el("aside", null, "remote-pad"), inside = el("div", null, "remote-inside");
  pad.setAttribute("aria-label", t("Télécommande"));
  // Nothing here takes the focus: the arrows act on what holds it.
  pad.addEventListener("pointerdown", event => event.preventDefault());
  pad.addEventListener("mousedown", event => event.preventDefault());
  const head = el("header"), shut = button("", close, "close", "remote-shut");
  shut.setAttribute("aria-label", t("Masquer la télécommande"));
  head.append(el("strong", t("TÉLÉCOMMANDE")), shut);
  const models = el("div", null, "remote-models"), body = el("div", null, "remote-body"), said = el("small"), volume = el("div", null, "remote-volume"), level = el("progress");
  models.setAttribute("role", "group");
  models.setAttribute("aria-label", t("Modèle"));
  level.max = 1;
  level.setAttribute("aria-label", t("Volume du lecteur"));
  const more = button("", () => { extra.hidden = !extra.hidden; moreShown(); }, null, "remote-more"), extra = el("div", null, "remote-extra");
  extra.hidden = true;
  const moreShown = () => { more.replaceChildren(icon(extra.hidden ? "down" : "up"), t("Options de lecture")); more.setAttribute("aria-expanded", String(!extra.hidden)); pad.classList.toggle("wide", !extra.hidden); };
  const act = action => { said.textContent = t(names[action]); send(action); };
  const key = (action, sign, title = names[action], cls = "round") => {
    const node = button("", () => act(action), null, "remote-key " + cls);
    if (sign.length === 4 && sign === "MENU") { node.textContent = sign; node.classList.add("menu"); } else node.append(icon(sign));
    node.setAttribute("aria-label", t(title));
    node.title = t(title);
    node.dataset.action = action;
    return node;
  };
  const pair = (...nodes) => { const row = el("div", null, "remote-pair"); row.append(...nodes); return row; };
  function surface(silver) {
    const node = el("div", null, "remote-surface"), mark = el("i", null, "remote-touch");
    node.setAttribute("role", "group");
    node.setAttribute("aria-label", t(silver ? "Clickpad circulaire" : "Pavé tactile"));
    node.title = t("Survolez le pavé et glissez à deux doigts, sans cliquer. Cliquez pour sélectionner.");
    for (const way of ["up", "down", "left", "right"]) { const arrow = icon(way === "left" ? "back" : way === "right" ? "next" : way); arrow.classList.add("at-" + way); node.append(arrow); }
    node.append(mark);
    mark.hidden = true;
    let press;
    const follow = event => {
      const at = node.getBoundingClientRect();
      mark.style.translate = event.clientX - at.left - at.width / 2 + "px " + (event.clientY - at.top - at.height / 2) + "px";
    };
    node.addEventListener("pointerdown", event => {
      if (event.button) return;
      const at = node.getBoundingClientRect();
      press = { x: event.clientX, y: event.clientY, at: performance.now(), rx: (event.clientX - at.left - at.width / 2) / (at.width / 2), ry: (event.clientY - at.top - at.height / 2) / (at.height / 2) };
      node.setPointerCapture(event.pointerId);
      mark.hidden = false;
      follow(event);
    });
    node.addEventListener("pointermove", event => press && follow(event));
    node.addEventListener("pointercancel", () => { press = null; mark.hidden = true; });
    node.addEventListener("pointerup", event => {
      if (!press) return;
      const { x, y, at, rx, ry } = press;
      press = null;
      mark.hidden = true;
      act(surfaceAction({ dx: event.clientX - x, dy: event.clientY - y, rx, ry, seconds: (performance.now() - at) / 1000, silver }));
    });
    // Two fingers on a trackpad: one glide, one step (RemoteScrollNavigation).
    let dx = 0, dy = 0, sent = false, rest;
    node.addEventListener("wheel", event => {
      event.preventDefault();
      clearTimeout(rest);
      rest = setTimeout(() => { dx = dy = 0; sent = false; node.classList.remove("glided"); }, 180);
      node.classList.add("glided");
      if (sent) return;
      const unit = event.deltaMode ? 24 : 1;
      dx += event.deltaX * unit;
      dy += event.deltaY * unit;
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 24) return;
      sent = true;
      act(surfaceAction({ dx, dy, seconds: 0 }));
    }, { passive: false });
    return node;
  }
  function draw() {
    const silver = look() === "silver", loud = el("div", null, "remote-volume-key");
    models.replaceChildren(...[["black", "Noire"], ["silver", "Aluminium"]].map(([value, title]) => {
      const one = button(t(title), () => { wear(value); draw(); }, null, "remote-model");
      one.setAttribute("aria-pressed", String(value === (silver ? "silver" : "black")));
      return one;
    }));
    body.className = "remote-body " + (silver ? "silver" : "black");
    loud.append(key("volumeUp", "plus", names.volumeUp, "flat"), key("volumeDown", "minus", names.volumeDown, "flat"));
    const left = el("div", null, "remote-left");
    const sound = key("mute", "mute");
    left.append(...silver ? [key("playPause", "playpause"), sound] : [key("search", "mic", "Recherche Dock IPTV"), key("playPause", "playpause")]);
    body.replaceChildren(...silver ? [key("home", "power", "Accueil Dock IPTV (arrêt matériel non simulé)", "round small")] : [], surface(silver),
      pair(silver ? key("back", "back") : key("back", "MENU", "Menu / retour"), key("home", "tvline", "Accueil Dock IPTV")), pair(left, loud),
      el("span", silver ? "SIRI REMOTE" : "", "remote-foot"), ...silver ? [key("search", "", "Bouton Siri : recherche dans Dock IPTV", "side")] : []);
    volumeShown();
  }
  function volumeShown() {
    const quiet = video.muted;
    volume.replaceChildren(icon(quiet ? "mute" : "loud"), level);
    level.value = quiet ? 0 : video.volume;
    for (const one of pad.querySelectorAll('.remote-extra [data-action="mute"]')) one.replaceChildren(icon(quiet ? "mute" : "loud"));
  }
  extra.append(pair(key("previous", "previous", names.previous, "wide"), key("next", "following", names.next, "wide"), key("mute", "loud", names.mute, "wide")),
    pair(key("rewind", "back15", names.rewind, "wide"), key("forward", "ahead15", names.forward, "wide"), key("fullscreen", "expand", names.fullscreen, "wide")),
    pair(key("options", "ellipsis", names.options, "wide"), key("search", "search", names.search, "wide")));
  said.textContent = t("Glisser · cliquer · maintenir");
  inside.append(head, models, body, said, volume, more, extra);
  pad.append(inside);
  moreShown();
  draw();
  video.addEventListener("volumechange", volumeShown);
  return { node: pad, draw, remove() { video.removeEventListener("volumechange", volumeShown); pad.remove(); } };
}
