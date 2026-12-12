import { storeGet, useStorageProfile } from "./desktop.mjs";
import { setInterfaceLanguage } from "./interface-language.mjs";

import { personalLibrary } from "./profile-session.mjs";

async function start() {
  useStorageProfile(personalLibrary.activeProfileID);
  const preferences = storeGet("preferences", {}) || {};
  await setInterfaceLanguage(preferences.interfaceLanguage || "system");
  await import("./app.mjs");
}

start().then(window.fluxBootReady, window.fluxBootFailed);
