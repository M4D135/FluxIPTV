const { contextBridge, ipcRenderer } = require("electron");
if (process.isMainFrame && location.href.split("#")[0] === "flux://app/index.html") {
  window.addEventListener("keydown", event => {
    if (event.key !== "F11" && !(event.ctrlKey && event.shiftKey && event.code === "KeyF")) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!event.repeat) ipcRenderer.send("player-window","toggle");
  }, true);
  contextBridge.exposeInMainWorld("dockWindows", {
    rolledBack: process.argv.includes("--update-rolled-back"),
    playback: open => ipcRenderer.send("player-window", open ? "enter" : "leave"),
    toggleFullscreen: () => ipcRenderer.send("player-window", "toggle"),
    exitFullscreen: () => ipcRenderer.send("player-window", "restore"),
    onFullscreen: callback => { ipcRenderer.on("window-state", (_event, active) => callback(active)); },
    history: (profile, changes) => ipcRenderer.sendSync("playback-history", profile, changes),
    update: async (version, build, progress) => {
      const listener = (_event, status) => progress(status);
      ipcRenderer.on("update-progress", listener);
      try { return await ipcRenderer.invoke("update-windows", {version,build}); }
      finally { ipcRenderer.off("update-progress", listener); }
    },
    pictures: Object.fromEntries(["give", "missing", "ahead", "full", "census", "empty"].map(action =>
      [action, value => ipcRenderer.invoke("pictures", action, value)])),
    openLink: address => ipcRenderer.send("open-link", address),
    cancelUpdate: () => ipcRenderer.send("cancel-update"),
  });
}
