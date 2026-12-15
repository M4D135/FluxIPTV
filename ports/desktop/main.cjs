const { app, BrowserWindow, Menu, protocol, net, session, shell } = require("electron");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const host = "app";
const scheme = "flux";
const startURL = "flux://app/index.html";
protocol.registerSchemesAsPrivileged([{ scheme, privileges: {
  standard: true, secure: true, supportFetchAPI: true, corsEnabled: true, stream: true,
} }]);
const policy = [
  "default-src 'self'", "script-src 'self'", "style-src 'self'", "connect-src 'self' https: http:",
  "img-src 'self' https: http: data:", "media-src 'self' https: http: blob:", "worker-src 'self' blob:",
  "frame-src https://www.youtube-nocookie.com", "frame-ancestors 'none'", "object-src 'none'", "base-uri 'none'", "form-action 'none'"
].join("; ");
function local(url) {
  return !!url && url.protocol === scheme + ":" && url.host === host && !url.username && !url.password;
}
function documentURL(url) {
  return local(url) && url.pathname === "/index.html";
}
function canPersist(contents, permission, details) {
  return permission === "persistent-storage" && !!contents && details?.isMainFrame === true &&
    documentURL(URL.parse(details.requestingUrl));
}
function openWindow() {
  const win = new BrowserWindow({
    width: 1280, height: 820, backgroundColor: "#090a0f", title: "Dock IPTV",
    icon: path.join(__dirname, "web", "assets", "flux.png"),
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false }
  });
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", event => {
    const target = URL.parse(event.url);
    if (documentURL(target)) return;
    event.preventDefault();
    if (target?.href === "https://flux.estrasse.fr/applications.html")
      shell.openExternal(target.href).catch(() => {});
  });
  win.webContents.on("will-redirect", event => {
    if (event.isMainFrame && !documentURL(URL.parse(event.url))) event.preventDefault();
  });
  win.loadURL(startURL);
  return win;
}
function ready() {
  const root = path.join(__dirname, "web");
  protocol.handle(scheme, async request => {
    const url = URL.parse(request.url);
    if (!local(url) || request.method !== "GET") return new Response(null, {status: 404});
    let relative;
    try { relative = decodeURIComponent(url.pathname).slice(1); } catch { return new Response(null, {status: 400}); }
    // Windows also treats trailing dots and spaces as aliases of a filename.
    if (/[:\\\x00-\x1f]/.test(relative) || relative.split("/").some(part => !part || /[. ]$/.test(part)))
      return new Response(null, {status: 404});
    const file = path.join(root, relative);
    try {
      const range = request.headers.get("Range");
      const response = await net.fetch(pathToFileURL(file).href, {headers: range ? {Range: range} : {}, signal: request.signal});
      const headers = new Headers(response.headers);
      headers.set("X-Content-Type-Options", "nosniff");
      if (/\.m?js$/i.test(file)) headers.set("Content-Type", "text/javascript");
      if (/\.html$/i.test(file)) headers.set("Content-Security-Policy", policy);
      return new Response(response.body, {status: response.status, headers});
    } catch { return new Response(null, {status: 404}); }
  });
  session.defaultSession.setPermissionCheckHandler((contents, permission, origin, details) =>
    permission === "fullscreen" || (canPersist(contents, permission, details) && local(URL.parse(origin))));
  session.defaultSession.setPermissionRequestHandler((contents, permission, callback, details) =>
    callback(permission === "fullscreen" || canPersist(contents, permission, details)));
  Menu.setApplicationMenu(null);
  const win = openWindow();
  app.on("second-instance", () => {
    if (win.isDestroyed()) return;
    if (win.isMinimized()) win.restore();
    // The profile lock outlives a renderer lost under memory pressure.
    if (win.webContents.isCrashed() && !win.webContents.isLoading()) win.loadURL(startURL);
    win.focus();
  });
}
// Two processes sharing the same Chromium profile would write the same library.
if (app.requestSingleInstanceLock()) {
  app.whenReady().then(ready);
  app.on("window-all-closed", () => app.quit());
} else app.quit();
