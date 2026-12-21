const { app, BrowserWindow, Menu, protocol, net, session, shell, ipcMain, dialog } = require("electron");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const host = "app";
const scheme = "flux";
const windows = process.platform === "win32";
const home = "flux://app/index.html";
const links = ["www.tvmaze.com/api#licensing", "archive.org/details/movie_trailers", "itunes.apple.com", "wikidata.org",
  "github.com/video-dev/hls.js", "github.com/xqq/mpegts.js", "github.com/electron/electron", "github.com/rsms/inter",
  // Those of the privacy policy (docs/CONFIDENTIALITE-WINDOWS.md).
  "github.com/M4D135/FluxIPTV/blob/main/docs/CONFIDENTIALITE-WINDOWS.md", "github.com/M4D135/FluxIPTV/issues", "github.com/tv-logo/tv-logos",
  "www.tvmaze.com/site/privacy", "policies.google.com/privacy", "archive.org/about/terms.php", "foundation.wikimedia.org/wiki/Policy:Privacy_policy",
  "www.apple.com/legal/privacy/fr-ww/", "kinocheck.com/api-terms-of-use", "www.themoviedb.org/privacy-policy"].map(link => "https://" + link);
let pictures;
async function confirmProvider(from, to, signal) {
  const win = BrowserWindow.getFocusedWindow() || BrowserWindow.getAllWindows()[0];
  if (!win || win.isDestroyed() || signal.aborted) return false;
  const cleartext = to.startsWith("http:") ? "\nLa connexion HTTP est en clair." : "";
  const result = await dialog.showMessageBox(win, {
    type:"warning", title:"Dock IPTV", message:"Autoriser le changement de serveur Xtream ?",
    detail:`Serveur actuel\n${from}\n\nServeur proposé\n${to}\n\nCe serveur recevra votre identifiant et votre mot de passe.${cleartext} N’acceptez que si votre fournisseur vous a confirmé cette adresse.`,
    buttons:["Annuler","Autoriser ce serveur"], defaultId:0, cancelId:0, noLink:true, signal
  });
  return result.response === 1 && !signal.aborted && !win.isDestroyed();
}
function connectWindows(win) {
  const contents = win.webContents;
  const trusted = event => !win.isDestroyed() && event.sender === contents &&
    event.senderFrame === contents.mainFrame && contents.getURL().split("#")[0] === home;
  const history = require("./history.cjs").historyStore(path.join(app.getPath("userData"), "playback"));
  ipcMain.on("playback-history", (event, profile, changes) => {
    event.returnValue = trusted(event) ? history(profile, changes) : null;
  });
  let prior = null;
  let update;
  ipcMain.handle("update-windows", async (event, expected) => {
    if (!trusted(event) || prior !== null || update || process.arch !== "x64") return "aborted";
    update = new AbortController();
    try {
      return await require("./windows-update.cjs").install({
        app, fetch:(...args) => net.fetch(...args), signal:update.signal, expected,
        canRestart:() => !contents.isDestroyed() && prior === null && trusted(event),
        notify:status => { if (!contents.isDestroyed()) contents.send("update-progress",status); },
      });
    } finally { update = null; }
  });
  ipcMain.on("cancel-update", event => { if (trusted(event)) update?.abort(); });
  contents.on("destroyed", () => update?.abort());
  function playback(open) {
    if (open && prior === null) {
      prior = win.isFullScreen();
      if (!prior) win.setFullScreen(true);
    } else if (!open && prior !== null) {
      win.setFullScreen(prior);
      prior = null;
    }
  }
  ipcMain.on("player-window", (event, command) => {
    if (!trusted(event)) return;
    if (command === "enter" || command === "leave") playback(command === "enter");
    if (command === "toggle") win.setFullScreen(!win.isFullScreen());
    if (command === "restore") win.setFullScreen(false);
    contents.send("window-state", win.isFullScreen());
  });
  // The pictures kept on this computer: what is asked of them, and nothing else.
  ipcMain.handle("pictures", async (event, action, value) => {
    if (!trusted(event)) return null;
    if (action === "give" && Number.isInteger(value)) return pictures.give(value);
    if (action === "missing" && Array.isArray(value) && value.length <= 20000) return pictures.missing(value);
    if (action === "ahead") return pictures.ahead(value);
    if (["full", "census", "empty"].includes(action)) return pictures[action]();
    return null;
  });
  // The pages that the settings name, and no other, open in the browser of the computer.
  ipcMain.on("open-link", (event, address) => {
    if (trusted(event) && links.includes(address)) shell.openExternal(address).catch(() => {});
  });
  for (const event of ["enter-full-screen", "leave-full-screen"])
    win.on(event, () => contents.send("window-state", win.isFullScreen()));
  contents.on("did-start-navigation", (_event, _url, inPlace, mainFrame) => {
    if (mainFrame && !inPlace) { update?.abort(); playback(false); }
  });
  contents.on("render-process-gone", () => playback(false));
}
protocol.registerSchemesAsPrivileged([{ scheme, privileges: {
  standard: true, secure: true, supportFetchAPI: true, corsEnabled: true, stream: true,
} }]);
const policy = [
  "default-src 'self'", "script-src 'self'", "style-src 'self'", "connect-src 'self' https: http:",
  "img-src 'self' https: http: data:", "media-src 'self' https: http: blob:", "worker-src 'self' blob:",
  "frame-src https://www.youtube-nocookie.com", "object-src 'none'", "base-uri 'none'", "form-action 'none'"
].join("; ");
function openWindow() {
  const win = new BrowserWindow({
    width: 1280, height: 820, backgroundColor: "#090a0f", title: "Dock IPTV",
    icon: path.join(__dirname, "web", "assets", "flux.png"),
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false,
      ...(windows && {preload: path.join(__dirname, "preload.cjs"),
        additionalArguments:process.argv.includes("--update-rolled-back") ? ["--update-rolled-back"] : []}) }
  });
  if (windows) connectWindows(win);
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (event, address) => {
    const target = new URL(address);
    if (target.protocol === scheme + ":" && target.hostname === host) return;
    event.preventDefault();
    if (!windows && target.href === "https://flux.estrasse.fr/applications.html")
      shell.openExternal(target.href).catch(() => {});
  });
  win.loadURL(home);
}
if (windows && !app.requestSingleInstanceLock()) app.quit();
else app.whenReady().then(async () => {
  // The page that holds the player of YouTube (trailer-page.cjs): the sheets frame it, and ask
  // where it is at flux://app/-/trailer-page. Without it the application still opens.
  const trailers = await require("./trailer-page.cjs").trailerPage().catch(() => null);
  const pagePolicy = trailers ? policy.replace("frame-src", "frame-src " + trailers.origin) : policy;
  if (windows) app.on("second-instance", () => {
    const win = BrowserWindow.getAllWindows()[0];
    if (win?.isMinimized()) win.restore();
    win?.focus();
  });
  // Also flush recent preferences and favourites on Quit and updater restarts.
  if (windows) app.on("will-quit", () => session.defaultSession.flushStorageData());
  const root = path.join(__dirname, "web");
  if (windows) pictures = require("./pictures.cjs").pictureStore(path.join(app.getPath("userData"), "pictures"),
    (address, options) => net.fetch(address, options));
  protocol.handle(scheme, async request => {
    const url = new URL(request.url);
    if (url.href === "flux://app/-/xtream") {
      const {catalogue, requestOnce} = require("./xtream.cjs");
      return catalogue(request, (address, options) => requestOnce(net, address, options), confirmProvider);
    }
    if (url.host !== host || request.method !== "GET") return new Response(null, {status: 404});
    if (windows && url.pathname === "/-/picture") return pictures.answer(url.searchParams.get("u"));
    if (url.pathname === "/-/trailer-page")
      return new Response(trailers?.address ?? null, {status: trailers ? 200 : 404, headers: {"Content-Type": "text/plain"}});
    let relative;
    try { relative = decodeURIComponent(url.pathname).slice(1); } catch { return new Response(null, {status: 400}); }
    if (!relative || relative.split(/[\\/]/).some(part => part === "..") || /[:\\\x00]/.test(relative))
      return new Response(null, {status: 404});
    const file = path.join(root, relative);
    try {
      const range = request.headers.get("Range");
      const response = await net.fetch(pathToFileURL(file).href, {headers: range ? {Range: range} : {}});
      const headers = new Headers(response.headers);
      if (file.endsWith(".mjs")) headers.set("Content-Type", "text/javascript");
      if (file.endsWith(".html")) headers.set("Content-Security-Policy", pagePolicy);
      return new Response(response.body, {status: response.status, headers});
    } catch { return new Response(null, {status: 404}); }
  });
  // Chromium asks before a page that is not on the network reaches 127.0.0.1, where the page of the
  // trailers is (Local Network Access): that permission is granted, under either name Chromium has
  // given it, and no other.
  const granted = ["fullscreen", "loopback-network", "local-network-access"];
  session.defaultSession.setPermissionRequestHandler((_contents, permission, callback) =>
    callback(granted.includes(permission)));
  Menu.setApplicationMenu(null);
  openWindow();
});
app.on("window-all-closed", () => app.quit());
