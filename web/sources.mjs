import { declaredGuide,playlistGuide } from "./playlist-guide.mjs";
import { canSaveSource, saveSource, forgetSource, hasSavedSource } from "./saved-source.mjs";
import { t as uiText, interfaceLocale } from "./interface-language.mjs";
import { advanceList, beginList, listFraction, listStatus, listSteps } from "./list-loading.mjs";
import { button, el, icon, rooms, namedButton } from "./desktop.mjs";
// Whether anything answers over TLS at this address. The application of Android asks it of an
// address typed without a protocol, before it falls back on HTTP. An answer the page may not
// read is an answer: nothing is read from it.
export async function reachesHTTPS(url, signal, patience = 6000) {
  const controller = new AbortController();
  const cancel = () => controller.abort();
  if (signal?.aborted) cancel();
  else signal?.addEventListener("abort", cancel, { once: true });
  const timeout = setTimeout(cancel, patience);
  try {
    await fetch(url, { mode: "no-cors", signal: controller.signal, credentials: "omit", cache: "no-store",
      referrerPolicy: "no-referrer" });
    return true;
  } catch {
    if (signal?.aborted) throw signal.reason || new DOMException("Aborted", "AbortError");
    return false;
  } finally {
    clearTimeout(timeout);
    signal?.removeEventListener("abort", cancel);
  }
}

// Some Xtream APIs return an empty authentication challenge even over valid TLS.
export async function probeXtreamHTTPS(url, signal) {
  const secure = new URL(url);
  secure.protocol = "https:";
  secure.search = secure.hash = "";
  const probe = new URL(secure);
  probe.pathname =
    probe.pathname
      .replace(/\/(player_api|get)\.php\/?$/i, "")
      .replace(/\/+$/, "") + "/player_api.php";
  const controller = new AbortController();
  const cancel = () => controller.abort();
  if (signal.aborted) cancel();
  else signal.addEventListener("abort", cancel, { once: true });
  const timeout = setTimeout(cancel, 8000);
  try {
    const response = await fetch(probe, {
      signal: controller.signal,
      credentials: "omit",
      cache: "no-store",
      referrerPolicy: "no-referrer",
      redirect: "error",
    });
    if (
      [401, 403, 511].includes(response.status) &&
      /^application\/json(?:\s*;|$)/i.test(
        response.headers.get("Content-Type") || "",
      )
    )
      return secure;
    if (response.ok && (await response.json())?.user_info) return secure;
  } catch {
    if (signal.aborted) throw signal.reason || new DOMException("Aborted", "AbortError");
  } finally {
    clearTimeout(timeout);
    signal.removeEventListener("abort", cancel);
  }
  return null;
}

// The address a user types keeps the slips of the keystroke: « http//hôte » and « HTTP :/hôte »
// name the http address they mean (David, 5/12). A host named « http » or « https » is a slip
// that went nowhere: it is an error, never an address.
export function usableURL(value) {
  let text = String(value ?? "").trim();
  const slip = text.match(/^https?[\s;:/]+/i);
  if (slip) {
    const scheme = slip[0].match(/^https?/i)[0].toLowerCase();
    text = scheme + "://" + text.slice(slip[0].length).replace(/^\s+/, "");
  } else if (!text.includes("://")) text = "https://" + text;
  let u;
  try {
    u = new URL(text);
  } catch {
    throw new Error(uiText("Saisissez une adresse HTTP ou HTTPS complète."));
  }
  if (!["http:", "https:"].includes(u.protocol))
    throw new Error(uiText("Saisissez une adresse HTTP ou HTTPS."));
  if (u.hostname === "http" || u.hostname === "https")
    throw new Error(uiText("Saisissez une adresse HTTP ou HTTPS complète."));
  if (u.username || u.password)
    throw new Error(
      uiText("Utilisez les champs prévus pour les identifiants Xtream."),
    );
  return u;
}

