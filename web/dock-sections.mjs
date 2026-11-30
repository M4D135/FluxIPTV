import { t } from "./interface-language.mjs";
import { el, rooms, button, image, safeImage, storeGet, storePut, showDialog } from "./desktop.mjs";

const defaultSection = { id: "shortcuts", name: "Raccourcis", folder: false };
export function readSections() {
  const saved = storeGet("sections", null);
  if (Array.isArray(saved) && saved.some((s) => s?.id === defaultSection.id)) {
    return saved.filter(
      (s) =>
        s &&
        typeof s.name === "string" &&
        typeof s.id === "string" &&
        Array.isArray(s.keys),
    );
  }
  const keys = storeGet("raccourcis", []);
  return [{ ...defaultSection, keys: Array.isArray(keys) ? keys : [] }];
}
export function saveSections(sections) {
  storePut("sections", sections);
}
export function sectionChoices(list, sections, key, remove, refresh) {
  list.append(el("small", t("Dock"), "eyebrow"));
  for (const section of sections) {
    const selected = section.keys.includes(key);
    const b = button(
      section.name,
      () => {
        if (selected) section.keys = section.keys.filter((k) => k !== key);
        else section.keys.push(key);
        refresh();
      },
      selected ? "check" : section.folder ? "folder" : "layout",
      "assign-row",
    );
    b.setAttribute("aria-pressed", String(selected));
    list.append(b);
  }
  for (const section of readSections().filter((s) => s.keys.includes(key))) {
    const label =
      section.id === defaultSection.id
        ? t("Retirer le raccourci du dock")
        : t("Retirer le raccourci de « %@ »", section.name);
    list.append(button(label, () => remove(section.id), "trash", "assign-row"));
  }
  function newSection(folder) {
    list.querySelector("form")?.remove();
    const form = el("form", null, "inline"),
      field = el("input");
    field.placeholder = folder ? t("Nom du dossier") : t("Nom de la section");
    field.setAttribute("aria-label", field.placeholder);
    field.required = true;
    field.maxLength = 40;
    field.oninput = () => field.setCustomValidity("");
    form.append(field, el("button", t("Créer")));
    form.onsubmit = (event) => {
      event.preventDefault();
      const name = field.value.trim();
      if (
        !name ||
        name.includes("/") ||
        sections.some(
          (s) =>
            s.name.localeCompare(name, "fr", { sensitivity: "base" }) === 0,
        )
      ) {
        field.setCustomValidity(t("Choisissez un autre nom."));
        field.reportValidity();
        return;
      }
      sections.push({ id: crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, "0")).join(""), name, folder, keys: [key] });
      refresh();
    };
    list.append(form);
    field.focus();
  }
  list.append(
    button(
      t("Créer une section du dock"),
      () => newSection(false),
      "plus",
      "assign-row",
    ),
    button(
      t("Créer un dossier du dock"),
      () => newSection(true),
      "folder",
      "assign-row",
    ),
  );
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

export function dockSide() {
  return document.body.matches(".room-home,.is-welcome") ? "bottom" : document.body.dataset.dockPosition || "bottom";
}

function fan(dock, anchor, title, actions) {
  const dialog = el("dialog", null, "dock-fan");
  dialog.setAttribute("aria-label", title);
  const side = dockSide();
  const upward = side === "bottom" || side === "corner";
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

export function renderSections(dock, roomButtons, sections, items, open, manage, editFolder, magnification) {
  const entries = roomButtons.map(node => ({
    label: node.getAttribute("aria-label"), icon: rooms[node.dataset.room].icon,
    node, run: () => node.click(),
  }));
  function shortcut(item) {
    return { label: item.title, art: item.art, icon: item.kind === "movie" ? "movie" : item.kind === "series" ? "series" : "live",
      run: () => open(item), edit: () => manage(item) };
  }
  for (const section of sections) {
    if (section.folder) {
      entries.push({ label: section.name, icon: "folder", run: anchor => {
        const actions = section.keys.map(key => items.get(key)).filter(Boolean).map(shortcut);
        actions.push({ label: t("Gérer le dossier"), icon: "gear", run: () => {
          pendingFolder = section.id;
          editFolder();
        } });
        fan(dock, anchor, section.name, actions);
      } });
    } else {
      for (const key of section.keys) {
        const item = items.get(key);
        if (item) entries.push(shortcut(item));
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
    const box = dock.getBoundingClientRect();
    if (!box.width) return;
    const side = dockSide(), vertical = side === "trailing" || side === "leading";
    const w = document.documentElement.clientWidth, h = document.documentElement.clientHeight;
    const css = getComputedStyle(dock), pad = 8;
    let length = vertical ? Math.min(h - 2 * pad, parseFloat(css.maxHeight) || h) : Math.min(w - 2 * pad, parseFloat(css.maxWidth) || w);
    for (const control of document.querySelectorAll("#zones")) {
      const r = control.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      if (vertical && r.left < box.right + pad && r.right > box.left - pad)
        length = Math.min(length, 2 * Math.max(0, r.top - pad - h / 2));
      if (!vertical && r.top < box.bottom + pad && r.bottom > box.top - pad) {
        if (side === "corner") length = Math.min(length, r.left - box.left - pad);
        else length = Math.min(length, 2 * Math.max(0, Math.max(r.left - w / 2, w / 2 - r.right) - pad));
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
    const available = side === "corner" ? entries.slice(0, roomButtons.length) : entries;
    const count = Math.min(available.length, vertical ? 9 : 12, dockSlotCount(length, cell, parseFloat(vertical ? css.rowGap : css.columnGap) || 0, padding + 2, vertical ? 0 : strength));
    const signature = side + "-" + count;
    if (signature === lastLayout) return;
    lastLayout = signature;
    const overflow = count < available.length, limit = overflow ? count - 1 : count;
    const nodes = available.slice(0, limit).map(tile);
    if (overflow) nodes.push(tile({ label: t("Autres"), icon: "list",
      run: anchor => fan(dock, anchor, t("Autres"), available.slice(limit)) }));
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
  prefs.observe(document.body, { attributes: true, attributeFilter: ["data-dock-position", "data-magnify", "data-dock"] });
  window.addEventListener("resize", fit);
  return () => {
    observer.disconnect();
    dockSize.disconnect();
    prefs.disconnect();
    window.removeEventListener("resize", fit);
    document.querySelector("dialog.dock-fan[open]")?.close();
  };
}
