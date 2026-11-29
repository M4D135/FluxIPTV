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
                ? [{ name: p.name, role: text(p.character, p.role) }]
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
