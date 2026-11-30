import { button, el, storeGet, storePut } from "./desktop.mjs";
import { t } from "./interface-language.mjs";

const releaseURL = "https://flux.estrasse.fr/version.json";
const downloadPage = "https://flux.estrasse.fr/applications.html";
const lastOffer = "lastOfferedRelease";

function versionParts(release) {
  if (typeof release?.version !== "string" || !/^\d{1,9}(\.\d{1,9}){0,2}$/.test(release.version) ||
      !Number.isSafeInteger(release.build) || release.build < 0) return null;
  const [major, minor = 0, patch = 0] = release.version.split(".").map(Number);
  return [major, minor, patch, release.build];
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
    return await response.json();
  } finally { clearTimeout(timeout); }
}

let installed;
export function installedRelease() {
  if (!installed) installed = readRelease("./version.json").catch(error => {
    installed = undefined;
    throw error;
  });
  return installed;
}

export async function checkPlatformUpdate({ manual = false } = {}) {
  const desktop = location.protocol === "flux:" && location.hostname === "app";
  const android = location.origin === "https://appassets.androidplatform.net";
  const hosted = !desktop && !android;
  if (hosted && !manual) {
    await installedRelease();
    return;
  }
  const [current, latest] = await Promise.all([installedRelease(), readRelease(releaseURL)]);
  if (!versionParts(current) || !versionParts(latest)) throw new Error("release");
  if (!shouldOfferRelease(current, latest)) return t("FLUX est à jour.");
  const versionID = versionParts(latest).join(".");
  if (!manual && storeGet(lastOffer, "") === versionID) return;

  // A source picker or a player may have opened while the manifest was loading.
  for (let opened; (opened = document.querySelector("dialog[open]"));) {
    if (opened.querySelector("#platform-update-title")) return;
    await new Promise(resolve => opened.addEventListener("close", resolve, { once: true }));
  }
  if (!manual && storeGet(lastOffer, "") === versionID) return;
  const dialog = el("dialog", "", "sheet compact");
  dialog.setAttribute("aria-labelledby", "platform-update-title");
  const title = el("h2", t("Mise à jour disponible"));
  title.id = "platform-update-title";
  dialog.append(title, el("p", "FLUX " + latest.version + " (" + latest.build + ")"));
  if (hosted) {
    dialog.append(button(t("Actualiser"), () => location.reload(), "refresh", "action"));
  } else {
    const download = el("a", t("Télécharger la mise à jour"), "action");
    download.href = android ? "https://flux.estrasse.fr/tv" : downloadPage;
    download.addEventListener("click", () => dialog.close());
    dialog.append(el("p", android ? "flux.estrasse.fr/tv" : "flux.estrasse.fr/applications.html"), download);
  }
  dialog.append(button(t("Plus tard"), () => dialog.close()));
  dialog.addEventListener("close", () => dialog.remove(), { once: true });
  document.body.append(dialog);
  dialog.showModal();
  storePut(lastOffer, versionID);
}
