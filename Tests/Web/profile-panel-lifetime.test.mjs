import test from "node:test";
import assert from "node:assert/strict";
import { createPersonalProfile } from "../../web/personal-library.mjs";
import { openProfilePanel } from "../../web/personal-panels.mjs";

function open(t, extra) {
  const elements = [];
  class Element extends EventTarget {
    children = [];
    dataset = {};
    constructor(tag) { super(); this.tag = tag; elements.push(this); }
    setAttribute() {}
    removeAttribute() {}
    remove() { if (this.parent) this.parent.children.splice(this.parent.children.indexOf(this), 1); }
    replaceWith(item) {
      const index = this.parent.children.indexOf(this);
      this.parent.children[index] = item;
      item.parent = this.parent;
    }
    focus() { document.activeElement = this; }
    querySelector() { return this.children.find(e => e?.tag === "button" && !e.disabled); }
    add(option) { this.children.push(option); }
    append(...items) {
      this.children.push(...items);
      for (const item of items) if (item instanceof Element) item.parent = this;
    }
    prepend(...items) { this.children.unshift(...items); }
    replaceChildren(...items) { this.children = []; this.append(...items); }
    showModal() { this.open = true; }
    close() { this.open = false; this.dispatchEvent(new Event("close")); }
  }
  globalThis.document = { body: new Element("body"), createElement: tag => new Element(tag), createTextNode: text => text };
  globalThis.Option = class {};
  t.after(() => { delete globalThis.document; delete globalThis.Option; });
  const activeProfile = createPersonalProfile("Adulte", false, "parent");
  const library = { managementUnlocked: !extra.library?.hasParentalPIN, activeProfile, activeProfileID: activeProfile.id, document: { profiles: [activeProfile] }, ...extra.library };
  openProfilePanel({ ...extra, library });
  return { elements, library, panel: elements.find(e => e.tag === "dialog"),
    click: text => elements.find(e => e.tag === "button" && e.children.includes(text)).onclick() };
}

test("Retour interrompt le fichier de sauvegarde et ne rouvre aucun aperçu", async t => {
  let previews = 0, finish, aborted = false;
  globalThis.FileReader = class {
    readAsText() { finish = () => { this.result = "{}"; this.onload(); }; }
    abort() { aborted = true; this.onabort(); }
  };
  t.after(() => { delete globalThis.FileReader; });
  const { elements, panel, click } = open(t, { preview() { previews++; return { aliases: [], summary: {} }; } });
  elements.find(e => e.type === "file").files = [{ size: 2, text: () => new Promise(resolve => { finish = resolve; }) }];
  const reading = click("Aperçu avant import");
  panel.close();
  if (!aborted) finish("{}");
  await reading;
  assert.equal(previews, 0);
  assert.equal(aborted, true);
  assert.equal(elements.filter(e => e.tag === "dialog").length, 1);
});

test("Retour pendant le déverrouillage laisse le panneau fermé", async t => {
  let opened = 0;
  const { click, panel } = open(t, { library: { hasParentalPIN: true, unlock: async () => true },
    changed: async () => {}, open: () => opened++ });
  const unlocking = click("Déverrouiller");
  panel.close();
  await unlocking;
  assert.equal(opened, 0);
});

test("le premier aperçu valide la sauvegarde une seule fois", async t => {
  let previews = 0;
  globalThis.FileReader = class {
    readAsText() { this.result = "{}"; this.onload(); }
  };
  t.after(() => { delete globalThis.FileReader; });
  const { elements, click } = open(t, { preview() { previews++; return { aliases: [], summary: {} }; } });
  elements.find(e => e.type === "file").files = [{ size: 2, text: async () => "{}" }];
  await click("Aperçu avant import");
  assert.equal(previews, 1);
  assert.equal(elements.filter(e => e.tag === "dialog" && e.open).length, 2);
});

test("supprimer un dossier ne rétablit pas les anciens critères d’un autre dossier", async t => {
  const activeProfile = createPersonalProfile("Adulte", false, "parent");
  const a = { id: "a", name: "Récents", query: { minYear: 2000 } }, b = { id: "b", name: "Courts" };
  activeProfile.smartShelves = [a, b];
  const edited = { ...a, query: { minYear: 2020 } };
  const library = { activeProfile, setSmartShelves(value) { library.saved = value; } };
  const changes = open(t, { library, disabled: [], changed: async () => {}, open() {},
    editRule() { changes.library.activeProfile = { ...activeProfile, smartShelves: [edited, b] }; } });
  await changes.click("Modifier · Récents");
  await changes.click("Supprimer · Courts");
  assert.deepEqual(library.saved, [edited]);
});

test("déplacer un titre dans une collection ne reconstruit pas les mille autres lignes", async t => {
  const activeProfile = createPersonalProfile("Adulte", false, "parent");
  const itemIDs = Array.from({ length: 1000 }, (_, i) => "film-" + i);
  activeProfile.collections = [{ id: "c", name: "Sélection", itemIDs }];
  let result;
  const { click, elements } = open(t, {
    library: { activeProfile, updateCollection(id, value) { result = value.itemIDs; } },
    title: id => id, completed: () => false, changed: async () => {},
  });
  await click("Organiser · Sélection");
  const rows = elements.find(e => e.tag === "span" && e.textContent === "film-0").parent.parent;
  const before = elements.length;
  const press = async (index, label) => rows.children[index].children.find(b => b.children.includes(label)).onclick();
  await press(0, "Descendre");
  assert.ok(elements.length - before < 20);
  assert.equal(document.activeElement.parent, rows.children[1]);
  await press(1, "Retirer");
  await press(1, "Monter");
  await press(998, "Retirer");
  await click("Enregistrer");
  assert.deepEqual(result, ["film-2", "film-1", ...itemIDs.slice(3, -1)]);
  assert.equal(rows.children[0].children[1].disabled, true);
  assert.equal(rows.children.at(-1).children[2].disabled, true);
});

test("retirer le dernier titre laisse la télécommande sur Enregistrer", async t => {
  const activeProfile = createPersonalProfile("Adulte", false, "parent");
  activeProfile.collections = [{ id: "c", name: "Sélection", itemIDs: ["film"] }];
  const { click } = open(t, { library: { activeProfile }, title: id => id, completed: () => true });
  await click("Organiser · Sélection");
  await click("Retirer");
  assert.ok(document.activeElement.children.includes("Enregistrer"));
});
