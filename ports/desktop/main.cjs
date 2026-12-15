const { app, BrowserWindow, Menu, protocol, net, session, shell } = require("electron");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const host = "app";
const scheme = "flux";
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
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false }
  });
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (event, address) => {
    const target = new URL(address);
    if (target.protocol === scheme + ":" && target.hostname === host) return;
    event.preventDefault();
    if (target.href === "https://flux.estrasse.fr/applications.html")
      shell.openExternal(target.href).catch(() => {});
  });
  win.loadURL("flux://app/index.html");
}
app.whenReady().then(() => {
  const root = path.join(__dirname, "web");
  protocol.handle(scheme, async request => {
    const url = new URL(request.url);
    if (url.host !== host || request.method !== "GET") return new Response(null, {status: 404});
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
      if (file.endsWith(".html")) headers.set("Content-Security-Policy", policy);
      return new Response(response.body, {status: response.status, headers});
    } catch { return new Response(null, {status: 404}); }
  });
  session.defaultSession.setPermissionRequestHandler((_contents, permission, callback) =>
    callback(permission === "fullscreen"));
  Menu.setApplicationMenu(null);
  openWindow();
});
app.on("window-all-closed", () => app.quit());
