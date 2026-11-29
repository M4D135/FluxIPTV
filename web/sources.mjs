import { filmDetails } from "./metadata.mjs";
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
        ? "Afficher le mot de passe"
        : "Masquer le mot de passe",
    );
  };
  function usableURL(value) {
    let u;
    try {
      u = new URL(value.includes("://") ? value : "https://" + value);
    } catch {
      throw new Error("Saisissez une adresse HTTP ou HTTPS complète.");
    }
    if (!["http:", "https:"].includes(u.protocol))
      throw new Error("Saisissez une adresse HTTP ou HTTPS.");
    if (u.username || u.password)
      throw new Error(
        "Utilisez les champs prévus pour les identifiants Xtream.",
      );
    return u;
  }
  // An HTTP subscription can also have TLS at the same address. Probe only
  // its public API, without account data or redirects, before authenticating.
  async function preferredXtreamURL(url, signal) {
    if (url.protocol !== "http:" || location.protocol !== "https:") return url;
    const secure = new URL(url);
    secure.protocol = "https:";
    secure.search = secure.hash = "";
    const probe = new URL(secure);
    probe.pathname = probe.pathname.replace(/\/(player_api|get)\.php\/?$/i, "").replace(/\/+$/, "") + "/player_api.php";
    try {
      const response = await fetch(probe, {
        signal: AbortSignal.any([signal, AbortSignal.timeout(3000)]),
        credentials: "omit", cache: "no-store", referrerPolicy: "no-referrer", redirect: "error"
      });
      if (response.ok && (await response.json())?.user_info) return secure;
    } catch {
      if (signal.aborted) throw new DOMException("Chargement annulé.", "AbortError");
    }
    return url;
  }
  function connectionError(url, reason) {
    const phone = navigator.maxTouchPoints > 0 && matchMedia("(pointer: coarse)").matches;
    const hint = url.protocol === "http:" && location.protocol === "https:"
      ? phone ? " Votre navigateur peut bloquer une source HTTP depuis cette page HTTPS. Vérifiez si votre fournisseur propose un accès HTTPS." : " Si votre navigateur bloque HTTP, dans Chrome sur ordinateur ouvrez les paramètres de ce site, autorisez le contenu non sécurisé puis rechargez Flux."
      : "";
    return new Error(reason + hint);
  }
  $("#source-form").onsubmit = async (e) => {
    e.preventDefault();
    cancelImport();
    const job = new AbortController();
    pending = job;
    const result = $("#source-result");
    result.textContent = "Ouverture de la source…";
    $("#connect").disabled = true;
    let label, key, items, episodes, details, refresh;
    try {
      if (format === "xtream") {
        const u = usableURL($("#server").value.trim());
        if (u.origin === location.origin)
          throw new Error("Indiquez le serveur de votre fournisseur IPTV.");
        const tvFormat = $("#format-tv").value;
        const username = $("#username").value.trim(),
          password = $("#password").value;
        const endpoint = await preferredXtreamURL(u, job.signal);
        const login = { server: endpoint.href, username, password };
        refresh = async (signal) => {
          const { loadXtream } = await import("./catalogue.mjs");
          const catalog = await loadXtream(login, signal);
          if (tvFormat === "ts") {
            catalog.items = catalog.items.map((item) =>
              item.kind === "live" && item.url
                ? { ...item, url: item.url.replace(/\.m3u8(?=[?#]|$)/i, ".ts") }
                : item,
            );
          }
          catalog.details ||= filmDetails(catalog.items, login);
          return catalog;
        };
        try {
          ({ items, episodes, details } = await refresh(job.signal));
        } catch {
          throw connectionError(u,
            "Connexion Xtream impossible. Vérifiez vos identifiants et l’autorisation CORS du fournisseur.",
          );
        }
        label = u.hostname;
        key = "xtream:" + u.origin + u.pathname + ":" + username;
      } else {
        let text, base;
        if (format === "file") {
          const file = $("#playlist").files[0];
          if (!file) throw new Error("Choisissez un fichier M3U.");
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
            throw connectionError(u,
              "Playlist inaccessible. Vérifiez l’autorisation CORS du fournisseur ou importez le fichier M3U.",
            );
          }
          if (!response.ok)
            throw new Error(
              "Le fournisseur a refusé la playlist ou ne la trouve pas.",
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
            "Ce fichier est un flux HLS. Importez une playlist M3U de titres qui contient son adresse.",
          );
        try {
          const { parseM3U } = await import("./catalogue.mjs");
          items = parseM3U(text, base);
        } catch {
          throw new Error("La playlist M3U est illisible.");
        }
      }
      if (!items?.length)
        throw new Error("Cette source ne contient aucun titre lisible.");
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
  };
}
