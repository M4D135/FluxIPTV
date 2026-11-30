/** Details are requested when the visitor opens a film, directly from the active provider. */
export function filmDetails(items, login) {
  const byId = new Map(
    items.filter((i) => i.kind === "movie").map((i) => [i.id, i]),
  );
  return async (id, signal) => {
    const item = byId.get(id);
    if (!item) return null;
    const endpoint = new URL(login.server);
    const base = endpoint.pathname
      .replace(/\/(player_api|get)\.php\/?$/i, "")
      .replace(/\/+$/, "");
    let streamID = item.streamId ?? item.stream_id;
    if (!streamID && item.url) {
      const last = new URL(item.url).pathname.split("/").at(-1);
      streamID = /^(\d+)(?:\.[a-z0-9]+)?$/i.exec(last)?.[1];
    }
    if (!streamID) return null;
    endpoint.pathname = base + "/player_api.php";
    endpoint.search = new URLSearchParams({
      username: login.username,
      password: login.password,
      action: "get_vod_info",
      vod_id: String(streamID),
    }).toString();
    endpoint.hash = "";
    const response = await fetch(endpoint, {
      redirect: "error",
      signal,
      credentials: "omit",
      cache: "no-store",
      referrerPolicy: "no-referrer",
    });
    if (!response.ok) return null;
    const data = await response.json(),
      info = data?.info;
    if (!info || typeof info !== "object") return null;
    const text = (...xs) => {
      const x = xs.find(
        (v) => typeof v === "string" && v.trim() && v.toLowerCase() !== "null",
      );
      return x?.trim();
    };
    const names = (v) =>
      Array.isArray(v)
        ? v
            .map((p) => (typeof p === "string" ? p : p?.name))
            .filter(Boolean)
            .join(", ")
        : text(v);
    const cast = info.credits?.cast || info.cast || info.actors;
    const fields = {
      trailer: [info.trailer_url, info.trailer, info.movie_trailer, info.youtube_trailer, info.preview_url]
        .find(url => typeof url === "string" && /\.(mp4|m3u8|mov|m4v|webm)(?:[?#]|$)/i.test(url)),
      synopsis: text(info.plot, info.description, info.overview),
      year: text(String(info.year || ""), info.release_date?.slice?.(0, 4)),
      duration: text(info.duration),
      genre: text(info.genre),
      director: names(info.director || info.credits?.directors),
      producer: names(info.producer || info.credits?.producers),
      cast: Array.isArray(cast)
        ? cast.flatMap((p) =>
            typeof p === "string"
              ? [p]
              : typeof p?.name === "string"
                ? [{ name: p.name, role: text(p.character, p.role), photo: [p.portrait_url, p.profile_url, p.photo_url, p.image_url, p.photo, p.image, p.picture, p.profile_path].find(url => typeof url === "string" && /^https?:\/\//i.test(url)) }]
                : [],
          )
        : text(cast),
      rating: text(String(info.rating || "")),
      backdrop: text(
        Array.isArray(info.backdrop_path)
          ? info.backdrop_path[0]
          : info.backdrop_path,
      ),
    };
    return Object.fromEntries(Object.entries(fields).filter(([, v]) => v));
  };
}

const portraitCache = new Map();
const personKey = name => name.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

async function publicPortrait(name, signal) {
  const key = personKey(name);
  if (!key || name.length > 100 || /[\/@?=:#]/.test(name)) return;
  if (portraitCache.has(key)) return portraitCache.get(key);
  const address = new URL("https://api.tvmaze.com/search/people");
  address.searchParams.set("q", name);
  const result = await fetch(address, {signal, credentials:"omit", referrerPolicy:"no-referrer"});
  if (!result.ok) return;
  const exact = (await result.json()).filter(hit => personKey(hit.person.name) === key);
  const photo = exact.length === 1 ? exact[0].person.image?.medium : null;
  const url = photo && new URL(photo);
  const portrait = url?.origin === "https://static.tvmaze.com" ? url.href : null;
  if (portraitCache.size >= 2048) portraitCache.clear();
  portraitCache.set(key, portrait);
  return portrait;
}

export function observeCastPortrait(slot, name, signal) {
  const observer = new IntersectionObserver(entries => {
    if (!entries.some(entry => entry.isIntersecting)) return;
    observer.disconnect();
    signal.removeEventListener("abort", stop);
    publicPortrait(name, signal).then(url => {
      if (!url || signal.aborted || !slot.isConnected) return;
      const image = new Image();
      image.alt = "";
      image.referrerPolicy = "no-referrer";
      image.onload = () => {
        if (!slot.isConnected || signal.aborted) return;
        const credit = document.createElement("small");
        credit.textContent = "TVmaze";
        slot.append(image, credit);
      };
      image.src = url;
    }).catch(() => {});
  });
  const stop = () => observer.disconnect();
  observer.observe(slot);
  signal.addEventListener("abort", stop, {once:true});
}
