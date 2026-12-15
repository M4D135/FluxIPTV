import { t } from "./interface-language.mjs";
import { el, rooms, button, image, safeImage, storeGet, storePut, showDialog } from "./desktop.mjs";

const defaultSection = { id: "shortcuts", name: "Raccourcis", folder: false };
export function readSections() {
  const saved = storeGet("sections", null);
  const sections = Array.isArray(saved) ? saved.filter(
      (s) =>
        s &&
        typeof s.name === "string" &&
        typeof s.id === "string" &&
        Array.isArray(s.keys),
    ) : [];
  for (const section of sections) section.keys = section.keys.filter(key => typeof key === "string" && key);
  if (!sections.some(s => s.id === defaultSection.id)) {
    sections.unshift({ ...defaultSection, keys: storeGet("raccourcis", []) });
  }
  return sections;
}
export function saveSections(sections, focus = null) {
  const saved = storePut("sections", sections);
  pendingFolder = saved ? focus : null;
  return saved;
}
let pendingFolder = null;

export function focusFolderWhenReady(folderID, renameButton) {
  if (pendingFolder !== folderID) return;
  requestAnimationFrame(() => {
    if (!renameButton.isConnected || pendingFolder !== folderID) return;
    pendingFolder = null;
    renameButton.scrollIntoView({ block: "center", inline: "nearest" });
    renameButton.focus({ preventScroll: true });
  });
}

// At maximum magnification three neighboring cells also expand. Reserve their
// combined extra width before deciding how many shortcuts can stay on the dock.
export function dockSlotCount(length, cell, gap, padding, zoom) {
  if (cell <= 0) return 1;
  const zoomAllowance = cell * zoom * 2.25;
  return Math.max(1, Math.floor((length - padding - zoomAllowance + gap) / (cell + gap)));
}

/// How large the icons are drawn for that many of them to find their room, down to two thirds of
/// their size; `slots`: how many the bar holds at a given size.
export function dockFit(wanted, slots) {
  for (let percent = 100; percent > 66; percent -= 4) if (slots(percent / 100) >= wanted) return percent / 100;
  return .66;
}

export function dockSide() {
  const { dock, dockPosition } = document.body.dataset;
  return dock === "off" || document.body.matches(".room-home,.is-welcome") ? "bottom" : dockPosition || "bottom";
}

// Keep the anchor alive until the last fan closes (More may open a folder).
export function deferDockUpdate(redraw, page = document) {
  const panel = page.querySelector("dialog.dock-fan[open]");
  if (!panel) return false;
  panel.addEventListener("close", () => {
    if (!deferDockUpdate(redraw, page)) redraw();
  }, { once: true });
  return true;
}

function fan(dock, anchor, title, actions) {
  const dialog = el("dialog", null, "dock-fan");
  dialog.setAttribute("aria-label", title);
  const side = dockSide();
  const upward = side === "bottom";
  const visible = upward ? [...actions].reverse() : actions;
  const rows = visible.map(action => {
    const row = button("", () => {
      dialog.close();
      action.run(anchor);
    }, action.icon, "dock-fan-item");
    const picture = safeImage(action.art);
    if (picture) {
      const cover = image(picture);
      row.prepend(cover);
    }
    const label = el("span", action.label);
    label.dir = "auto";
    row.append(label);
    if (action.edit) {
      const edit = e => { e.preventDefault(); dialog.close(); action.edit(); };
      row.oncontextmenu = edit;
      row.onkeydown = e => { if (["Delete", "Backspace"].includes(e.key)) edit(e); };
    }
    return row;
  });
  dialog.append(...rows);
  dialog.addEventListener("close", () => dialog.remove(), { once: true });
  dialog.addEventListener("click", e => { if (e.target === dialog) dialog.close(); });
  document.body.append(dialog);
  showDialog(dialog);
  function place() {
    const box = dock.getBoundingClientRect(), origin = anchor.getBoundingClientRect();
    const tile = anchor.querySelector(".dock-tile")?.getBoundingClientRect() || origin;
    const gap = 8, w = document.documentElement.clientWidth, h = document.documentElement.clientHeight;
    const alignEnd = side === "trailing" || (side !== "leading" && origin.left + origin.width / 2 > w / 2);
    dialog.dataset.align = alignEnd ? "end" : "start";
    const above = Math.min(box.top, tile.top) - gap;
    const below = Math.max(box.bottom, tile.bottom) + gap;
    const vertical = side === "leading" || side === "trailing";
    dialog.style.maxHeight = Math.max(1, (vertical ? h : upward ? above : h - below) - 2 * gap) + "px";
    const width = vertical ? (side === "leading" ? w - box.right : box.left) - 2 * gap : w - 2 * gap;
    dialog.style.maxWidth = Math.max(1, width) + "px";
    const panel = dialog.getBoundingClientRect();
    const x = vertical ? (side === "leading" ? box.right + gap : box.left - panel.width - gap)
      : (origin.left + origin.width / 2 > w / 2 ? origin.right - panel.width : origin.left);
    const y = vertical ? origin.top + (origin.height - panel.height) / 2 : upward ? above - panel.height : below;
    dialog.style.left = Math.max(gap, Math.min(x, w - panel.width - gap)) + "px";
    dialog.style.top = Math.max(gap, Math.min(y, h - panel.height - gap)) + "px";
  }
  place();
  const first = upward ? rows.at(-1) : rows[0];
  first?.focus({ preventScroll: true });
  if (upward) dialog.scrollTop = dialog.scrollHeight;
  window.addEventListener("resize", place);
  dialog.addEventListener("close", () => window.removeEventListener("resize", place), { once: true });
}