// The link a provider hands out for a list, …/get.php?username=…&password=…,
// names an Xtream Codes account. Pasted as the address of a playlist it could
// not be read by the Android application, which reaches an HTTP provider only
// as an account (David's box, 2/12: "Playlist inaccessible"). It is opened as
// the account it names. Null for any other address.
export function xtreamAccountFromLink(address) {
  let url;
  try { url = new URL(String(address).trim()); } catch { return null; }
  if (!["http:", "https:"].includes(url.protocol) || url.username || url.password ||
      !/\/get\.php$/i.test(url.pathname)) return null;
  const username = url.searchParams.get("username"), password = url.searchParams.get("password");
  if (!username || !password) return null;
  const output = (url.searchParams.get("output") || "").toLowerCase();
  return {
    server: url.origin + url.pathname.replace(/get\.php$/i, ""),
    username, password,
    tvFormat: ["ts", "mpegts"].includes(output) ? "ts" : ["m3u8", "hls"].includes(output) ? "m3u8" : null,
  };
}

const androidApp = () => globalThis.location?.origin === "https://appassets.androidplatform.net";
const httpUnavailable = "L’accès HTTP à ce serveur n’a pas été autorisé.";
// What the page accepts when it reads the list of a provider through the application of Android:
// the list is handed over as sent, where the manifest of a stream would be rewritten for its player.
export const titleList = "application/x-flux-title-list";
// The application of Android reaches an HTTP provider itself. This is the address it lends the page
// for that provider, checked before anything is asked of it.
function androidRoute(transportOrigin) {
  const route = new URL(transportOrigin);
  if (route.protocol !== "https:" || !route.hostname.endsWith(".flux-source.invalid") ||
      route.origin !== transportOrigin) throw new Error(uiText(httpUnavailable));
  return route;
}
function androidHTTP(action, origin, remember = false) {
  const reply = window.prompt("flux-android-http-v1", JSON.stringify({ action, origin, remember }));
  const result = JSON.parse(reply || "{}");
  if (!result.ok) throw new Error(uiText(httpUnavailable));
  return result.proxyOrigin;
}

export function forgetAndroidHTTP() {
  if (androidApp()) androidHTTP("forget");
}

// The application of Android keeps the memorized source in a private file of its own, under a
// key of its secure storage: when the data of the page is evicted at once, the source comes back
// from there (David, 5/12: « android il m'a oublié la liste !!!!! »). The identifiers travel by
// the prompt of the local document only, and the application never writes them down.
function androidVault(action, source) {
  const reply = window.prompt("flux-android-vault-v1", JSON.stringify(source ? { action, source } : { action }));
  return JSON.parse(reply || "{}");
}
export function vaultSaveSource(config) {
  if (!androidApp()) return;
  try { androidVault("save", config); } catch {}
}
export function vaultForgetSource() {
  if (!androidApp()) return;
  try { androidVault("clear"); } catch {}
}
export function vaultReadSource() {
  if (!androidApp()) return;
  try { const result = androidVault("read"); return result.ok ? result.source : undefined; } catch { return undefined; }
}
// The source the page kept alone, from a version before the private file, is mirrored into the
// application of Android once, so that an eviction cannot lose it twice (David, 5/12).
export function vaultMirrorSource(config) {
  if (!config || !androidApp()) return;
  if (!vaultReadSource()) vaultSaveSource(config);
}

// The key of every title of a list is made once: 50 000 of them, at a box's pace, are seconds. One
// encoder and a table of the 256 pairs of hexadecimal digits spare most of the work (10/12).
const encoder = new TextEncoder();
const hexPairs = Array.from({ length: 256 }, (_, x) => x.toString(16).padStart(2, "0"));
export async function digest(s) {
  if (!crypto.subtle) {
    await import("./vendor/js-sha256/sha256-0.11.1.min.js");
    return window.sha256(s);
  }
  const bytes = new Uint8Array(await crypto.subtle.digest("SHA-256", encoder.encode(s)));
  let hex = "";
  for (const x of bytes) hex += hexPairs[x];
  return hex;
}

