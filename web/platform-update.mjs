import { button, el, storeGet, storePut } from "./desktop.mjs";
import { interfaceLocale, t } from "./interface-language.mjs";
import { actionForKey, keyToken, normalizeRemoteState } from "./remote-controls.mjs";

const releaseURL = "https://flux.estrasse.fr/version.json";
const downloadPage = "https://flux.estrasse.fr/applications.html";
const lastOffer = "lastOfferedRelease", lastOfferTime = "lastOfferedReleaseAt";
// A television leaves its applications open, and « Plus tard » is not never: Dock IPTV asks the site
// again when it comes back to the front, a quarter of an hour apart at most, and a release put
// off is offered again half a day later. David's box, 2/12: it stayed two releases behind, on a
// question its update had removed, because the release was only looked for when Dock IPTV started.
const checkEvery = 15 * 60 * 1000, offerEvery = 12 * 60 * 60 * 1000;
let checkedAt = -Infinity;
const androidUpdate = "flux-android-update-v1";

function versionParts(release) {
  if (typeof release?.version !== "string" || !/^\d{1,9}(\.\d{1,9}){0,2}$/.test(release.version) ||
      !Number.isSafeInteger(release.build) || release.build < 0) return null;
  const [major, minor = 0, patch = 0] = release.version.split(".").map(Number);
  return [major, minor, patch, release.build];
}

// Whether this release was offered a short while ago: it is not offered again until then.
export function offeredLately(versionID, offered, at, now = Date.now()) {
  return offered === versionID && Number.isFinite(at) && at <= now && now - at < offerEvery;
}

export function shouldOfferRelease(installed, latest, previous) {
  const from = versionParts(installed), to = versionParts(latest);
  if (!from || !to || to.join(".") === previous) return false;
  const difference = to.findIndex((number, index) => number !== from[index]);
  return difference >= 0 && to[difference] > from[difference];
}

async function readRelease(url) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 7000);
  try {
    const response = await fetch(url, { cache: "no-store", credentials: "omit",
      redirect: "error", signal: controller.signal });
    if (!response.ok) throw new Error("release");
    const release = await response.json();
    if (!versionParts(release)) throw new Error("release");
    return release;
  } finally { clearTimeout(timeout); }
}

// The Android application replaces itself with the release of the site:
// "quand on fait update, ça peut pas update direct sans m'envoyer sur le site
// pour dl ? direct update et restart autonome" (David, 2/12). The page names
// the release; the application fetches its package, proves it and hands it to
// Android. An edition for a store answers nothing here, and the page keeps
// its link. `ask` is window.prompt, which the application listens to.
export function androidUpdater(ask = (name, value) => window.prompt(name, value)) {
  const call = command => {
    try {
      const answer = JSON.parse(ask(androidUpdate, JSON.stringify(command)) || "null");
      return answer && typeof answer === "object" ? answer : null;
    } catch { return null; }
  };
  return call({ action: "status" })?.ok === true ? call : null;
}

// A size in the way of the language shown; a WebView too old for units still says it.
function megabytes(bytes) {
  const value = Math.max(1, Math.round(bytes / (1024 * 1024)));
  try {
    return new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: "megabyte", maximumFractionDigits: 0 }).format(value);
  } catch { return value + " MB"; }
}

// Why an update did not install, when the application knows it: « maj sur android probleme »
// (David, 9/12), Android answered « Application non installée » and nothing told why. The
// application names the reason (UpdateFailure.java) and repeats what Android or the site said.
export function updateFailureText(status) {
  if (status?.ok !== true || status.state !== "failed") return "";
  const detail = typeof status.detail === "string" ? status.detail.replace(/\s+/g, " ").trim().slice(0, 160) : "";
  const lines = [];
  switch (status.reason) {
    case "storage":
      lines.push(t("Il n’y a pas assez de place sur l’appareil pour installer la mise à jour. Libérez de l’espace dans les paramètres d’Android, puis pressez de nouveau « Mettre à jour »."));
      if (Number.isFinite(status.free) && Number.isFinite(status.needed) && status.free >= 0 && status.free < status.needed)
        lines.push(t("Place libre : %1$@. Place nécessaire : environ %2$@.", megabytes(status.free), megabytes(status.needed)));
      break;
    case "conflict":
      lines.push(t("Android refuse de remplacer la version installée par celle-ci. Désinstallez Dock IPTV, puis installez-le de nouveau depuis flux.estrasse.fr/tv : la liste et les réglages seront à saisir de nouveau."));
      break;
    case "network": case "proof":
      lines.push(t("Le téléchargement de la mise à jour a échoué. Vérifiez la connexion à Internet, puis pressez de nouveau « Mettre à jour »."));
      break;
    // Given up by the owner or by Android (audit of 0.9.61, finding 1): the same key starts it over.
    case "aborted":
      lines.push(t("L’installation a été abandonnée. Pressez de nouveau « Mettre à jour » pour la relancer."));
      break;
    case "incompatible": case "blocked": case "invalid": case "package": case "unknown":
      lines.push(t("La mise à jour n’a pas pu être installée."));
      break;
    // No reason named: the caller says what it knows of the question Android asked.
    default: return "";
  }
  if (detail) lines.push(t("Détail : %@", detail));
  return lines.join(" ");
}

