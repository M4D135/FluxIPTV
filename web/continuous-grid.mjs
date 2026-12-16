// Bounded row/column strips. Item IDs, rather than a page or a DOM offset, own selection.
export function catalogNeighbour(index, count, lanes, axis, key, rtl = false) {
  if (index < 0 || index >= count || count < 1) return null;
  lanes = Math.max(1, Math.trunc(lanes));
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  const previous = rtl ? "ArrowRight" : "ArrowLeft";
  const next = rtl ? "ArrowLeft" : "ArrowRight";
  const across = axis === "horizontal";
  const lane = index % lanes;
  if (key === (across ? "ArrowUp" : previous)) return lane > 0 ? index - 1 : null;
  if (key === (across ? "ArrowDown" : next)) return lane + 1 < lanes && index + 1 < count ? index + 1 : null;
  if (key === (across ? previous : "ArrowUp")) return index >= lanes ? index - lanes : null;
  if (key === (across ? next : "ArrowDown")) return index + lanes < count ? index + lanes : null;
  return null;
}

export function visibleCatalogIndices({count, lanes, stride, viewport, offset, overscan = 2, retained = []}) {
  if (!count) return [];
  lanes = Math.max(1, Math.trunc(lanes));
  stride = Math.max(1, stride);
  const first = Math.max(0, Math.floor(Math.max(0, offset) / stride) - overscan);
  const end = Math.min(Math.ceil(count / lanes), Math.ceil((Math.max(0, offset) + viewport) / stride) + overscan);
  const indices = new Set();
  for (let i = first * lanes; i < Math.min(count, end * lanes); i++) indices.add(i);
  for (const i of retained) if (Number.isInteger(i) && i >= 0 && i < count) indices.add(i);
  return [...indices].sort((a,b) => a-b);
}

/** The tiles of a frame that holds whole rows only, as the native applications lay
    theirs out (DeskChannelTiles): the rows and the gaps between them fill its height,
    the same gap above the first, between two of them and under the last. Of the counts
    of columns and of rows that keep a tile near the width asked for, the one that shows
    the most picture wins. */
export function wholeRows({width, height, gap, rowGap = gap, columns, ratio, labels = 0}) {
  const asked = Math.max(36, (width - (columns - 1) * gap) / columns);
  const laid = (count, rows, tile) => {
    const tall = tile * ratio + labels, shared = (height - rows * tall) / (rows + 1);
    return {columns: count, rows, width: tile, height: tall, rowGap: Math.max(rowGap, shared),
      gap: count > 1 ? Math.max(gap, (width - count * tile) / (count - 1)) : gap};
  };
  const shown = layout => layout.columns * layout.rows * layout.width * layout.width;
  let best = null;
  for (let count = Math.max(1, columns - 2); count <= Math.min(20, columns + 3); count++) for (let rows = 1; rows <= 24; rows++) {
    const across = (width - (count - 1) * gap) / count;
    const down = ((height - (rows + 1) * rowGap) / rows - labels) / ratio;
    const tile = Math.min(across, down, asked * 1.24);
    if (!(tile >= asked * 0.78)) continue;
    const layout = laid(count, rows, tile);
    if ((count > 1 ? layout.gap - gap : width - tile) > asked * 0.14) continue;
    if (!best || shown(layout) > shown(best) + 1e-9) best = layout;
  }
  if (best) return best;
  // No whole rows near that width: the width asked for, and the rows that stand.
  const tall = asked * ratio + labels;
  return laid(columns, Math.max(1, Math.floor((height - rowGap) / (tall + rowGap) + 1e-9)), asked);
}

/** Which row to bring into the frame for the keys to rest on `row`: one further in the
    direction they go where three rows or more are seen (CatalogRowRest). */
export function revealedRow(row, previous, rows, count) {
  if (rows <= 2 || previous === undefined || previous === row) return row;
  return row > previous ? Math.min(Math.max(0, count - 1), row + 1) : Math.max(0, row - 1);
}

