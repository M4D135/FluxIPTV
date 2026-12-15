// The same persisted bindings are used by the web, TV WebView and Electron clients.
// Only keys actually delivered to this document can be captured or dispatched.
export const remoteProfiles = [
  ["apple-touch", "Siri Remote tactile"],
  ["apple-clickpad", "Siri Remote clickpad"],
  ["android-basic", "Android · touches simples"],
  ["multimedia", "Télécommande multimédia"],
  ["keyboard", "Clavier"],
];
export const remoteActions = [
  ["up", "Haut"], ["down", "Bas"], ["left", "Gauche"], ["right", "Droite"],
  ["select", "Valider"], ["back", "Retour"], ["zones", "Changer de zone"],
  ["playPause", "Lecture / pause"], ["home", "Accueil"], ["live", "TV"],
  ["movies", "Films"], ["series", "Séries"], ["favorites", "Favoris"],
  ["search", "Recherche"], ["settings", "Réglages"], ["dock", "Dock"],
];
const actions = new Set(remoteActions.map(([id]) => id));
const profiles = new Set(remoteProfiles.map(([id]) => id));
const directionKeys = { up:"ArrowUp", down:"ArrowDown", left:"ArrowLeft", right:"ArrowRight" };
const backKeys = new Set(["Escape", "BrowserBack"]);
const reservedKeys = new Set([
  "Tab", "Control", "Meta", "Alt", "AltGraph", "Shift", "CapsLock", "NumLock", "Fn", "FnLock",
  "F5", "F11", "F12", "Power", "PowerOff", "Standby", "WakeUp", "Sleep", "BrowserHome",
  "AudioVolumeUp", "AudioVolumeDown", "AudioVolumeMute", "VolumeUp", "VolumeDown", "VolumeMute",
]);
const legacyKeys = {
  13:"Enter", 27:"Escape", 32:"Space", 37:"ArrowLeft", 38:"ArrowUp", 39:"ArrowRight", 40:"ArrowDown",
  19:"MediaPause", 179:"MediaPlayPause", 403:"ColorF0Red", 404:"ColorF1Green", 405:"ColorF2Yellow",
  406:"ColorF3Blue", 412:"MediaRewind", 413:"MediaStop", 415:"MediaPlay", 417:"MediaFastForward", 461:"BrowserBack",
};
const aliases = { " ":"Space", Spacebar:"Space", Esc:"Escape", GoBack:"BrowserBack", Back:"BrowserBack",
  Select:"Enter", Accept:"Enter", NumpadEnter:"Enter", MediaTrackNext:"MediaTrackNext", MediaTrackPrevious:"MediaTrackPrevious" };

