// The plan of a screen that Back shows on the Mac when its user asks for it (ContentView.swift,
// DeskZones.swift): every part framed, the arrows go from one to the next.
import { t } from "./interface-language.mjs";
import { el, icon, showDialog } from "./desktop.mjs";

const names = { top: "Haut", column: "Colonne", content: "Contenu", dock: "Dock" };
const leads = {
  top: { ArrowDown: ["content", "column"] },
  column: { ArrowUp: ["top"], ArrowRight: ["content"] },
  content: { ArrowUp: ["top"], ArrowLeft: ["column"] },
};
const inward = { bottom: ["ArrowUp", ["content", "column", "top"]], top: ["ArrowDown", ["top", "content", "column"]],
  left: ["ArrowRight", ["column", "content", "top"]], right: ["ArrowLeft", ["content", "column", "top"]] };
const outward = { bottom: "ArrowDown", top: "ArrowUp", left: "ArrowLeft", right: "ArrowRight" };

/** The part that an arrow leads to from another; the same one when nothing lies that way. */
export function zoneFrom(zone, key, available, dock = "bottom") {
  const side = outward[dock] ? dock : "bottom";
  const ways = zone === "dock" ? (inward[side][0] === key ? inward[side][1] : [])
    : [...leads[zone]?.[key] || [], ...(outward[side] === key && (zone !== "top" || !leads.top[key]) ? ["dock"] : [])];
  return ways.find(way => available.includes(way)) || zone;
}

/** `zones`: the frame of each part and what it focuses. `leave` is what a second Back does. */
export function showZones({ zones, current, dock, backLabel, leave, enter }) {
  const names_ = Object.keys(zones), dialog = el("dialog", null, "zone-plan");
  let chosen = names_.includes(current) ? current : names_.includes("content") ? "content" : names_[0];
  dialog.setAttribute("aria-label", t("Montrer le plan"));
  for (const [name, node] of Object.entries(zones)) {
    const at = node.getBoundingClientRect(), frame = el("div", null, "zone-frame");
    frame.dataset.zone = name;
    frame.append(el("strong", t(names[name])));
    for (const [side, value] of [["left", at.left], ["top", at.top], ["width", at.width], ["height", at.height]]) frame.style[side] = value + "px";
    frame.style.borderRadius = getComputedStyle(node).borderRadius;
    frame.onclick = () => go(name);
    dialog.append(frame);
  }
  const said = el("p", null, "zone-caption"), ways = [];
  for (const [key, sign] of [["ArrowUp", "↑"], ["ArrowLeft", "←"], ["ArrowRight", "→"], ["ArrowDown", "↓"]]) {
    const next = zoneFrom(chosen, key, names_, dock);
    if (next === chosen) continue;
    const way = el("span", t(names[next]));
    way.prepend(Object.assign(el("b", sign), { ariaHidden: "true" }));
    ways.push(way);
  }
  const back = el("span", backLabel);
  back.prepend(icon("back"));
  said.append(...ways, el("i"), back);
  said.setAttribute("aria-label", t("Parties de l’écran.") + " " + ways.map(way => way.lastChild.textContent).join(", ") + ". " + backLabel + ".");
  said.setAttribute("role", "status");
  dialog.append(said);
  const light = () => { for (const frame of dialog.querySelectorAll(".zone-frame")) frame.classList.toggle("lit", frame.dataset.zone === chosen); };
  const go = name => { dialog.close(); enter(name); };
  dialog.tabIndex = -1;
  dialog.stepBack = () => { dialog.close(); leave(); return true; };
  dialog.addEventListener("cancel", event => { event.preventDefault(); dialog.stepBack(); });
  dialog.addEventListener("keydown", event => {
    if (event.key === "Enter" || event.key === " ") dialog.close();
    else if (event.key.startsWith("Arrow")) {
      const next = zoneFrom(chosen, event.key, names_, dock);
      if (next !== chosen) go(next);
    } else return;
    event.preventDefault();
    event.stopPropagation();
  });
  const held = document.activeElement;
  dialog.addEventListener("close", () => { dialog.remove(); if (document.activeElement === document.body && held?.isConnected) held.focus({ preventScroll: true }); }, { once: true });
  addEventListener("resize", () => dialog.close(), { once: true });
  document.body.append(dialog);
  light();
  showDialog(dialog);
  dialog.focus();
}
