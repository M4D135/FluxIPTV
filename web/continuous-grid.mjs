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

export function mountContinuousGrid(grid, {kind, axis = "vertical", createItem, removeItem = () => {}, onExit = () => {}, onViewport = () => {}}) {
  const doc = grid.ownerDocument, win = doc.defaultView;
  const extent = doc.createElement("div");
  extent.className = "catalog-extent";
  extent.setAttribute("aria-hidden", "true");
  grid.classList.add("continuous-grid");
  grid.setAttribute("role", "listbox");
  grid.append(extent);
  const mounted = new Map();
  let rows = [], indices = new Map(), selectedID, lanes = 1, tileWidth = 1, tileHeight = 1, gap = 0;
  let width = 1, height = 1, totalWidth = 1, totalHeight = 1, disposed = false, pending;
  const rtl = doc.documentElement.dir === "rtl";
  const horizontal = () => axis === "horizontal";
  const selectedIndex = () => indices.get(selectedID) ?? 0;
  function offset() {
    if (!horizontal()) return grid.scrollTop;
    return rtl ? Math.max(0, totalWidth - grid.clientWidth - grid.scrollLeft) : grid.scrollLeft;
  }
  function setOffset(value) {
    if (horizontal()) grid.scrollLeft = rtl ? Math.max(0, totalWidth - grid.clientWidth - value) : value;
    else grid.scrollTop = value;
  }
  function position(index) {
    const strip = Math.floor(index / lanes), lane = index % lanes;
    const column = horizontal() ? strip : lane;
    return {
      x: rtl ? totalWidth - tileWidth - column * (tileWidth + gap) : column * (tileWidth + gap),
      y: (horizontal() ? lane : strip) * (tileHeight + gap),
    };
  }
  function renderWindow() {
    if (disposed) return;
    const focused = doc.activeElement?.closest("[data-catalog-index]");
    const focusedIndex = grid.contains(focused) ? Number(focused.dataset.catalogIndex) : -1;
    const visible = visibleCatalogIndices({count:rows.length, lanes, stride:horizontal() ? tileWidth + gap : tileHeight + gap,
      viewport:horizontal() ? width : height, offset:offset(), retained:[selectedIndex(), focusedIndex]});
    const keep = new Set(visible.map(i => rows[i].id));
    for (const [id, tile] of mounted) if (!keep.has(id)) { removeItem(id, tile); tile.remove(); mounted.delete(id); }
    for (const index of visible) {
      const item = rows[index];
      let tile = mounted.get(item.id);
      if (!tile) {
        tile = createItem(item, index);
        tile.setAttribute("role", "option");
        mounted.set(item.id, tile); grid.append(tile);
      }
      tile.dataset.catalogIndex = String(index);
      tile.dataset.catalogId = item.id;
      tile.setAttribute("aria-posinset", String(index + 1));
      tile.setAttribute("aria-setsize", String(rows.length));
      tile.setAttribute("aria-selected", String(item.id === selectedID));
      const pos = position(index);
      Object.assign(tile.style, {left:pos.x + "px", top:pos.y + "px", width:tileWidth + "px", height:tileHeight + "px"});
    }
    grid.dataset.catalogLanes = String(lanes);
    onViewport();
  }
  function ensureVisible(index, center = false) {
    const stride = horizontal() ? tileWidth + gap : tileHeight + gap;
    const start = Math.floor(index / lanes) * stride;
    const size = horizontal() ? tileWidth : tileHeight;
    const viewport = horizontal() ? width : height;
    const current = offset();
    if (center) setOffset(Math.max(0, start - (viewport - size) / 2));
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
    gap = parseFloat(style.gap) || 0;
    const columns = Math.max(1, Math.min(20, parseInt(style.getPropertyValue("--catalog-columns")) || 7));
    const naturalWidth = Math.max(36, (width - (columns - 1) * gap) / columns);
    const font = parseFloat(win.getComputedStyle(mounted.values().next().value || grid).fontSize) || 16;
    const ratio = kind === "live" ? 9/16 : 3/2;
    const labels = kind === "live" ? font * 3.2 : 0;
    const naturalHeight = naturalWidth * ratio + labels;
    if (horizontal()) {
      lanes = Math.max(1, Math.min(20, Math.floor((height + gap) / (naturalHeight + gap))));
      tileHeight = Math.max(36, (height - (lanes - 1) * gap) / lanes);
      tileWidth = Math.max(36, (tileHeight - labels) / ratio);
      totalWidth = Math.max(width, Math.ceil(rows.length / lanes) * (tileWidth + gap) - gap);
      totalHeight = height;
    } else {
      lanes = columns; tileWidth = naturalWidth; tileHeight = naturalHeight;
      totalWidth = width;
      totalHeight = Math.max(height, Math.ceil(rows.length / lanes) * (tileHeight + gap) - gap);
    }
    extent.style.width = totalWidth + "px"; extent.style.height = totalHeight + "px";
    renderWindow();
    if (center) ensureVisible(selectedIndex(), true);
  }
  function focusIndex(index) {
    if (!rows[index]) return false;
    selectedID = rows[index].id;
    ensureVisible(index);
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
    if (next !== null) focusIndex(next);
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
    pending = win.requestAnimationFrame(() => { pending = null; renderWindow(); });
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
