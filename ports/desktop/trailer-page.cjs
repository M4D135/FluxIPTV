// YouTube plays a trailer only in a page that has a web address to give it: in the page of the
// application, flux://app, its player answers « erreur 153 » (19/12). This server, reached from this
// computer only, answers one page: the player of one trailer, whose messages it passes both ways.
const { createServer } = require("node:http");
const { createHash } = require("node:crypto");
const player = "https://www.youtube-nocookie.com";
const look = "html,body,iframe{margin:0;width:100%;height:100%;border:0;overflow:hidden;background:#000}";
const relay = `const frame = document.querySelector("iframe"), asked = new URLSearchParams(location.search), id = asked.get("v") || "";
if (/^[\\w-]{11}$/.test(id)) frame.src = "${player}/embed/" + id + "?" + new URLSearchParams({ enablejsapi: "1",
  origin: location.origin, autoplay: "1", playsinline: "1", mute: asked.get("mute") === "1" ? "1" : "0" });
addEventListener("message", event => {
  if (event.source === parent && parent !== window) frame.contentWindow?.postMessage(event.data, "${player}");
  else if (event.source === frame.contentWindow && event.origin === "${player}") parent.postMessage(event.data, "*");
});`;
const hash = text => "'sha256-" + createHash("sha256").update(text).digest("base64") + "'";
const page = `<!doctype html><html><meta charset="utf-8"><title>YouTube</title><style>${look}</style>` +
  `<iframe title="YouTube" allow="autoplay; encrypted-media; fullscreen" allowfullscreen referrerpolicy="origin"></iframe>` +
  `<script>${relay}</script></html>`;
const policy = ["default-src 'none'", "script-src " + hash(relay), "style-src " + hash(look), "frame-src " + player,
  "base-uri 'none'", "form-action 'none'"].join("; ");
/** The page on a free port of 127.0.0.1. Any other address, method or name of host is answered 404. */
exports.trailerPage = () => new Promise((resolve, reject) => {
  const server = createServer((request, response) => {
    const known = request.method === "GET" && request.url.split("?")[0] === "/youtube.html" &&
      request.headers.host === "127.0.0.1:" + server.address().port;
    if (!known) { response.writeHead(404).end(); return; }
    response.writeHead(200, { "Content-Type": "text/html; charset=utf-8", "Content-Security-Policy": policy,
      "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" }).end(page);
  });
  server.once("error", reject);
  server.listen(0, "127.0.0.1", () => {
    const origin = "http://127.0.0.1:" + server.address().port;
    resolve({ origin, address: origin + "/youtube.html", close: () => new Promise(done => server.close(done)) });
  });
});