export function shortcutAction(item, open, manage) {
  return { label: item.title, art: item.art, icon: item.kind === "movie" ? "movie" : item.kind === "series" ? "series" : "live",
    run: () => open(item), edit: () => manage(item) };
}

/// The rows of the fan of a folder: its shortcuts, then the top row that
/// opens the folder among the favourites, on the detail of what it keeps
/// (David, 6/12: no more « Gérer le dossier » there).
export function folderFanActions(section, items, open, manage, openFavorites) {
  const actions = section.keys.map(key => items.get(key)).filter(Boolean).map(item => shortcutAction(item, open, manage));
  actions.push({ label: t("Voir dans Favoris"), icon: "star", run: () => openFavorites(section) });
  return actions;
}

/// What an icon kept in the bar is to the home screen: the place whose titles stand above it, and
/// those titles where the place is a folder. What was watched last is a place of its kind.
export function keptEntry(section, key, items) {
  if (section.folder) return { id: "folder-" + section.id, place: "folder-" + section.id, name: section.name,
    items: section.items || section.keys.map(key => items.get(key)).filter(Boolean) };
  const item = items.get(key);
  if (section.id === "activity") {
    const resume = section.resume?.key === key;
    return { id: "activity-" + key, place: resume ? "resume" : "recents-" + item.kind, item, ...(resume ? { progress: section.resume.progress } : {}) };
  }
  return { id: section.id + "-" + key, place: "folder-" + section.id, item, section: section.name,
    items: section.items || section.keys.map(key => items.get(key)).filter(Boolean) };
}
/// « Autres » : the titles that found no room in the bar, then the folders.
export function restEntry(hidden) {
  const kept = hidden.map(entry => entry.kept).filter(Boolean);
  return { id: "more", place: "more", count: hidden.length, items: kept.filter(entry => entry.item).map(entry => entry.item),
    inside: kept.filter(entry => !entry.item).map(entry => ({ id: entry.id, name: entry.name, items: entry.items })) };
}

