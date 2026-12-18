// What the dock keeps, in the settings of Windows, as PlaybackSettingsView.swift draws it on the Mac:
// the sections, the folders with those they hold, their shortcuts, then the lists.
import { t } from "./interface-language.mjs";
import { button, el, icon, namedButton, textCount } from "./desktop.mjs";
import { readSections, saveSections } from "./dock-sections.mjs";
import { autoCounts, autoPlaces, autoShelves, createFolder, folderIcon, folderIcons, foldersIn, foldSection, isFolder, moveOn, removeSection, renameSection,
  sectionOf, shelfDefaults, treeOf, whole } from "./windows-shelves.mjs";

const kindSigns = { live: "live", movie: "movie", series: "series" };
const named = section => section.id === "shortcuts" && section.name === "Raccourcis" ? t("Raccourcis") : section.name;

/** `shelves`: { items(): the titles by key, drawn(): the dock is drawn again, stacks(): the lists in it, unstack(id) }. */
export function dockShelves(group, shelves) {
  const list = el("div", null, "dock-shelves");
  group.append(list);
  let items = new Map(), naming = "", asking = "", picking = "", creating = false;

  const key = (label, sign, run, { bare = true, tint = "", id } = {}) => {
    const node = bare ? namedButton(label, run, sign) : button(label, run, sign);
    node.classList.add("action-key", ...bare ? ["bare"] : [], ...tint ? [tint] : []);
    if (id) node.dataset.key = id;
    return node;
  };
  /** The sections become `next`; refused, nothing moves. */
  function keep(next, focus) {
    if (!next || !saveSections(next)) return false;
    shelves.drawn();
    draw(focus);
    return true;
  }
  const back = id => list.querySelector(`[data-key="${CSS.escape(id)}"]`)?.focus({ preventScroll: true });

  /** A name typed in the row itself: Enter keeps it, Escape gives up. */
  function typing(value, label, save, done, saving) {
    const form = el("form"), field = el("input");
    field.value = value; field.maxLength = 40; field.placeholder = label;
    field.setAttribute("aria-label", label);
    field.oninput = () => field.removeAttribute("aria-invalid");
    const refuse = () => { field.setAttribute("aria-invalid", "true"); field.focus(); };
    form.onsubmit = event => { event.preventDefault(); if (!save(field.value)) refuse(); };
    form.onkeydown = event => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); done(); } };
    const sure = key(saving, "check", () => form.requestSubmit(), { tint: "confirm" }), cancel = key(t("Annuler"), "close", done, { tint: "cancel" });
    for (const node of [sure, cancel]) node.type = "button";
    form.append(field, sure, cancel);
    return form;
  }

  function row(sections, { section, depth }) {
    const name = named(section), folder = isFolder(section), inside = foldersIn(sections, section.id).length;
    const shown = section.keys.map(one => [one, items.get(one)]).filter(([, item]) => item);
    const node = el("div", null, "shelf-row" + (folder ? " folder" : ""));
    node.style.setProperty("--depth", depth);
    node.append(icon(folder ? folderIcon(section.symbol)?.[1] || "folderfull" : "dockbar"));
    const rows = [node];
    if (naming === section.id) {
      node.append(typing(section.name, t(folder ? "Nom du dossier" : "Nom de la section"), value => {
        const next = renameSection(sections, section.id, value);
        if (!next) return false;
        naming = "";
        return keep(next, "rename-" + section.id);
      }, () => { naming = ""; draw("rename-" + section.id); }, t("Enregistrer le nom")));
    } else {
      const shortcuts = textCount(shown.length, "raccourci", "raccourcis"), words = el("div");
      words.append(el("strong", name), el("small", !folder ? shown.length ? shortcuts : t("Vide : elle n’apparaît pas dans le dock.")
        : [t("Dossier"), shortcuts, ...inside ? [textCount(inside, "dossier", "dossiers")] : []].join(" · ")));
      node.append(words);
      if (asking === section.id) {
        node.append(key(t("Garder"), "close", () => { asking = ""; draw("ask-" + section.id); }, { bare: false, tint: "cancel", id: "keep" }),
          key(t(!folder ? "Supprimer la section" : inside ? "Supprimer le dossier et ceux qu’il contient" : "Supprimer le dossier"), "trash", () => {
            asking = ""; keep(removeSection(sections, section.id), "create");
          }, { bare: false, tint: "danger" }));
      } else {
        if (folder) node.append(
          key(t("Icône de %@", name), "picture", () => { picking = picking === section.id ? "" : section.id; draw("icon-" + section.id); }, { id: "icon-" + section.id }),
          key(t("Ranger %@ ailleurs", name), "movein", () => keep(moveOn(sections, section.id), "move-" + section.id), { id: "move-" + section.id }));
        if (section.id !== "shortcuts" && !section.parentID) node.append(
          key(t(section.folder ? "Afficher les raccourcis de %@ dans le dock" : "Faire de %@ un dossier", name), section.folder ? "split" : "folder",
            () => keep(foldSection(sections, section.id, !section.folder), "fold-" + section.id), { id: "fold-" + section.id }));
        node.append(key(t("Renommer %@", name), "pencil", () => {
          naming = section.id; asking = ""; draw();
          const field = list.querySelector("form input"); field?.focus(); field?.select();
        }, { id: "rename-" + section.id }));
        if (section.id !== "shortcuts") node.append(key(t("Supprimer %@", name), "trash", () => { naming = ""; asking = section.id; draw("keep"); }, { id: "ask-" + section.id }));
      }
    }
    if (picking === section.id && folder) {
      const icons = el("div", null, "shelf-icons"), wears = folderIcon(section.symbol)?.[0];
      icons.style.setProperty("--depth", depth);
      for (const [symbol, sign, title] of [["", "stack", "Images de ses titres"], ...folderIcons]) {
        const choice = key(t(title), sign, () => {
          picking = "";
          keep(sections.map(one => {
            if (one.id !== section.id) return one;
            const { symbol: _old, ...rest } = one;
            return symbol ? { ...rest, symbol } : rest;
          }), "icon-" + section.id);
        });
        choice.setAttribute("aria-pressed", String((wears || "") === symbol));
        icons.append(choice);
      }
      rows.push(icons);
    }
    for (const [one, item] of shown) {
      const held = el("div", null, "shelf-row shortcut " + item.kind);
      held.style.setProperty("--depth", depth);
      held.append(icon(kindSigns[item.kind] || "movie"), el("span", item.title),
        key(t("Retirer %@ du dock", item.title), "minuscircle", () => keep(sections.map(other => other.id === section.id ? { ...other, keys: other.keys.filter(k => k !== one) } : other), "rename-" + section.id)));
      rows.push(held);
    }
    return rows;
  }

  function newFolder(sections) {
    if (!creating) return key(t("Créer un dossier du dock"), "folderplus", () => { creating = true; draw(); list.querySelector(".shelf-row.creating input")?.focus(); }, { bare: false, id: "create" });
    const node = el("div", null, "shelf-row folder creating");
    node.append(icon("folderplus"), typing("", t("Nom du dossier"), value => {
      const next = createFolder(sections, crypto.randomUUID(), value, "");
      if (!next) return false;
      creating = false;
      return keep(next, "create");
    }, () => { creating = false; draw("create"); }, t("Créer le dossier")));
    return node;
  }

  function draw(focus) {
    const sections = whole(readSections());
    list.replaceChildren(...treeOf(sections).flatMap(one => row(sections, one)), newFolder(sections), ...shelves.stacks().filter(stack => !stack.auto).map(stack => {
      const node = el("div", null, "shelf-row folder"), words = el("div");
      words.append(el("strong", stack.name), el("small", [t("Dossier"), t({ live: "Chaînes TV", movie: "Films", series: "Séries" }[stack.kind]), textCount(stack.count(items), "titre", "titres")].join(" · ")));
      node.append(icon("folderfull"), words, key(t("Retirer le dossier %@ du dock", stack.name), "minuscircle", () => { shelves.unstack(stack.id); draw("create"); }));
      return node;
    }));
    if (focus) back(focus);
  }
  draw();
  // The names of the titles come with the keys of the whole list.
  Promise.resolve(shelves.items()).then(map => {
    if (!list.isConnected || naming || creating || asking) { items = map; return; }
    const held = list.contains(document.activeElement) && document.activeElement.dataset.key;
    items = map; draw(held);
  }, () => {});
}

/** The libraries that fill themselves: how many titles, and where each one shows. */
export function automaticShelves({ choice, deskKey, prefs, save, change }) {
  choice("Titres dans chacune", "autoCount", autoCounts.map(count => [String(count), String(count)]));
  for (const shelf of autoShelves) choice(shelf.title, "auto_" + shelf.name, Object.entries(autoPlaces));
  deskKey("Bibliothèques par défaut", () => {
    for (const [key, value] of Object.entries(shelfDefaults)) if (prefs[key] !== value) save(key, value);
    change("Dock");
  });
}