// What the page says while the application updates itself. `asked` tells that Android put a
// question in between: the first time, whether Dock IPTV may install applications, and answering it
// ends that installation whatever the answer. The same key starts it again.
export function updateStatusText(status, asked = false) {
  const state = status?.ok === true ? status.state : "failed";
  // A reason that the application names is said first: a full device is not helped by the same key.
  const why = updateFailureText(status);
  if (why && !(asked && ["unknown", "blocked"].includes(status.reason))) return why;
  if (asked && !["downloading", "installing", "confirming", "idle"].includes(state))
    return t("La mise à jour n’est pas installée. Si Android vient de vous demander d’autoriser Dock IPTV à installer des applications, pressez de nouveau « Mettre à jour ».");
  switch (state) {
    case "downloading": {
      const text = t("Téléchargement de la mise à jour…");
      const { received, size } = status;
      if (!Number.isFinite(received) || !Number.isFinite(size) || size <= 0 || received < 0) return text;
      return text + " " + new Intl.NumberFormat(interfaceLocale, { style: "percent" }).format(Math.min(1, received / size));
    }
    case "installing":
      return t("Installation de la mise à jour…") + " " +
        t("Dock IPTV se ferme pour se mettre à jour, puis se rouvre. S’il ne revient pas, relancez-le.");
    case "confirming": return t("Confirmez l’installation à l’écran.");
    case "idle": return "";
    default: return t("La mise à jour n’a pas pu être installée.");
  }
}

let installed, checking;
export function installedRelease() {
  if (!installed) installed = readRelease("./version.json").catch(error => {
    installed = undefined;
    throw error;
  });
  return installed;
}

