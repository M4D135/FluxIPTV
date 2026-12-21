// Only the bundled catalogue uses this route. The provider receives a plain
// GET from the desktop application, without browser cookies or a referrer.
const actions = new Set([
  "get_live_categories", "get_live_streams", "get_vod_categories", "get_vod_streams",
  "get_series_categories", "get_series", "get_series_info", "get_vod_info",
  "get_short_epg", "get_simple_data_table",
]);
const fields = new Set(["username", "password", "action", "series_id", "vod_id", "stream_id", "limit"]);

// Electron reports net::ERR_* in the message, sometimes without a code.
// Only these fixed labels may leave the main process. Do not copy exception
// text, request paths, hostnames or response headers to the application.
function networkReason(error) {
  for (const cause of [error, error?.cause]) {
    if (cause?.message === "Attempted to redirect, but redirect policy was 'error'") return "REDIRECTION";
    for (const value of [cause?.code, cause?.message]) {
      if (typeof value !== "string") continue;
      const code = value.replace(/^net::/, "");
      switch (code) {
        case "ERR_NAME_NOT_RESOLVED": case "ERR_NAME_RESOLUTION_FAILED": case "ENOTFOUND": case "EAI_AGAIN": return "DNS";
        case "ERR_INTERNET_DISCONNECTED": return "HORS-LIGNE";
        case "ERR_ADDRESS_UNREACHABLE": case "ENETUNREACH": case "EHOSTUNREACH": return "INACCESSIBLE";
        case "ERR_CONNECTION_REFUSED": case "ECONNREFUSED": return "REFUS";
        case "ERR_TIMED_OUT": case "ERR_CONNECTION_TIMED_OUT": case "ETIMEDOUT": return "DELAI";
        case "ERR_CONNECTION_RESET": case "ERR_CONNECTION_CLOSED": case "ERR_CONNECTION_ABORTED":
        case "ERR_EMPTY_RESPONSE": case "ERR_NETWORK_CHANGED": case "ECONNRESET": return "COUPURE";
        case "ERR_BLOCKED_BY_CLIENT": case "ERR_BLOCKED_BY_ADMINISTRATOR": case "ERR_NETWORK_ACCESS_DENIED":
        case "ERR_ACCESS_DENIED": case "ERR_UNSAFE_PORT": return "BLOCAGE";
        case "ERR_TUNNEL_CONNECTION_FAILED": case "ERR_NO_SUPPORTED_PROXIES": return "PROXY";
        case "ERR_TOO_MANY_REDIRECTS": case "ERR_UNSAFE_REDIRECT": case "ERR_INVALID_REDIRECT": return "REDIRECTION";
      }
      if (/^ERR_DNS_[A-Z_]+$/.test(code)) return "DNS";
      if (/^ERR_PROXY_[A-Z_]+$/.test(code)) return "PROXY";
      if (/^ERR_(CERT|SSL|TLS)_[A-Z0-9_]+$/.test(code)) return "TLS";
    }
  }
  return "RESEAU";
}

async function providerResponse(address, signal, request) {
  let api;
  try { api = new URL(address); } catch { return new Response(null, {status:400}); }
  const query = api.searchParams;
  if (!["http:", "https:"].includes(api.protocol) || api.username || api.password || api.hash ||
      !api.pathname.endsWith("/player_api.php") || !query.get("username") || !query.get("password") ||
      (query.has("action") && !actions.has(query.get("action"))) ||
      Array.from(query.keys()).some(name => !fields.has(name) || query.getAll(name).length !== 1)) {
    return new Response(null, {status:400});
  }
  signal.throwIfAborted();
  const reply = await request(api.href, {
    method:"GET", signal, redirect:"error", credentials:"omit", cache:"no-store", referrerPolicy:"no-referrer",
  });
  // Pass the body as a stream. No provider headers, cookies, HTML documents
  // or redirects belong to the origin of the installed application.
  const headers = {"Content-Type":"application/json", "Cache-Control":"no-store", "X-Content-Type-Options":"nosniff"};
  if (!reply.ok) {
    await reply.body?.cancel();
    return new Response(null, {status:reply.status, headers});
  }
  return new Response(reply.body, {status:reply.status, headers});
}

async function catalogue(request, fetch) {
  // A non-simple POST from our own page only. Reject navigation, cross-origin
  // preflights and attempts to open the route as a document.
  // Electron omits Origin for same-scheme requests. Require an explicit
  // application header as well as JSON, even when Origin is absent.
  const origin = request.headers.get("origin");
  if (request.method !== "POST" || (origin !== null && origin !== "flux://app") ||
      request.headers.get("x-dock-catalogue") !== "xtream" ||
      request.headers.get("content-type") !== "application/json") {
    return new Response(null, {status:403});
  }
  try {
    const address = await request.json();
    if (typeof address !== "string") return new Response(null, {status:400});
    return await providerResponse(address, request.signal, fetch);
  } catch (error) {
    // Network errors must stay distinct from a provider's HTTP refusal.
    // Never log a provider URL or surface it in an error.
    return new Response(null, {status:502, headers:{
      "X-Dock-Unreachable":"1", "X-Dock-Reason":networkReason(error), "Cache-Control":"no-store"
    }});
  }
}
module.exports = {catalogue, providerResponse};
