const { contextBridge, ipcRenderer } = require("electron");
if (process.isMainFrame && location.href.split("#")[0] === "flux://app/index.html") {
  contextBridge.exposeInMainWorld("dockWindows", {
    playback: open => ipcRenderer.send("player-window", open ? "enter" : "leave"),
    toggleFullscreen: () => ipcRenderer.send("player-window", "toggle"),
    exitFullscreen: () => ipcRenderer.send("player-window", "restore"),
    onFullscreen: callback => { ipcRenderer.on("window-state", (_event, active) => callback(active)); },
    history: (profile, changes) => ipcRenderer.sendSync("playback-history", profile, changes),
  });
}
