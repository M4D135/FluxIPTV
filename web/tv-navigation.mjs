// The dock, the welcome page and the source form have their own remote controls.
const controls = "button:not(:disabled),a[href],input:not(:disabled),textarea:not(:disabled),select:not(:disabled),summary";

// A modal can outlive the button that opened it. Wait for its native focus
// restoration, and never move a remote that went elsewhere during the draw.
export function restoreFocus(page, current, entry, fallback, blocker) {
  function restore() {
    if (!current() || page.activeElement !== page.body) return;
    const focus = key => key?.focus({ preventScroll: key.dataset?.catalogId !== undefined });
    focus(entry?.());
    // A hidden or disabled replacement still exists, but cannot take focus.
    if (page.activeElement === page.body && current()) focus(fallback?.());
  }
  if (blocker?.open) blocker.addEventListener("close", restore, { once: true });
  else restore();
}

function available(scope) {
  return Array.from(scope?.querySelectorAll(controls) || []).filter(node =>
    !node.closest('[hidden],[aria-hidden="true"]') && node.getClientRects().length &&
    getComputedStyle(node).visibility === "visible");
}

function inDirection(from, candidates, key, alignedOnly = false) {
  const horizontal = key === "ArrowLeft" || key === "ArrowRight";
  const sign = key === "ArrowUp" || key === "ArrowLeft" ? -1 : 1;
  const axis = horizontal ? ["left","right","top","bottom"] : ["top","bottom","left","right"];
  const [start, end, side, opposite] = axis;
  const origin = from.getBoundingClientRect();
  let best, bestLane = Infinity, bestScore = Infinity;
  for (const node of candidates) {
    if (node === from) continue;
    const rect = node.getBoundingClientRect();
    const forward = sign * (rect[start] + rect[end] - origin[start] - origin[end]) / 2;
    if (forward < 2) continue;
    const sideGap = Math.max(0, rect[side] - origin[opposite], origin[side] - rect[opposite]);
    const lane = sideGap > 1 ? 1 : 0;
    if (alignedOnly && lane) continue;
    const offset = Math.abs(rect[side] + rect[opposite] - origin[side] - origin[opposite]) / 2;
    const score = forward + sideGap * 3 + offset * 0.6;
    if (lane < bestLane || (lane === bestLane && score < bestScore)) {
      best = node;
      bestLane = lane;
      bestScore = score;
    }
  }
  return best;
}

function editingText(node, key) {
  if (node.matches('input[type="range"]')) return key === "ArrowLeft" || key === "ArrowRight";
  if (!node.matches('textarea,input:not([type]),input[type="text"],input[type="url"],input[type="search"],input[type="password"],input[type="email"]')) return false;
  if (key === "ArrowUp" || key === "ArrowDown") return node.tagName === "TEXTAREA";
  if (!node.value) return false;
  const rtl = getComputedStyle(node).direction === "rtl";
  const backwards = key === (rtl ? "ArrowRight" : "ArrowLeft");
  return node.selectionStart == null || node.selectionStart !== node.selectionEnd ||
    (backwards ? node.selectionStart > 0 : node.selectionEnd < node.value.length);
}

// Consecutive rows share a column. Only measure at a group boundary.
export function adjacentSideRow(node, key) {
  if ((key !== "ArrowUp" && key !== "ArrowDown") || !node.matches(".side-row")) return;
  const step = key === "ArrowUp" ? "previousElementSibling" : "nextElementSibling";
  for (let row = node[step]; row?.matches(".side-row"); row = row[step]) {
    if (!row.hidden && !row.disabled) return row;
  }
}

// Use one handler per press. Native controls keep text editing, seeking and activation.
export function navigateTV(event, {main, dialog, roomEntry, showCategories}) {
  const node = event.target;
  const key = event.key;
  if (key === "Enter" && event.repeat) { event.preventDefault(); return true; }
  if (key === "Enter" && node.matches('input[type="checkbox"],input[type="radio"]')) {
    event.preventDefault();
    if (!event.repeat) node.click();
    return true;
  }
  if (!["ArrowLeft","ArrowRight","ArrowUp","ArrowDown"].includes(key)) return false;
  if (editingText(node, key)) return true;
  const forward = document.documentElement.dir === "rtl" ? "ArrowLeft" : "ArrowRight";
  const backward = forward === "ArrowRight" ? "ArrowLeft" : "ArrowRight";
  const side = main.querySelector(".sidebar");
  const grid = main.querySelector(".media-grid,.season-grid");
  const panel = main.querySelector(".settings-panel");
  const top = main.querySelector(".catalog-top");
  const chosenTile = () => grid?.querySelector('[aria-selected="true"]') || available(grid)[0];
  const chosenCategory = () => side?.querySelector("button.selected:not([hidden])") || available(side)[0];
  let next;
  if (dialog) {
    const season = node.closest(".series-seasons");
    const actions = node.closest(".series-preview .inline");
    const primary = node.parentElement?.classList.contains("detail-primary-actions");
    const currentEpisode = dialog.querySelector('.episode-list [aria-current="true"]');
    if (primary && key === forward && node.nextElementSibling) next = node.nextElementSibling;
    else if (primary && key === backward && node.previousElementSibling) next = node.previousElementSibling;
    else if ((season && key === forward) || (actions && key === backward && node === available(actions)[0])) next = currentEpisode;
    else if (!node.closest(".episode-list")) {
      const buttons = available(dialog);
      next = buttons.includes(node) ? inDirection(node, buttons, key) : buttons[0];
    }
  } else if (grid?.contains(node)) {
    const tiles = Array.from(grid.children);
    const at = tiles.indexOf(node);
    const columns = Math.max(1,getComputedStyle(grid).gridTemplateColumns.split(/\s+/).length);
    if (at < 0) next = chosenTile();
    else if (key === backward && at % columns === 0) {
      next = chosenCategory();
      if (!next || !next.getClientRects().length) { next = null; showCategories(); }
    } else if (key === "ArrowUp" && at < columns) next = inDirection(node, available(top), key);
    else if (key === "ArrowDown" && at + columns >= tiles.length) {
      if (Math.floor(at / columns) < Math.floor((tiles.length - 1) / columns)) next = tiles[tiles.length - 1];
    } else if (key !== forward || at % columns < columns - 1) {
      const step = key === forward ? 1 : key === backward ? -1 : key === "ArrowDown" ? columns : -columns;
      next = tiles[at + step];
    }
  } else if (side?.contains(node)) {
    if (key !== forward || node.closest(".side-title"))
      next = adjacentSideRow(node, key) || inDirection(node, available(side), key);
    if (key === forward && !next) {
      next = available(panel)[0] || chosenTile() || available(top)[0];
    }
  } else if (panel?.contains(node)) {
    next = inDirection(node, available(panel), key, key === backward || key === forward);
    if (!next && key === backward) next = chosenCategory();
  } else if (top?.contains(node)) {
    next = key === "ArrowDown" ? chosenTile() : inDirection(node, available(top), key);
    if (!next && key === backward) next = chosenCategory();
  } else {
    next = roomEntry();
  }
  event.preventDefault();
  next?.focus();
  return true;
}
