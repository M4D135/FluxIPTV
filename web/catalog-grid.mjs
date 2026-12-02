// The scrollbar covers the whole catalogue. Only visible lines and their neighbours own DOM nodes.
const grids = new WeakMap();
export const catalogGrid = element => grids.get(element);

export function gridNeighbor(index, length, lanes, horizontal, key, rtl = false) {
  const forward = rtl ? "ArrowLeft" : "ArrowRight";
  const backward = rtl ? "ArrowRight" : "ArrowLeft";
  if (key === "Home") return 0;
  if (key === "End") return length - 1;
  const lane = index % lanes;
  const steps = horizontal
    ? { [forward]: lanes, [backward]: -lanes, ArrowUp: lane ? -1 : 0, ArrowDown: lane < lanes - 1 ? 1 : 0 }
    : { ArrowDown: lanes, ArrowUp: -lanes, [backward]: lane ? -1 : 0, [forward]: lane < lanes - 1 ? 1 : 0 };
  const step = steps[key], next = index + step;
  return step && next >= 0 && next < length ? next : -1;
}

export function createCatalogGrid(grid, { makeTile, removeTile, onScroll }) {
  const extent = document.createElement("div");
  extent.className = "grid-extent";
  extent.setAttribute("aria-hidden", "true");
  const tiles = new Map();
  let length = 0, horizontal = false, lanes = 1, stride = 1, gap = 0;
  let width = 0, height = 0, cellWidth = 1, cellHeight = 1, total = 0;
  let frame = 0, rtl = false, columnCount = 0;
  const viewport = () => horizontal ? width : height;
  const offset = () => horizontal ? (rtl ? Math.max(0, total - width) - grid.scrollLeft : grid.scrollLeft) : grid.scrollTop;
  function scrollToOffset(value) {
    value = Math.max(0, Math.min(value, total - viewport()));
    if (horizontal) grid.scrollLeft = rtl ? Math.max(0, total - width) - value : value;
    else grid.scrollTop = value;
  }
  function position(node, index) {
    const line = Math.floor(index / lanes), lane = index % lanes;
    const x = (horizontal ? line : lane) * (cellWidth + gap);
    node.style.width = cellWidth + "px";
    node.style.left = (rtl ? (horizontal ? Math.max(width, total) : width) - cellWidth - x : x) + "px";
    node.style.top = ((horizontal ? lane : line) * (cellHeight + gap)) + "px";
  }
  function tile(index, before = null) {
    let node = tiles.get(index);
    if (!node) {
      node = makeTile(index);
      node.dataset.mediaIndex = String(index);
      node.dir = rtl ? "rtl" : "ltr";
      tiles.set(index, node);
      grid.insertBefore(node, before);
      position(node, index);
    }
    return node;
  }
  function paint(retainLane = true) {
    if (!length || !grid.isConnected) return;
    const at = Math.max(0, offset()), line = Math.floor(at / stride);
    const start = Math.max(0, line - 2) * lanes;
    const end = Math.min(length, (Math.ceil((at + viewport()) / stride) + 2) * lanes);
    const focused = document.activeElement;
    let displaced;
    for (const [index, node] of tiles) {
      if (index >= start && index < end) continue;
      if (focused === node) displaced = index % lanes;
      removeTile(node);
      node.remove();
      tiles.delete(index);
    }
    let before = null;
    for (let i = end - 1; i >= start; i--) before = tile(i, before);
    if (retainLane && displaced !== undefined) tiles.get(Math.min(length - 1, line * lanes + displaced))?.focus({preventScroll:true});
  }
  function keepVisible(index) {
    const start = Math.floor(index / lanes) * stride, end = start + stride - gap, pos = offset();
    if (start < pos) scrollToOffset(start);
    else if (end > pos + viewport()) scrollToOffset(Math.min(start, end - viewport()));
    else return false;
    return true;
  }
  function reveal(index) {
    if (!length) return;
    keepVisible(index);
    paint(false);
    return tiles.get(index);
  }
  function layout(index, force = false) {
    if (!length || !grid.clientWidth || !grid.clientHeight) return;
    const style = getComputedStyle(grid);
    const columns = Math.max(1, style.gridTemplateColumns.split(/\s+/).length);
    if (!force && width === grid.clientWidth && height === grid.clientHeight && columnCount === columns) return;
    const active = grid.contains(document.activeElement) ? Number(document.activeElement.dataset.mediaIndex) : NaN;
    const visible = Math.min(length - 1, Math.max(0, Math.floor(offset() / stride) * lanes));
    const anchor = index ?? (Number.isFinite(active) ? active : visible);
    columnCount = columns;
    width = grid.clientWidth;
    height = grid.clientHeight;
    gap = parseFloat(style.columnGap) || 0;
    cellWidth = (width - (columns - 1) * gap) / columns;
    const sample = tiles.values().next().value || tile(anchor);
    sample.style.width = cellWidth + "px";
    cellHeight = Math.max(1, sample.getBoundingClientRect().height);
    lanes = columns;
    if (horizontal) {
      // Fit complete rows. Keep the artwork proportions and the channel captions at their normal text size.
      lanes = Math.max(height >= 250 ? 2 : 1, Math.round((height + gap) / (cellHeight + gap)));
      const rowHeight = (height - (lanes - 1) * gap) / lanes;
      if (rowHeight < cellHeight) {
        const artwork = sample.querySelector(".sleeve").getBoundingClientRect().height;
        if (artwork > 0) cellWidth *= Math.max(1, artwork - cellHeight + rowHeight) / artwork;
        cellHeight = rowHeight;
      }
    }
    stride = (horizontal ? cellWidth : cellHeight) + gap;
    total = Math.ceil(length / lanes) * stride - gap;
    extent.style.width = (horizontal ? total : 1) + "px";
    extent.style.height = (horizontal ? 1 : total) + "px";
    for (const [i, node] of tiles) position(node, i);
    scrollToOffset(Math.floor(anchor / lanes) * stride);
    paint();
  }
  function reset(size, flow, anchor = 0) {
    for (const node of tiles.values()) removeTile(node);
    tiles.clear();
    length = size;
    horizontal = flow === "horizontal";
    rtl = document.documentElement.dir === "rtl";
    grid.dataset.flow = horizontal ? "horizontal" : "vertical";
    grid.replaceChildren();
    grid.scrollTop = grid.scrollLeft = 0;
    if (length) { grid.append(extent); layout(anchor, true); }
  }
  grid.addEventListener("scroll", () => {
    if (!frame) frame = requestAnimationFrame(() => { frame = 0; paint(); onScroll(); });
  }, {passive:true});
  grid.addEventListener("wheel", event => {
    if (!horizontal || event.ctrlKey || event.shiftKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
    const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? width : 1;
    const current = offset(), next = Math.max(0, Math.min(total - width, current + event.deltaY * unit));
    if (Math.abs(current - next) > .5) { event.preventDefault(); scrollToOffset(next); }
  }, {passive:false});
  const api = {
    reset, layout, reveal,
    move(index, key) {
      const next = gridNeighbor(index, length, lanes, horizontal, key, rtl);
      if (next < 0) return false;
      const target = reveal(next);
      target?.focus({preventScroll:true});
      // Some old TV engines reset the scroll position during focus even with preventScroll.
      if (target === document.activeElement && keepVisible(next)) paint(false);
      return true;
    },
  };
  grids.set(grid, api);
  return api;
}
