import test from "node:test";
import assert from "node:assert/strict";
import { restoreFocus } from "../../web/tv-navigation.mjs";

function fixture() {
  const page = {body: {}};
  page.activeElement = page.body;
  const key = () => ({focus() { page.activeElement = this; }});
  const tile = key(), side = key(), modal = new EventTarget();
  let active = true;
  return {page, tile, side, modal, leave() { active = false; },
    draw(entry, blocker) {
      restoreFocus(page, () => active, entry, () => side, blocker);
    },
  };
}

test("un dessin tardif ne reprend pas la main à une autre touche ou à un nouvel écran", () => {
  const {draw, leave, page, tile, side} = fixture();
  tile.focus();
  draw(() => side);
  assert.equal(page.activeElement, tile);
  page.activeElement = page.body;
  leave();
  draw(() => tile);
  assert.equal(page.activeElement, page.body);
});

test("après les filtres on retrouve la touche redessinée, ou une entrée si elle a disparu", () => {
  const {draw, page, tile, side, modal} = fixture();
  modal.open = true;
  draw(() => tile, modal);
  assert.equal(page.activeElement, page.body);
  modal.open = false;
  modal.dispatchEvent(new Event("close"));
  assert.equal(page.activeElement, tile);
  page.activeElement = page.body;
  draw(() => null);
  assert.equal(page.activeElement, side);
});

test("la fermeture tardive des filtres ne vole pas le focus d’un autre catalogue", () => {
  const {draw, leave, page, tile, modal} = fixture();
  modal.open = true;
  draw(() => tile, modal);
  leave();
  modal.open = false;
  modal.dispatchEvent(new Event("close"));
  assert.equal(page.activeElement, page.body);
});

test("une flèche parcourt les catégories visibles sans mesurer toute la barre", async t => {
  const { navigateTV } = await import("../../web/tv-navigation.mjs");
  const side = {contains:()=>true, querySelectorAll:()=>assert.fail("mesure complète de la barre")};
  const main = {querySelector:s=>s===".sidebar" ? side : null};
  globalThis.document = {documentElement:{dir:"ltr"}};
  t.after(() => { delete globalThis.document; });
  let focused;
  const row = () => ({matches:s=>s===".side-row", focus(){focused=this;}, closest:()=>null});
  const first = row(), hidden = row(), last = row();
  first.nextElementSibling = last.previousElementSibling = hidden;
  hidden.previousElementSibling = first;
  hidden.nextElementSibling = last;
  hidden.hidden = true;
  const press = (key,target)=>navigateTV({key,target,preventDefault(){}},{main});
  press("ArrowDown",first);
  assert.equal(focused,last);
  press("ArrowUp",last);
  assert.equal(focused,first);
  press("ArrowRight",first);
});

test("une touche devenue inactive au redessin laisse la main à l’entrée disponible",()=>{
  const {draw,page,side}=fixture();
  const disabled={focus(){}};
  draw(()=>disabled);
  assert.equal(page.activeElement,side);
});