const stepRooms = { live: "direct", movie: "films", series: "series", guide: "guide" };
// The panel of a list that is being loaded: its four steps, how far the whole has come and the
// key that stops it. « case a cocher pendant load de liste, charger guide des programmes qui fait
// raccourci avec l’option dans reglages » (David, 4/12). The box is gone (David, 7/12) : the
// guide is always read. Plain, it shows neither the steps nor the key: a list kept on the device
// opens without asking its provider anything.
export function sourceLoading({ cancel, plain = false }) {
  let list = beginList();
  const panel = el("section", null, "list-panel");
  // It takes the keys when nothing is left to press in it.
  panel.tabIndex = -1;
  const title = el("h2", uiText("Chargement de la liste…"));
  title.setAttribute("role", "status");
  const row = el("ol", null, "list-steps");
  const cells = new Map();
  for (const step of listSteps) {
    const cell = el("li"), tile = el("span", null, "step-tile");
    cell.dataset.room = stepRooms[step];
    tile.append(icon(step === "guide" ? "guide" : rooms[stepRooms[step]].icon));
    const status = el("span", null, "step-status"), mark = el("i", null, "step-mark"), text = el("span");
    mark.setAttribute("aria-hidden", "true");
    status.append(mark, text);
    cell.append(tile, el("strong", step === "guide" ? uiText("Guide") : rooms[stepRooms[step]].label), status);
    cells.set(step, { cell, mark, text });
    row.append(cell);
  }
  const bar = el("div", null, "list-bar"), done = el("i");
  bar.setAttribute("role", "progressbar");
  bar.setAttribute("aria-label", title.textContent);
  bar.setAttribute("aria-valuemin", "0");
  bar.setAttribute("aria-valuemax", "100");
  bar.append(done);
  // A key rather than a field: the remote and the keys that were set for it act on it as they do
  // on every other key.
  const stop = namedButton(uiText("Annuler"), () => cancel(), "close", "action-cancel");
  const keys = el("div", null, "list-keys");
  keys.append(stop);
  panel.append(title, row, bar, keys);
  panel.addEventListener("keydown", event => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    // The key held down that opened the panel does nothing in it.
    if (event.key === "Enter" && event.repeat) { event.preventDefault(); return; }
    const onward = document.documentElement.dir === "rtl" ? "ArrowLeft" : "ArrowRight";
    if (!["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    stop.focus();
  });
  function write(node, text) { if (node.textContent !== text) node.textContent = text; }
  function draw() {
    for (const [step, { cell, mark, text }] of cells) {
      const status = listStatus(list, step);
      if (cell.dataset.state !== status.state) {
        cell.dataset.state = status.state;
        mark.replaceChildren(...(status.state === "done" || status.state === "ready" ? [icon("check")] : []));
      }
      write(text, status.state === "done" ? status.count.toLocaleString(interfaceLocale) : uiText(status.text));
    }
    const fraction = listFraction(list);
    bar.classList.toggle("unsure", fraction === null);
    if (fraction === null) bar.removeAttribute("aria-valuenow");
    else bar.setAttribute("aria-valuenow", String(Math.round(fraction * 100)));
    done.style.transform = fraction === null ? "" : "scaleX(" + fraction + ")";
  }
  function show(simple, stopped = false) {
    panel.classList.toggle("plain", simple);
    row.hidden = simple;
    keys.hidden = stopped;
  }
  const entry = () => keys.hidden ? panel : stop;
  show(plain);
  draw();
  return {
    panel,
    update(event) { list = advanceList(list, event); draw(); },
    /** `stopped`, nothing is left to cancel: what was kept is opening. */
    show(simple, stopped) {
      const held = panel.contains(document.activeElement);
      show(simple, stopped);
      if (held) entry().focus();
    },
    focus() { entry().focus(); },
  };
}

// `kept` is the list this source gave the last time it was read ({ items, account,
// transportOrigin }): the source opens with it, and its provider is asked nothing.
// With `keptOnly`, its provider is not asked even when that list cannot be used.
export async function openPlaylist(config, signal, transportOrigin, report, kept, keptOnly = false) {
  const { loadXtream, parseM3U, artworkURL } = await import("./catalogue.mjs");
  const { format, name } = config;
  let key = "m3u", label, type, refresh, restoredGrant;
  if (format === "xtream") {
    const server = usableURL(config.server);
    key = "xtream:" + server.origin + server.pathname + ":" + config.username;
    label = server.hostname;
    type = "Xtream Codes";
    const endpoint = usableURL(config.endpoint || config.server);
    if (androidApp() && endpoint.protocol === "http:") {
      if (!transportOrigin) {
        try { transportOrigin = androidHTTP("restore", endpoint.origin); }
        catch {
          transportOrigin = androidHTTP("authorize", endpoint.origin);
          restoredGrant = endpoint.origin;
        }
      }
      androidRoute(transportOrigin);
    }
    refresh = (signal, report, kept, shown) => {
      if (!kept) report?.({ type: "account" });
      return loadXtream({ server: endpoint.href, username: config.username,
        password: config.password, tvFormat: config.tvFormat, transportOrigin, androidMedia: androidApp() }, signal, report, kept, shown);
    };
  } else {
    const url = format === "url" ? usableURL(config.address) : null;
    label = url?.hostname || "Playlist locale";
    type = url ? "URL M3U" : "Fichier M3U";
    // An HTTP list is read by the application of Android itself, as any IPTV player reads it:
    // "cette erreur avec les adresses http fait chier, ça marche les autres app" (David, 2/12).
    let route = url;
    if (url && androidApp() && url.protocol === "http:") {
      if (!transportOrigin) {
        try { transportOrigin = androidHTTP("restore", url.origin); }
        catch {
          transportOrigin = androidHTTP("authorize", url.origin);
          restoredGrant = url.origin;
        }
      }
      route = androidRoute(transportOrigin);
      route.pathname = url.pathname;
      route.search = url.search;
    }
    refresh = async (signal, report, kept) => {
      if (kept) return { items: kept.items,...playlistGuide(kept.guideURL || declaredGuide(config.text),kept.items) };
      report?.({ type: "list" });
      let text = config.text, base;
      if (url) {
        let response;
        try {
          response = await fetch(route, { signal, credentials: "omit", referrerPolicy: "no-referrer", cache: "no-store",
            ...(route === url ? {} : { headers: { Accept: titleList } }) });
        } catch (error) {
          if (signal?.aborted) throw error;
          const hint = url.protocol === "http:" && location.protocol === "https:"
            ? "Le navigateur du site interdit le http : pour une source HTTP, passez par une application de l’appareil (Android TV, Apple TV, Mac, Windows, Linux), ou ouvrez Dock IPTV via WireGuard, ou importez le fichier M3U."
            : "Vérifiez l’adresse et l’autorisation d’accès depuis Dock IPTV, ou importez le fichier M3U.";
          throw new Error(uiText("Playlist inaccessible.") + " " + uiText(hint));
        }
        if (!response.ok)
          throw new Error(uiText("Le fournisseur a refusé la playlist ou ne la trouve pas.") + " (HTTP " + response.status + ")");
        text = await response.text();
        // The titles of a list read through the application keep the addresses their provider gave them.
        base = route === url ? response.url : url.href;
      }
      if (/^[ \t]*#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE):/im.test(text))
        throw new Error(uiText("Ce fichier est un flux HLS. Importez une playlist M3U de titres qui contient son adresse."));
      let items;
      try { items = parseM3U(text, base); }
      catch { throw new Error(uiText("La playlist M3U est illisible.")); }
      // The images of the list follow the way its provider was granted: through the application
      // of Android, and for an image on another http origin, its image relay.
      for (const item of items) item.art = artworkURL(item.art, base, transportOrigin);
      for (const kind of ["live", "movie", "series"])
        report?.({ type: "part", kind, state: "done", count: items.reduce((count, item) => count + Number(item.kind === kind), 0) });
      return { items,...playlistGuide(declaredGuide(text,base),items) };
    };
  }
  try {
    const filterID = await digest(format === "xtream" ? key : format === "url" ? config.address : config.text);
    // The titles of a kept list carry the way the application of Android lent their provider
    // that day: with another way, the list is read again. So is the one of another source.
    const usable = kept?.items?.length && (kept.transportOrigin || "") === (transportOrigin || "") &&
      (!kept.source || kept.source === filterID) ? kept : undefined;
    if (keptOnly && !usable) throw new DOMException("Kept list", "AbortError");
    const data = await refresh(signal, report, usable);
    if (!data.items?.length) throw new Error(uiText("Cette source ne contient aucun titre lisible."));
    if (restoredGrant) androidHTTP("commit", restoredGrant, true);
    return { source: { ...data, label: name || label, type, refresh: (signal, report, shown) => refresh(signal, report, undefined, shown), filterID,
      transportOrigin: transportOrigin || "" }, key, kept: Boolean(usable) };
  } catch (error) {
    if (restoredGrant) androidHTTP("discard", restoredGrant);
    throw error;
  }
}

// `openLoading(stop)` shows the panel of the list: see app.mjs.
/** `making(source)`: on Windows, before the source in use is replaced (app.mjs). */
export function bindSourceForm(setSource, openLoading, making) {
  const $ = (s) => document.querySelector(s);
  let pending,
    format = "xtream";
  let candidateOrigin, loading;
  function endLoading() {
    loading?.end();
    loading = null;
  }
  function discardCandidate() {
    if (!candidateOrigin) return;
    androidHTTP("discard", candidateOrigin);
    candidateOrigin = undefined;
  }
  function cancelImport() {
    endLoading();
    pending?.abort();
    discardCandidate();
    pending = null;
    $("#connect").removeAttribute("aria-disabled");
  }
  function clearPrivateInputs() {
    for (const id of [
      "address",
      "username",
      "password",
      "server",
      "playlist",
      "source-name",
    ])
      $("#" + id).value = "";
  }
  // A Windows import should survive the next launch. Keep the choice in sight
  // before submission, including for a local file, outside the folded options.
  const rememberBox = $("#remember-source");
  if (globalThis.dockWindows) $("#source-form .source-actions").before($("#remember-source-row"));
  $("#remember-source-row").hidden = !canSaveSource;
  rememberBox.checked = canSaveSource && (androidApp() || !!globalThis.dockWindows);
  $("#source-dialog").addEventListener("close", () => {
    cancelImport();
    clearPrivateInputs();
    if (globalThis.dockWindows) rememberBox.checked = canSaveSource;
    $("#source-options").open = false;
    $("#password").type = "password";
    $("#show-password").setAttribute("aria-label", uiText("Afficher le mot de passe"));
  });
  const tvForm = document.body.classList.contains("tv-remote");
  document.querySelectorAll("[data-format]").forEach(
    (b) =>
      (b.onclick = () => {
        cancelImport();
        format = b.dataset.format;
        $("#source-result").textContent = "";
        document
          .querySelectorAll("[data-format]")
          .forEach((t) => t.setAttribute("aria-pressed", String(t === b)));
        document.querySelectorAll("[data-panel]").forEach((p) => {
          p.hidden = p.disabled = p.dataset.panel !== format;
        });
        if (tvForm) $("#source-form fieldset:not([hidden]) input").focus();
      }),
  );
  if (tvForm) {
    const dialog = $("#source-dialog");
    // Let the remote browse the fields. Open the TV keyboard only when a field is activated.
    const keyboardFields = document.body.classList.contains("android-tv")
      ? dialog.querySelectorAll("input:not([type=file]):not([type=checkbox])") : [];
    for (const field of keyboardFields) {
      const mode = field.inputMode || "text";
      field.inputMode = "none";
      function edit() {
        if (field.inputMode !== "none") return;
        field.blur();
        field.inputMode = mode;
        field.focus();
      }
      field.addEventListener("blur", () => { field.inputMode = "none"; });
      field.addEventListener("click", edit);
      field.addEventListener("keydown", event => {
        if (event.key === "Enter" && field.inputMode === "none") {
          event.preventDefault();
          edit();
        }
      });
    }
    dialog.addEventListener("keydown", event => {
      if (event.key === "Enter" && event.target.type === "checkbox") {
        event.preventDefault();
        if (!event.repeat) event.target.click();
        return;
      }
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key) || event.isComposing) return;
      const current = event.target;
      const selectors = [
        "[data-format]", "#server,#address,#playlist", "#username", "#password,#show-password",
        "#source-result a,#source-result button", ".source-actions button", "#source-options summary",
        "#source-name", "#format-tv", "#remember-source",
      ];
      const rows = selectors.map(selector => [...dialog.querySelectorAll(selector)].filter(node =>
        !node.disabled && node.getClientRects().length &&
        (!node.closest("details:not([open])") || node.tagName === "SUMMARY")
      )).filter(row => row.length);
      const i = rows.findIndex(row => row.includes(current));
      if (i < 0) return;
      const row = rows[i], col = row.indexOf(current);
      if (event.key === "ArrowDown" && current.dataset.format) {
        event.preventDefault();
        current.click();
        return;
      }
      if (event.key === "ArrowUp" || event.key === "ArrowDown") {
        event.preventDefault();
        const target = rows[i + (event.key === "ArrowUp" ? -1 : 1)];
        (target?.find(node => node.getAttribute("aria-pressed") === "true") || target?.[0])?.focus();
        return;
      }
      const forward = event.key === (document.documentElement.dir === "rtl" ? "ArrowLeft" : "ArrowRight");
      if (current.matches("input") &&
          !(current.id === "password" && forward && current.selectionStart === current.value.length)) return;
      event.preventDefault();
      row[col + (forward ? 1 : -1)]?.focus();
    });
  }
  $("#show-password").onclick = () => {
    const field = $("#password");
    field.type = field.type === "password" ? "text" : "password";
    $("#show-password").setAttribute(
      "aria-label",
      field.type === "password"
        ? uiText("Afficher le mot de passe")
        : uiText("Masquer le mot de passe"),
    );
  };
  $("#source-form").addEventListener("input", () => {
    cancelImport();
    $("#source-result").textContent = "";
  });
  // The site and the desktop cannot reach an HTTP provider from their HTTPS page.
  function showHttpOptions(result, address) {
    result.textContent =
      "Le navigateur du site interdit le http : Dock IPTV ne peut pas joindre un fournisseur HTTP depuis cette page. Pour un fournisseur uniquement HTTP, passez par une application de l’appareil — Android TV, Apple TV, Mac, Windows, Linux — ou activez WireGuard puis ouvrez ";
    const link = document.createElement("a");
    link.href = "http://10.66.66.1/flux/";
    link.textContent = uiText("Dock IPTV sur le VPN");
    link.referrerPolicy = "no-referrer";
    result.append(link, ". En HTTP, la liaison avec le fournisseur est en clair.");
    const direct = document.createElement("button");
    direct.type = "button";
    direct.onclick = () => {
      if ($("#source-form").reportValidity()) importSource(address);
    };
    direct.textContent = uiText("Essayer directement en HTTP");
    result.append(document.createElement("br"), direct);
  }
  $("#source-form").onsubmit = (event) => {
    event.preventDefault();
    if (!pending) importSource();
  };
  async function importSource(directHTTP) {
    cancelImport();
    const job = new AbortController();
    pending = job;
    const result = $("#source-result");
    result.textContent = "";
    loading = openLoading(() => { cancelImport(); $("#connect").focus(); });
    const { report } = loading;
    $("#connect").setAttribute("aria-disabled", "true");
    let config = { format, name: $("#source-name").value.trim() };
    const remember = rememberBox.checked && canSaveSource;
    let transportOrigin;
    // The application of Android reaches an HTTP provider itself, with no detour and no question.
    const reachDirectly = origin => {
      transportOrigin = androidHTTP("authorize", origin, remember);
      candidateOrigin = origin;
    };
    try {
      // An account, typed in its fields or named by the link of its playlist.
      const link = format === "url" ? $("#address").value.trim() : null;
      const account = format === "xtream"
        ? { server: $("#server").value.trim(), username: $("#username").value.trim(),
            password: $("#password").value, tvFormat: $("#format-tv").value }
        : link ? xtreamAccountFromLink(link) : null;
      if (account) {
        const u = usableURL(account.server);
        if (u.origin === location.origin)
          throw new Error(uiText("Indiquez le serveur de votre fournisseur IPTV."));
        let endpoint = u;
        if (androidApp()) {
          // An address typed with its protocol is used as typed. One typed without is tried
          // over HTTPS, then over HTTP, where most providers are.
          if (!account.server.includes("://") && !(await reachesHTTPS(new URL("player_api.php", u), job.signal))) {
            endpoint = new URL(u);
            endpoint.protocol = "http:";
          }
          if (endpoint.protocol === "http:") reachDirectly(endpoint.origin);
        } else if (
          location.protocol === "https:" &&
          u.protocol === "http:" &&
          directHTTP !== u.href
        ) {
          endpoint = await probeXtreamHTTPS(u, job.signal);
          if (!endpoint) {
            if (!job.signal.aborted) { endLoading(); showHttpOptions(result, u.href); }
            return;
          }
        }
        if (endpoint.origin === location.origin)
          throw new Error(uiText("Indiquez le serveur de votre fournisseur IPTV."));
        Object.assign(config, { format: "xtream", server: u.href, endpoint: endpoint.href, username: account.username,
          password: account.password, tvFormat: account.tvFormat || $("#format-tv").value });
      } else if (format === "file") {
        const file = $("#playlist").files[0];
        if (!file) throw new Error(uiText("Choisissez un fichier M3U."));
        // A file moved since it was chosen is refused in the words of the browser, in its own language.
        config.text = await new Promise((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(reader.result);
          reader.onerror = () => reject(new Error(uiText("La playlist M3U est illisible.")));
          reader.readAsText(file);
        });
      } else {
        const address = usableURL(link);
        config.address = address.href;
        if (androidApp() && address.protocol === "http:") reachDirectly(address.origin);
      }
      let opened;
      try {
        opened = await openPlaylist(config, job.signal, transportOrigin, report);
      } catch (error) {
        // The link of an account is also the address of a list: what the account does not
        // give, the list may. The first refusal is the one told if the list fails too.
        if (!account || !link || error.refused || job.signal.aborted || pending !== job) throw error;
        const listed = { format: "url", name: config.name, address: usableURL(link).href };
        try { opened = await openPlaylist(listed, job.signal, transportOrigin, report); }
        catch { throw error; }
        config = listed;
      }
      const { source, key } = opened;
      if (job.signal.aborted || pending !== job) return;
      // The source is kept in the page and, on Android, in the private file of the application:
      // « Déconnecter la source » empties both, and an eviction of the page leaves the vault.
      await making?.(source, config);
      if (remember) { await saveSource(config, job.signal); vaultSaveSource(config); }
      else { if (canSaveSource && await hasSavedSource()) await forgetSource(job.signal); vaultForgetSource(); }
      if (job.signal.aborted || pending !== job) return;
      if (candidateOrigin) {
        androidHTTP("commit", candidateOrigin, remember);
        candidateOrigin = undefined;
      } else forgetAndroidHTTP();
      await loading.finish();
      if (job.signal.aborted || pending !== job) return;
      $("#source-dialog").close();
      setSource(source, key, remember);
    } catch (err) {
      if (!job.signal.aborted) result.textContent = err.message;
    } finally {
      if (pending === job) {
        endLoading();
        if ($("#source-dialog").open) $("#connect").focus();
        discardCandidate();
        pending = null;
        $("#connect").removeAttribute("aria-disabled");
      }
    }
  }
  /** The fields of a source that was kept, to change it. */
  return config => {
    document.querySelector(`[data-format="${config.format}"]`)?.click();
    for (const [id, value] of Object.entries({ server: config.server, username: config.username, password: config.password, address: config.address, "source-name": config.name }))
      $("#" + id).value = value || "";
    if (config.tvFormat) $("#format-tv").value = config.tvFormat;
    rememberBox.checked = canSaveSource;
  };
}
