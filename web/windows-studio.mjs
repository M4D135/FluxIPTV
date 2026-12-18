// Windows desktop only: the studio of the appearance of the Mac application (AppearanceStudio.swift),
// over the whole window. What the cursor stands on is tried at once, behind the studio and in full
// screen; Enter keeps it for the screen chosen above. The other applications keep their own studio.
import { t } from "./interface-language.mjs";
import { asset, button, el, icon, rooms, showDialog } from "./desktop.mjs";
import { coloursOf, rgb, scoped } from "./windows-colours.mjs";
import { boutique, drawnPictures, intervals, keepsOwn, moved, planChanges, planOf, screenOf, screens, slotAt, themeFamilies as families, themeWords, toggled } from "./windows-backdrops.mjs";
import { dockSample, fitSample } from "./windows-dock.mjs";

const modes = [["automatic", "Automatique", "sparkletv"], ["plain", "Aucun", "slash"], ["pictures", "Images choisies", "photos"]];
const orders = [["listed", "Dans l’ordre", "numbers"], ["shuffle", "Au hasard", "shuffle"]];
const transitions = [["fade", "Fondu", "halfcircle"], ["cut", "Direct", "halves"]];
const signs = { accueil: "home", direct: "live", films: "movie", series: "series", recherche: "search", favoris: "star", reglages: "gear" };
const nameOf = (list, value) => list.find(([key]) => key === value)[1];
const screenName = room => room === "accueil" ? "Accueil" : rooms[room].label;
const counted = (text, ...values) => values.reduce((line, value) => line.replace("%lld", value), t(text));
const still = () => document.body.dataset.motion === "off" || matchMedia("(prefers-reduced-motion: reduce)").matches;

