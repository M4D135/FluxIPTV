import { canSaveSource, saveSource, forgetSource, hasSavedSource } from "./saved-source.mjs";
import { t as uiText } from "./interface-language.mjs";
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

function usableURL(value) {
  let u;
  try {
    u = new URL(value.includes("://") ? value : "https://" + value);
  } catch {
    throw new Error(uiText("Saisissez une adresse HTTP ou HTTPS complète."));
  }
  if (!["http:", "https:"].includes(u.protocol))
    throw new Error(uiText("Saisissez une adresse HTTP ou HTTPS."));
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

export async function digest(s) {
  if (!crypto.subtle) {
    await import("./vendor/js-sha256/sha256-0.11.1.min.js");
    return window.sha256(s);
  }
  const b = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return Array.from(new Uint8Array(b), (x) =>
    x.toString(16).padStart(2, "0"),
  ).join("");
}

export function sourceLoading(cancel) {
  const panel = document.createElement("section"), label = document.createElement("p");
  const bar = document.createElement("progress"), button = document.createElement("button");
  panel.className = "source-loading";
  label.textContent = uiText("Ouverture de la source…");
  label.setAttribute("role", "status");
  bar.setAttribute("aria-label", label.textContent);
  button.type = "button";
  button.textContent = uiText("Annuler");
  button.className = "action-cancel";
  button.onclick = cancel;
  panel.append(label, bar, button);
  return { panel, update(value, total) { bar.max = total; bar.value = value; } };
}

// `kept` is the list this source gave the last time it was read ({ items, account,
// transportOrigin }): the source opens with it, and its provider is asked nothing.
export async function openPlaylist(config, signal, transportOrigin, progress, kept) {
  const { loadXtream, parseM3U } = await import("./catalogue.mjs");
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
    refresh = (signal, report, kept) => loadXtream({ server: endpoint.href, username: config.username,
      password: config.password, tvFormat: config.tvFormat, transportOrigin, androidMedia: androidApp() }, signal, report, kept);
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
    refresh = async (signal, _report, kept) => {
      if (kept) return { items: kept.items };
      let text = config.text, base;
      if (url) {
        let response;
        try {
          response = await fetch(route, { signal, credentials: "omit", referrerPolicy: "no-referrer", cache: "no-store",
            ...(route === url ? {} : { headers: { Accept: titleList } }) });
        } catch (error) {
          if (signal?.aborted) throw error;
          const hint = url.protocol === "http:" && location.protocol === "https:"
            ? " Pour une source HTTP, ouvrez Dock IPTV via WireGuard ou importez le fichier M3U."
            : " Vérifiez l’adresse et l’autorisation d’accès depuis Dock IPTV, ou importez le fichier M3U.";
          throw new Error(uiText("Playlist inaccessible.") + hint);
        }
        if (!response.ok)
          throw new Error(uiText("Le fournisseur a refusé la playlist ou ne la trouve pas.") + " (HTTP " + response.status + ")");
        text = await response.text();
        // The titles of a list read through the application keep the addresses their provider gave them.
        base = route === url ? response.url : url.href;
      }
      if (/^[ \t]*#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE):/im.test(text))
        throw new Error(uiText("Ce fichier est un flux HLS. Importez une playlist M3U de titres qui contient son adresse."));
      try { return { items: parseM3U(text, base) }; }
      catch { throw new Error(uiText("La playlist M3U est illisible.")); }
    };
  }
  try {
    // The titles of a kept list carry the way the application of Android lent their provider
    // that day: with another way, the list is read again.
    const usable = kept?.items?.length && (kept.transportOrigin || "") === (transportOrigin || "") ? kept : undefined;
    const data = await refresh(signal, progress, usable);
    if (!data.items?.length) throw new Error(uiText("Cette source ne contient aucun titre lisible."));
    if (restoredGrant) androidHTTP("commit", restoredGrant, true);
    const filterID = await digest(format === "xtream" ? key : format === "url" ? config.address : config.text);
    return { source: { ...data, label: name || label, type, refresh: (signal, report) => refresh(signal, report), filterID,
      transportOrigin: transportOrigin || "" }, key, kept: Boolean(usable) };
  } catch (error) {
    if (restoredGrant) androidHTTP("discard", restoredGrant);
    throw error;
  }
}

export function bindSourceForm(setSource) {
  const $ = (s) => document.querySelector(s);
  let pending,
    format = "xtream";
  let candidateOrigin, loading;
  function endLoading() {
    loading?.panel.remove();
    loading = null;
    $("#source-dialog .source-layout").hidden = false;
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
  $("#source-dialog").addEventListener("close", () => {
    cancelImport();
    clearPrivateInputs();
    $("#source-options").open = false;
    $("#password").type = "password";
    $("#show-password").setAttribute("aria-label", uiText("Afficher le mot de passe"));
  });
  $("#remember-source-row").hidden = !canSaveSource;
  $("#remember-source").checked = canSaveSource && androidApp();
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
      "Dock IPTV n’a pas pu vérifier un accès HTTPS à cette adresse. Pour un fournisseur uniquement HTTP, activez WireGuard puis ouvrez ";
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
    loading = sourceLoading(() => { cancelImport(); $("#connect").focus(); });
    $("#source-dialog .source-layout").hidden = true;
    $("#source-dialog").append(loading.panel);
    loading.panel.querySelector("button").focus();
    const progress = loading.update;
    $("#connect").setAttribute("aria-disabled", "true");
    let config = { format, name: $("#source-name").value.trim() };
    const remember = $("#remember-source").checked && canSaveSource;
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
        config.text = typeof file.text === "function" ? await file.text() : await new Promise((resolve, reject) => {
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
        opened = await openPlaylist(config, job.signal, transportOrigin, progress);
      } catch (error) {
        // The link of an account is also the address of a list: what the account does not
        // give, the list may. The first refusal is the one told if the list fails too.
        if (!account || !link || error.refused || job.signal.aborted || pending !== job) throw error;
        const listed = { format: "url", name: config.name, address: usableURL(link).href };
        try { opened = await openPlaylist(listed, job.signal, transportOrigin, progress); }
        catch { throw error; }
        config = listed;
      }
      const { source, key } = opened;
      if (job.signal.aborted || pending !== job) return;
      if (remember) await saveSource(config, job.signal);
      else if (canSaveSource && await hasSavedSource()) await forgetSource(job.signal);
      if (job.signal.aborted || pending !== job) return;
      if (candidateOrigin) {
        androidHTTP("commit", candidateOrigin, remember);
        candidateOrigin = undefined;
      } else forgetAndroidHTTP();
      $("#source-dialog").close();
      setSource(source, key, remember);
    } catch (err) {
      if (!job.signal.aborted) result.textContent = err.message;
    } finally {
      if (pending === job) {
        const busyFocused = loading?.panel.contains(document.activeElement);
        endLoading();
        if (busyFocused && $("#source-dialog").open) $("#connect").focus();
        discardCandidate();
        pending = null;
        $("#connect").removeAttribute("aria-disabled");
      }
    }
  }
}