/** The first row to show for `row` to be seen, in a frame of `rows` that shows `first` on. */
export function firstShowing(row, first, rows) {
  if (row < first) return Math.max(0, row);
  return row > first + Math.max(1, rows) - 1 ? row - Math.max(1, rows) + 1 : first;
}

export function mountContinuousGrid(grid, {kind, presentation, axis = "vertical", createItem, removeItem = () => {}, onExit = () => {}, onViewport = () => {}}) {
  const doc = grid.ownerDocument, win = doc.defaultView;
  const extent = doc.createElement("div");
  extent.className = "catalog-extent";
  extent.setAttribute("aria-hidden", "true");
  grid.classList.add("continuous-grid");
  grid.setAttribute("role", "listbox");
  grid.append(extent);
  const mounted = new Map();
  let rows = [], indices = new Map(), selectedID, lanes = 1, tileWidth = 1, tileHeight = 1, gap = 0, rowGap = 0, shownRows = 1;
  let insetX = 0, insetY = 0;
  let width = 1, height = 1, totalWidth = 1, totalHeight = 1, disposed = false, pending;
  // How far the grid is scrolled and where it stands on the screen, kept here rather than asked
  // of the page: reading them after a key forced a layout at every key of the remote (10/12).
  let scrolled = 0, origin = {left: 0, top: 0}, frame = {left: 0, top: 0, right: 0, bottom: 0}, geometry = 0;
  const rtl = doc.documentElement.dir === "rtl";
  const horizontal = () => axis === "horizontal";
  const selectedIndex = () => indices.get(selectedID) ?? 0;
  function offset() {
    return scrolled;
  }
  function readOffset() {
    scrolled = !horizontal() ? grid.scrollTop : rtl ? Math.max(0, totalWidth - width - grid.scrollLeft) : grid.scrollLeft;
  }
  function setOffset(value) {
    const next = Math.min(Math.max(0, horizontal() ? totalWidth - width : totalHeight - height), Math.max(0, value));
    if (Math.abs(next - scrolled) < 0.5) return;
    scrolled = next;
    if (horizontal()) grid.scrollLeft = rtl ? Math.max(0, totalWidth - width - next) : next;
    else grid.scrollTop = next;
  }
  function position(index) {
    const strip = Math.floor(index / lanes), lane = index % lanes;
    const column = horizontal() ? strip : lane;
    return {
      x: rtl ? totalWidth - insetX - tileWidth - column * (tileWidth + gap) : insetX + column * (tileWidth + gap),
      y: insetY + (horizontal() ? lane : strip) * (tileHeight + rowGap),
    };
  }
  function renderWindow() {
    if (disposed) return;
    const focused = doc.activeElement?.closest("[data-catalog-index]");
    const focusedIndex = grid.contains(focused) ? Number(focused.dataset.catalogIndex) : -1;
    const visible = visibleCatalogIndices({count:rows.length, lanes, stride:horizontal() ? tileWidth + gap : tileHeight + rowGap,
      viewport:horizontal() ? width : height, offset:offset(), retained:[selectedIndex(), focusedIndex]});
    const keep = new Set(visible.map(i => rows[i].id));
    for (const [id, tile] of mounted) if (!keep.has(id)) { removeItem(id, tile); tile.remove(); mounted.delete(id); }
    // A tile already in place is left alone: writing its style and its attributes again at every
    // key made the page recompute the style of the whole window of tiles (10/12).
    for (const index of visible) {
      const item = rows[index];
      let tile = mounted.get(item.id);
      if (!tile) {
        tile = createItem(item, index);
        tile.setAttribute("role", "option");
        tile.dataset.catalogId = item.id;
        tile.setAttribute("aria-setsize", String(rows.length));
        mounted.set(item.id, tile); grid.append(tile);
      }
      const at = String(index);
      if (tile.dataset.catalogIndex !== at) {
        tile.dataset.catalogIndex = at;
        tile.setAttribute("aria-posinset", String(index + 1));
      }
      const selected = String(item.id === selectedID);
      if (tile.getAttribute("aria-selected") !== selected) tile.setAttribute("aria-selected", selected);
      const placed = geometry + ":" + index;
      if (tile.fluxPlaced !== placed) {
        tile.fluxPlaced = placed;
        const pos = position(index);
        Object.assign(tile.style, {left:pos.x + "px", top:pos.y + "px", width:tileWidth + "px", height:tileHeight + "px"});
      }
    }
    if (grid.dataset.catalogLanes !== String(lanes)) grid.dataset.catalogLanes = String(lanes);
    onViewport();
  }
  function ensureVisible(index, center = false, from) {
    const stride = horizontal() ? tileWidth + gap : tileHeight + rowGap;
    const strip = Math.floor(index / lanes), start = strip * stride;
    const size = horizontal() ? tileWidth : tileHeight;
    const viewport = horizontal() ? width : height;
    const current = offset();
    if (!horizontal()) {
      // Whole rows: a list that opens on a title shows it on its second one.
      const last = Math.max(0, Math.ceil(rows.length / lanes) - shownRows);
      const first = center ? Math.max(0, strip - (shownRows > 1 ? 1 : 0))
        : firstShowing(revealedRow(strip, from, shownRows, last + shownRows), Math.round(current / stride), shownRows);
      const wanted = Math.min(first, last) * stride;
      if (Math.abs(wanted - current) > 0.5) setOffset(wanted);
    }
    else if (center) setOffset(Math.max(0, start - (viewport - size) / 2));
    else if (start < current) setOffset(start);
    else if (start + size > current + viewport) setOffset(start + size - viewport);
    renderWindow();
  }
  function layout(center = false) {
    if (disposed || !grid.isConnected) return;
    grid.dataset.scrollAxis = axis;
    grid.style.overflowX = horizontal() ? "auto" : "hidden";
    grid.style.overflowY = horizontal() ? "hidden" : "auto";
    const style = win.getComputedStyle(grid);
    width = Math.max(1, grid.clientWidth); height = Math.max(1, grid.clientHeight);
    gap = rowGap = parseFloat(style.gap) || 0;
    const columns = Math.max(1, Math.min(20, parseInt(style.getPropertyValue("--catalog-columns")) || 7));
    const naturalWidth = Math.max(36, (width - (columns - 1) * gap) / columns);
    const font = parseFloat(win.getComputedStyle(mounted.values().next().value || grid).fontSize) || 16;
    const ratio = kind === "live" ? 9/16 : 3/2;
    const labels = kind === "live" ? font * 3.2 : 0;
    const naturalHeight = naturalWidth * ratio + labels;
    if (presentation) {
      const tiles = presentation(width,height);
      height = Math.max(1,grid.clientHeight);
      ({width:tileWidth, height:tileHeight, gap, rowGap, x:insetX, y:insetY, rows:shownRows} = tiles);
      lanes = horizontal() ? tiles.rows : tiles.columns;
      const strips = Math.ceil(rows.length/lanes);
      totalWidth = horizontal() ? Math.max(width, 2*insetX + strips*(tileWidth+gap)-gap) : width;
      totalHeight = horizontal() ? height : Math.max(height, 2*insetY + strips*(tileHeight+rowGap)-rowGap);
    } else if (horizontal()) {
      lanes = Math.max(1, Math.min(20, Math.floor((height + gap) / (naturalHeight + gap))));
      tileHeight = Math.max(36, (height - (lanes - 1) * gap) / lanes);
      tileWidth = Math.max(36, (tileHeight - labels) / ratio);
      totalWidth = Math.max(width, Math.ceil(rows.length / lanes) * (tileWidth + gap) - gap);
      totalHeight = height;
    } else {
      // The tile under the keys grows over its neighbours: half of that, at the least, between two rows.
      const least = Math.max(gap, Math.min(naturalHeight * 0.055, height * 0.03));
      const whole = wholeRows({width, height, gap, rowGap: least, columns, ratio, labels});
      ({columns: lanes, width: tileWidth, height: tileHeight, gap, rowGap, rows: shownRows} = whole);
      totalWidth = width;
      totalHeight = Math.max(height, rowGap + Math.ceil(rows.length / lanes) * (tileHeight + rowGap));
    }
    if (!presentation) insetY = horizontal() ? 0 : rowGap;
    extent.style.width = totalWidth + "px"; extent.style.height = totalHeight + "px";
    geometry++;
    const box = grid.getBoundingClientRect();
    origin = {left: box.left + grid.clientLeft, top: box.top + grid.clientTop};
    frame = {left: box.left, top: box.top, right: box.right, bottom: box.bottom};
    readOffset();
    renderWindow();
    if (center) ensureVisible(selectedIndex(), true);
  }
  function focusIndex(index, from) {
    if (!rows[index]) return false;
    selectedID = rows[index].id;
    ensureVisible(index, false, from === undefined ? undefined : Math.floor(from / lanes));
    mounted.get(selectedID)?.focus({preventScroll:true});
    return true;
  }
  function handleKey(event) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey ||
        !["ArrowUp","ArrowDown","ArrowLeft","ArrowRight","Home","End"].includes(event.key)) return false;
    const tile = event.target.closest("[data-catalog-index]");
    if (!tile || !grid.contains(tile)) return false;
    event.preventDefault(); event.stopPropagation();
    const index = Number(tile.dataset.catalogIndex);
    const next = catalogNeighbour(index, rows.length, lanes, axis, event.key, rtl);
    if (next !== null) focusIndex(next, index);
    else {
      const atTop = horizontal() ? index % lanes === 0 : index < lanes;
      const atStart = horizontal() ? index < lanes : index % lanes === 0;
      if (event.key === "ArrowUp" && atTop) onExit("top");
      if (event.key === (rtl ? "ArrowRight" : "ArrowLeft") && atStart) onExit("side");
    }
    return true;
  }
  function scroll() {
    if (pending) return;
    pending = win.requestAnimationFrame(() => {
      pending = null;
      // Where the page really is, read once per frame and before anything is written: a wheel, a
      // finger or the bar scrolls too, and a device may round what the keys asked for.
      readOffset();
      renderWindow();
    });
  }
  function wheel(event) {
    if (!horizontal() || event.ctrlKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY) || totalWidth <= width) return;
    const before = offset();
    setOffset(before + event.deltaY * (event.deltaMode === 1 ? 24 : event.deltaMode === 2 ? width : 1));
    if (offset() !== before) event.preventDefault();
  }
  grid.addEventListener("scroll", scroll, {passive:true});
  grid.addEventListener("wheel", wheel, {passive:false});
  const observer = new win.ResizeObserver(() => layout(true));
  observer.observe(grid);
  const controller = {
    setItems(items, preferredID) {
      for (const [id, tile] of mounted) { removeItem(id, tile); tile.remove(); }
      mounted.clear(); rows = items;
      indices = new Map(rows.map((item, index) => [item.id, index]));
      selectedID = indices.has(preferredID) ? preferredID : rows[0]?.id;
      layout(true);
    },
    setAxis(value) { axis = value === "horizontal" ? value : "vertical"; layout(true); },
    select(id) { if (indices.has(id)) selectedID = id; },
    focusSelected() { return focusIndex(selectedIndex()); },
    /** Where a title stands on the screen, and the frame of the grid, from the geometry the grid
        already holds: the tile lifted above the grid follows the keys without a layout read. */
    rectOf(id) {
      const index = indices.get(id);
      if (index === undefined) return null;
      const pos = position(index);
      const left = horizontal() ? (rtl ? Math.max(0, totalWidth - width - scrolled) : scrolled) : 0;
      const top = horizontal() ? 0 : scrolled;
      return {left: origin.left + pos.x - left, top: origin.top + pos.y - top, width: tileWidth, height: tileHeight};
    },
    get frame() { return frame; },
    handleKey,
    get selectedID() { return selectedID; },
    destroy() {
      disposed = true; observer.disconnect(); win.cancelAnimationFrame(pending);
      grid.removeEventListener("scroll", scroll); grid.removeEventListener("wheel", wheel);
      delete grid.fluxCatalog;
    },
  };
  grid.fluxCatalog = controller;
  return controller;
}
