const test = require("node:test");
const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const { readFileSync } = require("node:fs");
const vm = require("node:vm");

// Exercise the callbacks against an in-memory Electron API. No window, file fetch or shell launch.
async function desktop(primary = true) {
  const app = new EventEmitter(), windows = [], requests = [], external = [];
  const session = {
    setPermissionRequestHandler(handler) { this.ask = handler; },
    setPermissionCheckHandler(handler) { this.check = handler; }
  };
  app.requestSingleInstanceLock = () => primary;
  app.whenReady = () => Promise.resolve();
  app.quit = () => { app.quitCalled = true; };
  class BrowserWindow extends EventEmitter {
    constructor(options) {
      super();
      this.options = options;
      this.webContents = new EventEmitter();
      this.webContents.isCrashed = () => this.crashed === true;
      this.webContents.isLoading = () => this.loading === true;
      this.loads = [];
      this.webContents.setWindowOpenHandler = handler => { this.open = handler; };
      windows.push(this);
    }
    loadURL(url) { this.loads.push(url); this.url = url; return Promise.resolve(); }
    isDestroyed() { return false; }
    isMinimized() { return this.minimized; }
    restore() { this.minimized = false; }
    focus() { this.focused = true; }
  }
  const protocol = {
    registerSchemesAsPrivileged() {},
    handle(name, handler) { assert.equal(name, "flux"); this.serve = handler; }
  };
  const electron = {
    app, BrowserWindow, protocol, session: { defaultSession: session }, Menu: { setApplicationMenu() {} },
    net: { async fetch(url, options) {
      requests.push({url, options});
      return new Response("fixture", {status: options.headers.Range ? 206 : 200});
    } },
    shell: { async openExternal(url) { external.push(url); } }
  };
  vm.runInNewContext(readFileSync(__dirname + "/main.cjs", "utf8"), {
    require: name => name === "electron" ? electron : require(name), __dirname, URL, Headers, Response
  });
  await Promise.resolve();
  return { app, windows, protocol, requests, external, session };
}

test("un second lancement rend le focus à la fenêtre du même profil", async () => {
  const second = await desktop(false);
  assert.equal(second.app.quitCalled, true);
  assert.equal(second.windows.length, 0);
  assert.equal(second.protocol.serve, undefined);
  const { app, windows } = await desktop();
  windows[0].minimized = true;
  app.emit("second-instance");
  assert.equal(windows.length, 1);
  assert.equal(windows[0].minimized, false);
  assert.ok(windows[0].focused);
  app.emit("window-all-closed");
  assert.ok(app.quitCalled);
});

test("relancer après la perte de la page rouvre le lecteur dans la même fenêtre", async () => {
  const { app, windows } = await desktop();
  const [win] = windows;
  app.emit("second-instance");
  assert.equal(win.loads.length, 1);
  win.crashed = true;
  win.minimized = true;
  app.emit("second-instance");
  assert.deepEqual(win.loads, ["flux://app/index.html", "flux://app/index.html"]);
  win.loading = true;
  app.emit("second-instance");
  assert.equal(win.loads.length, 2);
  assert.equal(windows.length, 1);
  assert.ok(win.focused && !win.minimized);
});

test("seul le document embarqué navigue, le téléchargement officiel sort dans le navigateur", async () => {
  const { windows: [win], external, session } = await desktop();
  const prefs = win.options.webPreferences;
  assert.ok(prefs.contextIsolation && prefs.sandbox && prefs.nodeIntegration === false);
  assert.equal(win.open().action, "deny");
  for (const permission of ["fullscreen", "media", "openExternal", "geolocation"]) {
    let granted;
    session.ask(win.webContents, permission, answer => { granted = answer; });
    assert.equal(granted, permission === "fullscreen");
    assert.equal(session.check(win.webContents, permission), granted);
  }
  function blocked(url, type = "will-navigate", isMainFrame = true) {
    let stopped = false;
    win.webContents.emit(type, {url, isMainFrame, preventDefault() { stopped = true; }}, url);
    return stopped;
  }
  assert.equal(blocked(win.url + "#films"), false);
  for (const url of ["flux://app:777/index.html", "flux://other@app/index.html", "flux://app/assets/direct.m3u8",
    "https://example.invalid/", "file:///missing", "invalid"]) assert.ok(blocked(url), url);
  const update = "https://flux.estrasse.fr/applications.html";
  assert.ok(blocked(update + "?other"));
  assert.ok(blocked(update, "will-redirect"));
  assert.deepEqual(external, []);
  assert.ok(blocked(update));
  assert.deepEqual(external, [update]);
});

test("seule la page du lecteur peut demander la conservation du catalogue", async () => {
  const { windows: [win], session } = await desktop();
  const permission = "persistent-storage";
  const main = { isMainFrame: true, requestingUrl: win.url + "#accueil" };
  for (const [details, ok] of [
    [main, true], [{ ...main, isMainFrame: false }, false], [undefined, false],
    [{ isMainFrame: true }, false], [{ ...main, requestingUrl: "invalid" }, false],
    [{ ...main, requestingUrl: "flux://app:77/index.html" }, false],
    [{ ...main, requestingUrl: "flux://app/assets/demo.html" }, false],
    [{ ...main, requestingUrl: "https://www.youtube-nocookie.com/" }, false]
  ]) {
    let granted;
    session.ask(win.webContents, permission, answer => { granted = answer; }, details);
    assert.equal(granted, ok);
    assert.equal(session.check(win.webContents, permission, "flux://app", details), ok);
  }
  assert.equal(session.check(win.webContents, permission, "https://other.invalid", main), false);
  assert.equal(session.check(null, permission, "flux://app", main), false);
  assert.equal(session.check(win.webContents, "fileSystem", "flux://app", main), false);
});

test("le protocole limite les chemins, protège le HTML et conserve les plages vidéo", async () => {
  const { protocol, requests } = await desktop();
  const get = (url, method = "GET", headers) => protocol.serve({url, method, headers: new Headers(headers)});
  for (const url of ["invalid", "flux://other/index.html", "flux://other@app/index.html", "flux://app:99/index.html",
    "flux://app/%", "flux://app/%2e%2e%2fother", "flux://app/%5cother", "flux://app//other",
    "flux://app/index.html%00", "flux://app/index.html%3Aother", "flux://app/index.html.", "flux://app/%20"])
    assert.ok((await get(url)).status >= 400, url);
  assert.equal((await get("flux://app/index.html", "POST")).status, 404);
  assert.equal(requests.length, 0);
  for (const name of ["index.html", "INDEX.HTML"])
    assert.match((await get("flux://app/" + name)).headers.get("Content-Security-Policy"), /script-src 'self'/);
  assert.equal((await get("flux://app/start.mjs")).headers.get("Content-Type"), "text/javascript");
  const media = await get("flux://app/assets/cinema.mp4", "GET", {Range: "bytes=10-20"});
  assert.equal(media.status, 206);
  assert.equal(requests.at(-1).options.headers.Range, "bytes=10-20");
  assert.match(requests.at(-1).url, /\/web\/assets\/cinema.mp4$/);
});
