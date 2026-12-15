import test from "node:test";
import assert from "node:assert/strict";
import { mountContinuousGrid } from "../../web/continuous-grid.mjs";

function fixture() {
  const tiles = new Set(), created = [], removed = [];
  const doc = { documentElement: { dir: "ltr" }, activeElement: null,
    defaultView: {
      ResizeObserver: class { observe() {} disconnect() {} },
      getComputedStyle: () => ({ getPropertyValue: () => "7", gap: "8", fontSize: "16" }),
      cancelAnimationFrame() {},
    },
    createElement() {
      const attributes = new Map();
      return { dataset: {}, style: {}, closest() { return this; },
        setAttribute: (name, value) => attributes.set(name, value), getAttribute: name => attributes.get(name),
        remove() { tiles.delete(this); if (doc.activeElement === this) doc.activeElement = null; },
        focus() { doc.activeElement = this; } };
    },
  };
  const grid = Object.assign(doc.createElement(), {
    ownerDocument: doc, classList: { add() {} }, append: item => tiles.add(item), contains: item => tiles.has(item),
    isConnected: true, clientWidth: 1280, clientHeight: 720, clientLeft: 0, clientTop: 0,
    scrollLeft: 0, scrollTop: 0, getBoundingClientRect: () => ({ left: 0, top: 0, right: 1280, bottom: 720 }),
    addEventListener() {}, removeEventListener() {},
  });
  const control = mountContinuousGrid(grid, { kind: "movie",
    createItem(item) { created.push(item.id); return doc.createElement(); },
    removeItem(id) { removed.push(id); },
  });
  return { control, created, removed, doc };
}

test("revenir au dernier titre ne monte pas la première page en passant", () => {
  const { control, created, removed } = fixture();
  const items = Array.from({ length: 90000 }, (_, i) => ({ id: "film-" + i }));
  control.setItems(items, items.at(-1).id);
  assert.equal(removed.length, 0);
  assert.ok(created.includes(items.at(-1).id));
  assert.ok(!created.includes(items[0].id));
  assert.ok(created.length < 160);
});

test("détruire une grille libère chaque tuile une fois et empêche le retour du focus", () => {
  const { control, created, removed, doc } = fixture();
  control.setItems([{ id: "film-1" }, { id: "film-2" }]);
  assert.ok(control.focusSelected());
  assert.equal(doc.activeElement.dataset.catalogId, "film-1");
  control.destroy();
  control.destroy();
  assert.deepEqual(removed, created);
  assert.equal(control.focusSelected(), false);
  assert.equal(control.rectOf("film-1"), null);
});