// A version put off is offered again each time the application is opened: on a television a
// stray Back closes the offer, and a box then kept an old version for half a day (3/12). While
// the application stays open, the same offer does not come back before twelve hours.
let opening = true, pendingOffer, visibleOffer, revision = 0;
export async function checkPlatformUpdate({ manual = false } = {}) {
  const desktop = location.protocol === "flux:" && location.hostname === "app";
  const android = location.origin === "https://appassets.androidplatform.net";
  const hosted = !desktop && !android;
  if (hosted && !manual) {
    await installedRelease();
    return;
  }
  const insist = manual || opening;
  if (!manual) {
    const elapsed = Date.now() - checkedAt;
    if (elapsed >= 0 && elapsed < checkEvery) return;
    checkedAt = Date.now();
  }
  let current, latest;
  try {
    const local = installedRelease();
    checking ||= readRelease(releaseURL).finally(() => { checking = null; });
    [current, latest] = await Promise.all([local, checking]);
  } catch (error) {
    // A box that starts before its network asks again as soon as Dock IPTV is looked at.
    checkedAt = -Infinity;
    throw error;
  }
  // The site has answered: what follows in this opening of the application is a return to it.
  if (!manual) opening = false;
  const currentCheck = ++revision;
  const insistAgain = insist || pendingOffer?.insist;
  pendingOffer?.cancel();
  const versionID = versionParts(latest).join(".");
  if (visibleOffer?.dialog.open) {
    visibleOffer.stale = visibleOffer.versionID !== versionID;
    if (!visibleOffer.stale) return;
    if (!visibleOffer.busy) visibleOffer.dialog.close();
  }
  if (!shouldOfferRelease(current, latest)) return t("Dock IPTV est à jour.");
  const offered = () => offeredLately(versionID, storeGet(lastOffer, ""), Number(storeGet(lastOfferTime, NaN)));
  if (!insistAgain && offered()) return;

  // A source picker or a player may have opened while the manifest was loading.
  for (let opened; (opened = document.querySelector("dialog[open]"));) {
    if (opened.querySelector("#platform-update-title")) return;
    await new Promise(resolve => {
      function release() {
        opened.removeEventListener("close", release);
        pendingOffer = null;
        resolve();
      }
      pendingOffer = { insist:insistAgain, cancel:release };
      opened.addEventListener("close", release, {once:true});
    });
    if (revision !== currentCheck) return;
  }
  if (!insistAgain && offered()) return;
  const dialog = el("dialog", "", "sheet compact");
  const offer = { dialog, versionID, busy:false, stale:false };
  dialog.setAttribute("aria-labelledby", "platform-update-title");
  const title = el("h2", t("Mise à jour disponible"));
  title.id = "platform-update-title";
  dialog.append(title, el("p", "Dock IPTV " + latest.version + " (" + latest.build + ")"));
  const later = button(t("Plus tard"), () => dialog.close());
  const direct = android ? androidUpdater() : null;
  if (hosted) {
    dialog.append(button(t("Actualiser"), () => location.reload(), "refresh", "action"));
  } else {
    const download = el("a", t("Télécharger la mise à jour"), "action");
    download.href = android ? "https://flux.estrasse.fr/tv" : downloadPage;
    download.addEventListener("click", () => dialog.close());
    const address = el("p", android ? "flux.estrasse.fr/tv" : "flux.estrasse.fr/applications.html");
    if (direct) {
      // The link stays hidden unless the application cannot update itself.
      const status = el("p", "");
      status.setAttribute("role", "status");
      let asked = false, watch;
      const show = waiting => {
        offer.busy = waiting;
        update.hidden = later.hidden = waiting;
        address.hidden = download.hidden = waiting || !status.textContent;
      };
      const failed = last => {
        clearInterval(watch);
        if (offer.stale) return dialog.close();
        status.textContent = updateStatusText(last?.state === "failed" ? last : null, asked);
        asked = false;
        show(false);
        // Android asks once to let the application install packages, and
        // leaving that question ends here: the same key tries again.
        update.focus();
      };
      const update = button(t("Mettre à jour"), () => {
        if (offer.busy || offer.stale || !dialog.open) return;
        const started = direct({ action: "start", version: latest.version, build: latest.build });
        // Another version already on its way: it installs first, and this key says so (audit of 0.9.61, finding 2).
        if (started?.busy) { status.textContent = t("Une autre mise à jour se télécharge déjà : elle s’installe d’abord."); return; }
        if (started?.ok !== true) return failed();
        status.textContent = updateStatusText({ ok: true, state: "downloading" });
        show(true);
        watch = setInterval(() => {
          const now = direct({ action: "status" });
          if (now?.ok !== true || !["downloading","installing","confirming"].includes(now.state)) failed(now);
          else {
            if (now.state === "confirming") asked = true;
            const text = updateStatusText(now);
            if (status.textContent !== text) status.textContent = text;
          }
        }, 500);
      }, "refresh", "action");
      // The remote closes dialogs directly, before a native cancel can fire.
      const bindings = normalizeRemoteState(storeGet("remote-controls", null), "android-basic");
      function back(event) {
        if (!offer.busy || !dialog.open) return;
        if (event.type === "keydown" && actionForKey(bindings, keyToken(event)) !== "back") return;
        event.preventDefault();
        event.stopImmediatePropagation();
      }
      window.addEventListener("keydown", back, {capture:true});
      window.addEventListener("flux-remote-back", back, {capture:true});
      dialog.addEventListener("cancel", event => { if (offer.busy) event.preventDefault(); });
      dialog.addEventListener("close", () => {
        clearInterval(watch);
        window.removeEventListener("keydown", back, {capture:true});
        window.removeEventListener("flux-remote-back", back, {capture:true});
      }, { once: true });
      address.hidden = download.hidden = true;
      // The two keys on one line; the link, when it is needed, under them.
      const keys = el("div", null, "inline");
      keys.append(update, later);
      dialog.append(status, keys, address, download);
    } else {
      dialog.append(address, download);
    }
  }
  if (!later.parentNode) dialog.append(later);
  dialog.addEventListener("close", () => {
    if (visibleOffer === offer) visibleOffer = null;
    dialog.remove();
  }, { once: true });
  document.body.append(dialog);
  dialog.showModal();
  visibleOffer = offer;
  storePut(lastOffer, versionID);
  storePut(lastOfferTime, Date.now());
}
