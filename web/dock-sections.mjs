import { el, button, storeGet, storePut, showDialog } from "./desktop.mjs";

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
  list.append(el("small", "Dock", "eyebrow"));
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
        ? "Retirer le raccourci du dock"
        : "Retirer le raccourci de « " + section.name + " »";
    list.append(button(label, () => remove(section.id), "trash", "assign-row"));
  }
  function newSection(folder) {
    list.querySelector("form")?.remove();
    const form = el("form", null, "inline"),
      field = el("input");
    field.placeholder = folder ? "Nom du dossier" : "Nom de la section";
    field.setAttribute("aria-label", field.placeholder);
    field.required = true;
    field.maxLength = 40;
    field.oninput = () => field.setCustomValidity("");
    form.append(field, el("button", "Créer"));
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
        field.setCustomValidity("Choisissez un autre nom.");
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
      "Créer une section du dock",
      () => newSection(false),
      "plus",
      "assign-row",
    ),
    button(
      "Créer un dossier du dock",
      () => newSection(true),
      "folder",
      "assign-row",
    ),
  );
}
export function renderSections(dock, sections, items, open, manage) {
  function dockButton(b, label) {
    b.classList.add("dock-item");
    const tile = el("span", null, "dock-tile");
    tile.append(b.firstChild);
    b.replaceChildren(tile, el("span", label, "dock-label"));
    b.setAttribute("aria-label", label);
    return b;
  }
  function shortcut(i, dialog) {
    const b = button(
      i.title,
      () => {
        dialog?.close();
        open(i);
      },
      i.kind === "live" ? "live" : "movie",
      dialog ? "assign-row" : "dock-shortcut",
    );
    function showPanel(event) {
      event.preventDefault();
      dialog?.close();
      manage(i);
    }
    b.oncontextmenu = showPanel;
    b.onkeydown = (e) => {
      if (["Delete", "Backspace"].includes(e.key)) showPanel(e);
    };
    return dialog ? b : dockButton(b, i.title);
  }
  for (const section of sections) {
    const entries = section.keys.map((k) => items.get(k)).filter(Boolean);
    if (!entries.length) continue;
    const group = el("div", null, "dock-section");
    group.setAttribute("role", "group");
    group.setAttribute("aria-label", section.name);
    if (section.folder) {
      group.append(
        dockButton(button(
          section.name,
          () => {
            const dialog = el("dialog", null, "dock-folder");
            dialog.setAttribute("aria-label", section.name);
            dialog.append(
              el("h2", section.name),
              ...entries.map((i) => shortcut(i, dialog)),
              button("Fermer", () => dialog.close()),
            );
            dialog.addEventListener("close", () => dialog.remove(), {
              once: true,
            });
            document.body.append(dialog);
            showDialog(dialog);
          },
          "folder",
          "dock-shortcut",
        ), section.name),
      );
    } else for (const i of entries) group.append(shortcut(i));
    dock.append(group);
  }
}
