import assert from "node:assert/strict";
import test from "node:test";
import { keyboardRules } from "../../web/tv-keyboard.mjs";

// "au défilement sur android ça ouvre le clavier" (David, 2/12): on a television the keyboard
// comes when OK is pressed on a field, not when the remote passes over it.
function field(page, { kind = "search", inside = "", form = null, inputMode = "" } = {}) {
  const calls = [];
  return {
    kind, form, inputMode, calls,
    matches: selector => selector.includes(`input[type="${kind}"]`),
    closest: selector => selector === inside ? {} : null,
    blur() { calls.push("blur:" + this.inputMode); if (page.activeElement === this) page.activeElement = null; page.rules.left(this); },
    focus() { calls.push("focus:" + this.inputMode); page.activeElement = this; },
  };
}
function page() {
  const page = { activeElement: null, waiting: [] };
  page.rules = keyboardRules(page, "#source-dialog", run => page.waiting.push(run));
  page.settle = () => { for (const run of page.waiting.splice(0)) run(); };
  return page;
}
const enter = (target, more = {}) => ({ key: "Enter", target, ...more });

test("a field the remote passes over keeps the keyboard away, OK brings it", () => {
  const p = page(), filter = field(p);
  p.rules.adopt(filter);
  assert.equal(filter.inputMode, "none");
  // The remote arrives on the field, then leaves it: nothing asks for the keyboard.
  filter.focus(); filter.blur();
  assert.equal(filter.inputMode, "none");
  // OK: the field leaves and takes the focus again with its keyboard, which is how Android shows it.
  filter.focus(); filter.calls.length = 0;
  assert.equal(p.rules.key(enter(filter)), true);
  assert.deepEqual(filter.calls, ["blur:none", "focus:"]);
  assert.equal(p.activeElement, filter);
  // OK again puts the keyboard away: the field lets go of the focus, which is what makes Android
  // put it away, and takes it back once that is done.
  filter.calls.length = 0;
  assert.equal(p.rules.key(enter(filter)), true);
  assert.deepEqual(filter.calls, ["blur:"]);
  assert.equal(p.activeElement, null);
  p.settle();
  assert.deepEqual(filter.calls, ["blur:", "focus:none"]);
  assert.equal(p.activeElement, filter);
  // If the remote has gone elsewhere meanwhile, the field does not call the focus back.
  p.rules.key(enter(filter)); p.settle();
  p.rules.key(enter(filter));
  const elsewhere = {};
  p.activeElement = elsewhere;
  p.settle();
  assert.equal(p.activeElement, elsewhere);
  filter.focus();
  // A key held down does not open and close it in a row; another key is not its business.
  assert.equal(p.rules.key(enter(filter, { repeat: true })), true);
  assert.equal(filter.inputMode, "none");
  assert.equal(p.rules.key({ key: "ArrowDown", target: filter }), false);
  // The keyboard of Android ends a word it still underlines by the same key: it is OK too.
  p.rules.key(enter(filter));
  assert.equal(filter.inputMode, "");
  assert.equal(p.rules.key(enter(filter, { isComposing: true })), true);
  p.settle();
  assert.equal(filter.inputMode, "none");
  assert.equal(p.activeElement, filter);
});

test("a keyboard put away by Back comes back at the first OK", () => {
  const p = page(), filter = field(p);
  p.rules.adopt(filter);
  filter.focus();
  p.rules.key(enter(filter));
  assert.equal(filter.inputMode, "");
  // Back: Android puts its keyboard away, the field keeps the focus, the page gets its height back.
  p.rules.putAway(filter);
  assert.equal(filter.inputMode, "none");
  assert.equal(p.activeElement, filter);
  filter.calls.length = 0;
  assert.equal(p.rules.key(enter(filter)), true);
  assert.deepEqual(filter.calls, ["blur:none", "focus:"]);
  // A field already held, a button that has the focus, nothing at all: left as they are.
  for (const other of [field(p, { kind: "range" }), null, {}]) p.rules.putAway(other);
});

test("a pointer on the field brings the keyboard too, and leaving puts it away", () => {
  const p = page(), filter = field(p, { inputMode: "url" });
  p.rules.adopt(filter);
  filter.focus();
  p.rules.pressed(filter);
  assert.equal(filter.inputMode, "url");
  filter.blur();
  assert.equal(filter.inputMode, "none");
});

test("a field its screen puts the focus in is typed in at once, a form keeps its own OK", () => {
  const p = page(), form = {}, name = field(p, { kind: "text", form });
  // The name of a new list: the screen has just put the focus there.
  name.focus();
  p.rules.adopt(name);
  assert.equal(name.inputMode, "");
  // OK sends the form: the key is left to it.
  assert.equal(p.rules.key(enter(name)), false);
  name.blur();
  assert.equal(name.inputMode, "none");
  // Back on it by the remote, OK brings the keyboard first.
  name.focus();
  assert.equal(p.rules.key(enter(name)), true);
  // The keyboard of its kind, as before it was held: nothing is asked in its place.
  assert.equal(name.inputMode, "");
});

test("the form of a source keeps its own rules, and what is not text is left alone", () => {
  const p = page(), address = field(p, { kind: "url", inside: "#source-dialog" }), volume = field(p, { kind: "range" });
  for (const other of [address, volume, null, undefined, {}]) {
    p.rules.adopt(other); p.rules.left(other); p.rules.pressed(other);
    assert.equal(p.rules.key(enter(other)), false);
  }
  assert.equal(address.inputMode, "");
  assert.equal(volume.inputMode, "");
});

test("maintenir OK après ouverture du clavier ne le referme pas et ne valide pas le formulaire", () => {
  for (const form of [null, {}]) {
    const p = page(), f = field(p, {form});
    p.rules.adopt(f);
    f.focus();
    p.rules.key(enter(f));
    f.calls.length = 0;
    assert.equal(p.rules.key(enter(f, {repeat:true})), true);
    assert.deepEqual(f.calls, []);
    assert.equal(p.activeElement, f);
    assert.equal(f.inputMode, "");
  }
});