/** `pictures`: [id, title, width of its large file] for each picture; `themes`: their names; `look`: dresses the page. */
export function deskStudio({ prefs, save, shelf, pictures, themes, look }) {
  const kind = globalThis.dockLook?.kind || "live";
  const dialog = el("dialog", null, "desk-studio"), wall = el("div", null, "studio-wall"), chrome = el("div", null, "studio-chrome");
  const shades = el("div", null, "studio-shades"), bar = el("div", null, "studio-line"), scopes = el("div", null, "studio-line studio-screens");
  const info = el("div", null, "studio-info"), samples = el("div", null, "studio-samples"), shelves = el("div", null, "studio-shelves");
  const hints = el("div", null, "studio-hints"), whole = el("div", null, "studio-whole");
  dialog.setAttribute("aria-label", t("Studio d’apparence"));
  chrome.append(bar, scopes, info, samples, shelves, hints);
  dialog.append(wall, shades, chrome, whole);

  let scope = "all", row = "header", columns = {}, resting = null, full = false, moving = null, byPointer = false;
  const nodes = new Map();

  // ---- What is kept.
  const plan = () => planOf(prefs, scope);
  const themeOf = room => (room !== "all" && keepsOwn(prefs, "theme", room) ? prefs["theme_" + room] : prefs.theme_all) || "glass";
  const type = () => shelf === "art" ? "art" : "theme";
  const apart = () => screens.filter(room => keepsOwn(prefs, type(), room));
  const behind = () => scope === "all" ? "direct" : scope;
  const behindKind = () => rooms[behind()]?.kind || kind;
  const scopeName = () => t(scope === "all" ? "tous les écrans" : screenName(scope));
  const keep = changes => { for (const [key, value] of Object.entries(changes)) save(key, value); };
  const change = edit => keep(planChanges(prefs, scope, { ...plan(), ...edit }));

  // ---- The lines, and the place of the cursor in each.
  const rows = () => {
    if (shelf !== "art") return ["header", "scope", ...families.map(([title]) => title)];
    const { mode, shown } = plan();
    return ["header", "scope", "modes", "art", ...(shown.length > 1 ? ["order"] : []), ...(mode === "plain" ? [] : ["slideshow"])];
  };
  function items(line) {
    if (line === "header") return ["shelf:art", "shelf:theme", "full", "done"];
    if (line === "scope") return ["scope:all", ...screens.map(room => "scope:" + room),
      ...(scope !== "all" && keepsOwn(prefs, type(), scope) ? ["follow"] : []), ...(apart().length ? ["same"] : [])];
    if (line === "modes") return modes.map(([mode]) => "mode:" + mode);
    if (line === "art") return pictures.map(([id]) => "picture:" + id);
    if (line === "order") return plan().shown.map((_, at) => "ordered:" + at);
    if (line === "slideshow") return [...intervals.map(([time]) => "interval:" + time), ...orders.map(([key]) => "turn:" + key), ...transitions.map(([key]) => "change:" + key)];
    return families.find(([title]) => title === line)[1].map(theme => "theme:" + theme);
  }
  /** Where the cursor comes in a line that it has not been in yet: on what is chosen there. */
  function entry(line) {
    const { mode, kept, seconds } = plan();
    const chosen = { header: "shelf:" + shelf, scope: "scope:" + scope, modes: "mode:" + (mode === "pictures" && !kept.length ? "automatic" : mode),
      slideshow: "interval:" + seconds, art: "picture:" + plan().shown[0], order: "" }[line] ?? "theme:" + themeOf(scope);
    return Math.max(0, items(line).indexOf(chosen));
  }
  const column = line => Math.max(0, Math.min(items(line).length - 1, columns[line] ?? entry(line)));
  const line = () => rows().includes(row) ? row : "scope";
  const cursor = () => items(line())[column(line())] || "done";
  const split = item => { const at = item.indexOf(":"); return at < 0 ? [item] : [item.slice(0, at), item.slice(at + 1)]; };

  function move(across, down) {
    byPointer = false;
    const lines = rows();
    if (down) {
      const at = lines.indexOf(line()), held = moving != null;
      moving = null;
      if (down > 0 && at === lines.length - 1) { row = "header"; columns.header = items("header").indexOf("done"); }
      else if (down < 0 && row === "header" && cursor() === "done") row = lines.at(-1);
      else {
        const next = lines[Math.max(0, Math.min(lines.length - 1, at + down))];
        // The column is kept even when a shorter family ends before it.
        if (shelf === "theme" && at > 1 && lines.indexOf(next) > 1) columns[next] = columns[row] ?? column(row);
        row = next;
      }
      if (held) draw(); else point();
      return;
    }
    const list = items(line()), from = column(line()), to = Math.max(0, Math.min(list.length - 1, from + across));
    if (to === from) return;
    if (moving != null && line() === "order") { const held = moving; moving = to; columns.order = to; change(moved(plan(), held, to - from)); draw(); return; }
    columns[line()] = to;
    if (!settle(list[to])) point();
  }
  /** The shelf and the screen follow the cursor along their tabs. */
  function settle(item) {
    const [what, value] = split(item);
    if (what === "shelf" && value !== shelf) { shelf = value; moving = null; columns = { header: columns.header }; }
    else if (what === "scope" && value !== scope) { scope = value; columns = { header: columns.header, scope: columns.scope }; }
    else return false;
    draw();
    return true;
  }
  function activate(item) {
    const [what, value] = split(item), now = plan();
    if (what === "shelf" || what === "scope") { settle(item); row = rows()[2]; }
    else if (what === "full") { wholeScreen(true); return; }
    else if (what === "done") { dialog.close(); return; }
    else if (what === "follow") { save(type() + "_" + scope, "follow"); columns.scope = items("scope").indexOf("scope:" + scope); }
    else if (what === "same") { keep(Object.fromEntries(apart().map(room => [type() + "_" + room, "follow"]))); columns.scope = items("scope").indexOf("scope:" + scope); }
    // « Images choisies » waits for a picture.
    else if (what === "mode") { if (value !== "pictures" || now.kept.length) change({ mode: value }); }
    else if (what === "picture") change(toggled(now, value));
    else if (what === "ordered") moving = moving == null ? Number(value) : null;
    else if (what === "interval") change({ seconds: Number(value) });
    else if (what === "turn") change({ order: value });
    else if (what === "change") change({ transition: value });
    else save("theme_" + scope, value);
    draw();
  }
  function back() {
    if (full) wholeScreen(false);
    else if (moving != null) { moving = null; draw(); }
    else dialog.close();
  }

  // ---- What is tried: what the cursor rests on, else what the screen chosen keeps. On the tabs of
  // its shelves the studio is the boutique, whose pictures stand behind it.
  function tried() {
    const [what, value] = split(resting || cursor()), now = plan(), one = id => ({ ...now, mode: "pictures", shown: [id] });
    if (what === "shelf") return { mode: "pictures", shown: boutique, seconds: 15, order: "listed", transition: "fade" };
    if (what === "picture") return one(value);
    if (what === "ordered") return now.shown[value] ? one(now.shown[value]) : now;
    if (what === "mode" && value === "plain") return { mode: "plain", shown: [] };
    if (what === "mode" && (value === "automatic" || now.kept.length)) return { ...now, mode: value, shown: value === "pictures" ? now.kept : [] };
    return now;
  }
  const worn = () => { const [what, value] = split(cursor()); return what === "theme" ? value : themeOf(scope); };
  let stageTimer, stageKey = "", looked = "";
  function stage() {
    // The theme tried dresses the sample window, whose rules read it on the page.
    const palette = coloursOf(prefs, behindKind()), dress = worn() + " " + behindKind();
    if (globalThis.dockLook) globalThis.dockLook.kind = behindKind();
    look(worn());
    for (const [name, colour] of [["--wall", palette[0].map(part => part * .35)], ["--accent", palette[2]], ["--second", palette[3]]]) dialog.style.setProperty(name, rgb(colour));
    if (dress !== looked) { looked = dress; drawSamples(); }
    let now = tried(), room = behind();
    // In its own setting the home screen shows what stands behind the screen its icon opens.
    if (room === "accueil" && now.mode === "automatic") { room = Object.keys(rooms).find(name => rooms[name].kind === kind) || "direct"; now = planOf(prefs, room); }
    const frames = now.mode === "plain" ? [] : now.shown.length ? now.shown : drawnPictures(room), key = JSON.stringify([frames, now.seconds, now.order]);
    if (key === stageKey) return;
    stageKey = key;
    clearTimeout(stageTimer);
    const turn = first => {
      const slot = slotAt(Date.now(), frames.length, now);
      place(frames[slot.current], first ? frames.length === 1 && now.mode === "pictures" ? 450 : 1400 : now.transition === "cut" ? 0 : 1400);
      if (slot.change < Infinity) stageTimer = setTimeout(turn, slot.change - Date.now());
    };
    turn(true);
  }
  function place(id, time) {
    const before = wall.lastElementChild;
    if ((before?.dataset.picture || "") === (id || "")) return;
    for (const old of [...wall.children]) if (old !== before) old.remove();
    const leave = () => before?.remove();
    if (!id) {
      if (!before || still()) leave(); else before.animate([{ opacity: 1 }, { opacity: 0 }], { duration: time, easing: "ease-out" }).finished.then(leave, leave);
      return;
    }
    const now = new Image(), large = pictures.find(([name]) => name === id)?.[2] || 3840;
    now.alt = "";
    now.dataset.picture = id;
    now.sizes = "100vw";
    now.srcset = asset(id + ".jpg") + " 960w, " + asset("walls/" + id + ".jpg") + " " + large + "w";
    now.src = asset(id + ".jpg");
    wall.append(now);
    if (!before || !time || still()) { leave(); return; }
    now.style.opacity = "0";
    const come = () => { now.style.opacity = ""; now.animate([{ opacity: 0 }, { opacity: 1 }], { duration: time, easing: "ease-in-out" }).finished.then(leave, leave); };
    now.decode().then(come, come);
  }
  /** The theme tried on a dock and on a window, as far as it dresses each. */
  function drawSamples() {
    const theme = scoped(worn(), prefs.themeScope).dock, pane = el("span", null, "studio-panel"), lines = el("span", null, "studio-words");
    lines.append(el("i"), el("i"));
    pane.append(el("strong", t("Fenêtres")), el("small", t("Colonne, panneaux, fiches, réglages")), lines);
    const pair = el("div", null, "studio-pair");
    pair.setAttribute("aria-hidden", "true");
    pair.append(dockSample(theme, 6, behind()), pane);
    (full ? whole : samples).replaceChildren(pair);
    fitSample(pair);
  }

  // ---- Words.
  const titleOf = id => pictures.find(([name]) => name === id)?.[1] || id;
  function heading(item) {
    const [what, value] = split(item);
    switch (what) {
      case "shelf": return t(value === "art" ? "Fonds" : "Thème");
      case "full": return t("Plein écran");
      case "done": return t("Terminé");
      case "scope": return t(value === "all" ? "Tous les écrans" : screenName(value));
      case "follow": return t("Comme tous les écrans");
      case "same": return t("Le même partout");
      case "mode": return t(nameOf(modes, value));
      case "picture": return t(titleOf(value));
      case "ordered": return t(plan().shown[value] ? titleOf(plan().shown[value]) : "Diaporama");
      case "interval": return t("Une image toutes les %@", t(nameOf(intervals, Number(value))));
      case "turn": return t(nameOf(orders, value));
      case "change": return t(nameOf(transitions, value));
      default: return t(themes[value]);
    }
  }
  function detail(item) {
    const [what, value] = split(item), now = plan();
    switch (what) {
      case "shelf": return t(value === "art" ? "Les images derrière chaque écran, seules ou l’une après l’autre." : "Le thème de la barre et de ses icônes, pour chaque écran.");
      case "full": return t("Le fond seul, sans le studio. Une touche pour revenir.");
      case "done": return t("Ce qui est gardé reste en place.");
      case "scope":
        if (value === "all") return t("Le choix des écrans qui ne gardent pas le leur.");
        if (value === "accueil" && shelf === "art" && keepsOwn(prefs, "art", value)) return t("Accueil garde son propre choix ; une destination sélectionnée montre le fond de son écran.");
        return t(keepsOwn(prefs, type(), value) ? "%@ garde son propre choix." : "%@ suit le choix de tous les écrans.", t(screenName(value)));
      case "follow": return t("%@ reprend le choix de tous les écrans.", scopeName());
      case "same": return t("Chaque écran reprend le choix de tous les écrans.");
      case "mode":
        if (value === "plain") return t("La couleur de l’écran, sans image. Le plus léger à afficher.");
        if (value === "pictures") return now.kept.length ? counted(now.kept.length === 1 ? "%lld image choisie, l’une après l’autre." : "%lld images choisies, l’une après l’autre.", now.kept.length)
          : t("Choisissez une ou plusieurs images plus bas : elles passent l’une après l’autre.");
        return scope === "all" ? t("Chaque écran montre les images dessinées pour lui, l’une après l’autre.")
          : scope === "accueil" ? t("L’accueil montre les images de l’écran qu’ouvre son icône sélectionnée.") : t("Les images dessinées pour %@, l’une après l’autre.", scopeName());
      case "picture": { const room = screenOf(value); return room ? t("Dessiné pour l’écran %@.", t(screenName(room))) : t("Dessiné pour la boutique ; tout écran peut le montrer."); }
      case "ordered": return counted("Image %lld sur %lld du diaporama.", Number(value) + 1, now.shown.length);
      case "interval": return t("Chaque image reste %@ avant la suivante.", t(nameOf(intervals, Number(value))));
      case "turn": return t(value === "listed" ? "Les images passent dans l’ordre choisi." : "Un ordre nouveau à chaque tour, sans reprendre l’image qui a fini le tour d’avant.");
      case "change": return t(value === "fade" ? "Les images se fondent l’une dans l’autre." : "Les images se remplacent d’un coup.");
      default: return t(themeWords[value]);
    }
  }
  function collection(item) {
    const [what, value] = split(item);
    if (what === "picture") return t("Fonds dessinés · %@", t(screenOf(value) ? screenName(screenOf(value)) : "Boutique"));
    if (what === "theme") return t("Docks · %@", t(families.find(([, names]) => names.includes(value))[0]));
  }
  /** What Enter does on the item. */
  function action(item) {
    const [what, value] = split(item), now = plan();
    const choice = () => t(chosen(item) ? "Choisi pour %@" : "OK le choisit pour %@", scopeName());
    switch (what) {
      case "picture":
        return now.shown.includes(value) ? t("OK la retire du diaporama") : t(now.shown.length ? "OK l’ajoute au diaporama de %@" : "OK la garde pour %@", scopeName());
      case "theme": return t(chosen(item) ? "Gardé pour %@" : "OK le garde pour %@", scopeName());
      case "mode": return value === "pictures" && !now.kept.length ? t("Choisissez d’abord des images") : choice();
      case "ordered": return t(moving == null ? "OK puis ← → pour la déplacer" : "← → la déplacent, OK la pose");
      case "interval": case "turn": case "change": return choice();
      case "follow": case "same": return "OK";
    }
  }
  function chosen(item) {
    const [what, value] = split(item), now = plan();
    return { shelf: () => value === shelf, scope: () => value === scope, interval: () => Number(value) === now.seconds, turn: () => value === now.order,
      change: () => value === now.transition, theme: () => value === themeOf(scope), mode: () => value === now.mode && !(value === "pictures" && !now.kept.length),
      picture: () => now.shown.includes(value) }[what]?.() || false;
  }

  // ---- What is drawn.
  const thumbnail = id => { const art = new Image(); art.alt = ""; art.decoding = "sync"; art.src = asset(id + ".jpg"); return art; };
  function chip(item) {
    const [what, value] = split(item), sign = { shelf: value === "art" ? "photostack" : "brush", full: "expand", done: "check", follow: "undo", same: "equal",
      scope: value === "all" ? "grid" : signs[value], interval: value === "15" ? "timer" : null, turn: orders.find(([key]) => key === value)?.[2],
      change: transitions.find(([key]) => key === value)?.[2] }[what];
    const parts = [el("span", what === "interval" ? t(nameOf(intervals, Number(value))) : heading(item))];
    if (sign) parts.unshift(icon(sign));
    if (what === "scope" && value !== "all" && keepsOwn(prefs, type(), value)) parts.push(el("i", null, "studio-dot"));
    return parts;
  }
  function card(item) {
    const [what, value] = split(item), now = plan(), gloss = el("span", null, "studio-gloss"), sample = drawnPictures(behind())[0];
    if (what === "theme") {
      const small = dockSample(value, 4, behind()), tall = el("span", null, "studio-small");
      tall.append(small);
      gloss.append(thumbnail(sample), tall);
      if (chosen(item)) gloss.append(icon("checkedfull"));
      return [gloss, el("strong", heading(item)), el("small", detail(item))];
    }
    if (what === "picture") {
      gloss.append(thumbnail(value));
      const at = now.shown.indexOf(value);
      return [gloss, ...(at < 0 ? [] : [el("b", String(at + 1), "studio-badge")]), el("small", heading(item))];
    }
    if (what === "ordered") {
      gloss.append(thumbnail(now.shown[value]));
      if (moving === Number(value)) { const lifted = el("span", null, "studio-lifted"); lifted.append(icon("sideways")); gloss.append(lifted); }
      return [gloss, el("b", String(Number(value) + 1), "studio-badge"), el("small", heading(item))];
    }
    const words = el("span", null, "studio-mode"), count = now.kept.length;
    gloss.dataset.mode = value;
    if (value === "automatic") gloss.append(thumbnail(sample));
    if (value === "pictures" && count) gloss.append(thumbnail(now.kept[0]));
    words.append(icon(modes.find(([key]) => key === value)[2]), el("span", heading(item)));
    if (chosen(item)) words.append(icon("checkedfull"));
    gloss.append(words);
    return [gloss, el("small", value === "automatic" ? t(scope === "accueil" ? "Celles de l’écran de l’icône" : "Les images de l’écran") : value === "plain" ? t("La couleur seule")
      : count ? counted(count === 1 ? "%lld image" : "%lld images", count) : t("Aucune pour l’instant"))];
  }
  const carded = new Set(["theme", "picture", "ordered", "mode"]);
  let at = [];
  function node(item, line) {
    let key = nodes.get(item);
    const [what] = split(item);
    if (!key) {
      key = button("", () => { byPointer = true; aim(key); activate(key.item); }, null, carded.has(what) ? "studio-card" : "studio-chip");
      key.item = item;
      key.dataset.item = item;
      key.dataset.what = what;
      // The pointer tries what it passes over; a tab waits for a click.
      key.addEventListener("pointermove", event => {
        if (full || event.clientX === at[0] && event.clientY === at[1]) return;
        at = [event.clientX, event.clientY];
        if (cursor() === item && byPointer) return;
        byPointer = true;
        aim(key);
        point();
      });
      nodes.set(item, key);
    }
    key.line = line;
    const sign = JSON.stringify([chosen(item), heading(item), moving, scope, shelf, behindKind(), innerWidth, innerHeight, what === "mode" || what === "ordered" ? plan().kept : 0,
      what === "picture" ? plan().shown.indexOf(split(item)[1]) : 0, what === "scope" && item !== "scope:all" && keepsOwn(prefs, type(), split(item)[1])]);
    if (key.sign !== sign) {
      key.sign = sign;
      key.replaceChildren(...(carded.has(what) ? card(item) : chip(item)));
      key.setAttribute("aria-label", heading(item));
      if (!["full", "done", "follow", "same", "ordered"].includes(what)) key.setAttribute("aria-pressed", String(chosen(item)));
      key.classList.toggle("chosen", chosen(item));
      key.classList.toggle("lifted", what === "ordered" && moving === Number(split(item)[1]));
    }
    return key;
  }
  function aim(key) { row = key.line; columns[row] = items(row).indexOf(key.item); }
  function drawInfo() {
    const item = resting || cursor(), parts = [el("h2", heading(item))], facts = el("p", null, "studio-facts"), from = collection(item), does = action(cursor());
    parts.push(el("p", detail(item)));
    if (from) facts.append(el("span", from), el("b", t("Inclus")));
    if (does) facts.append(el("strong", does));
    if (facts.childNodes.length) parts.push(facts);
    if (shelf === "art" && prefs.backdrops === "off") {
      const off = el("p", null, "studio-off");
      off.append(icon("warning"), el("span", t("Les fonds sont coupés dans Graphismes : les écrans ne les montrent pas.")));
      parts.push(off);
    }
    info.replaceChildren(...parts);
  }
  function drawHints() {
    const held = moving != null;
    hints.replaceChildren(...[["Entrée", held ? "poser l’image" : "choisir"], ...(held ? [["← →", "déplacer"]] : []), ["Espace", "plein écran"], ["Échap", held ? "poser" : "terminé"]]
      .map(([key, text]) => { const hint = el("span"); hint.append(el("kbd", t(key)), el("span", t(text))); return hint; }));
  }
  const railTitle = line => line === "modes" ? t("Fond de %@", scopeName()) : t({ art: "Fonds dessinés", order: "Ordre du diaporama", slideshow: "Diaporama" }[line] || line);
  function draw() {
    const held = new Map([...shelves.querySelectorAll(".studio-rail")].map(rail => [rail.dataset.line, rail.lastElementChild.scrollLeft])), top = shelves.scrollTop;
    const rule = () => el("i", null, "studio-rule");
    dialog.dataset.shelf = shelf;
    const mark = el("strong", t("Studio"), "studio-mark");
    mark.prepend(icon("palette"));
    bar.replaceChildren(mark, ...items("header").map(item => node(item, "header")));
    const screensHeld = scopes.scrollLeft;
    scopes.replaceChildren(...items("scope").flatMap((item, at, all) => item === "follow" || item === "same" && all[at - 1] !== "follow" ? [rule(), node(item, "scope")] : [node(item, "scope")]));
    scopes.scrollLeft = screensHeld;
    shelves.replaceChildren(...rows().slice(2).map(line => {
      const rail = el("section", null, "studio-rail"), cards = el("div", null, shelf === "theme" ? "studio-themes" : "studio-cards");
      rail.dataset.line = line;
      cards.append(...items(line).flatMap(item => item === "turn:listed" || item === "change:fade" ? [rule(), node(item, line)] : [node(item, line)]));
      rail.append(el("h3", railTitle(line)), cards);
      return rail;
    }));
    fitSample(shelves);
    for (const rail of shelves.querySelectorAll(".studio-rail")) rail.lastElementChild.scrollLeft = held.get(rail.dataset.line) || 0;
    shelves.scrollTop = top;
    looked = "";
    point();
  }
  let rest;
  /** The cursor has come somewhere: what it stands on takes the keyboard, then is tried. */
  function point() {
    const item = cursor(), key = nodes.get(item), [what] = split(item);
    for (const other of dialog.querySelectorAll(".at")) if (other !== key) other.classList.remove("at");
    key?.classList.add("at");
    for (const rail of shelves.querySelectorAll(".studio-rail")) rail.classList.toggle("at-line", rail.dataset.line === line());
    if (!full) key?.focus({ preventScroll: true });
    if (!byPointer && key) follow(key);
    clearTimeout(rest);
    // A picture is tried once the cursor rests on it: running along a shelf decodes nothing.
    const try_ = () => { resting = item; drawInfo(); stage(); };
    if (what === "picture" || what === "ordered") { if (resting == null) resting = item; rest = setTimeout(try_, 220); drawInfo(); } else try_();
    drawHints();
  }
  function follow(key) {
    const behavior = still() ? "instant" : "smooth", rail = key.closest(".studio-rail");
    if (key.parentElement === scopes) { key.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "instant" }); return; }
    if (!rail) return;
    shelves.scrollTo({ top: rail.offsetTop, behavior });
    const cards = rail.lastElementChild;
    cards.scrollTo({ left: key.offsetLeft - (cards.clientWidth - key.offsetWidth) / 2, behavior });
  }

  // ---- The picture alone, or the theme on a dock and a window in full size.
  let hintTimer;
  function wholeScreen(on) {
    full = on;
    dialog.classList.toggle("whole", on);
    clearTimeout(hintTimer);
    whole.replaceChildren();
    if (on) {
      dialog.focus({ preventScroll: true });
      if (shelf === "theme") drawSamples();
      const hint = el("p", t("Une touche ou un clic pour revenir au studio"));
      whole.append(hint);
      hintTimer = setTimeout(() => hint.classList.add("gone"), 2600);
    } else { looked = ""; point(); }
  }

  dialog.tabIndex = -1;
  dialog.addEventListener("keydown", event => {
    event.stopPropagation();
    if (event.ctrlKey || event.altKey || event.metaKey || ["Shift", "Control", "Alt", "Meta"].includes(event.key)) return;
    if (full) { event.preventDefault(); if (!event.repeat) wholeScreen(false); return; }
    const act = { ArrowUp: () => move(0, -1), ArrowDown: () => move(0, 1), ArrowLeft: () => move(-1, 0), ArrowRight: () => move(1, 0),
      Enter: () => event.repeat || activate(cursor()), " ": () => event.repeat || wholeScreen(true), Escape: () => event.repeat || back(),
      Tab: () => move(0, event.shiftKey ? -1 : 1) }[event.key];
    if (act) { event.preventDefault(); act(); }
  });
  // The space bar would press the key that holds the keyboard as it is let go.
  dialog.addEventListener("keyup", event => { if (event.key === " ") event.preventDefault(); });
  // Escape goes back one step through the keys above: the browser would close the window at once.
  dialog.setAttribute("closedby", "none");
  dialog.addEventListener("cancel", event => event.preventDefault());
  dialog.stepBack = () => { back(); return true; };
  dialog.addEventListener("click", event => { if (full) { event.stopPropagation(); wholeScreen(false); } }, true);
  let sized;
  const resize = () => { clearTimeout(sized); sized = setTimeout(draw, 120); };
  addEventListener("resize", resize);
  dialog.addEventListener("close", () => {
    removeEventListener("resize", resize);
    for (const timer of [rest, stageTimer, hintTimer, sized]) clearTimeout(timer);
    if (globalThis.dockLook) globalThis.dockLook.kind = kind;
    dialog.remove();
  }, { once: true });
  document.body.append(dialog);
  showDialog(dialog);
  draw();
  return dialog;
}
