import { createPersonalLibrary, PERSONAL_LIBRARY_KEY } from "./personal-library.mjs";

// A failed migration leaves the boot screen in its recoverable error state.
// Never display an unrestricted catalogue when the active profile cannot be read.
function captureExisting() {
  if (localStorage.getItem(PERSONAL_LIBRARY_KEY)) return;
  const snapshot = {};
  for (const key of ["collections","sections","raccourcis","viewed","progress","recents","earlierEpisodesAsked","preferences","remote-controls"]) {
    const raw = localStorage.getItem("flux.web."+key);
    if (raw != null) snapshot[key] = JSON.parse(raw);
  }
  return snapshot;
}
export const personalLibrary = createPersonalLibrary({legacyState:captureExisting()});

addEventListener("storage", event => {
  if (event.key !== PERSONAL_LIBRARY_KEY && event.key !== null) return;
  // Reload all profile-dependent caches before another window can keep using a stale
  // allow-list or write over a management change.
  location.reload();
});
