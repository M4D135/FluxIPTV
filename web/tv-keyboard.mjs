// Android raises its keyboard as soon as a field of text has the focus, and a remote that only
// passed over a field brought it up: "au défilement sur android ça ouvre le clavier" (David,
// 2/12, on the filter of the categories). On a television a field is entered by OK, as the form
// of a source already was, and leaving it puts the keyboard away again.
const text = 'textarea,input:not([type]),input[type="text"],input[type="url"],input[type="search"],' +
  'input[type="password"],input[type="email"],input[type="number"],input[type="tel"]';

// The rules, apart from the page they are bound to. `skip` names what keeps its own; `later`
// runs what must wait for Android to have put its keyboard away.
export function keyboardRules(page, skip = "#source-dialog", later = run => setTimeout(run, 80)) {
  // What a field asked of its keyboard before it was held: nothing, most often, which leaves
  // Android the keyboard of its kind (a search key under a search field).
  const modes = new WeakMap();
  const asked = field => field.inputMode && field.inputMode !== "none" ? field.inputMode : "";
  const ours = node => typeof node?.matches === "function" && node.matches(text) && !node.closest(skip);
  const hold = field => {
    if (!modes.has(field)) modes.set(field, asked(field));
    field.inputMode = "none";
  };
  // Android shows its keyboard for a field that takes the focus, not for one that has it.
  const type = field => {
    field.blur();
    field.inputMode = modes.get(field) || "";
    field.focus();
  };
  return {
    // A field its screen puts the focus in asks to be typed in: the keyboard is its due.
    adopt(field) {
      if (!ours(field) || modes.has(field)) return;
      if (field === page.activeElement) modes.set(field, asked(field));
      else hold(field);
    },
    left(field) { if (ours(field)) hold(field); },
    // Back puts the keyboard of Android away without a word to the page. The field that still
    // has the focus is held again, so that OK brings the keyboard back at once.
    putAway(field) { if (ours(field) && field.inputMode !== "none") hold(field); },
    pressed(field) { if (ours(field) && field.inputMode === "none") type(field); },
    // OK enters the field; in it, OK puts the keyboard away and keeps the focus where it is.
    // A form keeps its own OK, which sends it. True when the key is spent. The key of the
    // keyboard of Android that ends a word still underlined is that OK too: the word is kept.
    key(event) {
      const field = event.target;
      if (event.key !== "Enter" || !ours(field)) return false;
      if (event.repeat) return true;
      if (field.inputMode === "none") {
        type(field);
        return true;
      }
      if (field.form) return false;
      // Android puts its keyboard away when the field loses the focus, and only then: the field
      // takes it back once that is done, held, unless the remote has gone elsewhere meanwhile.
      field.blur();
      later(() => {
        const elsewhere = page.activeElement;
        if (!elsewhere || elsewhere === page.body) field.focus();
      });
      return true;
    },
  };
}

export function keepKeyboardForOK(root = document.body) {
  const rules = keyboardRules(document);
  const adopt = node => {
    if (typeof node?.querySelectorAll !== "function") return;
    rules.adopt(node);
    for (const field of node.querySelectorAll(text)) rules.adopt(field);
  };
  adopt(root);
  new MutationObserver(changes => {
    for (const change of changes) for (const node of change.addedNodes) adopt(node);
  }).observe(root, { childList: true, subtree: true });
  root.addEventListener("focusout", event => rules.left(event.target));
  root.addEventListener("click", event => rules.pressed(event.target));
  root.addEventListener("keydown", event => { if (rules.key(event)) event.preventDefault(); }, true);
  // The page gets its height back when the keyboard leaves it.
  const view = globalThis.visualViewport;
  let height = view?.height || 0;
  view?.addEventListener("resize", () => {
    if (view.height > height + 80) rules.putAway(document.activeElement);
    height = view.height;
  });
}