/// `room`: how many icons the bar may hold where the screen has the place for them. Beyond the
/// twelve of every bar, more of the titles watched last were asked for: those of the home screen
/// draw closer before any goes into « Autres », so that the number chosen is the number seen.
export function renderSections(dock, roomButtons, sections, items, open, manage, openFolder, magnification, room = () => 12) {
  const entries = roomButtons.map(node => ({
    label: node.getAttribute("aria-label"), icon: rooms[node.dataset.room].icon,
    node, run: () => node.click(),
  }));
  for (const section of sections) {
    if (section.folder) {
      entries.push({ label: section.name, icon: "folder", kept: keptEntry(section, "", items), run: anchor => {
        fan(dock, anchor, section.name, folderFanActions(section, items, open, manage, openFolder));
      } });
    } else {
      // All icons of the section lead to the same shelf.
      const shared = section.id === "activity" ? section
        : { ...section, items: section.keys.map(key => items.get(key)).filter(Boolean) };
      for (const key of section.keys) {
        const item = items.get(key);
        if (item) entries.push({ ...shortcutAction(item, open, manage), kept: keptEntry(shared, key, items) });
      }
    }
  }
  function tile(entry) {
    if (entry.node) return entry.node;
    const node = button("", () => entry.run(node), entry.icon, "dock-item dock-shortcut");
    const picture = el("span", null, "dock-tile");
    picture.append(node.firstChild);
    const artwork = safeImage(entry.art);
    if (artwork) picture.append(image(artwork));
    node.append(picture, el("span", entry.label, "dock-label"));
    node.setAttribute("aria-label", entry.label);
    if (entry.kept) node.kept = entry.kept;
    if (entry.edit) {
      const edit = e => { e.preventDefault(); entry.edit(); };
      node.oncontextmenu = edit;
      node.onkeydown = e => { if (["Delete", "Backspace"].includes(e.key)) edit(e); };
    }
    entry.node = node;
    return node;
  }
  let lastLayout;
  function fit() {
    const side = dockSide(), vertical = side === "trailing" || side === "leading";
    const w = document.documentElement.clientWidth, h = document.documentElement.clientHeight;
    const draws = room() > 12 && w > 720 && document.body.matches(".room-home,.is-welcome");
    dock.style.removeProperty("--dock-fit");
    dock.classList.toggle("is-full", draws);
    const box = dock.getBoundingClientRect();
    if (!box.width) return;
    const css = getComputedStyle(dock), pad = 8;
    let length = vertical ? Math.min(h - 2 * pad, parseFloat(css.maxHeight) || h) : Math.min(w - 2 * pad, parseFloat(css.maxWidth) || w);
    for (const control of document.querySelectorAll("#zones")) {
      const r = control.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      if (vertical && r.left < box.right + pad && r.right > box.left - pad)
        length = Math.min(length, 2 * Math.max(0, r.top - pad - h / 2));
      if (!vertical && r.top < box.bottom + pad && r.bottom > box.top - pad) {
        length = Math.min(length, 2 * Math.max(0, Math.max(r.left - w / 2, w / 2 - r.right) - pad));
      }
    }
    const probe = roomButtons[0].cloneNode(true);
    probe.classList.add("dock-ruler");
    dock.append(probe);
    const cell = vertical ? probe.offsetHeight : probe.offsetWidth;
    probe.remove();
    const padding = vertical ? parseFloat(css.paddingTop) + parseFloat(css.paddingBottom)
      : parseFloat(css.paddingLeft) + parseFloat(css.paddingRight);
    const strength = ({off: 0, light: 1, normal: 1.55, strong: 2.1, maximum: 2.7}[magnification()] ?? 1.55)
      * (document.body.matches(".room-home,.is-welcome") ? .36 : .42);
    const gap = parseFloat(vertical ? css.rowGap : css.columnGap) || 0, most = Math.min(entries.length, vertical ? 9 : room());
    const slots = size => dockSlotCount(length, cell * size, gap * size, padding + 2, vertical ? 0 : strength);
    const size = draws ? dockFit(most, slots) : 1, count = Math.min(most, slots(size));
    if (size < 1) dock.style.setProperty("--dock-fit", size);
    const signature = side + "-" + count;
    if (signature === lastLayout) return;
    lastLayout = signature;
    const overflow = count < entries.length, limit = overflow ? count - 1 : count;
    const nodes = entries.slice(0, limit).map(tile);
    if (overflow) nodes.push(tile({ label: t("Autres"), icon: "list", kept: restEntry(entries.slice(limit)),
      run: anchor => fan(dock, anchor, t("Autres"), entries.slice(limit)) }));
    const focused = document.activeElement;
    const hadFocus = dock.contains(focused);
    dock.replaceChildren(...nodes);
    if (hadFocus) (nodes.includes(focused) ? focused : nodes.at(-1))?.focus({ preventScroll: true });
  }
  fit();
  const observer = new ResizeObserver(fit);
  for (const node of document.querySelectorAll("#desk-bar,#zones")) observer.observe(node);
  const dockSize = new ResizeObserver(() => {
    const box = dock.getBoundingClientRect();
    if (box.width && box.height) {
      document.body.style.setProperty("--dock-width", box.width + "px");
      document.body.style.setProperty("--dock-height", box.height + "px");
    }
  });
  dockSize.observe(dock);
  const prefs = new MutationObserver(fit);
  prefs.observe(document.body, { attributes: true, attributeFilter: ["data-dock-position", "data-magnify", "data-dock", "data-quality"] });
  window.addEventListener("resize", fit);
  return () => {
    observer.disconnect();
    dockSize.disconnect();
    prefs.disconnect();
    window.removeEventListener("resize", fit);
  };
}
