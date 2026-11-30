import { t as uiText } from "./interface-language.mjs";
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

export function bindSourceForm(setSource) {
  const $ = (s) => document.querySelector(s);
  let pending,
    format = "xtream";
  function cancelImport() {
    pending?.abort();
    pending = null;
    $("#connect").disabled = false;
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
    $("#password").type = "password";
  });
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
      }),
  );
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
  $("#source-form").addEventListener("input", () => {
    cancelImport();
    $("#source-result").textContent = "";
  });
  function showHttpOptions(result, address) {
    result.textContent =
      "Flux n’a pas pu vérifier un accès HTTPS à cette adresse. Pour un fournisseur uniquement HTTP, activez WireGuard puis ouvrez ";
    const link = document.createElement("a");
    link.href = "http://10.66.66.1/flux/";
    link.textContent = uiText("Flux sur le VPN");
    link.referrerPolicy = "no-referrer";
    result.append(
      link,
      ". En HTTP, la liaison avec le fournisseur est en clair.",
    );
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
    importSource();
  };
  async function importSource(directHTTP) {
    cancelImport();
    const job = new AbortController();
    pending = job;
    const result = $("#source-result");
    result.textContent = uiText("Ouverture de la source…");
    $("#connect").disabled = true;
    let label, key, items, episodes, details, refresh;
    try {
      if (format === "xtream") {
        const u = usableURL($("#server").value.trim());
        if (u.origin === location.origin)
          throw new Error(uiText("Indiquez le serveur de votre fournisseur IPTV."));
        const tvFormat = $("#format-tv").value;
        const username = $("#username").value.trim(),
          password = $("#password").value;
        let endpoint = u;
        if (
          location.protocol === "https:" &&
          u.protocol === "http:" &&
          directHTTP !== u.href
        ) {
          endpoint = await probeXtreamHTTPS(u, job.signal);
          if (!endpoint) {
            if (!job.signal.aborted) showHttpOptions(result, u.href);
            return;
          }
        }
        if (endpoint.origin === location.origin)
          throw new Error(uiText("Indiquez le serveur de votre fournisseur IPTV."));
        const login = { server: endpoint.href, username, password, tvFormat };
        refresh = async (signal) => {
          const { loadXtream } = await import("./catalogue.mjs");
          return loadXtream(login, signal);
        };
        ({ items, episodes, details } = await refresh(job.signal));
        label = u.hostname;
        key = "xtream:" + u.origin + u.pathname + ":" + username;
      } else {
        let text, base;
        if (format === "file") {
          const file = $("#playlist").files[0];
          if (!file) throw new Error(uiText("Choisissez un fichier M3U."));
          text = await file.text();
          refresh = async () => ({
            items: (await import("./catalogue.mjs")).parseM3U(
              await file.text(),
            ),
          });
          label = "Playlist locale";
          key = "m3u";
        } else {
          const u = usableURL($("#address").value.trim());
          let response;
          try {
            response = await fetch(u, {
              signal: job.signal,
              credentials: "omit",
              referrerPolicy: "no-referrer",
              cache: "no-store",
            });
          } catch {
            const hint =
              u.protocol === "http:" && location.protocol === "https:"
                ? " Pour une source HTTP, ouvrez Flux via WireGuard ou importez le fichier M3U."
                : " Vérifiez l’adresse et l’autorisation d’accès depuis Flux, ou importez le fichier M3U.";
            throw new Error(uiText("Playlist inaccessible.") + hint);
          }
          if (!response.ok)
            throw new Error(
              uiText("Le fournisseur a refusé la playlist ou ne la trouve pas."),
            );
          text = await response.text();
          base = response.url;
          refresh = async (signal) => {
            const r = await fetch(u, {
              signal,
              credentials: "omit",
              referrerPolicy: "no-referrer",
              cache: "no-store",
            });
            if (!r.ok) throw new Error();
            return {
              items: (await import("./catalogue.mjs")).parseM3U(
                await r.text(),
                r.url,
              ),
            };
          };
          label = u.hostname;
          key = "m3u";
        }
        if (
          /^[ \t]*#EXT-X-(TARGETDURATION|STREAM-INF|MEDIA-SEQUENCE):/im.test(
            text,
          )
        )
          throw new Error(
            uiText("Ce fichier est un flux HLS. Importez une playlist M3U de titres qui contient son adresse."),
          );
        try {
          const { parseM3U } = await import("./catalogue.mjs");
          items = parseM3U(text, base);
        } catch {
          throw new Error(uiText("La playlist M3U est illisible."));
        }
      }
      if (!items?.length)
        throw new Error(uiText("Cette source ne contient aucun titre lisible."));
      if (job.signal.aborted || pending !== job) return;
      label = $("#source-name").value.trim() || label;
      $("#source-dialog").close();
      setSource(
        {
          label,
          items,
          episodes,
          details,
          refresh,
          type:
            format === "xtream"
              ? "Xtream Codes"
              : format === "url"
                ? "URL M3U"
                : "Fichier M3U",
        },
        key,
      );
    } catch (err) {
      if (!job.signal.aborted) result.textContent = err.message;
    } finally {
      if (pending === job) {
        pending = null;
        $("#connect").disabled = false;
      }
    }
  }
}