export function keyToken(event) {
  if (event.isComposing || event.keyCode === 229 || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return null;
  let key = aliases[event.key] || event.key;
  if (key === "Dead" || key === "Process") return null;
  if (!key || key === "Unidentified") {
    if ([9,16,17,18,20,91,92,116,122,123,144,173,174,175,229].includes(event.keyCode)) return null;
    key = legacyKeys[event.keyCode];
    if (!key && Number.isInteger(event.keyCode) && event.keyCode > 0 && event.keyCode < 65536) return "Code:" + event.keyCode;
  }
  if (!key) return null;
  if (backKeys.has(key) || Object.values(directionKeys).includes(key) || key === "Enter" || key === "Space") return key;
  if (reservedKeys.has(key)) return null;
  // Letters follow the printed key in the user's layout; punctuation follows its symbol.
  if (key.length === 1) return /^[a-z]$/i.test(key) ? "Letter:" + key.toLowerCase() : "Character:" + key;
  return /^[a-zA-Z][a-zA-Z0-9]{0,39}$/.test(key) ? key : null;
}

function validToken(token) {
  return typeof token === "string" && token.length <= 50 && !reservedKeys.has(token) &&
    /^(?:[a-zA-Z][a-zA-Z0-9]*|Letter:[a-z]|Character:.|Code:[1-9][0-9]{0,4})$/u.test(token);
}
export function defaultBindings(profile) {
  const bindings = Object.fromEntries(remoteActions.map(([id]) => [id, []]));
  Object.entries(directionKeys).forEach(([id, key]) => { bindings[id] = [key]; });
  bindings.select = ["Enter"];
  bindings.back = ["Escape", "BrowserBack"];
  if (profile !== "android-basic") bindings.playPause = ["MediaPlayPause", "MediaPlay", "MediaPause"];
  if (profile === "keyboard") {
    Object.assign(bindings, {
      zones:["Letter:z"], playPause:[...bindings.playPause, "Space"], home:["Letter:h"], live:["Letter:t"],
      movies:["Letter:f"], series:["Letter:s"], favorites:["Letter:v"], search:["Character:/"],
      settings:["Letter:r"], dock:["Letter:d"],
    });
  }
  return bindings;
}
export function normalizeRemoteState(raw, fallback = "keyboard") {
  const profile = profiles.has(raw?.profile) ? raw.profile : profiles.has(fallback) ? fallback : "keyboard";
  const result = { version:1, profile, profiles:{} };
  for (const [id] of remoteProfiles) {
    const defaults = defaultBindings(id);
    const saved = raw?.version === 1 ? raw.profiles?.[id] : null;
    const used = new Set();
    for (const [action] of remoteActions) {
      const candidates = Array.isArray(saved?.[action]) ? saved[action] : defaults[action];
      defaults[action] = [...new Set(candidates)].filter(key => validToken(key) && !used.has(key) && (!backKeys.has(key) || action === "back"))
        .slice(0, 6);
      defaults[action].forEach(key => used.add(key));
    }
    // An independent escape path survives corrupt preferences and remapping.
    defaults.back = [...new Set([...backKeys, ...defaults.back])];
    result.profiles[id] = defaults;
  }
  return result;
}
export function actionForKey(state, token) {
  if (backKeys.has(token)) return "back";
  if (!validToken(token)) return null;
  return remoteActions.find(([id]) => state.profiles[state.profile][id]?.includes(token))?.[0] || null;
}
export function assignRemoteKey(state, action, token, replace = false) {
  if (!actions.has(action) || (token !== null && (!validToken(token) || (backKeys.has(token) && action !== "back"))))
    return { error:"reserved" };
  const conflict = token && actionForKey(state, token);
  if (conflict && conflict !== action && !replace) return { conflict };
  const next = normalizeRemoteState(state);
  const bindings = next.profiles[next.profile];
  if (conflict && conflict !== action) bindings[conflict] = bindings[conflict].filter(key => key !== token);
  bindings[action] = token ? [token] : [];
  if (action === "back") bindings.back = [...new Set([...backKeys, ...bindings.back])];
  return { state:next };
}

const keyLabels = {
  ArrowUp:"Flèche haut", ArrowDown:"Flèche bas", ArrowLeft:"Flèche gauche", ArrowRight:"Flèche droite",
  Enter:"OK / Entrée", Escape:"Échap", BrowserBack:"Retour de la télécommande", Space:"Espace",
  MediaPlayPause:"Lecture / pause", MediaPlay:"Lecture", MediaPause:"Pause", MediaStop:"Arrêter",
  MediaTrackNext:"Piste suivante", MediaTrackPrevious:"Piste précédente", MediaFastForward:"Avance rapide", MediaRewind:"Retour rapide",
  ColorF0Red:"Touche rouge", ColorF1Green:"Touche verte", ColorF2Yellow:"Touche jaune", ColorF3Blue:"Touche bleue",
  ContextMenu:"Menu", Info:"Informations", Guide:"Guide", ChannelUp:"Chaîne suivante", ChannelDown:"Chaîne précédente",
};
export function describeRemoteKey(token, translate = text => text) {
  if (keyLabels[token]) return translate(keyLabels[token]);
  if (token?.startsWith("Letter:")) return token.slice(7).toLocaleUpperCase();
  if (token?.startsWith("Character:")) return token.slice(10);
  if (token?.startsWith("Code:")) return "#" + token.slice(5);
  return token || translate("Non affectée");
}
export function editingControl(target) {
  return Boolean(target?.closest?.('input,textarea,select,[contenteditable]:not([contenteditable="false"]),[role="textbox"]'));
}

export function installRemoteControls({ document:doc = document, read, write, execute, profile = "keyboard" }) {
  let state = normalizeRemoteState(read(), profile), capture, captureTimer;
  const held = new Set(), consumed = new Set(), forwarded = new Map();
  const physicalKeys = new Map();
  const win = doc.defaultView;
  const consume = event => { event.preventDefault(); event.stopImmediatePropagation(); };
  const recovering = () => Boolean(doc.querySelector('.remote-config,dialog[open][data-remote-dialog]'));
  function persist(next) {
    if (write(next) === false) return false;
    state = next;
    return true;
  }
  function finishCapture(result) {
    if (!capture) return;
    clearTimeout(captureTimer);
    const callback = capture.callback;
    capture = null;
    callback(result);
  }
  function forward(event, press) {
    const {key, target} = press;
    const mapped = new win.KeyboardEvent(event.type, { key, code:key, bubbles:true, cancelable:true, repeat:event.repeat });
    Object.defineProperty(mapped, "fluxMapped", { value:true });
    const allowed = target.dispatchEvent(mapped);
    if (event.type === "keydown" && !event.repeat) press.activate = allowed;
    // Synthetic events intentionally have no browser activation default. onHold/seek
    // handlers cancel them themselves, preserving their complete down/up lifecycle.
    if (event.type === "keyup" && key === "Enter" && press.activate && allowed && target.isConnected && target === doc.activeElement &&
        target.matches('button:not(:disabled),a[href],summary,input[type="checkbox"],input[type="radio"]')) target.click();
  }
  /** The press goes on under the name of `key`: the screens read that name. */
  function relay(event, token, key) {
    consume(event);
    let press = forwarded.get(token);
    if (!press) { press = {key, target:event.target}; forwarded.set(token, press); }
    // Each directional repeat starts from the newly focused control. Only OK
    // keeps its original target so a long press cannot activate another item.
    else if (key !== "Enter") press.target = event.target;
    forward(event, press);
  }
  function handle(event) {
    if (event.fluxMapped) return;
    const code = event.code && event.code !== "Unidentified" ? event.code : event.keyCode;
    const token = ((event.type === "keyup" || event.repeat) && physicalKeys.get(code)) || keyToken(event);
    if (event.type === "keyup") {
      physicalKeys.delete(code);
      held.delete(token);
      if (consumed.delete(token)) { consume(event); return; }
      const press = forwarded.get(token);
      if (press) { forwarded.delete(token); consume(event); forward(event, press); }
      return;
    }
    // The first press may have opened a field or changed the bindings.
    if (event.repeat && consumed.has(token)) { consume(event); return; }
    const alreadyHeld = held.has(token);
    if (code && token && !event.repeat) physicalKeys.set(code, token);
    if (token) held.add(token);
    if (capture) {
      if (backKeys.has(token)) { consumed.add(token); consume(event); finishCapture({type:"cancelled"}); return; }
      if (event.repeat || alreadyHeld) { if (token) { consumed.add(token); consume(event); } return; }
      if (!token) { capture.callback({type:"reserved"}); return; }
      consumed.add(token); consume(event);
      finishCapture({type:"key", token, action:actionForKey(state, token)});
      return;
    }
    if (!token || event.defaultPrevented || editingControl(event.target)) return;
    // The configuration page always has a physical D-pad/OK exit path, even
    // after the user has assigned the normal directional keys to other actions.
    // A television that says the number of a key and not its name is understood all the same.
    if (recovering() && (Object.values(directionKeys).includes(token) || token === "Enter")) {
      if (event.key !== token) relay(event, token, token);
      return;
    }
    const action = actionForKey(state, token);
    if (!action) {
      // These are the application's old navigation keys. An explicit removal
      // must not silently reactivate the hard-coded handler underneath.
      if (Object.values(directionKeys).includes(token) || token === "Enter" ||
          (state.profile === "keyboard" && token === "Character:/")) {
        consume(event); consumed.add(token);
      }
      return;
    }
    const canonical = directionKeys[action] || (action === "select" ? "Enter" : null);
    if (canonical) {
      if (event.key !== canonical) relay(event, token, canonical);
      return;
    }
    // Space keeps normal button/anchor activation; a media key is still global.
    if (token === "Space" && event.target.closest('button,a[href],summary')) return;
    if (event.repeat || consumed.has(token)) { consume(event); consumed.add(token); return; }
    if (execute(action, { token, event }) !== false) { consume(event); consumed.add(token); }
  }
  function nativeBack(event) {
    if (!capture) return;
    consume(event);
    finishCapture({type:"cancelled"});
  }
  function release() {
    // Losing the window cancels a press; it must never activate the focused item.
    for (const press of forwarded.values()) press.target.dispatchEvent(new win.Event("blur"));
    forwarded.clear(); physicalKeys.clear(); held.clear(); consumed.clear();
    finishCapture({type:"cancelled"});
  }
  doc.addEventListener("keydown", handle, true);
  doc.addEventListener("keyup", handle, true);
  doc.addEventListener("flux-remote-back", nativeBack, true);
  win.addEventListener("blur", release);
  return {
    get state() { return state; },
    selectProfile(id) { return profiles.has(id) && persist({...state, profile:id}); },
    assign(action, token, replace = false) {
      const result = assignRemoteKey(state, action, token, replace);
      return result.state ? { saved:persist(result.state) } : result;
    },
    resetProfile() { return persist({...state, profiles:{...state.profiles, [state.profile]:defaultBindings(state.profile)}}); },
    capture(callback, timeout = 10000) {
      finishCapture({type:"cancelled"});
      capture = {callback};
      captureTimer = setTimeout(() => finishCapture({type:"timeout"}), timeout);
    },
    cancelCapture() { finishCapture({type:"cancelled"}); },
    dispose() {
      release();
      doc.removeEventListener("keydown", handle, true); doc.removeEventListener("keyup", handle, true);
      doc.removeEventListener("flux-remote-back", nativeBack, true); win.removeEventListener("blur", release);
    },
  };
}
