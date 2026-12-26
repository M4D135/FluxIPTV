import { episodeBanner, episodeCard } from "./windows-episodes.mjs";
import {desktopNetwork,networkProfiles} from "./stream-policy.mjs";
import { t as uiText, interfaceLocale, setInterfaceLanguage, staticTranslations } from "./interface-language.mjs";
import {checkPlatformUpdate, installedRelease} from "./platform-update.mjs";
import {lookDefaults} from "./windows-colours.mjs";
import {autoCount,autoPlace,autoShelf,autoShelves,createFolder,folderDepth,folderIcon,isFolder,keysUnder,pathTo,sectionOf,shelfDefaults,stackID,stackOf,treeOf,whole} from "./windows-shelves.mjs";
import {displayDefaults, deskScale, posterLayout, channelLayout, catalogGroups, catalogComparator, headings} from "./windows-display.mjs";
import {historyRows,showGuide,guideShortcuts,displayPanel} from "./windows-catalog.mjs";
import {deskGuide} from "./windows-guide.mjs";
import {
  readSections,
  saveSections,
  renderSections,
  dockSide,
} from "./dock-sections.mjs";
import { forgetLocales, localeFor, localeName } from "./media-locale.mjs";
import { showAppearance } from "./appearance.mjs";
import { planOf } from "./windows-backdrops.mjs";
import {
  $,
  rooms,
  el,
  downloadsLink,
  button,
  namedButton,
  icon,
  badge,
  asset,
  safeImage,
  image,
  normalized,
  storeGet,
  storePut,
  profileStorageKey,
  storePlayback,
  useStorageProfile,
  textCount,
  showDialog,
  notice,
  sample,
  renameKey,
  showKeyNames,
  captionedKey,
} from "./desktop.mjs";
import { bindSourceForm, digest, forgetAndroidHTTP, openPlaylist, sourceLoading, vaultForgetSource, vaultMirrorSource, vaultReadSource } from "./sources.mjs";
import { canSaveSource, hasSavedSource, savedSource, savedSourceState, persistStorage, forgetSource, saveSource, saveCatalogue, keptCatalogue, forgetCatalogue, bringBack, forgetOther, otherSources, setAside } from "./saved-source.mjs";
import { isDue, isDueWhileOpen, listAge as frequencyAge } from "./list-frequency.mjs";
import { keptPicture, observeCastPortrait, ownSeasonName } from "./metadata.mjs";
import { filmPreview } from "./film-preview.mjs";
import { tmdbKey } from "./tmdb.mjs";
import { episodeCode, keptMarks, unwatchedEntry, watchedEntry } from "./watched.mjs";
import { READING, resumeCandidates, resumeSaid } from "./resume.mjs";
import { logoAddress, rememberMiss } from "./channel-logo.mjs";
import { episodeOf, followFacts } from "./fiche-facts.mjs";
import { navigateTV } from "./tv-navigation.mjs";
import { keepKeyboardForOK } from "./tv-keyboard.mjs";
import { deskWidth, remotePad } from "./windows-remote.mjs";
import { createReserve, forgetFiches, keepFiches, reserveDefaults, reservePlan } from "./windows-reserve.mjs";
import { journalWith } from "./windows-report.mjs";
import { showZones } from "./windows-zones.mjs";
import { dockOrder, screenNavigation, onHold, transitionRoomHistory, previousRoom } from "./desktop.mjs";
import { liveMemory } from "./live-opening.mjs";
import { createPlayer, devicePlayers, devicePlayerGuarded, trustDevicePlayer, warmDevicePlayers } from "./player.mjs";
import { pages as settingsPages, settings } from "./settings.mjs";
import * as homeShelves from "./home-shelf.mjs";
import { mountControls, playbackTime } from "./controls.mjs";
import { installRemoteControls } from "./remote-controls.mjs";
import { mountContinuousGrid } from "./continuous-grid.mjs";
import { automaticPreset, effectivePreset, followsPreset, isTelevision, machinePlatform, measureSpeed, migratedChoice,
  presetSettings } from "./device-quality.mjs";

import { portableScope, capturePortable, restorePortable, inspectReferences } from "./personal-backup.mjs";
import { createSleepTimer,archiveItem,framePreviews,movieResumeKey,sameCut } from "./playback-experience.mjs";
import { timerPanel,diagnosticPanel,audioPanel } from "./playback-panels.mjs";
import { personalLibrary as library } from "./profile-session.mjs";
import { reconcileKeys } from "./profile-aliases.mjs";
import { projectCatalogue, itemReference, sortedCatalogRows } from "./profile-catalog.mjs";
import { readObservation, saveAliases, recordObservation, acknowledgeObservation } from "./catalog-observations.mjs";
import { setVersionPreference } from "./catalog-versions.mjs";
import { matchesCatalogQuery, normalizeCatalogQuery } from "./catalog-discovery.mjs";
import { openProfilePanel, openItemTools, filterPanel, openPersonalList } from "./personal-panels.mjs";

const platform = new URLSearchParams(location.search).get("platform");
const androidTV = platform === "androidtv";
if (androidTV) {
  document.body.classList.add("android-tv");
  keepKeyboardForOK();
}
const tvRemote = androidTV || /Android TV|Google[ -]?TV|Smart[ -]?TV|BRAVIA|SHIELD Android TV|\bAFT[A-Z0-9]+\b|HbbTV|\bCrKey\b|\bMiTV/i.test(navigator.userAgent);
document.body.classList.toggle("tv-remote", tvRemote);
const focusSelector = CSS.supports("selector(:focus-visible)") ? ":focus-visible" : ":focus";

const main = $("#main"),
  dock = $("#dock"),
  detail = $("#detail-dialog"),
  playDialog = $("#play-dialog");
const storedPrefs = storeGet("preferences", {});
const defaultPrefs = {
    motion: "on",
    glass: "on",
    dock: globalThis.dockWindows ? "on" : "off",
    dockPosition: "bottom",
    dockRecents: "on",
    magnify: "normal",
    back: "bar",
    previewDelay: "1",
    preview: "on",
    timeout: "20",
    skipSeconds: "15",
    liveBufferMinutes: 15,
    resume: "on",
    nextEpisode: "on",
    autoplay: "on",
    devicePlayer: "on",
    listRefresh: "1",
    muted: "off",
    subs: "off",
    focusLook: "halo",
    selectionColor: "red",
    trailers: "on",
    ficheFacts: "on",
    passthrough: "off",
    ...(globalThis.dockWindows ? {...displayDefaults,...lookDefaults,...shelfDefaults,...reserveDefaults,remoteLook:"black",...networkProfiles.balanced,bitrateMbps:0,reconnectLive:"on",reconnectOnDemand:"on"} : {}),
    catalogScrollAxis: globalThis.dockWindows ? "horizontal" : "vertical",
};
function profilePrefs(stored) {
  const values={...defaultPrefs,...stored};
  if(globalThis.dockWindows && !stored.catalogScrollAxis && values.dock==="off") values.catalogScrollAxis="vertical";
  return values;
}
const prefs = profilePrefs(storedPrefs);
if (globalThis.dockWindows) {
  function scaleDesktop() {
    document.documentElement.style.setProperty("--mac", deskScale(innerWidth,innerHeight)+"px");
  }
  scaleDesktop();
  window.addEventListener("resize",scaleDesktop);
}
// The graphics preset (Réglages › Graphismes), new in 0.9.62. A version that had only the two
// switches leaves its choice: both on, the default, becomes « Automatique », which on an old box
// is Fluide (« rapide doit etre vraiment rapide meme sur les boitier android ancienne gen »,
// David, 10/12); switches turned off keep their preset, and stay as they were.
const machine = {
  platform: machinePlatform(location.search, navigator.userAgent),
  memory: navigator.deviceMemory,
  cores: navigator.hardwareConcurrency,
  speed: storeGet("device-speed", null)?.ms,
};
const television = isTelevision(machine.platform);
if (!("quality" in storedPrefs)) {
  prefs.quality = migratedChoice(prefs);
  if (prefs.quality !== "auto") prefs.qualityApplied = prefs.quality;
}
// Settings kept from before the mark of the part that holds the keyboard get the one of their motion.
if (globalThis.dockWindows && !("panelGlint" in storedPrefs) && prefs.motion === "off") prefs.panelGlint = "edge";
const qualityState = () => {
  const automatic = automaticPreset(machine), effective = effectivePreset(prefs.quality, machine);
  return { chosen: prefs.quality, automatic, effective, custom: !followsPreset(prefs, effective, Boolean(globalThis.dockWindows)) };
};
/** The preset that applies dresses the page; the switches take its settings when it changes. */
function applyQuality() {
  const { effective } = qualityState();
  if (prefs.qualityApplied !== effective) {
    Object.assign(prefs, presetSettings(effective, television, Boolean(globalThis.dockWindows)), { qualityApplied: effective });
    storePut("preferences", prefs);
  }
  document.body.dataset.quality = effective;
}
const fluid = () => document.body.dataset.quality === "fluid";
applyQuality();
// « corner » and « aboveColumn » no longer exist (David, 6/12): the bar under
// the column is read as the bottom bar, the bar above the column as the top.
if (prefs.dockPosition === "corner") prefs.dockPosition = "bottom";
else if (prefs.dockPosition === "aboveColumn") prefs.dockPosition = "top";
// The guide has no setting any more (David, 7/12): it is always read, per channel
// when one is watched. The saved "off" is dropped.
if (prefs.guide !== undefined) { delete prefs.guide; storePut("preferences", prefs); }
const makeRemoteControls = () => installRemoteControls({
  read: () => storeGet("remote-controls", null),
  write: state => storePut("remote-controls", state),
  profile: androidTV ? "android-basic" : "keyboard",
  execute: executeRemoteAction,
});
let remoteControls=makeRemoteControls(), remoteDockOrigin;
function executeRemoteAction(action, {token} = {}) {
  if (action === "back") {
    if (!document.querySelector("dialog[open]") && route() === "accueil" && token === "BrowserBack") return false;
    goBack(); return true;
  }
  if (action === "playPause") {
    const video = playDialog.open ? $("#player") : document.querySelector(".film-preview video");
    if (!video || !video.getClientRects().length || (!video.currentSrc && !video.src)) return false;
    if (token === "MediaPlay") { if (video.paused) video.play().catch(() => {}); }
    else if (token === "MediaPause") { if (!video.paused) video.pause(); }
    else if (video.paused) video.play().catch(() => {});
    else video.pause();
    return true;
  }
  if (action === "zones") {
    const modal = [...document.querySelectorAll("dialog[open]")].at(-1);
    if (modal) modal.querySelector("button:not(:disabled),input,select")?.focus();
    else cycleZone();
    return true;
  }
  if (action === "dock") {
    if (document.querySelector("dialog[open]")) return false;
    if (dock.contains(document.activeElement)) {
      const origin = remoteDockOrigin;
      document.body.classList.remove("remote-dock-open"); remoteDockOrigin = null;
      if (origin?.isConnected) origin.focus(); else roomEntry()?.focus();
    } else {
      remoteDockOrigin = document.activeElement;
      document.body.classList.add("remote-dock-open"); preferredDockItem()?.focus();
    }
    return true;
  }
  const paths = {home:"accueil", live:"direct", movies:"films", series:"series", favorites:"favoris", search:"recherche", settings:"reglages"};
  if (!paths[action]) return false;
  // Nowhere to go while a list loads: the screen is its panel.
  if (loading?.shown) return true;
  for (const modal of [...document.querySelectorAll("dialog[open]")].reverse()) modal.close();
  if (route() === paths[action]) roomEntry()?.focus();
  else location.hash = paths[action];
  return true;
}
// ---- The remote drawn beside the catalogue (Windows): until it is closed, as on the Mac.
let deskPad;
function showPad(on) {
  if (Boolean(deskPad) === on) return;
  if (on) {
    deskPad = remotePad({ send: pressPad, look: () => prefs.remoteLook, wear: look => savePref("remoteLook", look), close: () => showPad(false), video: $("#player") });
    main.after(deskPad.node);
  } else { deskPad.remove(); deskPad = null; }
  syncPad();
}
/** Beside the catalogue and the home screen, never beside the settings, nor in a narrow window. */
function syncPad() {
  const on = Boolean(deskPad) && innerWidth >= 800 && route() !== "reglages";
  if (document.body.classList.toggle("remote-beside", on) !== (syncPad.shown || false)) { syncPad.shown = on; dispatchEvent(new Event("resize")); }
}
if (globalThis.dockWindows) for (const sign of ["resize", "hashchange"]) addEventListener(sign, syncPad);
/** What a key of the remote does to what holds the focus; the film it names goes on by itself. */
function pressPad(action) {
  const held = () => document.activeElement && document.activeElement !== document.body ? document.activeElement : null;
  const front = frontDialog();
  if (["up", "down", "left", "right", "select", "options"].includes(action)) {
    if (!held() || !(front || document).contains(held())) (front ? front.querySelector("button:not(:disabled)") : roomEntry())?.focus();
    const node = held();
    if (!node) return;
    if (action === "options") { const at = node.getBoundingClientRect();
      node.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: at.left + at.width / 2, clientY: at.top + at.height / 2 })); return; }
    const key = { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", select: "Enter" }[action];
    const press = type => { const event = new KeyboardEvent(type, { key, code: key, bubbles: true, cancelable: true }); Object.defineProperty(event, "fluxMapped", { value: true }); return (held() || node).dispatchEvent(event); };
    const before = held(), went = press("keydown");
    if (action === "select") { if (press("keyup") && went && before.isConnected && before === held()) before.click(); } else press("keyup");
    return;
  }
  const video = $("#player");
  if (action === "volumeUp" || action === "volumeDown") { video.volume = Math.min(1, Math.max(0, Math.round((video.volume + (action === "volumeUp" ? .1 : -.1)) * 100) / 100)); if (action === "volumeUp") video.muted = false; }
  else if (action === "mute") video.muted = !video.muted;
  else if (action === "playPause") { if (executeRemoteAction(action) === false) pressPad("select"); }
  else if (["back", "home", "search"].includes(action)) executeRemoteAction(action);
}
document.addEventListener("focusin", event => {
  if (!dock.contains(event.target)) document.body.classList.remove("remote-dock-open");
});

if (prefs.liveBufferMinutes !== 0 && prefs.liveBufferMinutes !== 15) {
  prefs.liveBufferMinutes = 15;
  storePut("preferences", prefs);
}

/** One switch controlled both kinds of activity in the dock, then each had its own; how many of the
    titles watched last it shows is chosen now (David, 14/12): the switch turned off is none of them. */
function countDockRecents(choices) {
  const before = choices.dockResume + "|" + choices.dockRecentCount;
  choices.dockResume ??= choices.dockRecents;
  choices.dockRecentCount ??= choices.dockRecents === "off" ? "0" : "3";
  return before !== choices.dockResume + "|" + choices.dockRecentCount;
}
if (countDockRecents(prefs)) storePut("preferences", prefs);
const dockRecentCount = () => Math.max(0, Math.min(12, Number(prefs.dockRecentCount) || 0));

const translateTemplate = staticTranslations(document.body);
translateTemplate();
void checkPlatformUpdate().catch(() => {});
// A television leaves its applications open: coming back to Dock IPTV looks for a release again,
// and checks the kept list of its source (« une fois par jour ou une fois tous les 3 jours ...
// ça doit fonctionner », David, 7/12).
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") {
    void checkPlatformUpdate().catch(() => {});
    void silentListRefresh().catch(() => {});
  }
});
// The page left open checks the kept list of its source every hour (David, 7/12).
setInterval(() => { void silentListRefresh().catch(() => {}); }, 3600000);

if (prefs.magnify === "on") prefs.magnify = "normal";

let source = null,
  sourceKey = "",
  homeRoom = "direct",
  // The icon that the user keeps in the bar, when the home screen tells of it and not of a room.
  homeKept = null,
  section = "Sources",
  activeScope = "direct",
  subgroup = "",
  query = "",
  categoryQuery = "",
  sublist = "",
  page = 0,
  folded = false,
  sortOrder = "",
  selectedRegions = [],
  shownItem = null,
  detailJob,
  nowPlaying = null,
  refreshJob,
  viewGeneration = 0,
  previewTimer,
  preview = null,
  lastFocus = "",
  originRoute = "accueil",
  roomHistory = [];
const byRoom = new Map();
let regionPreferences = {};
let currentRows = [];
let gridObserver;
let catalogGrid;
let favorites = storeGet("collections", { Favoris: [] }),
  recent = storeGet("recents", []);
if (!favorites || typeof favorites !== "object" || Array.isArray(favorites))
  favorites = { Favoris: [] };
if (!Array.isArray(favorites.Favoris)) favorites.Favoris = [];
const itemKeys = new Map();
let indexed = null;
// The player that fills the screen is one of the device where the application has some.
// "on", the choice of a new installation, is « Automatique »: VLC, then Android's own player.
const wantedPlayers = () => ({ off: [], device: ["device"], vlc: ["vlc"] })[prefs.devicePlayer] || ["vlc", "device"];
let liveChoices=liveMemory(() => storeGet("live-choices", null), kept => storePut("live-choices", kept));
const player = createPlayer($("#player"), (m, details) => {
  $("#play-status").textContent = uiText(m) + (details ? "\n" + details : "");
}, () => Number(prefs.timeout), () => prefs.liveBufferMinutes, wantedPlayers,
  {choice:channel=>liveChoices.choice(channel),remember:(channel,choice)=>liveChoices.remember(channel,choice)},
  ()=>globalThis.dockWindows ? desktopNetwork(prefs) : null, globalThis.dockWindows ? keepReport : null);
/** The last streams of this computer, for the page « Diagnostic ». */
const playbackJournal=()=>{const kept=storeGet("journal",[]);return Array.isArray(kept) ? kept : [];};
function keepReport(report) { storePut("journal",journalWith(playbackJournal(),report)); }
/** What a channel is remembered by, and its category: their names are kept nowhere. */
const channelOf = item => item?.kind === "live" ? { source: sourceKey, id: item.id, group: item.group || "" } : null;
setTimeout(() => warmDevicePlayers(wantedPlayers(), { passthrough: prefs.passthrough === "on" }), 1500);
// The speed of a television is measured once, at rest, then kept: « Automatique » raises a box above
// Fluide only on a measure (10/12).
if (television && !Number.isFinite(machine.speed)) setTimeout(() => {
  const idle = window.requestIdleCallback || (run => setTimeout(run, 1));
  idle(() => {
    machine.speed = measureSpeed();
    storePut("device-speed", { ms: machine.speed });
    if (prefs.quality !== "auto") return;
    applyQuality();
    applyPrefs();
  }, { timeout: 10000 });
}, 5000);
for (const i of document.querySelectorAll("[data-icon]"))
  i.replaceWith(icon(i.dataset.icon));
showKeyNames();
function route() {
  const n = location.hash.slice(1);
  return n in rooms ? n : "accueil";
}
function activeKind() {
  return rooms[activeScope]?.kind || "live";
}
/**
 * How many titles of a kind the list holds, or null while it cannot be told. The catalogue is made
 * after the list is read, and takes seconds on a box: « 0 séries » stood there meanwhile (« sur
 * android au lancement? pendant 10s on a ça, ensuite ça va », David, 18/12). The list itself gives
 * the same figure, unless this profile is kept from a part of it.
 */
let tally = { items: null, byKind: {} };
function count(kind) {
  if (projection) return projection.byKind[kind]?.length || 0;
  if (!source?.items || library.restricts()) return null;
  if (tally.items !== source.items) {
    tally = { items: source.items, byKind: {} };
    for (const item of source.items) tally.byKind[item.kind] = (tally.byKind[item.kind] || 0) + 1;
  }
  return tally.byKind[kind] || 0;
}
function savePref(k, v) {
  // A switch of the preset changed by hand leaves « Automatique » for the preset it was in:
  // « Chacun se change à part ; en changer un quitte Automatique », as on the Apple application.
  if (Object.hasOwn(presetSettings("quality", television, Boolean(globalThis.dockWindows)), k) && (globalThis.dockWindows || k !== "preview") &&
      prefs.quality === "auto") prefs.quality = qualityState().effective;
  if (k === "catalogGrouping" && prefs[k] !== v) {
    for (const room of ["films","series"]) {
      const state = byRoom.get(room);
      if (state) state.subgroup = "";
    }
    if (["films","series"].includes(route())) subgroup = "";
  }
  prefs[k] = v;
  if (k === "quality") delete prefs.qualityApplied;
  storePut("preferences", prefs);
  if (k === "quality") applyQuality();
  if (k === "interfaceLanguage") {
    void setInterfaceLanguage(v).then(changed => {
      if (!changed) return;
      translateTemplate();
      document.dispatchEvent(new Event("flux-language-change"));
      render();
      clock();
      document.querySelector("#interface-language")?.focus();
    });
    return;
  }
  applyPrefs();
  if (k === "remoteLook") deskPad?.draw();
  if (k === "reserveRoom") void reserve?.give(Number(v)).then(() => reserve.begin(0));
  if (k === "reserveDepth") { reserve?.resume(); void reserve?.begin(0); }
  if (k === "dockOrder" || k === "dockRecentCount" || k === "dockResume" || k === "autoCount" || k.startsWith("auto_")) drawDock(true);
  if (k === "magnify") highlightDock(dock.querySelector(".magnified"));
  if (k === "magnify" && globalThis.dockBar && homeShelf && route() === "accueil" && source) showHomeShelf();
  if (route() === "reglages") dress("reglages");
}
function applyPrefs() {
  applyComfort();
  for (const k of ["motion", "glass", "dock", "dockPosition", "magnify", "focusLook"])
    document.body.dataset[k] = prefs[k];
  document.body.dataset.selection = prefs.selectionColor;
  document.body.dataset.quality = qualityState().effective;
  if (globalThis.dockWindows) document.body.dataset.sleeves = prefs.sleeves;
}
// The picture and the theme of the screen. While a list loads they are those of the home screen,
// and what the room asked for is dressed again after.
let dressed = ["accueil"];
function dress(...look) {
  dressed = look;
  if (globalThis.dockLook) globalThis.dockLook.kind = route() === "accueil" && rooms[homeRoom]?.kind || activeKind();
  if (!loading?.shown) showAppearance(prefs, ...look);
}
function sectionName(p) {
  return rooms[p]?.title || uiText("Accueil");
}
function backLabel() {
  return uiText("Retour : %@", sectionName(previousRoom(roomHistory, route()) || "accueil"));
}
function rememberRoom(path) {
  byRoom.set(path, {
    subgroup,
    sublist,
    query,
    categoryQuery,
    page,
    selectedID: lastFocus,
    selectedRegions,
    folded,
  });
}
function readRoom(path) {
  const v = byRoom.get(path) || {};
  subgroup = v.subgroup || "";
  sublist = v.sublist || "";
  query = v.query || "";
  categoryQuery = v.categoryQuery || "";
  page = v.page || 0;
  selectedRegions = v.selectedRegions || regionPreferences[path] || [];
  folded = v.folded || false;
  lastFocus = v.selectedID || v.lastFocus || "";
}
let projection, projectionJob, visibleItems = [], observation;
let versionPreferences = storeGet("versions", {version: 1, choices: {}});
let activeQuery = normalizeCatalogQuery(), queryLanguages = [], resultSelection;
// Windows: how the titles stand, and the choice of several, opened from the menu of a title.
let showDisplay = null, selectSeveral = null;
const revealedEpisodes = new Set(), itemHistoryKeys = new Map(), metadataCache = new Map();
const sourceScope = () => portableScope(source?.filterID);
const reference = item => itemReference(sourceScope(), projection?.stableID(item.id) || item.id);
function permitted(item) {
  if (!item || !source) return false;
  const scope = sourceScope(), parent = item.parentalSeries || item.parentalChannel;
  if (parent && !projection?.byID.has(parent)) return false;
  if (!parent && !projection?.byID.has(item.id)) return false;
  return library.canPlay(itemReference(scope, projection.exactID(item.id)), { sourceID: scope, group: item.group, seriesID: parent && itemReference(scope, projection.exactID(parent)) });
}
function keyFor(i) {
  const id = projection?.stableID(i.id) || i.id;
  const origin = projection;
  if (!itemKeys.has(id)) itemKeys.set(id, digest(sourceKey + "\n" + id).then(key => { if (projection===origin) itemHistoryKeys.set(id, key); return key; }));
  return itemKeys.get(id);
}
function physicalRef(item) { return itemReference(sourceScope(), projection?.exactID(item.id) || item.id); }
function separateRef(item) { return itemReference(sourceScope(), "version-"+projection.exactID(item.id)); }
function exactVersion(stream) {
  if (!stream?.startsWith("version-") || !projection) return;
  const physical=stream.slice("version-".length), item=projection.resolve(physical);
  if (item?.kind==="movie" && projection.exactID(item.id)===physical) return item;
}
function playableKey(item,shared,progress) {
  if (item.kind!=="movie" || item.parentalChannel) return shared;
  const separate=separateRef(item), physical=physicalRef(item);
  if (viewed[separate] || Object.hasOwn(progress,separate)) return separate;
  if (!projection.versions.key(item.id) || !projection.workIDs.has(item.id)) return shared;
  return movieResumeKey({shared,separate,physical,history:viewed,progress,duration:measuredDurations[physical]});
}
let comfortSettings;
async function migrateVariantKeys(catalog, job) {
  if (!catalog.ledger.length) return;
  if (!Object.keys(viewed).length && !recent.length && !Object.values(favorites).some(keys=>keys.length) &&
    !readSections().some(section=>section.keys.length) && !Object.keys(storeGet("progress",{})).length) return;
  const aliases = new Map(), hashes = new Map(), physical = new Map(), namespace = sourceKey;
  async function hashed(id) {
    if (!hashes.has(id)) hashes.set(id,digest(namespace+"\n"+id));
    return hashes.get(id);
  }
  for (const [at,[id]] of catalog.ledger.entries()) {
    if (at && at % 128 === 0) { await pause(); if (job.signal.aborted) return; }
    const current = catalog.resolve(id);
    if (!current) continue;
    const canonical = catalog.stableID(current.id);
    const key=await hashed(id);
    if (current.kind==="movie") physical.set(key,{ref:itemReference(catalog.scope,id),separate:itemReference(catalog.scope,"version-"+id)});
    if (canonical !== id) aliases.set(key,await hashed(canonical));
  }
  if (!aliases.size || job.signal.aborted) return;
  const before = {collections:favorites,sections:readSections(),progress:storeGet("progress",{}),viewed,recents:recent};
  const after = reconcileKeys(before,aliases,physical);
  for (const key of Object.keys(after)) {
    if (JSON.stringify(before[key])===JSON.stringify(after[key])) continue;
    if (!keptOrTold(storePut(key,after[key]))) continue;
    if (key==="collections") favorites=after.collections;
    if (key==="recents") recent=after.recents;
    if (key==="viewed") { for (const id of Object.keys(viewed)) delete viewed[id]; Object.assign(viewed,after.viewed); }
  }
}
const sleepTimer=createSleepTimer(), thumbnails=framePreviews();
let timerAlarm=0, playbackSerial=0, playbackPolicy, triedVersions=new Set(), measuredDurations=storeGet("measuredDurations",{});
function sleepLabel() {
  const {deadline,count}=sleepTimer.state;
  if(deadline) return uiText("Minuterie")+" · "+new Date(deadline).toLocaleTimeString(interfaceLocale,{hour:"2-digit",minute:"2-digit"});
  return count ? uiText("Minuterie")+" · "+uiText("%@ épisodes",count) : uiText("Minuterie");
}
function syncSleep() {
  clearTimeout(timerAlarm);
  if(sleepTimer.expired() && playDialog.open) {recordPosition();cancelNextEpisode();playDialog.close();}
  else if (sleepTimer.state.deadline) timerAlarm=setTimeout(syncSleep,Math.max(1,sleepTimer.state.deadline-Date.now()));
  $("#player").dispatchEvent(new Event("fluxplaystate"));
}
function trackSettings() {
  return storeGet("tracks",library.activeProfile.portableState.audioPreferences);
}
/** What the settings of the Windows application show on their pages, where the others open a window. */
const deskSettings={
  get video() { return video; },
  report:()=>player.report() || playbackJournal()[0], journal:playbackJournal, retry:()=>retryStream(), others:remainingVersions, play:playVersion, tracks:()=>player.tracks(true), select:manualTrack, preferences:trackSettings,
  prefer(value) {
    if(!storePut("tracks",value)) return false;
    if(playbackPolicy) Object.assign(playbackPolicy,value);
    player.applyPolicy();
    return true;
  },
  positions:()=>Object.keys(storeGet("progress",{})).length,
  clear(){writeWatchMaps({},{});storePut("journal",[]);},
  get reserve() { return reserve; },
  pad: { shown: () => Boolean(deskPad), show: showPad },
  /** What the dock keeps, for its page of the settings. */
  shelves:{
    items:()=>source ? indexItems() : new Map(), drawn:()=>void drawDock(true), unstack:id=>setStack(id,false),
    stacks:()=>stacks().map(stack=>({...stack,count:index=>stackRows(stack.id,index).length})),
  },
};
function retryStream() {
  return permitted(nowPlaying) && player.play(nowPlaying.url, true, nowPlaying.alternatives, player.lastPosition ?? requestedStart, true, channelOf(nowPlaying),{policy:playbackPolicy});
}
// A window that closes tells what it was playing: its player has no time to stop.
if(globalThis.dockWindows) addEventListener("pagehide",()=>{const report=player.report();if(report) keepReport(report);});
function profileAudio() {
  audioPanel(trackSettings(),value=>{
    if(!storePut("tracks",value)) throw Error(uiText("Stockage plein"));
    if(playbackPolicy) Object.assign(playbackPolicy,value);
    player.applyPolicy();
  });
}
function manualTrack(kind,id) {
  const track=player.tracks(true)[kind]?.find(t=>t.id===id); if(!track || !playbackPolicy) return;
  const selection={off:id===-1,label:track.label,language:track.language};
  playbackPolicy.manual[kind]=selection;
  if(resumeKey) {
    const saved=storeGet("trackChoices",{}), keys=[resumeKey];
    if(nowPlaying?.kind==="episode" && nowPlaying.seriesKey) keys.push("series:"+nowPlaying.seriesKey);
    for(const key of keys) { delete saved[key]; saved[key]=playbackPolicy.manual; }
    keptOrTold(storePut("trackChoices",keptMarks(saved,200)));
  }
  player.selectTrack(kind,id);
}
function remainingVersions() {
  if(!nowPlaying || !projection || nowPlaying.kind==="episode" || nowPlaying.parentalChannel) return [];
  return projection.versions.variants(nowPlaying.id).filter(i=>permitted(i) && !triedVersions.has(i.id) && i.id!==nowPlaying.id);
}
/** The same cut goes on where the one that failed stopped. */
const followsCut=i=>{
  const duration=measuredDurations[physicalRef(nowPlaying)], position=player.lastPosition;
  return sameCut(duration,measuredDurations[physicalRef(i)]) && position>=1 && position<duration-2;
};
function playVersion(i) {
  if(!permitted(i)) return;
  const sharing=followsCut(i), position=player.lastPosition;
  triedVersions.add(nowPlaying.id);triedVersions.add(i.id);
  startPlayer(i,sharing ? resumeKey : separateRef(i),sharing ? position : 0,true);
}
function offerVersion() {
  const alternatives=remainingVersions(); if(!alternatives.length) return;
  const actions=alternatives.map(i=>[i.title+" · "+(followsCut(i) ? uiText("Reprendre à %@",playbackTime(player.lastPosition)) : uiText("Lire depuis le début")),()=>playVersion(i)]);
  const panel=openPersonalList(uiText("Autre version"),[],openItem,actions);
  panel.body.prepend(el("p",uiText("Ce choix s’applique à cette lecture.")));

}
async function archiveGuide() {
  const item=nowPlaying;
  if(item?.parentalChannel) {const live=projection?.byID.get(item.parentalChannel);if(permitted(live)) openPlayer(live);return;}
  if(!permitted(item) || item.kind!=="live" || !source?.programmes) return;
  const panel=openPersonalList(uiText("Guide et replay"),[],openItem), job=new AbortController();
  panel.box.addEventListener("close",()=>job.abort(),{once:true});
  panel.body.append(el("p",uiText("Chargement…")));
  try {
    const list=await source.programmes(item.id,job.signal,!!item.archive);
    if(job.signal.aborted || nowPlaying!==item || !permitted(item)) return;
    rememberGuide(item,list);panel.body.replaceChildren();
    let playable=0;
    for(const entry of list) {
      const row=el("div",null,"personal-order");row.append(el("span",new Date(entry.start).toLocaleString(interfaceLocale)+" · "+entry.title));panel.body.append(row);
      const replay=entry.archiveClock!==false && archiveItem(item,entry);
      if(replay) { playable++; panel.action(uiText("Revoir"),()=>{const fresh=archiveItem(item,entry);if(fresh && permitted(fresh)) {panel.close();openPlayer(fresh);}},row); }
    }
    if(!list.length) panel.body.append(el("p",uiText("Aucun programme dans le guide disponible.")));
    else if(!playable) panel.body.prepend(el("p",uiText("Aucun replay disponible pour ces programmes.")));
  } catch { if(!job.signal.aborted) panel.body.replaceChildren(el("p",uiText("Guide indisponible pour cette chaîne."))); }
}
function profileSettings() { return comfortSettings ||= library.activeProfile.preferences; }
const solidSurfacePreference = matchMedia("(prefers-contrast: more), (prefers-reduced-transparency: reduce)");
if (solidSurfacePreference.addEventListener) solidSurfacePreference.addEventListener("change", applyComfort);
else solidSurfacePreference.addListener(applyComfort);
function applyComfort() {
  const p = profileSettings();
  document.body.style.setProperty("--profile-text", p.textScale);
  document.body.classList.toggle("profile-contrast", p.highContrast || solidSurfacePreference.matches);
  document.body.classList.toggle("profile-reduce-motion", p.reduceMotion);
}
const observationKey = () => "catalog:" + library.activeProfileID + ":" + sourceScope();
/**
 * `kept`: the same list, read again for the same profile. What is on screen stays usable until the
 * new catalogue replaces it at once; any other change takes the old one away first, so that a
 * profile never sees what another one was shown.
 */
async function rebuildProjection(observe = false, kept = false) {
  projectionJob?.abort();
  const job = projectionJob = new AbortController(), origin = source;
  const forget = () => {
    indexed = null; projection = null; visibleItems = []; itemKeys.clear(); itemHistoryKeys.clear(); homePicks = null; resultSelection = null;
    shelfCache=new Map();
  };
  if (!kept || !origin) forget();
  observeSeriesJob?.abort();
  if (!origin) return;
  const scope = sourceScope(), aliasKey = "aliases:" + scope, watchKey = observationKey();
  try {
    const ledger = await readObservation(aliasKey).catch(() => undefined);
    if (job.signal.aborted) return;
    const made = await projectCatalogue(origin.items, scope, library, ledger, pause, job.signal);
    if (job.signal.aborted || source !== origin) return;
    await migrateVariantKeys(made,job);
    if (job.signal.aborted || source !== origin) return;
    if (kept) { forget(); forgetLocales(); }
    projection = made; visibleItems = made.rows; indexed = null;
    void reserve?.begin();
    prepareIndex(); render(false, waitingKey() ? undefined : sameKey());
    void noteCatalogue();
  } catch (error) {
    if (job.signal.aborted) return;
    notice(uiText("Bibliothèque"), uiText("Impossible de préparer le catalogue local."));
  }
  // Behind the screen: what was added since the last time is only read in the profiles, and
  // writing it down held the first screen half a second more on a box.
  async function noteCatalogue() {
    const made = projection, superseded = () => job.signal.aborted || source !== origin;
    if (made.ledger.length) void saveAliases(aliasKey, made.ledger).catch(() => {
      if (!job.signal.aborted) console.warn("Catalogue : index des variantes indisponible.");
    });
    await atRest();
    if (superseded()) return;
    const changes = await (observe && !origin.partial && made.rows.length
      ? recordObservation(watchKey, made.collapse(made.rows).map(i => made.stableID(i.id)))
      : readObservation(watchKey)).catch(() => undefined);
    if (superseded()) return;
    observation = changes;
    if (observe) void observeFollowed(origin,scope);
  }
}
/** A room waiting for its catalogue has nothing but the way back to hold the remote: its titles take it over. */
const waitingKey = () => Boolean(main.querySelector(".awaits-catalog .side-title")?.contains(document.activeElement));
/**
 * The key that has the remote, to be found again in the same screen drawn anew. The catalogue is
 * made after the list is read — « Actualiser », a check in the background, another profile —
 * and draws the screen a second time: the remote stays on its key, not on the page.
 */
function sameKey() {
  const at = document.activeElement;
  if (!at || !main.contains(at)) return undefined;
  const tile = at.closest(".media-item")?.dataset.favoriteKey;
  const keys = () => [...main.querySelectorAll("button, input, select, a[href], [tabindex]")];
  // The page of the Réglages is drawn again the same: its keys keep their order. Elsewhere a key
  // is known by its name — the axis of the catalogue, the filters, the order.
  const place = route() === "reglages" ? keys().indexOf(at) : -1;
  // The figure beside a category is no part of its name: a list read again changes it.
  const name = key => key.getAttribute("aria-label") ||
    [...key.childNodes].filter(node => node.nodeName !== "SMALL").map(node => node.textContent).join("").trim();
  const named = name(at);
  const again = tile ? () => main.querySelector('.media-item[data-favorite-key="' + CSS.escape(tile) + '"]') ||
      main.querySelector('.media-item[aria-selected="true"]')
    : at.dataset.refresh !== undefined ? () => main.querySelector("[data-refresh]")
      : at.id ? () => document.getElementById(at.id)
        : place >= 0 ? () => keys()[place]
          : named ? () => keys().find(key => key.tagName === at.tagName && name(key) === named) : undefined;
  // A key the new drawing kept — the field of the search —, or one the remote went to meanwhile,
  // is left as it is: only a remote left on nothing is given its key back.
  return again && Object.assign(() => (at.isConnected || document.activeElement !== document.body ? undefined : again()), { tile: Boolean(tile) });
}
function spoiler(ep, key) {
  return profileSettings().hideSpoilers && !viewed[key]?.completed && !revealedEpisodes.has(key);
}
function cleanEpisode(ep, key) {
  return spoiler(ep, key) ? { ...ep, title: uiText("Épisode %@", ep.episode), synopsis: "", art: "", backdrop: "" } : ep;
}
// The keys of a whole list held a box for seconds in one go (Favoris: 0,9 s at ×6 for 50 000
// titles, 10/12): they are made by small batches, the page drawing in between, and at rest after a
// list arrives when favourites or recent titles will ask for them.
// Each time behind what already waits its turn: scheduler.yield() comes back before it, and a room
// opened from the bar was only drawn once the whole catalogue and its keys were made (18/12).
const pause = () => new Promise(resolve => {
  const channel = new MessageChannel();
  channel.port1.onmessage = () => { channel.port1.close(); channel.port2.close(); resolve(); };
  channel.port2.postMessage(0);
});
async function indexItems() {
  if (!source) return new Map();
  if (indexed) return indexed;
  const list = visibleItems;
  const version = projection;
  indexed = (async () => {
    const m = new Map();
    for (let n = 0; n < list.length; n += 200) {
      if (projection !== version) return new Map();
      const batch = list.slice(n, n + 200);
      const keys = await Promise.all(batch.map(keyFor));
      if (projection!==version) return new Map();
      batch.forEach((i, j) => m.set(keys[j], version.choose(i, versionPreferences)));
      for (const i of batch) if (version.exactID(i.id)===i.id && version.stableID(i.id) !== i.id) m.set(await digest(sourceKey + "\n" + i.id), i);
      await pause();
    }
    for (const key of Object.keys(viewed)) {
      const item=exactVersion(localID(key));
      if (item) m.set(key,item);
    }
    return m;
  })();
  return indexed;
}
function prepareIndex() {
  const wanted = recent.length || Object.values(favorites).some(keys => keys.length) || pinnedKeys().length ||
    readSections().some(section => section.keys.length);
  if (!wanted || !source) return;
  void atRest().then(indexItems);
}
/** Once the page has nothing to draw nor to answer, or four seconds later. */
function atRest() {
  const idle = window.requestIdleCallback || (run => setTimeout(run, 300));
  return new Promise(resolve => idle(resolve, { timeout: 4000 }));
}
const episodeRefs = new Map(Object.entries(storeGet("episodeRefs",{}))), guideCache = new Map();
let previousSelectionAction, observeSeriesJob;
let shelfCache = new Map();
async function observeFollowed(origin, scope) {
  observeSeriesJob?.abort();
  const job = observeSeriesJob = new AbortController();
  if (!origin.episodes || origin.partial) return;
  for (const f of library.activeProfile.followedSeries) {
    if (f.sourceID !== scope || source !== origin || job.signal.aborted) continue;
    const series = itemForReference(f.id); if (!series) continue;
    try {
      const episodes = await (origin.freshEpisodes || origin.episodes)(series.id,job.signal);
      if (episodes?.length && !job.signal.aborted && source === origin) library.observeEpisodes(f.id,episodes.map(ep=>itemReference(scope,ep.id)));
    } catch { if (job.signal.aborted) return; }
    await pause();
  }
}
function rememberGuide(item,list) {
  if (!permitted(item) || !Array.isArray(list)) return;
  if (guideCache.size >= 128 && !guideCache.has(item.id)) guideCache.delete(guideCache.keys().next().value);
  guideCache.set(item.id,list);
}
function desktopGuide(channels,selected) {
  const origin=source, version=projection;
  const beside=globalThis.dockWindows && !$("#play-dialog").open ? main.querySelector(".catalog .sidebar") : null;
  stopPreview();
  return (globalThis.dockWindows ? deskGuide : showGuide)({channels,selected,beside,logo:sleeve,
    favorite:item=>{void keyFor(item);return favorites.Favoris.includes(itemHistoryKeys.get(projection?.stableID(item.id) || item.id));},
    filter:beside && (subgroup || selectedRegions.map(code=>localeName(code,"live")).join(", ")),
    programmes:origin?.programmes?.bind(origin),
    replay:archiveItem,remember:rememberGuide,
    play:item=>{if(origin===source && projection===version && permitted(item)) void openPlayer(item);}});
}
function playingChannels() {
  return currentRows.some(i=>i.kind==="live" && i.id===nowPlaying?.id) ?
    currentRows.filter(i=>i.kind==="live") : projection?.byKind.live || [];
}
/** The drawer of the channels over the picture, with its arrows from one category to the next:
    the one of the Mac (channelDrawer). */
function channelPicker() {
  const playing=nowPlaying?.id;
  const list=openPersonalList(uiText("Liste des chaînes"),[],openItem);
  const all=(projection?.byKind.live || []).filter(permitted), first=playingChannels();
  const groups=[...new Set(all.map(i=>i.group).filter(Boolean))];
  const own=first.length && first.length!==all.length && first.every(i=>i.group===first[0].group) ? first[0].group || "" : "";
  const pages=[["",first.length && !own ? first : all],...groups.map(name=>[name,own===name ? first : all.filter(i=>i.group===name)])];
  let page=Math.max(0,pages.findIndex(([name])=>name===own)), matches=pages[page][1];
  list.box.classList.add("zapping-panel");
  const name=el("strong"), count=el("small"), names=el("div",null,"zapping-name");
  names.append(name,count);
  const turn=step=>{page=(page+step+pages.length)%pages.length;show();};
  const head=el("div",null,"zapping-head");
  head.append(namedButton(uiText("Catégorie précédente"),()=>turn(-1),"back"),names,
    namedButton(uiText("Catégorie suivante"),()=>turn(1),"next"),
    namedButton(uiText("Fermer la liste des chaînes"),list.close,"close"));
  const rows=el("div",null,"windows-channels");
  list.body.replaceChildren(head,rows,el("p",uiText("↑ ↓ choisir  ·  Entrée regarder  ·  ← → catégorie  ·  Échap fermer"),"zapping-keys"));
  let from=0, to=0;
  function row(item,index) {
    const current=item.id===playing;
    const key=button("",()=>{
      list.close(); if(!current && permitted(item)) void openPlayer(item);
    },null,"side-row"+(current?" selected":""));
    const logo=safeImage(item.art), plate=el("span",null,"channel-logo"), copy=el("span",null,"channel-copy");
    plate.append(logo ? image(logo) : icon("live"));
    copy.append(el("strong",item.title),el("small",item.group||""));
    key.append(plate,copy);
    if (current) {const mark=el("span",null,"channel-playing");mark.append(icon("play"));key.append(mark);key.setAttribute("aria-current","true");}
    key.append(el("small",String(item.number ?? index+1)));
    key.dataset.index=index;
    key.onpointermove=event=>{if (event.movementX || event.movementY) key.focus({preventScroll:true});};
    return key;
  }
  // Sixty rows at a time: a list of thirty thousand channels grows at the end that is reached.
  function grow(step) {
    if (step>0 && to<matches.length) {
      const until=Math.min(matches.length,to+60);
      rows.append(...matches.slice(to,until).map((item,n)=>row(item,to+n)));to=until;
    } else if (step<0 && from>0) {
      const start=Math.max(0,from-60), height=rows.scrollHeight;
      rows.prepend(...matches.slice(start,from).map((item,n)=>row(item,start+n)));from=start;
      rows.scrollTop+=rows.scrollHeight-height;
    }
  }
  function show() {
    matches=pages[page][1];
    name.textContent=pages[page][0] || uiText(matches.length===all.length || own ? "Toutes les chaînes" : route()==="favoris" ? "Favoris" : "Liste des chaînes");
    count.textContent=textCount(matches.length,"chaîne","chaînes");
    const at=Math.max(0,matches.findIndex(i=>i.id===playing));
    from=to=Math.max(0,at-30);rows.replaceChildren();grow(1);
    const target=rows.querySelector(`[data-index="${at}"]`);
    if (at) target?.scrollIntoView({block:"center"}); else rows.scrollTop=0;
    target?.focus({preventScroll:true});
  }
  rows.onscroll=()=>{
    if (rows.scrollTop+rows.clientHeight>rows.scrollHeight-400) grow(1);
    if (rows.scrollTop<200) grow(-1);
  };
  list.box.addEventListener("keydown",event=>{
    const held=event.target.closest(".side-row");
    const rtl=document.documentElement.dir==="rtl";
    if (event.key==="ArrowLeft" || event.key==="ArrowRight") turn((event.key==="ArrowRight")!==rtl ? 1 : -1);
    else if (event.key==="ArrowUp" || event.key==="ArrowDown") {
      const index=Number(held?.dataset.index ?? from)+(event.key==="ArrowDown" ? 1 : -1);
      if (index>=to) grow(1); else if (index<from) grow(-1);
      const target=rows.querySelector(`[data-index="${index}"]`);
      target?.focus({preventScroll:true});target?.scrollIntoView({block:"nearest"});
    } else return;
    event.preventDefault();event.stopPropagation();
  });
  show();
}
function programmeSearch() {
  const panel=openPersonalList(uiText("Rechercher dans le guide"),[],openItem);
  panel.body.prepend(el("p",uiText("Guide partiel des chaînes consultées sur cette source.")));
  const term=panel.field(uiText("Programme")), start=panel.field(uiText("Du"),new Date().toISOString().slice(0,10),"date"),
    end=panel.field(uiText("Au"),new Date(Date.now()+86400000).toISOString().slice(0,10),"date");
  const results=el("div"); panel.body.append(results);
  panel.action(uiText("Rechercher"),()=>{
    const from=new Date(start.value+"T00:00:00").getTime(), until=new Date(end.value+"T23:59:59.999").getTime();
    if (!Number.isFinite(from) || !Number.isFinite(until) || from>until) throw Error(uiText("Vérifiez les bornes des filtres."));
    results.replaceChildren();
    for(const [id,list] of guideCache) {
      const channel=projection?.byID.get(id); if(!permitted(channel)) continue;
      for(const row of list) if(row.start<=until && row.end>=from && normalized(row.title).includes(normalized(term.value))) {
        results.append(button(channel.title+" · "+new Date(row.start).toLocaleString(interfaceLocale)+" · "+row.title,()=>{panel.close();openItem(channel);}));
      }
    }
    if(!results.children.length) results.append(el("p",uiText("Aucun programme dans le guide disponible.")));
  });
}
const localID = ref => ref.startsWith(sourceScope()+":") ? ref.slice(sourceScope().length+1) : null;
const itemForReference = ref => projection?.resolve(localID(ref));
function hasFilters() {
  return Object.entries(activeQuery).some(([k,v]) => k === "watched" ? v !== "any" : !!v);
}
function matchesQuery(i, criteria = activeQuery) {
  const key = itemHistoryKeys.get(projection?.stableID(i.id));
  const history = viewed[key];
  return matchesCatalogQuery(i, criteria, history && {...history,seconds:history.resumable ? 60 : 0,duration:history.resumable ? 600 : 0}, metadataCache.get(i.id));
}
async function folderItems(id) {
  const profile = library.activeProfile, catalog = projection;
  if (!catalog) return [];
  const c = profile.collections.find(c => c.id === id);
  if (c) return c.itemIDs.map(itemForReference).filter(Boolean);
  const rule = profile.smartShelves.find(r => r.id === id);
  if (!rule || rule.enabled === false || (rule.sourceID && rule.sourceID !== sourceScope()) || storeGet("disabledShelves",[]).includes(id)) return [];
  if (rule.query.watched !== "any") await indexItems();
  const cache=shelfCache;
  if (cache.has(id)) return cache.get(id);
  const results = [];
  for (const [at,i] of (catalog.byKind[rule.kind] || []).entries()) {
    if (at && at % 512 === 0) { await pause(); if (projection !== catalog) return []; }
    if ((!rule.languageCodes?.length || rule.languageCodes.includes(localeFor(i))) && matchesQuery(i,rule.query)) results.push(i);
  }
  if (rule.order === "name") results.sort(catalog.compare);
  if (rule.order === "recent") results.sort((a,b)=>(b.added || 0)-(a.added || 0));
  const answer = catalog.collapse(results); cache.set(id,answer); return answer;
}
async function openFilters(kind,path,rule) {
  const profile = library.activeProfile, catalog=projection, codes=new Set(rule?.languageCodes || queryLanguages);
  for (const [n,item] of (catalog?.byKind[kind] || []).entries()) {
    if (n && n%512===0) { await pause(); if (catalog!==projection || route()!==path) return; }
    codes.add(localeFor(item));
  }
  filterPanel({query:rule?.query || {...activeQuery,text:query}, name:rule?.name, kind, manage:!profile.isChild, source:source?.label,
    languages:[...codes].sort().map(code=>[code,localeName(code,kind)]), selected:rule?.languageCodes || queryLanguages,
    apply: rule ? undefined : async (q,languages)=>{
      if (q.watched !== "any") await indexItems();
      activeQuery = {...q,text:""}; queryLanguages=languages; query=q.text; page=0; await browse(path);
    },
    async save(value) {
      const shelves = library.activeProfile.smartShelves;
      const updated = {...value, id:rule?.id || value.id, sourceID:rule?.sourceID || sourceScope(),order:rule?.order || (sortOrder === "az" ? "name" : sortOrder === "recent" ? "recent" : "provider"),...(rule?.enabled===false ? {enabled:false} : {})};
      library.setSmartShelves(rule ? shelves.map(r=>r.id===rule.id ? updated : r) : [...shelves,updated]);
      await drawDock(); render();
    },
  });
}
async function profileChanged() {
  comfortSettings = null; applyComfort();
  cancelNextEpisode(); stopPreview(); detailJob?.abort();
  if (detail.open) detail.close();
  await rebuildProjection(); if(nowPlaying && !permitted(nowPlaying)) playDialog.close(); render(false, sameKey());
}
function itemTools(item, episodes) {
  if (!permitted(item)) return;
  const opts = projection.versions.variants(item.id).filter(permitted);
  const work = projection.versions.key(item.id);
  openItemTools({item,library, profile:library.activeProfile,ref:reference(item), exact:itemReference(sourceScope(),projection.exactID(item.id)),scope:sourceScope(),variants:opts,
    current:versionPreferences.choices?.[work] || "", episodes,
    changed:profileChanged,
    async onChoose(id) {
      const next = setVersionPreference(versionPreferences,item,id,projection.versions);
      if (!storePut("versions",next)) throw Error(uiText("Stockage plein"));
      versionPreferences=next;
      if (detail.open) { detailJob?.abort(); openItem(item); }
      else render();
    }});
}
async function captureCurrentProfile() {
  const map = await indexItems();
  const keyRef = key => localID(key)?.startsWith("version-") ? key : map.has(key) ? reference(map.get(key)) : episodeRefs.get(key);
  const state = capturePortable({favorites,sections:readSections(),viewed,progress:storeGet("progress",{}), keyRef,
    kindFor:key=>map.get(key)?.kind, audioPreferences:trackSettings()});
  library.setPortableState(state);
}
async function switchUser(id,pin) {
  if (id === library.activeProfileID) return;
  recordPosition();
  await captureCurrentProfile();
  const target = library.document.profiles.find(p=>p.id === id);
  await library.switchProfile(id,{pin,apply:async (_,p)=>{
    if (p.id !== target.id || p.id === "principal") return;
    const key = "flux.web.import." + p.id;
    if (localStorage.getItem(key) != null) return;
    const absent = {};
    const snapshot = await restorePortable(p.portableState, async ref => {
      const id = localID(ref);
      if (!id || id.startsWith("version-")) return ref;
      const item = projection?.resolve(id);
      // A child imports against the provider inventory; its current allow-list will still
      // gate projecting and opening media when that profile takes control.
      const kept = await digest(sourceKey + "\n" + (item ? projection.stableID(item.id) : id));
      // An episode, or a title its provider does not give for now, keeps its reference: without
      // it, the next backup could no longer say which one it was.
      if (!item) absent[kept] = ref;
      return kept;
    });
    snapshot.episodeRefs = Object.fromEntries(Object.entries(absent).slice(0,1000));
    localStorage.setItem(key,JSON.stringify(snapshot));
  }});
  // Stop every producer before changing its namespace. Reuse the in-memory source so
  // a session-only playlist survives the switch without being written to disk.
  playRequest++; viewGeneration++; resumeKey=""; sleepTimer.cancel();clearTimeout(timerAlarm);thumbnails.clear();
  detailJob?.abort(); guideJob?.abort(); homeRestJob?.abort(); refreshJob?.abort(); observeSeriesJob?.abort();
  stopPreview(); player.stop(); player.forgetReport(); cancelNextEpisode(); closeEpisodePanel(); closeEpisodeOffer();
  nowPlaying=null; shownItem=null; detailLauncher=null; playerLauncher=null;
  for (const modal of [...document.querySelectorAll("dialog[open]")].reverse()) modal.close();
  remoteControls.dispose(); useStorageProfile(id);
  for (const k of Object.keys(prefs)) delete prefs[k];
  Object.assign(prefs,profilePrefs(storeGet("preferences",{})));
  prefs.quality ||= migratedChoice(prefs); countDockRecents(prefs);
  remoteControls=makeRemoteControls(); liveChoices=liveMemory(()=>storeGet("live-choices",null),v=>storePut("live-choices",v));
  favorites=storeGet("collections",{Favoris:[]}); if (!Array.isArray(favorites.Favoris)) favorites.Favoris=[];
  recent=storeGet("recents",[]);
  for (const key of Object.keys(viewed)) delete viewed[key];
  Object.assign(viewed,storeGet("viewed",{}));
  versionPreferences=storeGet("versions",{version:1,choices:{}});
  episodeRefs.clear(); for (const [k,v] of Object.entries(storeGet("episodeRefs",{}))) episodeRefs.set(k,v);
  measuredDurations=storeGet("measuredDurations",{});
  previousSelectionAction=null;activeQuery=normalizeCatalogQuery(); queryLanguages=[]; section="Profils"; homeDetails.clear(); homeProgrammes.clear(); homeContent=null; currentRows=[];
  comfortSettings=null; applyQuality(); applyPrefs();
  const next=source && {...source}; setSource(next,sourceKey,"accueil");
  if (await setInterfaceLanguage(prefs.interfaceLanguage || "system")) {translateTemplate(); render();}
}
function profilePanel() {
  const changes = observation;
  openProfilePanel({library,open:profilePanel, changed:profileChanged, switchProfile:switchUser,
    title:id=>itemForReference(id)?.title, completed:id=>!!viewed[itemHistoryKeys.get(localID(id))]?.completed,rawTitle:id=>source?.items.find(i=>i.id===localID(id))?.title,
    changes, disabled:library.activeProfile.smartShelves.filter(r => r.enabled === false).map(r=>r.id),
    editRule:rule=>openFilters(rule.kind,route(),rule),
    toggleRule:id=>library.setSmartShelves(library.activeProfile.smartShelves.map(rule=>rule.id===id ? {...rule,enabled:rule.enabled === false} : rule)),
    acknowledge:()=>acknowledgeObservation(observationKey()),
    showAdditions:()=>openPersonalList(uiText("Derniers ajouts"),(changes?.added || []).map(id=>projection?.resolve(id)).filter(Boolean).slice(0,200),openItem),
    async exportBackup() {
      await captureCurrentProfile();
      const blob=new Blob([library.exportBackup()],{type:"application/json"}), url=URL.createObjectURL(blob);
      const a=el("a"); a.href=url; a.download="Dock-IPTV-bibliotheque.json"; document.body.append(a); a.click(); a.remove(); setTimeout(()=>URL.revokeObjectURL(url),1000);
    },
    preview:(text,alias)=>inspectReferences(text,alias,source && sourceScope(),id=>!!(id.startsWith("version-") ? exactVersion(id) : projection?.resolve(id))),
  });
}
function selectionTools() {
  const selection = [...resultSelection.values()], ids = [...resultSelection.keys()];
  const done = async run => { await run(); resultSelection=null; await profileChanged(); };
  const actions = [[uiText("Quitter la sélection"),()=>{resultSelection=null; browse(route());}]];
  if (ids.length) {
    actions.push([uiText("Masquer"),()=>done(()=>library.hideItems(ids))]);
    actions.push([uiText("Ajouter aux favoris"),()=>done(async()=>{
      const keys=await Promise.all(selection.map(keyFor)), added=new Set(keys.filter(key=>!favorites.Favoris.includes(key)));
      const next={...favorites,Favoris:[...favorites.Favoris,...added]};
      if (!storePut("collections",next)) throw Error(uiText("Stockage plein"));
      favorites=next; previousSelectionAction=()=>{
        const restored={...favorites,Favoris:favorites.Favoris.filter(key=>!added.has(key))};
        if (!storePut("collections",restored)) throw Error(uiText("Stockage plein"));
        favorites=restored;
      };
    })]);
    for (const c of library.activeProfile.collections) actions.push([uiText("Ajouter à la collection")+" · "+c.name,()=>done(()=>library.updateCollection(c.id,{itemIDs:[...c.itemIDs,...ids]}))]);
    for (const state of [true,false]) actions.push([uiText(state ? "Marquer comme vu" : "Marquer comme non vu"),()=>done(async()=>{
      previousSelectionAction=await changeWatched(selection.filter(i=>i.kind!=="live"),state);
    })]);
  }
  if (previousSelectionAction || library.canUndo) actions.push([uiText("Annuler la dernière modification"),()=>done(()=>{if(previousSelectionAction){previousSelectionAction(); previousSelectionAction=null;}else library.undo();})]);
  openPersonalList(uiText("%@ sélectionnés",ids.length),[],openItem,actions);
}
function openSource(destination) {
  if (library.activeProfile.isChild) return;
  const d = $("#source-dialog");
  d.dataset.destination = typeof destination === "string" && rooms[destination] ? destination : "accueil";
  d.dataset.editing = "";
  $("#source-result").textContent = "";
  showDialog(d);
  if (tvRemote) d.querySelector('[data-format][aria-pressed="true"]')?.focus();
}
function setSource(next, key, destination = "accueil") {
  refreshJob?.abort();
  stopPreview();
  if (source !== next && playDialog.open) {
    recordPosition(); resumeKey=""; playDialog.close();
  }
  homeRestJob?.abort(); detailJob?.abort(); guideJob?.abort();
  homeDetails.clear(); homeProgrammes.clear(); homeContent=null; currentRows=[];
  source = globalThis.dockWindows ? keepFiches(next) : next;
  sourceKey = key;
  activeQuery=normalizeCatalogQuery(); queryLanguages=[]; metadataCache.clear(); revealedEpisodes.clear(); guideCache.clear(); observeSeriesJob?.abort(); observation = null;
  void rebuildProjection(true);
  indexed = null;
  itemKeys.clear();
  forgetLocales();
  byRoom.clear();
  regionPreferences = next?.filterID ? storeGet("regions." + next.filterID, {}) || {} : {};
  readRoom(destination);
  homeRoom = "direct"; homeKept = null;
  roomHistory = [];
  originRoute = destination;
  history.replaceState(null, "", "#" + destination);
  render();
  prepareIndex();
}
// The list of the source stays on the device between two updates: "mise à jour playlist on doit
// pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12). `listDate` is when it was last read
// at its provider.
let listDate = 0;
const listAge = () => frequencyAge(prefs.listRefresh);
async function keepList(read) {
  // A catalogue of which a part failed is asked for again the next time.
  if (!canSaveSource || read.partial || !await hasSavedSource()) return;
  // A list whose every group came back empty has lost its countries (« ils sont ou les pays ? »,
  // 5/12) : it is not kept either, so the next opening asks the provider again.
  if (read.items?.length && read.items.every(item => !item.group)) return;
  try {
    const { build } = await installedRelease();
    const savedAt = await saveCatalogue({ items: read.items, account: read.account, guideURL:read.guideURL, source: read.filterID, transportOrigin: read.transportOrigin }, build);
    // Over the cap the list is not kept (audit of 0.9.61, finding 8): the Diagnostic says why it
    // is read again at every opening, and the card of the settings must not claim a list stays on
    // the device when none does — the one kept before, if any, still opens.
    if (savedAt === null) {
      recordRestoreCause("liste-trop-grosse");
      if (!await keptCatalogue(build).catch(() => undefined)) listDate = 0;
      return;
    }
    if (savedAt && source === read) listDate = savedAt;
    if (savedAt) markSourceKept();
  } catch (error) { if (error?.storageFault) recordRestoreCause("stockage-illisible"); }
}
// The cause of the last restore that failed, told in Réglages › Diagnostic without any address or
// identifier: the box of David showed the welcome screen and said nothing (« android il m'a
// oublié la liste !!!!! », 5/12). A cause is kept between two openings; a success clears it.
const restoreCauseKey = "flux.restore-cause", hadSourceKey = "flux.had-source";
const restoreCauseLabels = {
  "aucune-liste": () => uiText("aucune liste n’a encore été mémorisée sur cet appareil"),
  "stockage-illisible": () => uiText("le stockage privé de l’application est illisible"),
  "fenetre-ouverte": () => uiText("une fenêtre ouverte bloquait la reprise de la source"),
  "coffre-vide": () => uiText("ni le stockage de la page ni le coffre de l’application n’ont la source"),
  "liste-trop-grosse": () => uiText("la liste est trop grande pour être gardée sur l’appareil ; elle est relue chez le fournisseur à chaque ouverture"),
};
function recordRestoreCause(cause) {
  try { localStorage.setItem(restoreCauseKey, cause); } catch {}
}
function clearRestoreCause() {
  try { localStorage.removeItem(restoreCauseKey); } catch {}
}
function markSourceKept() {
  try { localStorage.setItem(hadSourceKey, "1"); } catch {}
}
function clearHadSource() {
  try { localStorage.removeItem(hadSourceKey); } catch {}
}
function hadSourceOnce() {
  try { return localStorage.getItem(hadSourceKey) === "1"; } catch { return false; }
}
function restoreCause() {
  try { return restoreCauseLabels[localStorage.getItem(restoreCauseKey)]?.() || null; } catch { return null; }
}
// ---- The loading of a list: its panel over the picture of the home screen, and nothing else.
// « si on charge liste on reste fond accueil et pas d’accès à la barre pendant refresh liste »
// (David, 4/12).
let loading = null;
/** Two frames: what was just written on the screen is seen before what follows. */
function painted() {
  return new Promise(resolve => {
    const late = setTimeout(resolve, 200);
    requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(late); resolve(); }));
  });
}
/** The browser's Back stops the loading and stays on its screen, as it closes a list of favourites. */
function holdBrowserBack(back) {
  if (!history.state?.fluxLoading) history.pushState({ fluxLoading: true }, "");
  const popped = () => { if (!history.state?.fluxLoading) back(); };
  window.addEventListener("popstate", popped);
  let freed;
  return () => freed ||= new Promise(resolve => {
    window.removeEventListener("popstate", popped);
    if (!history.state?.fluxLoading) { resolve(); return; }
    const gone = () => { clearTimeout(late); window.removeEventListener("popstate", gone); resolve(); };
    const late = setTimeout(gone, 300);
    window.addEventListener("popstate", gone);
    history.back();
  });
}
/**
 * `stop` is asked by « Annuler » and by Back, once at most; it is for it to end() the loading.
 * finish() shows the last state of the steps, then leaves the panel: what was loaded is installed
 * at once after it. Under a film or a channel, the panel waits for the player to be left.
 */
function openLoading(stop, { plain = false, history: keepsBack = true } = {}) {
  loading?.end();
  const launcher = document.activeElement;
  const dialog = el("dialog", null, "list-loading");
  let asked = false, finishing, freeBack = () => Promise.resolve();
  const askStop = () => {
    if (asked || finishing || loading !== self) return;
    asked = true;
    stop();
  };
  const panel = sourceLoading({ cancel: askStop, plain });
  dialog.setAttribute("aria-label", uiText("Chargement de la liste…"));
  dialog.append(panel.panel);
  dialog.addEventListener("cancel", event => { event.preventDefault(); askStop(); });
  dialog.addEventListener("close", () => {
    askStop();
    // A browser may close it at the second Back whatever it is told, and the kept list is still
    // opening: its panel stays.
    if (loading === self && self.shown) { showDialog(dialog); panel.focus(); }
  });
  // A press beside its keys leaves the remote where it was.
  dialog.addEventListener("mousedown", event => { if (!event.target.closest("button")) event.preventDefault(); });
  function show() {
    if (loading !== self || self.shown) return;
    stopPreview();
    clearTimeout(homeRest);
    homeRestJob?.abort();
    clearCatalogFront();
    showAppearance(prefs, "accueil");
    self.shown = true;
    document.body.classList.add("list-loads");
    document.body.append(dialog);
    showDialog(dialog);
    panel.focus();
    if (keepsBack) freeBack = holdBrowserBack(askStop);
  }
  const self = {
    shown: false,
    stop: askStop,
    report: panel.update,
    show: panel.show,
    finish() {
      return finishing ||= (async () => {
        panel.update({ type: "installed" });
        if (self.shown) await painted();
        await freeBack();
        self.end();
      })();
    },
    end() {
      if (loading !== self) return;
      loading = null;
      playDialog.removeEventListener("close", show);
      if (!self.shown) return;
      void freeBack();
      document.body.classList.remove("list-loads");
      if (dialog.open) dialog.close();
      dialog.remove();
      showAppearance(prefs, ...dressed);
      // Back where it was asked from, unless what was loaded draws the screen anew.
      if (launcher?.isConnected && document.activeElement === document.body) launcher.focus({ preventScroll: true });
    },
  };
  loading = self;
  if (playDialog.open) playDialog.addEventListener("close", show);
  else show();
  return self;
}
const fillSource = bindSourceForm((next, key, remembered) => {
  listDate = Date.now();
  setSource(next, key, $("#source-dialog").dataset.destination || "accueil");
  if (remembered) void keepList(next);
  else void forgetCatalogue();
}, openLoading, globalThis.dockWindows && makeRoom);
// ---- Several sources, as on the Mac: the others wait under the active one (Windows).
/** Those that are not kept on the device last as long as the application is open. */
const sessionSources = new Map();
/** What the row of a source says once it is no longer the one in use. */
const sourceNote = one => ({ label: one.label, type: one.type, account: one.account, filterID: one.filterID,
  totals: Object.fromEntries(Object.values(rooms).filter(room => room.kind).map(room => [room.kind, one.items.filter(item => item.kind === room.kind).length])) });
/** The same of one that is kept but did not open, its provider being out: its form says it. */
const unopenedNote = config => {
  // Its address may hold the identifiers: its host alone is shown, as for the others.
  let host = "";
  try { host = new URL(config.server || config.address).hostname; } catch {}
  return { label: config.name || host || uiText("Playlist locale"),
    type: config.format === "xtream" ? "Xtream Codes" : config.format === "url" ? "URL M3U" : "Fichier M3U" };
};
async function stepAside() {
  if (!source?.filterID) {
    const unopened = await savedSource();
    if (unopened) await setAside(unopenedNote(unopened));
    return;
  }
  if (await hasSavedSource()) await setAside(sourceNote(source));
  else sessionSources.set(crypto.randomUUID(), { note: sourceNote(source), source, key: sourceKey });
}
/** Every source but the active one. */
async function waitingSources() {
  return [...await otherSources(), ...[...sessionSources].map(([id, one]) => ({ id, ...one }))].filter(one => !source?.filterID || one.note?.filterID !== source.filterID);
}
/** Those of the page of the settings: the one that is kept but did not open is there too, to try it again. */
async function listedSources() {
  const unopened = source?.filterID ? undefined : await savedSource().catch(() => undefined);
  return [...unopened ? [{ id: "active", note: unopenedNote(unopened) }] : [], ...await waitingSources()];
}
async function dropSource(id) {
  if (id === "active") { await disconnectSource(); return; }
  const gone = (await waitingSources()).find(one => one.id === id)?.note?.filterID;
  if (!sessionSources.delete(id)) await forgetOther(id);
  if (gone) await forgetFiches(gone);
}
/** A source has just been read: the one it changes goes, the one in use steps aside for another. */
async function makeRoom(next, config) {
  const changed = $("#source-dialog").dataset.editing;
  // One that is kept but did not open steps aside as well: only its own form replaces it.
  const unopened = changed !== "active" && !source?.filterID && await savedSource().catch(() => undefined);
  if (unopened && ["server", "username", "address", "text"].some(field => unopened[field] !== config[field])) await setAside(unopenedNote(unopened));
  for (const one of await waitingSources()) if (one.id === changed || one.note?.filterID === next.filterID) await dropSource(one.id);
  if (changed !== "active" && source?.filterID && source.filterID !== next.filterID) await stepAside();
}
async function useSource(id) {
  if (loading || restoring) return;
  try {
    if (id === "active") { setSource(null, "", route()); await restoreSource(); return; }
    const one = sessionSources.get(id);
    await stepAside();
    sessionSources.delete(id);
    if (one) { listDate = 0; setSource(one.source, one.key, route()); return; }
    if (!await bringBack(id)) return;
    listDate = 0;
    setSource(null, "", route());
    await restoreSource();
  } catch (error) { notice(uiText("Sources"), error.message); }
}
/** The form with what the source was added with. */
async function editSource(id) {
  openSource("reglages");
  const dialog = $("#source-dialog");
  dialog.dataset.editing = id;
  const config = id === "active" ? await savedSource().catch(() => undefined) : (await waitingSources()).find(one => one.id === id)?.config;
  if (config && dialog.open && dialog.dataset.editing === id) fillSource(config);
}
async function disconnectSource() {
  try {
    if (globalThis.dockWindows && source?.filterID) await forgetFiches(source.filterID);
    await forgetSource();
    await forgetCatalogue();
    // « Déconnecter la source » vide les deux : le stockage de la page et le coffre de l'application.
    vaultForgetSource();
    forgetAndroidHTTP();
    clearRestoreCause();
    clearHadSource();
    listDate = 0;
    const there = globalThis.dockWindows && route() === "reglages";
    setSource(null, "", there ? "reglages" : undefined);
    // As on the Mac, the first of those that remain takes its place.
    const next = globalThis.dockWindows && (await waitingSources())[0];
    if (next) await useSource(next.id);
  } catch (error) { notice(uiText("Déconnecter la source"), error.message); }
}

function listDay(time) {
  return new Intl.DateTimeFormat(interfaceLocale, { dateStyle: "medium", timeStyle: "short" }).format(new Date(time));
}
let restoring = false;
async function restoreSource() {
  if (source || restoring) return;
  const blocking = document.querySelector("dialog[open]");
  if (blocking) {
    // The restore waits for the window that stands in its way instead of never coming back
    // (David, 5/12). The cause is written down, without an identifier.
    recordRestoreCause("fenetre-ouverte");
    blocking.addEventListener("close", () => { if (!source && !restoring) void restoreSource(); }, { once: true });
    return;
  }
  restoring = true;
  const job = new AbortController();
  let due = false, askAgain = false;
  // The list kept from the last time loads in the middle of the screen, and the application stays
  // on its home screen (David, 1/12). Its provider is asked again when it is due, and only then are
  // there steps to show.
  const sync = openLoading(() => {
    job.abort();
    // What was kept comes back as it was, even when it was not known yet whether its provider was
    // to be asked; without it there is the home screen and its bar.
    sync.show(true, true);
  }, { plain: true, history: false });
  $("#remember-source").checked = true;
  try {
    let config = await savedSource();
    if (!config) {
      // The data of the page may have been evicted at once; the application of Android kept the
      // source in its private file, and what the vault gives is written back to the page.
      const fromVault = vaultReadSource();
      if (fromVault) {
        try { await saveSource(fromVault); } catch {}
        config = fromVault;
      }
    }
    if (!config) { recordRestoreCause("coffre-vide"); return; }
    // The vault receives the source the page kept, when no earlier version put one there (David, 5/12).
    vaultMirrorSource(config);
    // The list kept on the device opens at once; its provider is asked again when it is older
    // than its user chose, and a provider that does not answer leaves the kept list in place.
    let held = await installedRelease().then(release => keptCatalogue(release.build)).catch(() => undefined);
    const ask = () => { if (!due && !job.signal.aborted) { due = true; sync.show(false); } };
    // A kept list that cannot be used here is read again: it has its steps too.
    const report = event => { if (event.type === "account" || event.type === "list") ask(); sync.report(event); };
    const launch = prefs.listRefresh === "launch";
    // « À chaque démarrage » (David, 7/12) : the kept list opens at once, and its provider is
    // asked after it, in the background — never steps at a launch.
    if (!launch && (!held || Date.now() - held.savedAt >= listAge() || held.savedAt > Date.now() + 60000)) ask();
    // When the list is due, avoid keeping two full inventories in the WebView.
    // The old one is only needed if the update fails or is cancelled.
    const readKept = () => held?.read().catch(() => undefined);
    let kept = due ? undefined : await readKept();
    if (!due && !kept) ask();
    let opened, missed;
    if (due && !job.signal.aborted) {
      try { opened = await openPlaylist(config, job.signal, undefined, report); }
      catch (error) {
        missed = error;
      }
    }
    if (due && (!opened || job.signal.aborted)) kept = await readKept();
    held = undefined;
    if (!opened && !job.signal.aborted) {
      if (missed && !kept) throw missed;
      try { opened = await openPlaylist(config, job.signal, undefined, report, kept, !!missed); }
      catch (error) { if (!job.signal.aborted) throw missed || error; }
    }
    if (job.signal.aborted) {
      if (!kept) return;
      missed = undefined;
      opened = await openPlaylist(config, new AbortController().signal, undefined, undefined, kept, true);
    }
    if (!opened.kept) await sync.finish();
    if (source) return;
    sync.end();
    listDate = opened.kept ? kept.savedAt : Date.now();
    setSource(opened.source, opened.key, route());
    clearRestoreCause();
    if (!opened.kept) void keepList(opened.source);
    else if (missed) notice(uiText("Mise à jour de la liste"), uiText("La liste n’a pas pu être mise à jour : %@ Dock IPTV montre celle du %@.", missed.message, listDay(kept.savedAt)));
    askAgain = launch && opened.kept;
  } catch (error) {
    sync.end();
    if (!job.signal.aborted) {
      if (error?.storageFault) recordRestoreCause("stockage-illisible");
      restoreFailed(error);
    }
  } finally { sync.end(); restoring = false; }
  // Only once the restore is over: a check made during it withdraws at once.
  if (askAgain) void silentListRefresh(true);
}
function restoreFailed(error) {
  const dialog = el("dialog", "", "sheet compact restore-source");
  dialog.setAttribute("aria-label", uiText("Ouverture de la source…"));
  dialog.addEventListener("close", () => dialog.remove(), { once: true });
  const status = el("p", error.message);
  status.setAttribute("role", "status");
  const retry = namedButton(uiText("Réessayer"), () => { dialog.close(); void restoreSource(); }, "refresh");
  dialog.append(status, retry, namedButton(uiText("Charger une liste"), () => {
    dialog.close(); openSource();
  }, "plusbox"), namedButton(uiText("Déconnecter la source"), () => { dialog.close(); void disconnectSource(); }, "power"));
  document.body.append(dialog);
  showDialog(dialog);
  retry.focus();
}

function demo() {
  setSource(sample(), "demo");
}
async function refresh() {
  if (!source || loading) return;
  const old = source;
  if (!old.refresh) {
    render();
    return;
  }
  refreshJob?.abort();
  const job = (refreshJob = new AbortController());
  // « Actualiser », « Mettre à jour maintenant » or « Actualiser la source »: back on that key.
  const asked = sameKey();
  const sync = openLoading(() => { job.abort(); sync.end(); });
  try {
    const data = await old.refresh(job.signal, sync.report, old.items);
    if (source !== old || job.signal.aborted) return;
    if (!data.items?.length) throw new Error();
    await sync.finish();
    if (source !== old || job.signal.aborted) return;
    if (!data.programmes) { delete old.programmes; delete old.guideURL; }
    Object.assign(old, data);
    if (globalThis.dockWindows) keepFiches(old);
    old.partial = !!data.partial;
    void rebuildProjection(true, true);
    // A part that did not answer is asked for again at the next check.
    if (!data.partial) listDate = Date.now();
    void keepList(old);
    render(false, asked);
  } catch (error) {
    sync.end();
    if (!job.signal.aborted)
      notice(
        uiText("Actualiser"),
        error?.status === 521 ? error.message + " " + uiText("La source précédente reste disponible.") :
          uiText("Impossible de mettre à jour le catalogue. La source précédente reste disponible."),
      );
  } finally { sync.end(); }
}
// « la liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque demarage,
// on doit pouvoir choisir ça et ça doit fonctionner » (David, 7/12) : the provider of the source
// on screen is asked again in the background when its kept list is due — at a launch, at a return
// to the front, every hour. The list on screen stays usable; the new one replaces it when it is
// ready, without losing the place, the focus, a video or a screen. A video on screen is never
// interrupted: the check waits for its end.
let listRefreshing = false;
async function silentListRefresh(atLaunch = false) {
  if (!source || loading || restoring || listRefreshing || !source.refresh || !listDate) return;
  // Never while the page is hidden or a video plays: the next check comes back to it.
  if (!atLaunch && (document.visibilityState !== "visible" || nowPlaying)) return;
  const due = atLaunch ? isDue(listDate, prefs.listRefresh) : isDueWhileOpen(listDate, prefs.listRefresh);
  if (!due) return;
  const old = source;
  listRefreshing = true;
  const job = new AbortController();
  try {
    const data = await old.refresh(job.signal, undefined, old.items);
    if (source !== old || job.signal.aborted) return;
    // Half an answer, in the background: the list on screen stays, and the next check asks again.
    if (!data.items?.length || data.partial) return;
    if (!data.programmes) { delete old.programmes; delete old.guideURL; }
    Object.assign(old, data);
    if (globalThis.dockWindows) keepFiches(old);
    old.partial = !!data.partial;
    listDate = Date.now();
    void keepList(old);
    // It draws the screen itself, once, when the new catalogue is ready.
    await rebuildProjection(true, true);
  } catch {
    // In the background: the list on screen stays usable, and its provider answers at the next check.
  } finally {
    listRefreshing = false;
  }
}
function pinnedKeys() {
  return readSections().flatMap((section) => section.keys);
}
function savedKeys(name) {
  if (name.startsWith("dock:")) {
    if (globalThis.dockWindows) return keysUnder(whole(readSections()), name.slice(5));
    return readSections().find((section) => section.id === name.slice(5))?.keys ?? [];
  }
  return name === "Favoris"
    ? [...new Set([...favorites.Favoris, ...pinnedKeys()])]
    : favorites[name] || [];
}
function updateStars() {
  const kept = new Set([...Object.values(favorites).flat(), ...pinnedKeys()]);
  for (const element of document.querySelectorAll("[data-favorite-key]")) {
    const on = kept.has(element.dataset.favoriteKey);
    element.classList.toggle("is-favorite", on);
    if (element.classList.contains("favorite-control")) {
      renameKey(element, on ? uiText("Dans les favoris") : uiText("Favoris"));
    }
  }
}
async function addGeneralFavorite(item) {
  if (!permitted(item)) return;
  const origin = source;
  const key = item.seriesKey || await keyFor(item);
  if (!origin || source !== origin) return;
  if (!favorites.Favoris.includes(key)) {
    favorites.Favoris.push(key);
    if (!keptOrTold(storePut("collections", favorites))) { favorites.Favoris.pop(); return; }
  }
  updateStars();
  const status = document.getElementById("quick-favorite-status") || el("div", null, "favorite-feedback");
  status.id = "quick-favorite-status";
  status.setAttribute("role", "status");
  (frontDialog() || document.body).append(status);
  status.textContent = uiText("Ajouté aux favoris");
  clearTimeout(favoriteStatusTimer);
  favoriteStatusTimer = setTimeout(() => status.remove(), 1500);
}
let favoriteStatusTimer;
function filmFavorite(item) {
  const action = namedButton(uiText("Favoris"), () => openCollection(item), "star", "favorite-control");
  if (globalThis.dockWindows) { const hollow = icon("staroutline"); hollow.classList.add("hollow"); action.prepend(hollow); }
  keyFor(item).then((key) => { action.dataset.favoriteKey = key; updateStars(); });
  return onHold(action, () => addGeneralFavorite(item));
}
async function openCollection(item) {
  clearCatalogFront();
  stopPreview();
  const dialog = $("#lists-dialog"), box = $("#lists-body");
  if (dialog.open) return;
  const title = el("h2", uiText("Favoris, listes et dock"));
  title.id = "lists-title";
  box.replaceChildren(title, el("p", item.title));
  const launcher = document.activeElement;
  const origin = source, path = route();
  let changed = false;
  showDialog(dialog);

  // The browser's Back button closes only this panel, including over a film sheet.
  if (!history.state?.fluxCollection) history.pushState({ fluxCollection: true }, "");
  const browserBack = () => { if (!history.state?.fluxCollection) dialog.close(); };
  window.addEventListener("popstate", browserBack);
  dialog.addEventListener("close", async () => {
    window.removeEventListener("popstate", browserBack);
    if (history.state?.fluxCollection) history.back();
    if (source !== origin || route() !== path || dialog.open) return;
    if (changed) {
      drawDock(true);
      if (homeShelf) void readHome();
      if (rooms[path]?.kind || path === "favoris" || path === "recherche") await browse(path);
    }
    const originalTile = launcher?.closest(".media-item");
    const replacement = originalTile
      ? Array.from(main.querySelectorAll(".media-item")).find(node => node.dataset.favoriteKey === originalTile.dataset.favoriteKey)
      : launcher?.closest(".dock-item") && Array.from(dock.querySelectorAll(".dock-item")).find(node => node.getAttribute("aria-label") === launcher.getAttribute("aria-label"));
    const target = launcher?.isConnected ? launcher : replacement || roomEntry();
    const modal = Array.from(document.querySelectorAll("dialog[open]")).at(-1);
    if (!modal || modal.contains(target)) target?.focus({ preventScroll: true });
  }, { once: true });

  const key = await keyFor(item);
  if (!dialog.open || title.parentNode !== box || origin !== source) return;
  const pinned = el("p", null, "pinned-info"), error = el("p");
  error.setAttribute("role", "alert");
  function updatePinned() {
    const sections = globalThis.dockWindows ? whole(readSections()) : readSections();
    const names = sections.filter(section => section.keys.includes(key)).map(section => globalThis.dockWindows ? folderPath(sections, section.id) : section.name);
    pinned.hidden = !names.length;
    pinned.textContent = names.length ? uiText("En favori dans le dock · %@", names.join(", ")) : "";
  }
  updatePinned();
  box.append(pinned);
  const listRows = el("div"), dockRows = el("div");
  function written(ok) {
    error.hidden = ok;
    error.textContent = ok ? "" : uiText("Impossible d’enregistrer sur cet appareil.");
    if (ok) { changed = true; updateStars(); updatePinned(); }
    return ok;
  }
  function toggleRow(container, label, symbol, selected, save) {
    // On the Mac a circle says what is held, and the kind of the list stands at the end.
    const sign = on => globalThis.dockWindows ? on ? "checkedfull" : "circle" : on ? "check" : symbol;
    const row = button(label, () => {
      const next = row.getAttribute("aria-pressed") !== "true";
      if (save(next)) {
        row.setAttribute("aria-pressed", String(next));
        row.firstChild.replaceWith(icon(sign(next)));
      }
    }, sign(selected), "assign-row");
    row.setAttribute("aria-pressed", String(selected));
    if (globalThis.dockWindows && (symbol !== "star" || label === uiText("Favoris"))) row.append(icon(symbol));
    container.append(row);
    return row;
  }
  function listChoice(name, selected) {
    return toggleRow(listRows, name === "Favoris" ? uiText(name) : name, "star", selected, on => {
      const lists = storeGet("collections", favorites);
      const members = new Set(lists[name]);
      if (on) members.add(key); else members.delete(key);
      const updated = { ...lists, [name]: [...members] };
      if (!storePut("collections", updated)) return written(false);
      favorites = updated;
      return written(true);
    });
  }
  function dockChoice(section) {
    const windows = globalThis.dockWindows;
    return toggleRow(dockRows, windows ? folderPath(whole(readSections()), section.id) : section.name, windows ? folderSign(section) : section.folder ? "folder" : "layout", section.keys.includes(key), on => {
      const sections = readSections(), current = sections.find(s => s.id === section.id);
      if (!current) return written(false);
      const members = new Set(current.keys);
      if (on) members.add(key); else members.delete(key);
      current.keys = [...members];
      return written(saveSections(sections));
    });
  }
  function createAction(label, symbol, placeholder, limit, create, before) {
    const add = button(uiText(label), () => {
      box.querySelectorAll("form,.dock-parent").forEach(node => node.remove());
      const form = el("form", null, "inline"), input = el("input"), above = before?.();
      input.required = true;
      input.maxLength = limit;
      input.placeholder = uiText(placeholder);
      input.setAttribute("aria-label", input.placeholder);
      input.oninput = () => input.setCustomValidity("");
      form.append(input, renameKey(el("button", null, "sign-key"), uiText("Créer"), "check"));
      form.onsubmit = event => {
        event.preventDefault();
        const name = input.value.trim();
        const row = name && create(name);
        if (row) { above?.remove(); form.remove(); row.focus(); }
        else if (error.hidden) {
          input.setCustomValidity(uiText("Choisissez un autre nom."));
          input.reportValidity();
        }
      };
      add.after(...above ? [above, form] : [form]);
      input.focus();
    }, symbol, "assign-row");
    return add;
  }
  for (const [name, members] of Object.entries(favorites)) listChoice(name, members.includes(key));
  const createList = createAction("Créer une nouvelle liste", "plus", "Nom de la liste", 45, name => {
    const lists = storeGet("collections", favorites);
    if (Object.hasOwn(lists, name) || ["__proto__", "constructor", "prototype"].includes(name)) return;
    const updated = { ...lists, [name]: [key] };
    if (!storePut("collections", updated)) return written(false);
    favorites = updated;
    written(true);
    return listChoice(name, true);
  });
  for (const section of globalThis.dockWindows ? treeOf(whole(readSections())).map(one => one.section) : readSections()) dockChoice(section);
  // Where a new folder goes: the bar, or a folder that is not too deep, one press from one to the next.
  let parent = "";
  function parentRow() {
    const sections = whole(readSections());
    const places = ["", ...treeOf(sections).filter(one => isFolder(one.section) && one.depth + 1 < folderDepth).map(one => one.section.id)];
    parent = "";
    if (places.length < 2) return null;
    const row = button("", () => { parent = places[(places.indexOf(parent) + 1) % places.length]; tell(); }, "movein", "assign-row dock-parent");
    const tell = () => {
      const label = uiText("Dans : %@", parent ? folderPath(sections, parent) : uiText("Le dock"));
      row.replaceChildren(icon("movein"), label, icon(parent ? "folderfull" : "dockbar"));
    };
    tell();
    return row;
  }
  function createDock(folder) {
    return createAction(folder ? "Créer un dossier du dock" : "Créer une section du dock",
      folder ? "folder" : "plus", folder ? "Nom du dossier" : "Nom de la section", 40, name => {
        const sections = readSections();
        if (globalThis.dockWindows) {
          const id = crypto.randomUUID(), next = createFolder(whole(sections), id, name, folder ? parent : "", [key]);
          if (!next) return;
          if (!folder) sectionOf(next, id).folder = false;
          return written(saveSections(next)) ? dockChoice(sectionOf(next, id)) : undefined;
        }
        if (name.includes("/") || sections.some(s => s.name.localeCompare(name, "fr", { sensitivity: "base" }) === 0)) return;
        const id = crypto.randomUUID?.() ?? Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, "0")).join("");
        const section = { id, name, folder, keys: [key] };
        if (written(saveSections([...sections, section]))) return dockChoice(section);
      }, globalThis.dockWindows && folder ? parentRow : undefined);
  }
  error.hidden = true;
  const forget = globalThis.dockWindows && recent.some(isRecent(key)) ? [button(uiText("Retirer des récents du dock"), event => {
    if (!written(dropRecent(key))) return;
    event.currentTarget.remove();
    (dockRows.querySelector("button") || listRows.querySelector("button"))?.focus();
  }, "minuscircle", "assign-row forget-recent")] : [];
  box.append(el("small", uiText("Listes"), "eyebrow"), listRows, createList,
    el("small", uiText("Dock"), "eyebrow"), dockRows, ...forget, createDock(false), createDock(true), error);
  const keys = [namedButton(uiText("Options du titre"),()=>{dialog.close(); itemTools(item)},"ellipsis")];
  if (globalThis.dockWindows && launcher?.closest(".media-grid")) {
    keys.push(namedButton(uiText("Affichage"),()=>{dialog.close(); showDisplay?.();},"grid","catalog-presentation"));
    if (!library.activeProfile.isChild) keys.push(namedButton(uiText("Sélection multiple"),()=>{dialog.close(); selectSeveral?.();},"list"));
  }
  if (globalThis.dockWindows) {
    const row = el("div", null, "title-keys");
    row.append(...keys);
    pinned.after(row);
  } else box.append(...keys);
  listRows.querySelector("button")?.focus();
}

$("#lists-dialog").addEventListener("click", event => {
  const dialog = event.currentTarget;
  if (event.target !== dialog) return;
  const rect = dialog.getBoundingClientRect();
  if (event.clientX < rect.left || event.clientX >= rect.right ||
      event.clientY < rect.top || event.clientY >= rect.bottom) dialog.close();
});
function leaveScreen() {
  const current = route();
  while (roomHistory.length && roomHistory.at(-1) === current) roomHistory.pop();
  const prior = previousRoom(roomHistory, current);
  if (prior) {
    history.back();
    return;
  }
  location.hash = "accueil";
}
/** The dialog in front is the one that holds the remote: the profiles opened over the sheet of a
    film come before it in the page, and Back closed the sheet behind them. */
const frontDialog = () => document.activeElement?.closest?.("dialog[open]") ||
  [...document.querySelectorAll("dialog[open]")].at(-1);
function goBack() {
  const opened = frontDialog();
  if (opened?.classList.contains("list-loading")) {
    loading?.stop();
    return;
  }
  if (opened) {
    if (opened.exitRegionSearch?.() || opened.stepBack?.()) return;
    opened.close();
    return;
  }
  if (document.body.classList.contains("remote-dock-open")) {
    const origin = remoteDockOrigin;
    document.body.classList.remove("remote-dock-open"); remoteDockOrigin = null;
    if (origin?.isConnected) origin.focus(); else roomEntry()?.focus();
    return;
  }
  if (globalThis.dockWindows) {
    if (deskBack()) return;
  } else if (
    prefs.back === "bar" && prefs.dock === "on" &&
    !dock.contains(document.activeElement) &&
    route() !== "accueil"
  ) {
    const target = preferredDockItem();
    if (target) { target.focus(); return; }
  }
  leaveScreen();
}
/** What Back does first inside a catalogue, as on the Mac: from its grid, the key of the bar; or the
    plan of the screen. False where it leaves at once. */
function deskBack() {
  const held = document.activeElement, stage = main.querySelector(".catalog .grid-stage");
  if (!stage || dock.contains(held)) return false;
  if (prefs.back === "bar") {
    const key = stage.contains(held) && main.querySelector(".screen-navigation button");
    key && key.focus();
    return Boolean(key);
  }
  if (prefs.back !== "plan") return false;
  const parts = { top: main.querySelector(".catalog-top"), column: main.querySelector(".sidebar"), content: stage, dock: prefs.dock === "on" && (dock.querySelector(".bar-face") || dock) };
  const zones = Object.fromEntries(Object.entries(parts).filter(([, node]) => node && node.getClientRects().length));
  if (Object.keys(zones).length < 2) return false;
  showZones({ zones, dock: prefs.dockPosition, backLabel: backLabel(), leave: leaveScreen,
    current: held?.closest?.(".screen-navigation") ? "top" : Object.keys(zones).find(name => zones[name].contains(held)),
    enter: name => ({ top: () => main.querySelector(".catalog-search input"), column: () => main.querySelector(".sidebar .side-row.selected") || main.querySelector(".sidebar .side-row"),
      content: roomEntry, dock: preferredDockItem })[name]()?.focus() });
  return true;
}
function clock() {
  const now = new Date(),
    fmt = (opts) => new Intl.DateTimeFormat(interfaceLocale, opts).format(now);
  $("#clock").replaceChildren(
    document.createTextNode(
      fmt({ weekday: "long", day: "numeric", month: "long" }) + " ",
    ),
    el("b", fmt({ hour: "2-digit", minute: "2-digit" })),
  );
}
function describeHome(room) {
  const r = rooms[room];
  if (r.kind) {
    const held = count(r.kind);
    if (held === null) return uiText("Chargement du catalogue…");
    return room === "direct"
      ? textCount(held, "chaîne en direct", "chaînes en direct")
      : textCount(held, r.one, r.many);
  }
  if (room === "recherche")
    return (
      uiText({ live: "Rechercher une chaîne", series: "Rechercher une série", movie: "Rechercher un film" }[activeKind()])
    );
  if (room === "favoris")
    return (
      textCount(Object.keys(favorites).length, "liste", "listes") +
      " · " +
      textCount(new Set([...Object.values(favorites).flat(), ...pinnedKeys()]).size, "titre", "titres")
    );
  return uiText("Sources, interface, dock et lecture");
}
function pickHome(room, initial = false) {
  if (!rooms[room]) return;
  homeRoom = room;
  homeKept = null;
  if (!source || route() !== "accueil" || !$("#room-title")) return;
  dress(initial && !globalThis.dockWindows ? "accueil" : room);
  sayPlace();
  if (homeShelf) showHomeShelf();
}
/** An icon that the user keeps in the bar: what was watched last, or what its folder holds, stands
    above it in large (David, 14/12). */
function pickKept(kept) {
  if (!source || route() !== "accueil" || !$("#room-title")) return;
  homeKept = kept;
  if (kept.item) homeShelf?.aim(kept.place, kept.item.id);
  dress(homeLook());
  sayPlace();
  if (homeShelf) showHomeShelf();
}
const homeLook = () => !homeKept ? homeRoom
  // On Windows the home screen keeps its own picture behind them, as the Mac does.
  : globalThis.dockWindows && planOf(prefs, "accueil").mode !== "automatic" ? "accueil"
  : homeKept.item ? Object.keys(rooms).find(name => rooms[name].kind === homeKept.item.kind) || homeRoom : "favoris";
function sayPlace() {
  if (!homeKept) { sayHome(rooms[homeRoom].title, describeHome(homeRoom)); return; }
  const { item, place, name, items, count, section, progress } = homeKept;
  if (place === "more") {
    sayHome(uiText("Autres raccourcis"), uiText(count === 1 ? "%@ raccourci de plus" : "%@ raccourcis de plus", count));
  } else if (!item) {
    sayHome(name, uiText("Dossier du dock · %@", textCount(items.length, "titre", "titres")));
  } else if (place === "resume") {
    sayHome(item.title, seenSoFar(progress));
  } else {
    const kind = uiText({ live: "Chaîne en direct", movie: "Film", series: "Série" }[item.kind]);
    sayHome(item.title, uiText("%@ · %@", kind, place.startsWith("recents-") ? uiText("vu récemment") : section === "Raccourcis" ? uiText(section) : section));
  }
}
const seenSoFar = progress => uiText("Reprendre · %lld %% vus").replace("%lld", Math.round((progress || 0) * 100)).replace("%%", "%");
/** The icon of that place in the bar, drawn again meanwhile: the same one, or another of its place. */
const keptIcon = () => homeKept && route() === "accueil"
  ? [...dock.children].find(item => item.kept?.id === homeKept.id) || [...dock.children].find(item => item.kept?.place === homeKept.place) : null;
/** The bar was drawn again under the shelf of one of its icons; `last`: with all that it keeps. */
function followKept(last) {
  if (!homeKept) return;
  const icon = keptIcon();
  if (icon) { homeKept = icon.kept; if (homeShelf) showHomeShelf(); } else if (last) pickHome(homeRoom);
}
function highlightDock(target) {
  if (globalThis.dockBar) { globalThis.dockBar.refresh(); return; }
  const items = [...dock.querySelectorAll(".dock-item")];
  const home = route() === "accueil" || document.body.classList.contains("is-welcome");
  const selected = target || items.find(item => item === document.activeElement) ||
    (!globalThis.dockWindows && home && source && !document.querySelector("dialog[open]") && (keptIcon() || items.find(item => item.dataset.room === homeRoom)));
  const index = items.indexOf(selected);
  // Fluide has no magnifier: the dock keeps its size and the tile under the remote wears a ring.
  const zoom = fluid() ? 0 : {off: 0, light: 1, normal: 1.55, strong: 2.1, maximum: 2.7}[prefs.magnify] ?? 1.55;
  const strength = zoom * (home ? 0.36 : 0.42);
  items.forEach((item, i) => {
    const distance = index < 0 ? 1 : Math.min(Math.abs(i - index) / 2.2, 1);
    const scale = (1 + strength * (1 + Math.cos(Math.PI * distance)) / 2).toFixed(4);
    if (item.style.getPropertyValue("--dock-scale") !== scale) item.style.setProperty("--dock-scale", scale);
    item.classList.toggle("magnified", item === selected);
  });
}
function pointDock(item) {
  if (item?.dataset.room) pickHome(item.dataset.room);
  else if (item?.kept) pickKept(item.kept);
  highlightDock(item);
}
// A stationary pointer can cross a tile boundary when keyboard focus resizes the dock.
dock.addEventListener("pointermove", e => {
  if (e.pointerType === "touch" || globalThis.dockBar) return;
  const item = e.target.closest(".dock-item");
  if (item && !item.classList.contains("magnified")) pointDock(item);
});
dock.addEventListener("focusin", e => pointDock(e.target.closest(".dock-item")));
dock.addEventListener("pointerleave", () => highlightDock(dock.querySelector(".dock-item" + focusSelector)));
dock.addEventListener("focusout", e => {
  if (!dock.contains(e.relatedTarget)) highlightDock();
});
let dockRevision = 0;
let disposeDockLayout;
/** What the remote holds in the dock, by its name. A dock drawn again gives it back: a room at
    once, a shortcut when the list that names it is read; its room stands in for it meanwhile. */
let dockHeld = null;
const dockName = item => item.dataset.room || item.getAttribute("aria-label");
function holdDock() {
  const item = document.activeElement?.closest("#dock .dock-item");
  if (!item || !tvRemote && !item.matches(focusSelector)) dockHeld = null;
  else if (item !== dockHeld?.stand) dockHeld = { name: dockName(item) };
}
function giveDockBack(last) {
  const active = document.activeElement;
  if (!dockHeld || active !== document.body && active !== dockHeld.stand) { dockHeld = null; return; }
  const own = [...dock.children].find(item => dockName(item) === dockHeld.name);
  (dockHeld.stand = own || preferredDockItem())?.focus({ preventScroll: true });
  if (own || last) dockHeld = null;
}
/** A title, with the episodes of a series, leaves what was watched last. */
const isRecent = key => one => one === key || viewed[one]?.seriesKey === key;
function dropRecent(key) {
  recent = recent.filter(one => !isRecent(key)(one));
  return storePut("recents", recent);
}
/** What the menu and the gestures of the Windows dock change (windows-dock.mjs). */
const dockDesk = {
  prefs: () => prefs, save: savePref, recentCount: dockRecentCount, hover: pointDock,
  theme: () => document.body.dataset.dockTheme || "glass",
  setTheme(theme) {
    // A screen with a theme of its own keeps it apart from the others.
    const own = "theme_" + (route() === "accueil" ? "accueil" : dressed[0]), alone = prefs[own] && prefs[own] !== "follow";
    savePref(alone ? own : "theme_all", theme);
    dress(...dressed);
  },
  orderRooms(order) {
    savePref("dockOrder", order);
    if (route() === "reglages" && section === "Dock") render();
  },
  orderKeys: (id, keys) => changeSection(id, entry => { entry.keys = [...keys, ...entry.keys.filter(key => !keys.includes(key))]; }),
  setSymbol: (id, symbol) => changeSection(id, entry => { if (symbol) entry.symbol = symbol; else delete entry.symbol; }),
  remove(tile) {
    if (tile.kind === "shortcut") { changeSection(tile.section.id, entry => { entry.keys = entry.keys.filter(key => key !== tile.key); }); return; }
    if (tile.kind === "stack") { setStack(tile.section.id, false); if (["favoris", "reglages"].includes(route())) render(); return; }
    dropRecent(tile.key);
    drawDock(true);
  },
  settings() {
    section = "Dock";
    if (route() === "reglages") render(); else location.hash = "reglages";
  },
};
/** The lists that stand in the dock as folders (Windows, as on the Mac): those of favourites once they are
    put there, the libraries that fill themselves as the settings say, and the personal ones unless
    they were taken out of it. `id`: « personal » folders keep their own, the others say what they are. */
function inDock(id) {
  if (autoShelf(id)) return autoPlace(prefs, autoShelf(id)) === "dock";
  return id.startsWith("list:") ? storeGet("dockStacks", []).includes(id) : !storeGet("dockHidden", []).includes(id);
}
function setStack(id, shown) {
  if (autoShelf(id)) { savePref("auto_" + autoShelf(id).name, shown ? "dock" : "lists"); return; }
  const list = id.startsWith("list:"), key = list ? "dockStacks" : "dockHidden", kept = storeGet(key, []).filter(one => one !== id);
  storePut(key, shown === list ? [...kept, id] : kept);
  drawDock(true);
}
/** What fills one of those libraries. */
const autoRows = (shelf, index) => historyRows(shelf.kind, index, recent, viewed, shelf.unfinished, autoCount(prefs));
function stackRows(id, index) {
  if (autoShelf(id)) return autoRows(autoShelf(id), index);
  const { kind, name } = stackOf(id.slice(5));
  return savedKeys(name).map(key => index.get(key)).filter(item => item?.kind === kind)
    .sort((a, b) => a.title.localeCompare(b.title, interfaceLocale, { numeric: true }));
}
/** Those of the dock, in the order of the Mac: the lists, then the libraries that fill themselves. */
function stacks() {
  if (!globalThis.dockWindows || !source) return [];
  return [...storeGet("dockStacks", []).filter(id => Object.hasOwn(favorites, stackOf(id.slice(5)).name)).map(id => ({ id, kind: stackOf(id.slice(5)).kind, name: stackOf(id.slice(5)).name, sign: "star" })),
    ...autoShelves.filter(shelf => inDock("auto:" + shelf.name)).map(shelf => ({ id: "auto:" + shelf.name, kind: shelf.kind, name: uiText(shelf.title), sign: shelf.sign, auto: true }))];
}
const folderPath = (sections, id) => pathTo(sections, id).map(one => one.id === "shortcuts" && one.name === "Raccourcis" ? uiText("Raccourcis") : one.name).join(" › ");
const folderSign = section => isFolder(section) ? folderIcon(section.symbol)?.[1] || "folderfull" : "dockbar";
/** A list that has just another name, at its place, in the dock as well. */
function renameList(name, next) {
  if (!next || next.length > 45 || ["__proto__", "constructor", "prototype"].includes(next) || /^(auto:|dock:|personal:|:)/.test(next) ||
      Object.keys(favorites).some(other => other !== name && other.localeCompare(next, "fr", { sensitivity: "base" }) === 0)) return false;
  const lists = Object.fromEntries(Object.entries(favorites).map(([one, keys]) => [one === name ? next : one, keys]));
  if (!keptOrTold(storePut("collections", lists))) return false;
  favorites = lists;
  storePut("dockStacks", storeGet("dockStacks", []).map(id => stackOf(id.slice(5)).name === name ? "list:" + stackID(stackOf(id.slice(5)).kind, next) : id));
  drawDock(true);
  return true;
}
function deleteList(name) {
  const { [name]: _gone, ...lists } = favorites;
  if (name === "Favoris" || !keptOrTold(storePut("collections", lists))) return false;
  favorites = lists;
  storePut("dockStacks", storeGet("dockStacks", []).filter(id => stackOf(id.slice(5)).name !== name));
  updateStars(); drawDock(true);
  return true;
}
function changeSection(id, change) {
  const sections = readSections(), entry = sections.find(one => one.id === id);
  if (!entry) return;
  change(entry);
  saveSections(sections);
  drawDock(true);
}
/** `held`: the same screen draws it again. A screen that opens gives the remote its own place. */
async function drawDock(held = false) {
  const revision = ++dockRevision;
  const path = route();
  if (held) holdDock(); else dockHeld = null;
  disposeDockLayout?.();
  dock.replaceChildren();
  for (const k of dockOrder(prefs.dockOrder)) {
    const r = rooms[k];
    const a = el("a", null, "dock-item");
    a.href = "#" + k;
    a.draggable = true;
    const dragType = "application/x-flux-dock";
    a.ondragstart = event => {
      event.dataTransfer.setData(dragType, k);
      event.dataTransfer.effectAllowed = "move";
    };
    a.ondragover = event => {
      if (event.dataTransfer.types.includes(dragType)) event.preventDefault();
    };
    a.ondrop = event => {
      const from = event.dataTransfer.getData(dragType), order = dockOrder(prefs.dockOrder);
      if (!order.includes(from) || from === k) return;
      event.preventDefault();
      const target = order.indexOf(k);
      order.splice(order.indexOf(from), 1);
      order.splice(target, 0, from);
      savePref("dockOrder", order);
      if (route() === "reglages" && section === "Dock") render();
    };
    a.dataset.room = k;
    if (!source && k !== "reglages") {
      a.addEventListener("click", event => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        pointDock(a);
        openSource(k);
      });
    }
    a.setAttribute("aria-label", uiText(r.label));
    if (k === path || globalThis.dockWindows && !source && path === "accueil" && k === "direct")
      a.setAttribute("aria-current", "page");
    const tile = el("span", null, "dock-tile");
    tile.append(icon(r.icon));
    a.append(tile, el("span", uiText(r.label), "dock-label"));
    dock.append(a);
  }
  const roomButtons = [...dock.children];
  function install(sections, items) {
    disposeDockLayout?.();
    disposeDockLayout = renderSections(dock, roomButtons, sections, items, openItem, openCollection, (folder) => {
      // "Voir dans Favoris": the folder among the favourites, on the detail
      // of what it keeps (David, 6/12: no more « Gérer le dossier » there).
      const kind = folder.kind || folder.keys.map(key => items.get(key)).find(Boolean)?.kind;
      activeScope = Object.keys(rooms).find(key => rooms[key].kind === kind) ?? activeScope;
      sublist = folder.sublist ?? (folder.personal ? "personal:" : "dock:") + folder.id;
      byRoom.set("favoris",{sublist});
      subgroup = "";
      if (route() === "favoris") void browse("favoris");
      else location.hash = "favoris";
    }, () => prefs.magnify, () => 12 + Math.max(0, dockRecentCount() - 3), globalThis.dockWindows && dockDesk);
    highlightDock();
  }
  install([], new Map());
  const sections = globalThis.dockWindows ? whole(readSections()) : readSections();
  const piles = stacks();
  const activity = recent.length && (prefs.dockResume === "on" || dockRecentCount() > 0);
  const profile = library.activeProfile, disabled = new Set(storeGet("disabledShelves",[]));
  const personal = [...profile.collections,...profile.smartShelves.filter(r=>r.enabled !== false && !disabled.has(r.id) && (!r.sourceID || r.sourceID === sourceScope()))].filter(folder => !globalThis.dockWindows || inDock(folder.id));
  const shortcuts = source && (personal.length || piles.length || activity || sections.some(s => s.folder || s.keys.length));
  giveDockBack(!shortcuts);
  if (!shortcuts) followKept(true);
  if (shortcuts) {
    const token = source;
    const items = activity || piles.length || sections.some(s => s.keys.length) ? await indexItems() : new Map();
    for (const { id, kind, name, sign, auto } of piles) {
      const inside = stackRows(id, items);
      // A library that nothing fills yet does not show.
      if (auto && !inside.length) continue;
      sections.push({ id, kind, name, sign, sublist: auto ? id : name, personal: true, folder: true, keys: [], items: inside.slice(0, homeShelves.limits.folder), total: inside.length });
    }
    for (const folder of personal) {
      const inside = await folderItems(folder.id), members = inside.slice(0,homeShelves.limits.folder);
      if (revision !== dockRevision || source !== token) return;
      const keys = await Promise.all(members.map(keyFor));
      members.forEach((i,n)=>items.set(keys[n],i));
      sections.push({id:folder.id,name:folder.name,kind:folder.kind || members[0]?.kind || "movie",personal:true,folder:true,keys:keys.slice(0,12),items:members,total:inside.length});
    }
    if (activity) {
      // Episode history uses the episode key. Its series opens at the saved episode.
      const activityItem = key => items.has(key) ? key : viewed[key]?.seriesKey;
      const resume = prefs.dockResume === "on" && recent.find(key => viewed[key]?.resumable && items.has(activityItem(key)));
      const pinned = new Set(sections.filter(section => !section.folder).flatMap(section => section.keys));
      const keys = new Set(resume ? [activityItem(resume)] : []), most = dockRecentCount() + keys.size;
      const badges = {};
      for (const key of recent) {
        if (keys.size >= most) break;
        const item = activityItem(key);
        if (!items.has(item) || pinned.has(item)) continue;
        keys.add(item);
        if (item !== key) badges[item] ??= viewed[key]?.code?.replace(" · ", "·");
      }
      if (keys.size) sections.push({ id: "activity", folder: false, keys: [...keys], badges,
        resume: resume ? { key: activityItem(resume), progress: viewed[resume].fraction } : null });
    }
    if (revision === dockRevision && source === token && path === route()) { install(sections, items); followKept(true); giveDockBack(true); }
  }
}
function welcome() {
  const box = el("section", null, "welcome");
  box.append(
    icon(globalThis.dockWindows ? "playstack" : "flux"),
    el("h1", uiText("Bienvenue dans Dock IPTV")),
    el("p", uiText("Chargez votre liste pour retrouver vos chaînes, films et séries.")),
  );
  const types = el("div", null, "welcome-types");
  for (const [ic, s] of [
    ["server", "Xtream Codes"],
    ["link", "Lien M3U"],
    ["file", "Fichier M3U"],
  ]) {
    types.append(icon(ic), el("span", uiText(s)));
  }
  box.append(
    types,
    captionedKey(uiText("Charger une liste"), openSource, "plusbox", "accent welcome-load"),
    downloadsLink(),
  );
  main.replaceChildren(box);
}
function home() {
  const box = el("section", null, "home-name");
  const h = el("h1");
  h.id = "room-title";
  const p = el("p");
  p.id = "room-line";
  const story = el("p");
  story.id = "room-story";
  box.append(h, p, story);
  const stage = el("section", null, "home-shelf");
  stage.setAttribute("aria-label", uiText("Accueil"));
  main.replaceChildren(box, stage);
  $("#home-source").textContent = source.label;
  homeShelf = homeShelves.mountHomeShelf(stage, {
    button: homeTile, heading: homeHeading, rest: restOnTile, leave: leaveTile,
    bar: () => preferredDockItem()?.focus(),
  });
  pickHome(homeRoom, true);
  void readHome();
}

// ---- The shelf of the home screen: see home-shelf.mjs.
let homeShelf = null, homeContent = null, homePicks = null, homeRest, homeRestJob;
const homeDetails = new Map(), homeProgrammes = new Map();
function sayHome(title, line, story = "", tile = false) {
  $("#room-title").textContent = title;
  $("#room-line").textContent = line;
  $("#room-story").textContent = story;
  $("#room-title").parentNode.classList.toggle("of-tile", tile);
}
function homePlace() {
  if (globalThis.dockWindows) {
    const unit=deskScale(innerWidth,innerHeight);
    const top=58*1.35*unit;
    // Under the name, the icons of the dock of the Mac application at their largest.
    if (globalThis.dockBar?.iconsTop) {
      const place=homeShelves.place({top,foot:globalThis.dockBar.iconsTop-24*unit,unit,width:deskWidth()-56*unit});
      if (place) { place.shelfTop+=24*unit; place.headlineTop+=24*unit; }
      return place;
    }
    const foot=dock.getBoundingClientRect().top;
    const zoom={off:0,light:1,normal:1.55,strong:2.1,maximum:2.7}[prefs.magnify]??1.55;
    const growth=dock.querySelector(".dock-tile")?.offsetHeight*zoom*.36 || 0;
    const place=homeShelves.place({top,foot:foot-growth-18*unit,unit,width:deskWidth()});
    if (place) {
      // The title and the rail are centred above the dock, leaving room for its loupe.
      const offset=Math.min(75*unit,Math.max(0,foot-place.shelfTop-place.metrics.cover.height-52*unit));
      place.shelfTop+=offset;
      place.headlineTop+=Math.min(offset,20*unit);
    }
    return place;
  }
  const probe = el("i");
  probe.style.cssText = "position:absolute;visibility:hidden;width:calc(500 * var(--s))";
  document.body.append(probe);
  const u = Math.max(0.5, probe.getBoundingClientRect().width / 1000);
  probe.remove();
  const bar = $("#home-bar").getBoundingClientRect(), foot = dock.getBoundingClientRect();
  if (!foot.height) return null;
  // The icons grow out of the bar, up to the half of their size.
  const tile = dock.querySelector(".dock-tile")?.offsetHeight || 0;
  const zoom = { off: 0, light: 1, normal: 1.55, strong: 2.1, maximum: 2.7 }[prefs.magnify] ?? 1.55;
  const top = dock.querySelector(".dock-tile")?.offsetParent ? foot.top + 10 * u * 2 - tile * 0.36 * zoom : foot.top;
  return homeShelves.place({ top: bar.bottom, foot: Math.min(foot.top, top), unit: u, width: document.documentElement.clientWidth });
}
function showHomeShelf() {
  const stage = main.querySelector(".home-shelf"), spot = homeContent && homePlace();
  const shelf = !homeKept ? homeContent?.[homeRoom] : homeKept.items ? homeShelves.folderShelf(homeKept.items, homeKept.inside) : homeContent?.[homeKept.place];
  const name = main.querySelector(".home-name");
  stage.hidden = !spot || !shelf?.length;
  name.classList.toggle("over-shelf", !stage.hidden);
  if (stage.hidden) {
    name.style.removeProperty("top"); name.style.removeProperty("height");
    homeShelf.clear();
    return;
  }
  name.style.top = spot.headlineTop + "px";
  name.style.height = spot.headlineHeight + "px";
  stage.style.top = spot.shelfTop + "px";
  homeShelf.show(homeKept?.place || homeRoom, shelf, spot.metrics);
}
addEventListener("resize", () => { if (homeShelf && route() === "accueil" && source) showHomeShelf(); });
// The bar is lower once its icons draw closer (`dockFit`): the shelf stands above it again.
let barHeight = 0;
new ResizeObserver(() => {
  const height = dock.offsetHeight, before = barHeight;
  barHeight = height;
  if (before && height && height !== before && homeShelf && route() === "accueil" && source) showHomeShelf();
}).observe(dock);
/** The languages of the films and the series, the countries of the channels that the user keeps. */
function keptRegions(kind) {
  const room = Object.keys(rooms).find(name => rooms[name].kind === kind);
  const own = regionPreferences[room] || [];
  return own.length ? own : kind === "live" ? [] : [interfaceLocale.slice(0, 2), "mul"];
}
// ---- What the computer keeps of the library, and prepares while nobody uses it (Windows).
let lastHand = performance.now();
const reserve = globalThis.dockWindows?.pictures ? createReserve({
  pictures: globalThis.dockWindows.pictures, plan: planReserve,
  playing: () => playDialog.open || Boolean(nowPlaying || document.querySelector("iframe")) || [...document.querySelectorAll("video")].some(video => !video.paused),
  rested: () => performance.now() - lastHand,
  address(item) { try { const address = new URL(item.art); return ["http:", "https:"].includes(address.protocol) ? address.href : ""; } catch { return ""; } },
}) : null;
if (reserve) {
  for (const sign of ["keydown", "pointerdown", "pointermove", "wheel"]) addEventListener(sign, () => { lastHand = performance.now(); }, { capture: true, passive: true });
  void globalThis.dockWindows.pictures.give(Number(prefs.reserveRoom));
}
async function planReserve() {
  if (prefs.reserveDepth === "seen" || !source || !projection || sourceKey === "demo") return null;
  const origin = source, map = await indexItems();
  if (source !== origin || !projection) return null;
  const marks = Object.entries(viewed).sort((a, b) => (b[1]?.time || 0) - (a[1]?.time || 0)).map(([key, entry]) => entry?.seriesKey || key);
  const accepted = Object.fromEntries(["live", "movie", "series"].map(kind => [kind, new Set(keptRegions(kind))]));
  return { source, pictures: document.body.dataset.sleeves !== "off" && Number(prefs.reserveRoom) > 0,
    items: reservePlan({ own: [...recent, ...marks, ...pinnedKeys(), ...Object.values(favorites).flat()].map(key => map.get(key)),
      byKind: projection.byKind, adult: homeShelves.isAdult, everything: prefs.reserveDepth === "all",
      accepts: item => !accepted[item.kind].size || accepted[item.kind].has(localeFor(item)) }) };
}
/** The titles a list offers are chosen once for each list, apart from the first picture of the screen. */
function pickHomeTitles() {
  const day = Math.floor(Date.now() / 86400000);
  const codes = keptRegions;
  const stamp = JSON.stringify([day, codes("movie"), codes("series"), codes("live")]);
  if (homePicks?.items === visibleItems && homePicks.stamp === stamp) return homePicks;
  const of = kind => {
    const wanted = new Set(codes(kind)), items = (projection?.byKind[kind] || []);
    return homeShelves.pickTitles(items, day, wanted.size ? { accepts: item => wanted.has(localeFor(item)) } : {});
  };
  const own = new Set(codes("live"));
  homePicks = { items: visibleItems, stamp, movie: of("movie"), series: of("series"),
    live: homeShelves.categoryChannels((projection?.byKind.live || []),
      { seen: byRoom.get("direct")?.subgroup, accepts: item => !own.size || own.has(localeFor(item)) }) };
  return homePicks;
}
async function readHome() {
  const origin = source, generation = viewGeneration;
  const current = () => source === origin && generation === viewGeneration && route() === "accueil" && homeShelf;
  const show = async (map) => {
    if (!current()) return;
    const built = await buildHome(map);
    if (!current()) return;
    homeContent = built;
    showHomeShelf();
  };
  await new Promise(resolve => setTimeout(resolve, 0));
  if (!current()) return;
  const known = recent.length || Object.keys(viewed).length || pinnedKeys().length || Object.values(favorites).some(keys => keys.length);
  // The shelf first: what the keys of a whole list name is read behind it.
  if (!known || !indexed) await show(new Map());
  if (known) show(await indexItems());
}
async function buildHome(map) {
  const picks = pickHomeTitles();
  const resume = { movie: [], series: [] }, seen = new Set(), begun = [];
  const unfinished = Object.entries(viewed).filter(([, entry]) => entry?.resumable).sort((a, b) => (b[1].time || 0) - (a[1].time || 0));
  for (const [key, entry] of unfinished.slice(0, 40)) {
    const item = map.get(entry.seriesKey || key);
    if (!item || item.kind === "live" || homeShelves.isAdult(item.group) || seen.has(item.id)) continue;
    seen.add(item.id);
    const tile = { id: item.id, item, resume: key, progress: entry.fraction, badge: entry.code || "" };
    resume[item.kind]?.push(tile);
    begun.push(tile);
  }
  // What was watched last: what was played here, the last one first, then what the marks remember.
  const watched = { live: [], movie: [], series: [] }, known = new Set();
  const marks = Object.entries(viewed).sort((a, b) => (b[1]?.time || 0) - (a[1]?.time || 0)).map(([key]) => key);
  for (const key of [...recent, ...marks]) {
    const entry = viewed[key], item = map.get(key) || map.get(entry?.seriesKey), tiles = watched[item?.kind];
    if (!tiles || tiles.length >= homeShelves.limits.watched || known.has(item.id) || homeShelves.isAdult(item.group)) continue;
    known.add(item.id);
    tiles.push({ id: item.id, item, badge: entry?.code || "", ...(entry?.resumable ? { resume: key, progress: entry.fraction } : {}) });
  }
  const items = (keys, kind) => keys.map(key => map.get(key)).filter(item => item && (!kind || item.kind === kind));
  const byName = list => [...list].sort((a, b) => a.title.localeCompare(b.title, interfaceLocale, { numeric: true }));
  const lists = [];
  for (const name of Object.keys(favorites)) {
    for (const [room, kind] of [["direct", "live"], ["films", "movie"], ["series", "series"]]) {
      const label = room === "direct" ? uiText("Chaînes") : rooms[room].title;
      lists.push({ id: name + "-" + kind, kind, items: byName(items(savedKeys(name), kind)),
        name: name === "Favoris" ? label : name + " · " + label });
    }
  }
  const p = library.activeProfile, order = p.preferences.homeSections;
  const fits = i => !p.preferences.availableMinutes || matchesQuery(i,{maxMinutes:p.preferences.availableMinutes});
  const covers = (name,list) => ({part:"list",name,shape:"cover",tiles:list.filter(fits).slice(0,16).map(item=>({id:item.id,item}))});
  const shelves = [];
  if (order.includes("smart")) for (const rule of p.smartShelves) shelves.push(covers(rule.name,await folderItems(rule.id)));
  function titles(kind) {
    const pick = picks[kind], sections = {
      continue:[{part:"resume",shape:"cover",tiles:resume[kind].filter(tile=>fits(tile.item)).slice(0,5)}],
      recent:[covers(pick.newest ? uiText("Derniers ajouts") : uiText("À découvrir"),pick.items)],
      followed:kind === "series" ? [{part:"list",name:uiText("Séries suivies"),shape:"cover",tiles:p.followedSeries.flatMap(f=>{
        const item=itemForReference(f.id);
        return item && fits(item) ? [{id:item.id,item,episodeCount:f.newEpisodeIDs.length}] : [];
      }).slice(0,16)}] : [],
      collections:p.collections.map(c=>covers(c.name,c.itemIDs.map(itemForReference).filter(i=>i?.kind===kind))),
      smart:shelves.map(s=>({...s,tiles:s.tiles.filter(t=>t.item.kind===kind)})),
    };
    return homeShelves.makeShelf(order.flatMap(key=>sections[key] || []));
  }
  return {
    direct: homeShelves.channelShelf({ recent: order.includes("live") ? items(recent, "live").filter(item => !homeShelves.isAdult(item.group)) : [],
      favorites: order.includes("favorites") ? byName(items(savedKeys("Favoris"), "live")) : [], category: order.includes("live") ? picks.live.items : [], name: picks.live.name }),
    films: titles("movie"), series: titles("series"), favoris: order.includes("favorites") ? homeShelves.listShelf(lists) : [],
    recherche: homeShelves.searchShelf(storeGet("searches", []), picks.movie.items.length ? picks.movie : picks.series),
    reglages: homeShelves.pageShelf(p.isChild ? settingsPages.filter(([key])=>key==="Profils") : settingsPages),
    // Above what the bar keeps of what was watched (`pickKept`).
    resume: homeShelves.watchedShelf(watched, "", begun),
    ...Object.fromEntries(Object.keys(watched).map(kind => ["recents-" + kind, homeShelves.watchedShelf(watched, kind)])),
  };
}
function homeHeading(group) {
  const kinds = group.part === "watched" ? { live: globalThis.dockWindows ? "Chaînes récentes" : "Dernières chaînes regardées", movie: "Derniers films vus", series: "Dernières séries vues" }
    : { live: "Chaînes", movie: "Films", series: "Séries" };
  return { resume: uiText("À reprendre"), channels: uiText("Vos chaînes"), live: group.name || uiText("En direct"),
    newest: uiText("Derniers ajouts"), discover: uiText("À découvrir"), list: group.name,
    watched: uiText(kinds[group.kind]), kept: uiText(kinds[group.kind]),
    queries: uiText("Recherches récentes"), pages: uiText("Toutes les pages") }[group.part];
}
function homeTile(tile, shape) {
  const b = button("", () => openTile(tile, b));
  if (tile.item) {
    const item = tile.item;
    b.setAttribute("aria-label", item.title);
    const cover = sleeve(item, shape === "screen" ? "screen-face" : "cover-face");
    if (tile.progress != null || tile.badge) {
      const bar = el("span", null, "home-progress");
      if (tile.badge) bar.append(el("small", tile.badge));
      if (tile.progress != null) {
        const line = el("i");
        line.style.setProperty("--done", Math.max(3, Math.min(100, tile.progress * 100)) + "%");
        bar.append(line);
      }
      cover.append(bar);
    }
    if(tile.episodeCount) cover.append(el("span",uiText("%@ nouveaux épisodes",tile.episodeCount),"episode-count"));
    cover.append(el("span", "★", "saved-star"));
    b.append(cover);
    if (shape === "screen") b.append(el("strong", item.title), el("small", homeProgrammes.get(item.id)?.now?.title || item.group || ""));
    void keyFor(item).then(key => {
      b.dataset.favoriteKey = key;
      b.classList.toggle("is-favorite", Object.values(favorites).some(keys => keys.includes(key)) || pinnedKeys().includes(key));
    });
    b.oncontextmenu = event => { event.preventDefault(); openCollection(item); };
    onHold(b, () => openCollection(item));
  } else {
    b.append(...homeShelves.plateFace(tile.page ? tile.sign : "search", tile.page ? uiText(tile.page) : tile.query));
    b.setAttribute("aria-label", tile.page ? uiText(tile.page) : tile.query);
  }
  return b;
}
function openTile(tile, node) {
  if (tile.page) { section = tile.page; location.hash = "reglages"; return; }
  if (tile.query) {
    const kept = byRoom.get("recherche") || {};
    byRoom.set("recherche", { ...kept, query: tile.query, selectedID: "", page: 0 });
    location.hash = "recherche";
    return;
  }
  if (document.activeElement !== node) node.focus({ preventScroll: true });
  if (!tile.resume) openItem(tile.item);
  else if (tile.item.kind === "movie") openPlayer(tile.item);
  else void resumeEpisode(tile);
}
/** The episodes of a series in the order of its seasons, as its page shows them. */
function episodeOrder(entries) {
  const seasons = new Map();
  for (const ep of entries) {
    const n = String(ep.season ?? 1);
    if (!seasons.has(n)) seasons.set(n, []);
    seasons.get(n).push(ep);
  }
  return [...seasons.keys()].sort((a, b) => Number(a) - Number(b)).flatMap(n => seasons.get(n));
}
/** The episode after the one on screen, in its series; none outside a series or at its end. */
function nextEpisode(item = nowPlaying, step = 1) {
  if (item?.kind !== "episode" || !Array.isArray(item.sequence)) return null;
  const index = item.sequence.findIndex(ep => ep.id === item.id);
  const next = index >= 0 ? item.sequence[index + step] : null;
  return next ? { ...next, kind: "episode", seriesKey: item.seriesKey, seriesInfo: item.seriesInfo, sequence: item.sequence, followed: true } : null;
}
// « Enchaîner les épisodes » (David, 9/12): at the end of an episode the next one is told, then
// opened after ten seconds unless it is played at once or cancelled.
let nextEpisodeTimer = 0;
function cancelNextEpisode() {
  clearInterval(nextEpisodeTimer);
  nextEpisodeTimer = 0;
  $("#next-episode").hidden = true;
}
function offerNextEpisode() {
  const next = nextEpisode();
  // The end may be told twice (the device player, then the page): one countdown is enough.
  if (!next || prefs.nextEpisode !== "on" || !playDialog.open || nextEpisodeTimer) return;
  let left = 10;
  const card = $("#next-episode"), time = $("#next-episode-time");
  const tell = () => { time.textContent = uiText("Épisode suivant dans %@ s", left); };
  $("#next-episode-title").textContent = cleanEpisode(next, itemHistoryKeys.get(next.id)).title;
  const play = namedButton(uiText("Lire maintenant"), () => { cancelNextEpisode(); openPlayer(next); }, "play", "accent");
  $("#next-episode-actions").replaceChildren(play, namedButton(uiText("Annuler"), cancelNextEpisode, "close", "action-cancel"));
  tell();
  card.hidden = false;
  if (tvRemote) play.focus();
  nextEpisodeTimer = setInterval(() => {
    left -= 1;
    if (left > 0) { tell(); return; }
    cancelNextEpisode();
    if (playDialog.open && nowPlaying?.id !== next.id) openPlayer(next);
  }, 1000);
}
// One season at a time, the one playing first. Back closes the list before leaving the player.
let episodePanelLauncher, episodePanelTimer;
if (globalThis.dockWindows) {
  const panel = $("#episode-panel");
  const keepOpen = () => {
    clearTimeout(episodePanelTimer);
    episodePanelTimer = setTimeout(closeEpisodePanel, 12000);
  };
  for (const event of ["pointermove", "focusin", "keydown", "wheel"]) {
    panel.addEventListener(event, keepOpen, {capture:true, passive:true});
  }
}
function closeEpisodePanel() {
  const panel = $("#episode-panel");
  if (panel.hidden) return false;
  const held = panel.contains(document.activeElement), launcher = episodePanelLauncher;
  clearTimeout(episodePanelTimer);
  panel.hidden = true;
  panel.replaceChildren();
  episodePanelLauncher = null;
  // The remote goes back to the key that opened the list: on nothing, its arrows did nothing.
  if (held && playDialog.open && launcher?.isConnected) launcher.focus({ preventScroll: true });
  return true;
}
async function openEpisodePanel(season, markIndex) {
  const item = nowPlaying;
  if (item?.kind !== "episode" || !Array.isArray(item.sequence)) return;
  const panel = $("#episode-panel");
  if (panel.hidden) episodePanelLauncher = document.activeElement;
  if (globalThis.dockWindows) {
    if (!item.sequence.length) return;
    const keys = new Map(await Promise.all(item.sequence.map(async ep => [ep.id, await keyFor(ep)])));
    if (nowPlaying !== item || !playDialog.open) return;
    recordPosition();
    const episode = ep => ({ ...ep, kind:"episode", seriesKey:item.seriesKey, seriesInfo:item.seriesInfo, sequence:item.sequence });
    episodeBanner(panel, item, {
      state:ep => viewed[keys.get(ep.id)],
      clean:ep => cleanEpisode(ep, keys.get(ep.id)),
      spoiler:ep => spoiler(ep, keys.get(ep.id)),
      play:ep => openPlayer(episode(ep)),
      mark:(ep, changed) => watchedButton(episode(ep), keys.get(ep.id), changed),
      close:closeEpisodePanel,
    });
    return;
  }
  const seasons = [...new Set(item.sequence.map(ep => String(ep.season ?? 1)))];
  const shown = season ?? String(item.season ?? seasons[0]);
  const list = item.sequence.filter(ep => String(ep.season ?? 1) === shown);
  const keys = await Promise.all(list.map(ep => keyFor(ep)));
  if (nowPlaying !== item || !playDialog.open) return;
  const at = seasons.indexOf(shown);
  const head = el("div", null, "episode-panel-head");
  const step = delta => button("", () => openEpisodePanel(seasons[(at + delta + seasons.length) % seasons.length]), delta < 0 ? "back" : "next");
  const previousSeason = step(-1), nextSeason = step(1);
  previousSeason.setAttribute("aria-label", uiText("Saison %@", seasons[(at - 1 + seasons.length) % seasons.length]));
  nextSeason.setAttribute("aria-label", uiText("Saison %@", seasons[(at + 1) % seasons.length]));
  previousSeason.hidden = nextSeason.hidden = seasons.length < 2;
  const name = el("strong", shown === "0" ? uiText("Spéciaux") : uiText("Saison %@", shown));
  const close = namedButton(uiText("Fermer la liste des épisodes"), closeEpisodePanel, "close");
  head.append(previousSeason, name, nextSeason, close);
  const rows = el("div", null, "episode-panel-list");
  rows.addEventListener("keydown", event => {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey ||
        !["ArrowUp", "ArrowDown"].includes(event.key)) return;
    const row = event.target.closest(".episode-panel-row");
    if (!row) return;
    const adjacent = event.key === "ArrowUp" ? row.previousElementSibling : row.nextElementSibling;
    if (!adjacent) return;
    const column = event.target.closest(".episode-panel-mark") ? ".episode-panel-mark" : "button:first-child";
    event.preventDefault();
    adjacent.querySelector(column).focus();
  });
  let current;
  list.forEach((ep, index) => {
    const key = keys[index];
    ep = cleanEpisode(ep, key);
    const line = el("div", null, "episode-panel-row");
    const play = button("", () => { closeEpisodePanel(); openPlayer({ ...ep, kind: "episode", seriesKey: item.seriesKey, sequence: item.sequence }); });
    const title = el("span", null, "episode-name");
    title.append(el("small", uiText("Épisode %@", ep.episode)), el("strong", ep.title));
    play.append(title);
    markItem(play, key);
    const entry = viewed[key];
    if (entry?.resumable && Number.isFinite(entry.fraction)) {
      const progress = el("progress");
      progress.value = entry.fraction;
      title.append(progress);
    }
    if (ep.id === item.id) { play.setAttribute("aria-current", "true"); current = play; }
    const mark = button("", async () => {
      await setWatched({ ...ep, seriesKey: item.seriesKey }, !viewed[key]?.completed);
      if (playDialog.open && nowPlaying===item && !panel.hidden) await openEpisodePanel(shown,index);
    }, "check", "episode-panel-mark");
    const tell = () => {
      const text = uiText(viewed[key]?.completed ? "Marquer comme non vu" : "Marquer comme vu");
      mark.setAttribute("aria-label", text);
      mark.title = text;
      mark.classList.toggle("is-watched", !!viewed[key]?.completed);
    };
    tell();
    line.append(play, mark);
    rows.append(line);
  });
  panel.setAttribute("aria-label", uiText("Liste des épisodes"));
  panel.replaceChildren(head, rows);
  panel.hidden = false;
  const target = rows.children[markIndex]?.querySelector(".episode-panel-mark") || current || rows.querySelector("button");
  target?.scrollIntoView({ block: "center" });
  target?.focus();
}
// Started in the middle of a season, the episodes before it that were never marked are offered
// to be marked as watched (David, 9/12); once answered, not again for that season.
let episodeOfferTimer = 0;
function closeEpisodeOffer() {
  clearTimeout(episodeOfferTimer);
  episodeOfferTimer = 0;
  const card = $("#episode-offer");
  if (card.hidden) return false;
  card.hidden = true;
  return true;
}
async function offerEarlierEpisodes(item) {
  closeEpisodeOffer();
  if (item?.kind !== "episode" || item.followed || !Array.isArray(item.sequence)) return;
  const season = String(item.season ?? 1);
  const answered = storeGet("earlierEpisodesAsked", {});
  const asked = item.seriesKey + "|" + season;
  if (answered[asked]) return;
  const index = item.sequence.findIndex(ep => ep.id === item.id);
  const earlier = item.sequence.slice(0, Math.max(0, index)).filter(ep => String(ep.season ?? 1) === season);
  if (!earlier.length) return;
  const keys = await Promise.all(earlier.map(ep => keyFor(ep)));
  const unseen = earlier.filter((ep, n) => !viewed[keys[n]]?.completed);
  if (!unseen.length || nowPlaying !== item || !playDialog.open) return;
  // The answer is written last and bounded like the marks (audit of 0.9.61, finding 7).
  const remember = () => { delete answered[asked]; answered[asked] = Date.now(); keptOrTold(storePut("earlierEpisodesAsked", keptMarks(answered, ANSWERS_KEPT))); };
  $("#episode-offer-title").textContent = uiText("Marquer les épisodes précédents comme vus ?");
  $("#episode-offer-count").textContent = uiText("Épisodes précédents non vus : %@", unseen.length);
  const yes = namedButton(uiText("Marquer comme vus"), async () => {
    remember();
    closeEpisodeOffer();
    try { await changeWatched(unseen.map(ep=>({...ep,seriesKey:item.seriesKey})),true); } catch { keptOrTold(false); }
  }, "check", "accent");
  $("#episode-offer-actions").replaceChildren(yes, namedButton(uiText("Ignorer"), () => { remember(); closeEpisodeOffer(); }, "close", "action-cancel"));
  $("#episode-offer").hidden = false;
  episodeOfferTimer = setTimeout(closeEpisodeOffer, 12000);
}
/** The episode left unfinished, found in its series. */
async function resumeEpisode(tile) {
  const origin = source, series = tile.item;
  if (!origin?.episodes) { openItem(series); return; }
  // The home says the series is being read for its unfinished episode: on a slow box the reading
  // takes a while, and the key was left without answer (audit of 0.9.61, finding 9). The line of
  // the room is given back whatever comes of it, unless the selection has moved on.
  const room = [$("#room-title"), $("#room-line"), $("#room-story")];
  const before = room.map(node => node.textContent);
  const searching = uiText("Recherche de l'épisode…");
  sayHome(series.title, searching, "", true);
  const stays = () => source === origin && route() === "accueil" && !document.querySelector("dialog[open]");
  const job = new AbortController(), timeout = setTimeout(() => job.abort(), READING);
  let stopped = false;
  try {
    const seriesKey = await keyFor(series);
    const sequence = episodeOrder((await origin.episodes(series.id, job.signal)).map(ep => ({ ...ep, parentalSeries: series.id, group: series.group })).filter(permitted));
    // The badge « S2 · E5 » the mark keeps names the episode among the others: a whole series
    // need not be digested key by key on a slow box. A series that does not hold it is read
    // whole, as before.
    const read = async list => {
      for (const episode of list) {
        if (!stays()) return "left";
        if (await keyFor(episode) === tile.resume) { openPlayer({ ...episode, kind: "episode", seriesKey, seriesInfo: series, sequence }); return "found"; }
      }
      return "none";
    };
    const candidates = resumeCandidates(sequence, tile.badge);
    let outcome = await read(candidates);
    if (outcome === "none" && candidates !== sequence) outcome = await read(sequence);
    if (outcome === "none" && stays()) openItem(series);
  } catch { stopped = true; }
  finally {
    clearTimeout(timeout);
    if (room[1].textContent === searching) room.forEach((node, n) => { node.textContent = before[n]; });
  }
  // The reading did not come back in time, or failed: the sheet opens, and says why — landing on
  // it without knowing why the resume did not happen was the defect (finding 9).
  if (stopped && stays()) { notice(uiText("À reprendre"), uiText(resumeSaid(true))); openItem(series); }
}
function tileFacts(item, info) {
  return [info.year, info.duration, String(info.genre || "").split(/[,·]/).map(word => word.trim()).filter(Boolean).slice(0, 3).join(", ")]
    .filter(Boolean).join("  ·  ") || item.group || "";
}
/** What the home screen says of the tile the selection is on; its details are read once it rests there. */
function restOnTile(tile, node) {
  clearTimeout(homeRest);
  homeRestJob?.abort();
  stopPreview();
  if (tile.page || tile.query) {
    sayHome(tile.page ? uiText(tile.page) : tile.query, uiText(tile.page ? "Réglages" : "Refaire cette recherche"), "", true);
    return;
  }
  const item = tile.item, info = { ...item, ...homeDetails.get(item.id) };
  const line = tile.progress == null ? tileFacts(item, info)
    : [tile.badge, seenSoFar(tile.progress)].filter(Boolean).join("  ·  ");
  const programme = homeProgrammes.get(item.id);
  const said = () => item.kind === "live" ? sayProgramme(item, homeProgrammes.get(item.id)) : sayHome(item.title, line, info.synopsis || "", true);
  if (item.kind === "live") previewItem(item, node.querySelector(".sleeve"));
  said();
  if (item.kind !== "live" && item.backdrop) dress(homeLook(), item.backdrop);
  const job = homeRestJob = new AbortController();
  homeRest = setTimeout(async () => {
    const origin = source;
    const stays = () => !job.signal.aborted && source === origin && route() === "accueil" && node.isConnected;
    if (item.kind === "live") {
      if (typeof origin?.programmes !== "function") return;
      if (!programme || programme.until < Date.now()) {
        const list = await origin.programmes(item.id, job.signal).catch(() => null);
        if (source===origin && !job.signal.aborted) rememberGuide(item,list);
        if (!list) return;
        const time = Date.now(), now = list.find(show => show.start <= time && time < show.end);
        homeProgrammes.set(item.id, { now, until: now ? now.end : time + 15 * 60000 });
      }
      if (!stays()) return;
      const now = homeProgrammes.get(item.id)?.now;
      if (now) node.querySelector("small").textContent = now.title;
      said();
    } else {
      let found = homeDetails.get(item.id);
      if (!found && item.kind === "movie" && origin?.details) {
        const data = await origin.keptDetails?.(item.id) || await origin.details(item.id, job.signal).catch(() => null);
        if (data) {
          found = { year: data.year, duration: data.duration, genre: data.genre, synopsis: data.synopsis, backdrop: data.backdrop };
          if (homeDetails.size > 80) homeDetails.delete(homeDetails.keys().next().value);
          homeDetails.set(item.id, found);
        }
      }
      if (!stays() || !found) return;
      const all = { ...item, ...Object.fromEntries(Object.entries(found).filter(([, value]) => value)) };
      sayHome(item.title, tile.progress == null ? tileFacts(item, all) : line, all.synopsis || "", true);
      if (all.backdrop) dress(homeLook(), all.backdrop);
    }
  }, 450);
}
function sayProgramme(item, known) {
  const now = known?.now, hour = new Intl.DateTimeFormat(interfaceLocale, { hour: "2-digit", minute: "2-digit" });
  sayHome(item.title, now ? now.title + "  ·  " + hour.format(now.start) + " – " + hour.format(now.end) : item.group || "", now?.description || "", true);
}
function leaveTile() {
  clearTimeout(homeRest);
  homeRestJob?.abort();
  stopPreview();
  if (!source || route() !== "accueil" || !homeShelf) return;
  dress(homeLook());
  sayPlace();
}
let catalogFront;
function clearCatalogFront() {
  catalogFront?.remove();
  catalogFront = null;
}
function stopPreview() {
  clearTimeout(previewTimer);
  if (preview) {
    preview.controller.stop();
    preview.video.remove();
    preview = null;
  }
}
function previewItem(i, cover) {
  if (!permitted(i)) return;
  stopPreview();
  if (
    i.kind !== "live" ||
    prefs.preview !== "on" ||
    !i.url ||
    matchMedia("(hover:none)").matches
  )
    return;
  previewTimer = setTimeout(() => {
    if (!cover.isConnected || document.querySelector("dialog[open]")) return;
    const v = el("video", null, "channel-preview");
    v.muted = true;
    v.dataset.kind = i.kind;
    v.playsInline = true;
    cover.append(v);
    // A channel <video> cannot read falls back to the sleeve's own logo: the
    // empty player is removed once it has given up, never left as a dark plate
    // nor a spinner that never ends.
    const c = createPlayer(v, () => { if (v.dataset.failed === "true") stopPreview(); });
    preview = { controller: c, video: v };
    c.play(i.url, true, i.alternatives, 0, false);
  }, 1000 * ([1, 3, 5, 10].includes(Number(prefs.previewDelay)) ? Number(prefs.previewDelay) : 1));
}
const viewed = storeGet("viewed", {});
// Two windows share one storage, and each writes its lists whole: what the other one marks is
// taken here too, or the next mark of this one would erase it.
addEventListener("storage", event => {
  if (event.key === profileStorageKey("viewed")) {
    for (const key of Object.keys(viewed)) delete viewed[key];
    Object.assign(viewed, storeGet("viewed", {}));
    shelfCache = new Map();
    for (const node of document.querySelectorAll("[data-watch-key]")) watchMarker(node, node.dataset.watchKey);
  } else if (event.key === profileStorageKey("collections")) {
    favorites = storeGet("collections", { Favoris: [] });
    if (!Array.isArray(favorites.Favoris)) favorites.Favoris = [];
  } else if (event.key === profileStorageKey("recents")) recent = storeGet("recents", []);
});
// The marks are bounded on the device (audit of 0.9.61, finding 7): a series of a hundred
// seasons added an entry per season watched, and a box that runs out of storage stops keeping
// marks without saying so. The answers about earlier episodes are per season: far fewer.
const MARKS_KEPT = 1000, ANSWERS_KEPT = 200;
let storageTold = false;
/** A write refused by the storage is said once per session: the user believes the marks kept. */
function keptOrTold(kept) {
  if (kept || storageTold) return kept;
  storageTold = true;
  notice(uiText("Enregistrement impossible"), uiText("Les dernières modifications n’ont pas été enregistrées. Vérifiez l’espace disponible et les droits d’écriture."));
  return kept;
}
function keepViewed() {
  const kept = keptMarks(viewed, MARKS_KEPT);
  if (kept === viewed) return;
  for (const key of Object.keys(viewed)) if (!Object.prototype.hasOwnProperty.call(kept, key)) delete viewed[key];
}
function watchMarker(node, key) {
  node.dataset.watchKey = key;
  const entry = viewed[key];
  node.classList.toggle("in-progress", !!entry?.resumable && !entry.completed);
  node.textContent = entry?.completed ? uiText("✓ Vu") : entry?.resumable ? uiText("À reprendre") : "";
  node.hidden = !node.textContent;
}
/** An episode or a film marked by hand (David, 9/12): watched, or neither watched nor to resume. */
function writeWatchMaps(next, positions) {
  if (!storePlayback(next,positions)) return false;
  for(const key of Object.keys(viewed)) delete viewed[key];
  Object.assign(viewed,next);shelfCache=new Map();
  for(const node of document.querySelectorAll("[data-watch-key]")) watchMarker(node,node.dataset.watchKey);
  return true;
}
async function changeWatched(items, watched) {
  const origin=source,active=library.activeProfileID;
  const keys=await Promise.all(items.map(keyFor));
  if (source!==origin || library.activeProfileID!==active) return;
  const before={...viewed}, progress=storeGet("progress",{}), next={...before}, positions={...progress};
  items.forEach((item,index)=>{
    const key=keys[index], old=before[key];
    const entry=watched ? watchedEntry(old,{code:episodeCode(item),seriesKey:item.seriesKey,legacy:progress[key]}) : unwatchedEntry(old);
    delete next[key]; delete positions[key];
    if(entry) next[key]={...entry,time:Date.now()};
    if(!watched && entry?.resumable && Number(old?.kept?.time)>=30) positions[key]=Number(old.kept.time);
  });
  const retained=keptMarks(next,MARKS_KEPT), remaining=keptMarks(positions,MARKS_KEPT);
  if (!writeWatchMaps(retained,remaining)) throw Error(uiText("Stockage plein"));
  // Undo the rows that still contain this action's result, including an oldest
  // row evicted by the limit. Keep more recent playback and unrelated edits.
  return ()=>{
    const current={...viewed}, times=storeGet("progress",{}), reverted={...current}, restored={...times};
    for (const key of new Set([...Object.keys(before),...keys,...Object.keys(progress)])) {
      if (JSON.stringify(current[key])!==JSON.stringify(retained[key]) || times[key]!==remaining[key]) continue;
      if (before[key]===undefined) delete reverted[key]; else reverted[key]=before[key];
      if (progress[key]===undefined) delete restored[key]; else restored[key]=progress[key];
    }
    if (!writeWatchMaps(keptMarks(reverted,MARKS_KEPT),keptMarks(restored,MARKS_KEPT))) throw Error(uiText("Stockage plein"));
  };
}
async function setWatched(item, watched) {
  previousSelectionAction=null;
  try { await changeWatched([item],watched); } catch { keptOrTold(false); }
  return keyFor(item);
}
function watchedButton(item, key, after) {
  const control = namedButton(uiText("Marquer comme vu"), async () => {
    await setWatched(item, !viewed[key]?.completed);
    label();
    after?.();
  }, "checked");
  const label = () => {
    const seen = viewed[key]?.completed;
    renameKey(control, uiText(seen ? "Marquer comme non vu" : "Marquer comme vu"), seen ? "checkedfull" : "checked");
  };
  label();
  return control;
}
function markItem(container, key) {
  const marker = el("span", null, "watch-marker");
  watchMarker(marker, key);
  container.append(marker);
}
let resumeKey = "", lastProgressWrite = 0, requestedStart = 0, playRequest = 0;
const resumeDialog = $("#resume-dialog");
function recordPosition() {
  const media = $("#player");
  if (!resumeKey || media.seeking || media.dataset.positioning === "true" || !Number.isFinite(media.duration) || media.currentTime < 1) return;
  const saved = storeGet("progress", {});
  const complete = media.ended || media.currentTime / media.duration >= 0.95;
  const resumable = !complete && media.currentTime >= 30 && media.duration - media.currentTime >= 30;
  // Written last comes last: the bound lets the oldest marks go, never the recent ones.
  delete saved[resumeKey];
  if (!complete) saved[resumeKey] = Math.floor(media.currentTime);
  const before = viewed[resumeKey];
  if ((!before?.completed && complete) || !!before?.resumable!==resumable) shelfCache=new Map();
  const code = (nowPlaying?.kind === "episode" && episodeCode(nowPlaying)) || before?.code;
  delete viewed[resumeKey];
  viewed[resumeKey] = { ...(nowPlaying?.kind==="movie" && !nowPlaying.parentalChannel ? {physicalID:physicalRef(nowPlaying)} : {}), seriesKey: nowPlaying?.seriesKey, code, completed: before?.completed || complete, resumable, fraction: media.currentTime / media.duration, duration: media.duration, time: Date.now() };
  keepViewed();
  keptOrTold(storePlayback(viewed, keptMarks(saved, MARKS_KEPT)));
  for (const marker of document.querySelectorAll("[data-watch-key]")) {
    if (marker.dataset.watchKey === resumeKey) watchMarker(marker, resumeKey);
  }
}
// The programme of the channel on screen, and what follows it. It is asked of the provider when
// the channel is watched, never with the list: the guide is always read (David, 7/12).
let guideJob, guideTimer;
function showProgramme(item, again = 120000) {
  guideJob?.abort();
  clearTimeout(guideTimer);
  const line = $("#play-programme");
  line.replaceChildren();
  line.hidden = true;
  if (item?.kind !== "live" || typeof source?.programmes !== "function") return;
  const job = (guideJob = new AbortController());
  source.programmes(item.id, job.signal).then(list => {
    if (job.signal.aborted || nowPlaying !== item) return;
    rememberGuide(item,list);
    const now = Date.now();
    const current = list.find(programme => programme.start <= now && now < programme.end);
    const next = list.find(programme => programme.start >= (current?.end ?? now));
    // The same question again when what is on ends; a provider that says nothing is asked later.
    const wait = current ? current.end - now : next ? next.start - now : 15 * 60000;
    guideTimer = setTimeout(() => showProgramme(item), Math.min(3600000, Math.max(30000, wait + 2000)));
    if (!current && !next) return;
    const hour = new Intl.DateTimeFormat(interfaceLocale, { hour: "2-digit", minute: "2-digit" });
    if (current) line.append(el("strong", current.title), el("span", hour.format(current.start) + " – " + hour.format(current.end)));
    if (next) line.append(el("small", uiText("À suivre") + " : " + next.title + " · " + hour.format(next.start)));
    line.hidden = false;
  }).catch(() => {
    // Its provider did not answer, or the network was cut: asked again, less and less often.
    if (!job.signal.aborted && nowPlaying === item)
      guideTimer = setTimeout(() => showProgramme(item, Math.min(1800000, again * 2)), again);
  });
}
let detailLauncher, playerLauncher;
function restoreLauncher(node) {
  if (!tvRemote) return;
  const opened = Array.from(document.querySelectorAll("dialog[open]")).at(-1);
  // What opened it may have been drawn again meanwhile: its screen then has the place of its title.
  if (holdsRemote(node) && (!opened || opened.contains(node))) node.focus();
  else placeRemote();
}
/** Whether the remote can be on this key. The one of a window that has just closed still says it is. */
function holdsRemote(key) {
  return Boolean(key?.isConnected && key !== document.body && key.getClientRects().length && !key.matches(":disabled"));
}
/** Gives the remote a place on what is in front, when it has none. */
function placeRemote() {
  if (holdsRemote(document.activeElement)) return false;
  const opened = Array.from(document.querySelectorAll("dialog[open]")).at(-1);
  const own = opened?.remoteEntry?.();
  const place = opened ? holdsRemote(own) ? own : Array.from(opened.querySelectorAll("button,a[href],input,select")).find(holdsRemote)
    : roomEntry() || preferredDockItem();
  place?.focus();
  return holdsRemote(document.activeElement);
}
// On a television the remote always has a place. What it was on leaves the screen in many ways: a
// list drawn again, a window that closes, a key that has nothing left to do. The code that draws
// gives it another one; where it did not, this does, a moment later.
if (tvRemote) {
  let wait = 0, lost = false;
  const look = () => {
    wait ||= setTimeout(() => {
      wait = 0;
      if (holdsRemote(document.activeElement)) lost = false;
      else if (lost) { lost = false; placeRemote(); }
      else { lost = true; look(); }
    }, 350);
  };
  new MutationObserver(look).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden", "disabled", "open"] });
  document.addEventListener("close", look, true);
}
async function openPlayer(i) {
  if (!permitted(i)) return;
  if (!playDialog.open) playerLauncher = document.activeElement;
  const request = ++playRequest;
  const origin = source, generation = viewGeneration;
  const shared = await keyFor(i);
  if (request !== playRequest || source !== origin || generation !== viewGeneration) return;
  const progress=storeGet("progress",{}), key=playableKey(i,shared,progress);
  const position = Number(progress[key]);
  if (i.kind !== "live" && prefs.resume === "on" && Number.isFinite(position) &&
      position >= 30 && (viewed[key]?.resumable ?? true)) {
    $("#resume-title").textContent = i.title;
    const choose = seconds => {
      resumeDialog.close();
      if (request === playRequest && source === origin) startPlayer(i, key, seconds);
    };
    const resume = captionedKey(uiText("Reprendre à %@", playbackTime(position)), () => choose(position), "play", "accent", playbackTime(position));
    $("#resume-actions").replaceChildren(resume,
      namedButton(uiText("Lire depuis le début"), () => choose(0), "restart"),
      namedButton(uiText("Annuler"), () => resumeDialog.close(), "close", "action-cancel"));
    showDialog(resumeDialog);
    resume.key.focus();
    return;
  }
  startPlayer(i, key, 0);
}

function startPlayer(i, key, seconds, fallback=false) {
  if (!permitted(i)) return;
  if (sleepTimer.expired()) { recordPosition(); cancelNextEpisode(); if(playDialog.open) playDialog.close(); return; }
  cancelNextEpisode();
  if(!fallback) triedVersions=new Set([i.id]);
  playbackSerial++;thumbnails.clear();
  sleepTimer.enter(i.kind==="episode" ? i.seriesKey : "");syncSleep();
  closeEpisodePanel();
  recordPosition();
  resumeKey = i.kind === "live" ? "" : key;
  requestedStart = seconds;
  lastProgressWrite = Date.now();
  stopPreview();
  if (i.kind === "episode") i = cleanEpisode(i, key);
  if (i.kind === "episode") {
    episodeRefs.set(key, itemReference(sourceScope(),i.id));
    if (episodeRefs.size > 1000) episodeRefs.delete(episodeRefs.keys().next().value);
    storePut("episodeRefs",Object.fromEntries(episodeRefs));
  }
  nowPlaying = i;
  $("#play-title").textContent = i.title;
  if (globalThis.dockWindows) {
    const names=playDialog.querySelector(".play-names");
    names.querySelector(".play-meta")?.remove();
    playDialog.querySelector(".play-logo")?.remove();
    const live=i.kind==="live";
    const channelNumber=live ? i.number || (projection?.byKind.live.indexOf(i) ?? -1)+1 : 0;
    const details=live ? [channelNumber ? "N° "+channelNumber : "",i.group] : [i.year,i.duration,i.genre];
    if (live && safeImage(i.art)) names.before(image(safeImage(i.art),"play-logo"));
    const meta=el("p",details.filter(Boolean).join("  ·  "),"play-meta");
    if (live) meta.prepend(el("strong",uiText("En direct").toUpperCase()));
    const star=playDialog.querySelector(".player-star");
    star.dataset.favoriteKey=i.seriesKey || key;updateStars();
    meta.classList.toggle("live",live);
    $("#play-title").after(meta);
  }
  $("#play-status").textContent = "";
  showProgramme(i);
  $("#player-next").hidden = !nextEpisode(i);
  const wasPlaying=playDialog.open;
  if (!wasPlaying) globalThis.dockWindows?.playback(true);
  showDialog(playDialog);
  void offerEarlierEpisodes(i);
  const v = $("#player");
  if (!globalThis.dockWindows || !wasPlaying) v.muted = prefs.muted === "on";
  v.dataset.kind = i.kind;
  const remembered=storeGet("trackChoices",{}), ownTracks={...(i.seriesKey ? remembered["series:"+i.seriesKey] : {}),...remembered[key]};
  playbackPolicy={...trackSettings(),manual:{...ownTracks,...(fallback ? playbackPolicy?.manual : {})}};
  if(playbackPolicy.subtitleMode==="auto" && prefs.subs==="off") playbackPolicy.subtitleMode="off";
  player.play(i.url, prefs.autoplay === "on", i.alternatives, seconds, true, channelOf(i),{policy:playbackPolicy});
  const recentKey = itemHistoryKeys.get(projection.stableID(i.id)) || key;
  recent = [recentKey, ...recent.filter(x => x !== recentKey)].slice(0, 70);
  storePut("recents", recent);
}
/** The searches that led somewhere, the last one first; six of them, as on the Mac. */
function rememberSearch() {
  const text = query.trim();
  if (route() !== "recherche" || text.length < 2) return;
  const kept = storeGet("searches", []).filter(known => typeof known === "string" && normalized(known) !== normalized(text));
  storePut("searches", [text, ...kept].slice(0, 6));
}
function openItem(i) {
  clearCatalogFront();
  if (!permitted(i)) return;
  i = projection.choose(i, versionPreferences);
  rememberSearch();
  stopPreview();
  if (i.kind === "live" || i.kind === "episode") {
    openPlayer(i);
    return;
  }
  detailLauncher = document.activeElement;
  if (i.kind === "series" && !i.url && source?.episodes) {
    seriesScreen(i);
    return;
  }
  filmSheet(i);
}
// The logo of a channel its provider gave no picture to, computed from its name (channel-logo.mjs,
// « il faut faire du fiable », David, 10/12): asked for one visible tile at a time, never for the
// whole list, and never while a Fluide page scrolls; the channels whose logo never came are kept,
// bounded, so a scroll does not ask again. The provider's picture, when it comes, stays first.
const logoMisses = new Set(storeGet("logo-misses", []));
let lastScroll = 0;
document.addEventListener("scroll", () => { lastScroll = Date.now(); }, { capture: true, passive: true });
const scrollingNow = () => Date.now() - lastScroll < 500;
function channelLogoFallback(cover, item, broken = false) {
  if (item.kind !== "live" || cover.dataset.logoAsked) return;
  const address = logoAddress(item, localeFor, broken);
  if (!address || logoMisses.has(address)) return;
  cover.dataset.logoAsked = "1";
  const ask = () => {
    if (!cover.isConnected || cover.dataset.logoShown) return;
    // In Fluide, a tile that scrolls waits for the page to rest: a box does not ask for pictures
    // while a finger moves the list (« la fluidité avant tout », David, 10/12).
    if (fluid() && scrollingNow()) { setTimeout(ask, 450); return; }
    cover.dataset.logoShown = "1";
    const picture = image(keptPicture(address));
    if (picture.complete && picture.naturalWidth) cover.classList.add("pictured");
    else {
      picture.addEventListener("load", () => { if (cover.isConnected) cover.classList.add("pictured"); }, { once: true });
      picture.addEventListener("error", () => {
        const kept = rememberMiss([...logoMisses], address);
        logoMisses.clear();
        for (const entry of kept) logoMisses.add(entry);
        storePut("logo-misses", kept);
      }, { once: true });
    }
    cover.append(picture);
  };
  ask();
}
function sleeve(i, cls = "") {
  const cover = el("span", null, "sleeve " + cls);
  // The name of a title holds its place until its picture has come, and stays when none comes:
  // "le temps que ça affiche les jaquettes c'est vide" (David, 3/12).
  cover.append(icon(i.kind === "live" ? "live" : "movie"), el("strong", i.title));
  const src = safeImage(i.art);
  // The picture the sleeve shows travels with it: the sheet of lot 2 redraws it when what was
  // missing arrives from outside (MISSION.md, 10/12).
  cover.dataset.art = src || "";
  if (src) {
    const picture = image(src);
    const shown = () => cover.classList.add("pictured");
    if (picture.complete && picture.naturalWidth) shown();
    else picture.addEventListener("load", shown, { once: true });
    // A channel whose provider picture never comes gets the logo computed from its name.
    if (i.kind === "live") picture.addEventListener("error", () => channelLogoFallback(cover, i, true), { once: true });
    cover.append(picture);
  } else if (i.kind === "live") channelLogoFallback(cover, i);
  return cover;
}
/** The case of a sheet: under Windows its spine carries the name of the title, as on the Mac. */
function sheetSleeve(i, cls = "") {
  const cover = sleeve(i, cls);
  if (globalThis.dockWindows) cover.prepend(el("span", i.title, "spine"));
  return cover;
}
/** A fact of a title; the sheet of the Mac signs the year and the length. */
function factBadge(text, sign) {
  const fact = badge(text);
  if (globalThis.dockWindows && sign) fact.prepend(icon(sign));
  return fact;
}
// The sheet of a title has no key for the title before or after it: "pas de film suivant
// precedent… ça fait des boutons supplementaire a gerer c pas pratique telecommande" (David,
// 2/12), then, asked whether they stay where they were left, "vire" (3/12). Every version is
// the one of the Mac, which has none.
// The search of trailers: online unless the setting is off or the demo plays, in the language of the
// interface, and at TMDB with the key of the user when there is one (Réglages › Apparence › Fiches).
const trailerOptions = () => ({
  online: () => prefs.trailers !== "off" && sourceKey !== "demo",
  language: () => interfaceLocale.slice(0, 2),
  tmdb: () => tmdbKey(storeGet("tmdb-key", "")),
});
function filmSheet(i) {
  let playable = i;
  shownItem = i;
  detailJob?.abort();
  const job = (detailJob = new AbortController());
  const box = $("#details");
  showDialog(detail);
  const preview = i.kind === "movie" ? filmPreview(i, detail, job.signal, trailerOptions()) : null;
  const top = el("div", null, "detail-top");
  const back = namedButton(uiText("Retour au catalogue"), () => detail.close(), "back");
  const options=namedButton(uiText("Options du titre"),()=>itemTools(i),globalThis.dockWindows ? "books" : "ellipsis");
  if (globalThis.dockWindows) options.classList.add("title-options");
  const nature = badge(i.kind === "series" ? uiText("Série") : uiText("Cinéma"), "orange");
  if (globalThis.dockWindows) nature.prepend(icon(i.kind === "series" ? "series" : "movie"));
  top.append(back,options,nature);
  const col = el("section", null, "detail-copy");
  const tags = el("div", null, "tags");
  const actions = el("div", null, "inline");
  const primaryActions = el("div", null, "detail-primary-actions");
  primaryActions.append(namedButton(i.kind === "series" ? uiText("Regarder") : uiText("Voir le film"), () => { preview?.stop(); openPlayer(playable); }, "play", "accent"), filmFavorite(i));
  // The order of the Mac: read, favour, then the whole description as one icon key, then the
  // trailer (David, 6/12). The description waits for the synopsis it has to show.
  let synopsisText = "";
  const describe = namedButton(uiText("Description complète"), () => notice(i.title, synopsisText), globalThis.dockWindows ? "text" : "list");
  describe.disabled = true;
  actions.append(primaryActions, describe);
  const previewControls = el("div", null, "film-action-slot");
  actions.classList.add("film-actions");
  actions.append(previewControls);
  if (globalThis.dockWindows) actions.append(options);
  const synopsis = el("section", null, "film-synopsis");
  const title = el("h1", i.title);
  title.title = i.title;
  const crew = globalThis.dockWindows ? el("div", null, "film-crew") : null;
  col.append(title, tags, actions, synopsis, ...(crew ? [crew] : []));
  const media = el("aside", null, "detail-poster");
  media.append(sheetSleeve(i));
  const credits = el("section", null, "credits");
  box.dataset.layout = "film";
  box.replaceChildren(top, col, media, credits);
  if (globalThis.dockWindows) box.append(el("p", uiText("Directions : choisir  ·  Valider : ouvrir  ·  Lecture : regarder  ·  Retour : fermer"), "sheet-keys"));
  primaryActions.firstElementChild.focus({preventScroll:true});
  const observers = [];
  function disconnectReaders() {
    for (const observer of observers) observer.disconnect();
    observers.length = 0;
  }
  job.signal.addEventListener("abort", disconnectReaders, {once:true});
  // The title of the Mac: one line, reduced to sixty per cent of its size, then « … » (David, 6/12).
  function fitTitle() {
    const base = 2.04;
    let size = base;
    title.style.fontSize = "";
    while (title.scrollWidth > title.clientWidth + 1 && size > base * 0.6 + 0.001) {
      size = Math.max(base * 0.6, size * 0.94);
      title.style.fontSize = size.toFixed(3) + "em";
    }
  }
  // The observer measures the title once the sheet is laid out, before it is drawn: measuring it
  // here too forced one more layout of the whole sheet at the key that opens it (10/12).
  const titleObserver = new ResizeObserver(fitTitle);
  titleObserver.observe(title);
  // The synopsis of the Mac: as much of the story as its place holds, ended by « … »; the whole
  // of it stays one key away, in "Description complète".
  function fitSynopsis() {
    const story = synopsis.querySelector("p"), head = synopsis.querySelector("h3");
    if (!story) return;
    const style = getComputedStyle(synopsis);
    const room = synopsis.clientHeight - parseFloat(style.paddingTop || 0) - (head?.offsetHeight || 0);
    const line = parseFloat(getComputedStyle(story).lineHeight) || 20;
    story.style.webkitLineClamp = String(Math.max(1, Math.floor(room / line)));
  }
  const synopsisObserver = new ResizeObserver(fitSynopsis);
  synopsisObserver.observe(synopsis);
  // These two live for the whole sheet: the readers of the cast are put away and taken again at
  // every rendering, the title and the synopsis are measured once and kept.
  job.signal.addEventListener("abort", () => { titleObserver.disconnect(); synopsisObserver.disconnect(); }, {once:true});
  function pageControls(scroller, horizontal) {
    const nav = el("div", null, "film-pages");
    const keys = [-1, 1].map(step => namedButton(uiText(step < 0 ? "Page précédente" : "Page suivante"), () => {
      if (horizontal) scroller.scrollLeft += step * scroller.clientWidth * (document.documentElement.dir === "rtl" ? -1 : 1);
      else scroller.scrollTop += step * Math.max(1, scroller.clientHeight - parseFloat(getComputedStyle(scroller).lineHeight));
    }, step < 0 ? "back" : "next"));
    nav.append(...keys);
    nav.hidden = true;
    function update() {
      const room = horizontal ? scroller.clientWidth : scroller.clientHeight;
      const extent = horizontal ? scroller.scrollWidth : scroller.scrollHeight;
      nav.hidden = !room || extent <= room + 1;
      const pos = horizontal ? Math.abs(scroller.scrollLeft) : scroller.scrollTop;
      const focused = keys.indexOf(document.activeElement);
      keys[0].disabled = pos <= 1;
      keys[1].disabled = pos + room >= extent - 1;
      if (!nav.hidden && focused >= 0 && keys[focused].disabled)
        keys[1 - focused].focus({preventScroll:true});
    }
    const observer = new ResizeObserver(update);
    observer.observe(scroller);
    observers.push(observer);
    scroller.addEventListener("scroll", update, {passive:true});
    return nav;
  }
  const renderDetail = (info, ready) => {
    disconnectReaders();
    playable = info;
    const bg = safeImage(info.backdrop || info.art);
    if (bg && box.querySelector(".detail-bg")?.src !== bg) {
      box.querySelector(".detail-bg")?.remove();
      box.prepend(image(bg, "detail-bg"));
    }
    // The poster follows what the sheet knows of the title: when the provider had none and the
    // outside fills it, the sleeve is drawn again (lot 2, MISSION.md).
    const sleeveNow = media.querySelector(".sleeve");
    if (safeImage(info.art) && sleeveNow && sleeveNow.dataset.art !== safeImage(info.art)) sleeveNow.replaceWith(sheetSleeve(info));
    tags.replaceChildren();
    for (const tag of [info.year, info.duration, info.rating && "★ " + info.rating, info.country, ...String(info.genre || "").split(/[,·]/)])
      if (String(tag || "").trim()) tags.append(factBadge(String(tag).trim(), tag === info.year ? "calendar" : tag === info.duration ? "clock" : ""));
    // What the stream holds, as its provider says it: definition, HDR, codec, sound (10/12).
    for (const tag of Array.isArray(info.technical) ? info.technical : []) tags.append(badge(tag, "tech"));
    keyFor(i).then(key => { if (!job.signal.aborted && !tags.querySelector(".watch-marker")) markItem(tags, key); });
    preview?.update(info, previewControls, media, ready);
    synopsisText = String(info.synopsis || "");
    describe.disabled = !synopsisText.trim();
    if (info.synopsis) {
      synopsis.replaceChildren(el("h3", uiText("Synopsis"), "eyebrow"), el("p", info.synopsis));
      fitSynopsis();
    }
    credits.replaceChildren();
    crew?.replaceChildren();
    for (const [label, val] of [["Réalisation", info.director], ["Production", info.producer]]) {
      if (val && crew) {
        const line = el("p", uiText(label));
        line.append(el("span", String(val)));
        crew.append(line);
      } else if (val) credits.append(el("p", uiText(label) + "   " + val));
    }
    const cast = Array.isArray(info.cast) ? info.cast : String(info.cast || "").split(/[,;]/).filter(name => name.trim());
    if (!cast.length) return;
    const list = el("div", null, "cast-row");
    for (const person of cast) {
      const name = (typeof person === "string" ? person : person.name)?.trim();
      if (!name) continue;
      const card = el("div");
      const initials = name.split(/\s+/).slice(0,2).map(word => word[0]).join("");
      const portrait = el("div", initials, "cast-photo");
      card.append(portrait, el("strong", name));
      if (person.role) card.append(el("small", person.role));
      list.append(card);
      const supplied = safeImage(person.photo);
      const lookup = () => {
        if (sourceKey !== "demo" && document.body.dataset.sleeves !== "off" && !job.signal.aborted) observeCastPortrait(portrait, name, job.signal);
      };
      if (supplied) {
        const photo = image(supplied);
        photo.onerror = () => { photo.remove(); lookup(); };
        portrait.append(photo);
      } else lookup();
    }
    const heading = el("div", null, "film-cast-heading");
    heading.append(el("h3", uiText("Distribution"), "eyebrow"), pageControls(list, true));
    credits.append(heading, list);
  };
  // Lot 2 — ce que le fournisseur laisse vide est combé de l'extérieur, une fois par ouverture,
  // jamais pour les tuiles d'une grille : le résumé de la langue de l'interface (Wikipédia), les
  // faits TMDB avec la clé, et ce que le fournisseur donne prime toujours (MISSION.md, 10/12).
  const cachedMetadata = metadataCache.get(i.id);
  let supplied = cachedMetadata ? library.corrected({ ...i, ...cachedMetadata }, reference(i)) : i;
  let fill = {};
  const draw = ready => renderDetail({ ...supplied, ...Object.fromEntries(Object.entries(fill).filter(([key, value]) => value && !supplied[key])) }, ready);
  draw(!source?.details);
  let answered = false;
  // What the computer kept of the title shows at once, and stays when the provider does not answer.
  if (!cachedMetadata) void source?.keptDetails?.(i.id).then(data => {
    if (!data || answered || job.signal.aborted || !detail.open || shownItem !== i) return;
    supplied = library.corrected({ ...i, ...data }, reference(i));
    draw(true);
  });
  if (source?.details) {
    const request = new AbortController();
    const abort = () => request.abort();
    job.signal.addEventListener("abort", abort, {once:true});
    const timeout = setTimeout(abort, 8000);
    source.details(i.id, request.signal).catch(() => null).then(data => {
      clearTimeout(timeout);
      job.signal.removeEventListener("abort", abort);
      if (job.signal.aborted || !detail.open || shownItem !== i) return;
      if (data) {
        answered = true;
        supplied = library.corrected({ ...i, ...data }, reference(i));
        // Reopening may reuse the synopsis and artwork. Playback uses the current
        // catalogue or fresh provider response, and profile edits are applied at display time.
        const { url, alternatives, ...descriptiveMetadata } = data;
        metadataCache.delete(i.id);
        if (metadataCache.size >= 300) metadataCache.delete(metadataCache.keys().next().value);
        metadataCache.set(i.id, descriptiveMetadata);
        draw(true);
      }
      else preview?.update(i, previewControls, media, true);
    });
  }
  if (prefs.ficheFacts !== "off" && sourceKey !== "demo") {
    followFacts(i, interfaceLocale.slice(0, 2), tmdbKey(storeGet("tmdb-key", "")))
      .then(facts => {
        if (!facts || job.signal.aborted || !detail.open || shownItem !== i) return;
        fill = { synopsis: facts.synopsis, art: facts.art, backdrop: facts.backdrop, year: facts.year, genre: facts.genre, rating: facts.rating };
        draw(true);
      })
      .catch(() => {});
  }
}
async function seriesScreen(i) {
  shownItem = i;
  detailJob?.abort();
  const job = (detailJob = new AbortController());
  const box = $("#details");
  showDialog(detail);
  delete box.dataset.layout;
  box.replaceChildren(el("p", uiText("Chargement des saisons…"), "loading"));
  let entries;
  try {
    entries = (await source.episodes(i.id, job.signal)).map(ep => ({ ...ep, parentalSeries: i.id, group: i.group })).filter(permitted);
  } catch {
    if (!job.signal.aborted) {
      box.replaceChildren(
        namedButton(uiText("Retour aux séries"), () => detail.close(), "back"),
        el("p", uiText("Impossible de charger les épisodes.")),
      );
    }
    return;
  }
  if (job.signal.aborted || !detail.open) return;
  // The sheet of the series came with its episodes: its summary, its trailer, its seasons.
  const details = source.seriesDetails ? await source.seriesDetails(i.id, job.signal).catch(() => null) : null;
  if (job.signal.aborted || !detail.open) return;
  const series = details ? { ...details, ...Object.fromEntries(Object.entries(i).filter(([, value]) => value)) } : { ...i };
  const seasons = new Map();
  for (const ep of entries) {
    const n = String(ep.season ?? 1);
    if (!seasons.has(n)) seasons.set(n, []);
    seasons.get(n).push(ep);
  }
  const numbers = [...seasons.keys()].sort((a,b) => Number(a) - Number(b));
  const seriesKey = await keyFor(i);
  const keys = new Map(await Promise.all(entries.map(async ep => [ep.id, await keyFor(ep)])));
  if (job.signal.aborted || !detail.open) return;
  if (entries.length && library.activeProfile.followedSeries.some(s => s.id === reference(i))) {
    library.observeEpisodes(reference(i), entries.map(ep => itemReference(sourceScope(), ep.id)));
  }
  const legacy = storeGet("progress", {});
  const state = ep => viewed[keys.get(ep.id)] || { resumable: Number(legacy[keys.get(ep.id)]) >= 30 };
  const ordered = numbers.flatMap(number => seasons.get(number));
  const episodeItem = ep => ({ ...cleanEpisode(ep, keys.get(ep.id)), kind: "episode", seriesKey, seriesInfo: series, sequence: ordered });
  const resume = ordered.filter(ep => state(ep).resumable).sort((a,b) => (state(b).time || 0) - (state(a).time || 0))[0];
  const first = resume || ordered.find(ep => !state(ep).completed) || ordered[0];
  box.replaceChildren();
  const art = safeImage(series.backdrop || series.art);
  // Under Windows the sheet stands over the backdrop of its title in the catalogue, as on the Mac.
  const seasonWall = picture => {
    if (!globalThis.dockLook) return image(picture, "detail-bg season-bg");
    const wall = el("div", null, "detail-bg season-bg");
    globalThis.dockLook.backdrop(wall, picture, true, true);
    return wall;
  };
  if (art) box.append(seasonWall(art));
  const desktopSeries=!!globalThis.dockWindows;
  const rail = el("aside", null, "series-rail");
  const back = namedButton(uiText(desktopSeries ? "Retour au catalogue" : "Retour"), () => detail.close(), "back");
  const picker = el("div", null, "series-seasons");
  picker.setAttribute("aria-label", uiText("Saisons"));
  rail.append(back, namedButton(uiText("Options du titre"), () => itemTools(i,entries.map(ep=>itemReference(sourceScope(),ep.id))),"ellipsis"), sheetSleeve(series, "series-cover"), picker);
  const column = el("section", null, "series-episodes");
  const heading = el("div", null, "series-count");
  const seasonNote = el("p", null, "series-season-note");
  const grid = el("div", null, "episode-list");
  // One trailer for the whole series, with the key and the player of a film's sheet, never one per
  // episode (« je veux les bandes anonces dans la fiche série aussi comme pour les films, pas pour
  // chaque episode, juste pour chaque serie », David, 10/12). It plays over the panel of the episode.
  const trailerSlot = el("div", null, "film-action-slot series-trailer");
  column.append(badge(uiText("Série"), "kind-series"), el("h1", i.title), trailerSlot, heading, seasonNote, grid);
  const panel = el("aside", null, "series-preview");
  const side = el("div", null, "series-side");
  side.append(panel);
  box.dataset.layout = "episodes";
  if (desktopSeries) {
    // Keep the same episode buttons and state. Only their layout and the arrow axes differ.
    const options=rail.querySelector("button:nth-child(2)");
    const seriesTitle=column.querySelector("h1");
    const nature=column.querySelector(".kind-series");
    nature.prepend(icon("series"));
    rail.append(nature);
    options.classList.add("title-options");
    options.replaceChildren(icon("books"));
    options.title=uiText("Options du titre");
    options.setAttribute("aria-label",options.title);
    side.replaceChildren(rail.querySelector(".series-cover"));
    column.replaceChildren(seriesTitle,panel,heading,seasonNote);
    panel.titleOptions=options;
    box.append(rail,column,side,picker,grid);
    picker.onkeydown=event=>{
      const active=event.target.closest("[data-season]");
      if (!active) return;
      const rtl=document.documentElement.dir==="rtl";
      const move={
        ArrowDown:grid.querySelector("[aria-current]")||grid.querySelector("button"),
        ArrowUp:panel.querySelector("button")||back,
        [rtl?"ArrowLeft":"ArrowRight"]:active.nextElementSibling,
        [rtl?"ArrowRight":"ArrowLeft"]:active.previousElementSibling,
        Home:picker.firstElementChild,End:picker.lastElementChild,
      };
      if (Object.hasOwn(move,event.key)) {
        event.preventDefault();event.stopPropagation();move[event.key]?.focus();
      }
    };
    panel.addEventListener("keydown",event=>{
      if(event.key!=="ArrowDown") return;
      event.preventDefault();event.stopPropagation();
      picker.querySelector('[aria-pressed="true"]')?.focus();
    });
  } else box.append(rail, column, side);
  // The background and the cover follow what the sheet knows of the series: when what was
  // missing arrives from outside, they are drawn again (lot 2, MISSION.md).
  function dress() {
    box.querySelector(".season-bg")?.remove();
    const picture = safeImage(series.backdrop || series.art);
    if (picture) box.prepend(seasonWall(picture));
    const cover = (desktopSeries ? side : rail).querySelector(".sleeve");
    if (cover) cover.replaceWith(sheetSleeve(series, "series-cover"));
  }
  filmPreview(series, detail, job.signal, { ...trailerOptions(), hideWhenNone: true }).update(series, trailerSlot, side, true);
  const seasonName = n => n === "0" ? uiText("Spéciaux") : uiText("Saison %@", n);
  // Lot 4 point 5 (MISSION.md, 10/12) : the season the provider described keeps its own name
  // next to its number and its summary under the heading; the tabs stay light.
  const seasonFacts = details?.seasons instanceof Map ? details.seasons : null;
  let selectedRow, shown = { season: String(first?.season ?? numbers[0] ?? 1), episode: first?.id };
  for (const number of numbers) {
    const tab = button(seasonName(number), () => display(number));
    tab.dataset.season = number;
    const season=seasons.get(number);
    const watched=desktopSeries ? season.filter(ep=>state(ep).completed).length : 0;
    tab.append(el("small",(watched ? watched+"/" : "")+String(season.length)));
    picker.append(tab);
  }
  function select(ep, row) {
    ep = cleanEpisode(ep, keys.get(ep.id));
    if (selectedRow === row) return;
    shown = { season: String(ep.season ?? 1), episode: ep.id };
    selectedRow?.removeAttribute("aria-current");
    selectedRow = row;
    row.setAttribute("aria-current", "true");
    const still = el("div", null, "series-still");
    const photo = safeImage(spoiler(ep,keys.get(ep.id)) ? "" : ep.art || series.backdrop || series.art);
    if (photo) still.append(image(photo));
    const code = episodeCode(ep) || ep.title;
    still.append(badge(code));
    const tags = el("div", null, "tags");
    const year = ep.released || series.year;
    for (const tag of [...(desktopSeries ? [year, ep.duration] : [ep.duration, year]), (ep.rating || series.rating) && "★ " + (ep.rating || series.rating), ...String(series.genre || "").split(/[,·]/)]) {
      if (tag?.trim()) tags.append(factBadge(tag.trim(), tag === year ? "calendar" : tag === ep.duration ? "clock" : ""));
    }
    for (const tag of Array.isArray(ep.technical) ? ep.technical : []) tags.append(badge(tag, "tech"));
    const actions = el("div", null, "inline");
    const primaryActions = el("div", null, "detail-primary-actions");
    const action=desktopSeries && state(ep).resumable ? uiText("Reprendre") : uiText("Regarder");
    primaryActions.append(captionedKey(action + " " + code, () => openPlayer(episodeItem(ep)), "play", "accent", code), filmFavorite(i));
    const mark=watchedButton({ ...ep, seriesKey }, keys.get(ep.id),()=>{
      if (!detail.open || job.signal.aborted) return;
      display(String(ep.season ?? 1),ep.id);
      panel.querySelector(".episode-watch-toggle")?.focus({preventScroll:true});
    });
    mark.classList.add("episode-watch-toggle");actions.append(primaryActions,mark);
    const masked = spoiler(ep, keys.get(ep.id));
    if (masked) actions.append(namedButton(uiText("Révéler cet épisode"), () => { revealedEpisodes.add(keys.get(ep.id)); display(String(ep.season ?? 1), ep.id); },"eye"));
    const synopsis = masked ? "" : ep.synopsis || series.synopsis;
    if (synopsis) actions.append(namedButton(uiText("Description complète"), () => notice(ep.title, synopsis), desktopSeries ? "text" : "list"));
    if (desktopSeries) {
      mark.classList.add("sign-only");
      mark.title=mark.getAttribute("aria-label");
      mark.querySelector(".symbol")?.replaceWith(icon(state(ep).completed ? "checkedfull" : "checked"));
      actions.append(trailerSlot,panel.titleOptions);
      const name=[seasonName(shown.season),uiText("Épisode %@",ep.episode)];
      if (ep.title && ep.title!==name[1]) name.push(ep.title);
      panel.replaceChildren(tags,actions);
      const entry=state(ep);
      if (entry.resumable && Number.isFinite(entry.fraction)) {
        const status=el("div",null,"episode-resume");
        const progress=el("progress");
        progress.value=entry.fraction;
        progress.setAttribute("aria-label",uiText("Position de lecture"));
        status.append(progress,el("small",uiText("À reprendre")+" · "+Math.round(entry.fraction*100)+" %"));
        panel.append(status);
      }
      panel.append(el("h2",name.join(" · "),"eyebrow"));
    } else panel.replaceChildren(still, el("h2", ep.title), tags, actions);
    if (synopsis) panel.append(el("p", synopsis));
  }
  /** `quiet`: what was missing has come from outside; the remote stays where it is. */
  function display(number, preferred, quiet = false) {
    const rowHeld = grid.contains(document.activeElement), panelHeld = panel.contains(document.activeElement), place = grid.scrollTop,
      across = grid.scrollLeft;
    for (const tab of picker.children) tab.setAttribute("aria-pressed", String(tab.dataset.season === number));
    const list = seasons.get(number) || [];
    const fact = seasonFacts?.get(Number(number));
    const own = fact && !profileSettings().hideSpoilers ? ownSeasonName(fact.name) : undefined;
    if (desktopSeries) {
      const completed=list.filter(ep=>state(ep).completed).length;
      const counter=picker.querySelector('[aria-pressed="true"] small');
      if (counter) counter.textContent=(completed ? completed+"/" : "")+list.length;
      heading.hidden=!own;
    }
    heading.replaceChildren(el("strong", own ? seasonName(number) + " — " + own : seasonName(number)),
      el("span", textCount(list.length, "épisode", "épisodes")));
    seasonNote.textContent = profileSettings().hideSpoilers ? "" : fact?.synopsis || "";
    grid.replaceChildren();
    let target;
    for (const [index, original] of list.entries()) {
      const ep = cleanEpisode(original, keys.get(original.id));
      const row = button("", () => openPlayer(episodeItem(ep)));
      const entry = state(ep);
      if (desktopSeries) episodeCard(row, ep, series, index, entry);
      else {
        const photo = safeImage(ep.art || series.art);
        if (photo) row.append(image(photo, "episode-art"));
        const title = el("span", null, "episode-name");
        title.append(el("small", uiText("Épisode %@", ep.episode)), el("strong", ep.title));
        row.append(title);
        if (entry.resumable && Number.isFinite(entry.fraction)) {
          const progress = el("progress");
          progress.value = entry.fraction;
          progress.setAttribute("aria-label", uiText("Position de lecture"));
          title.append(progress);
        }
        if (ep.duration) row.append(el("small", ep.duration, "episode-duration"));
      }
      markItem(row, keys.get(ep.id));
      row.onfocus = () => select(ep, row);
      row.onpointermove = event => {
        if (event.pointerType !== "touch" && (event.movementX || event.movementY)) select(ep, row);
      };
      grid.append(row);
      if (ep.id === preferred) target = row;
    }
    const activeSeason = picker.querySelector('[aria-pressed="true"]');
    activeSeason?.scrollIntoView({block:"nearest",inline:"nearest"});
    const row = target || grid.firstElementChild;
    if (!quiet || rowHeld) row?.focus();
    else {
      grid.scrollTop = place;
      grid.scrollLeft = across;
      if (!panelHeld) row?.onfocus();
      else if (row) { selectedRow = row; row.setAttribute("aria-current", "true"); }
    }
    if (!list.length) { panel.replaceChildren(); grid.append(el("p", uiText("Aucun épisode disponible."))); }
  }
  grid.onkeydown = event => {
    const row = event.target.closest("button");
    if (!row) return;
    const rtl = document.documentElement.dir === "rtl";
    const season = picker.querySelector('[aria-pressed="true"]');
    if (desktopSeries) {
      const dest={ArrowUp:season,ArrowDown:null,Home:grid.firstElementChild,End:grid.lastElementChild,
        [rtl?"ArrowRight":"ArrowLeft"]:row.previousElementSibling,
        [rtl?"ArrowLeft":"ArrowRight"]:row.nextElementSibling};
      if (Object.hasOwn(dest,event.key)) {
        event.preventDefault();event.stopPropagation();dest[event.key]?.focus();
      }
      return;
    }
    const dest = {ArrowUp: row.previousElementSibling || season, ArrowDown: row.nextElementSibling,
      [rtl ? "ArrowRight" : "ArrowLeft"]: season,
      [rtl ? "ArrowLeft" : "ArrowRight"]: panel.querySelector("button")}[event.key];
    if (dest) { event.preventDefault(); event.stopPropagation(); dest.focus(); }
  };
  display(String(first?.season ?? numbers[0] ?? 1), first?.id);
  if (desktopSeries) panel.querySelector(".accent")?.focus({preventScroll:true});
  const refreshAfterPlayer=()=>{if (detail.open && !job.signal.aborted) display(shown.season,shown.episode);};
  detail.addEventListener("flux-playback-return",refreshAfterPlayer);
  job.signal.addEventListener("abort",()=>detail.removeEventListener("flux-playback-return",refreshAfterPlayer),{once:true});
  // Lot 2 — la fiche de la série et ses épisodes, combés de l'extérieur une fois par ouverture :
  // les images d'épisodes servent dans toutes les langues, leurs résumés en anglais seulement,
  // et ce que le fournisseur donne prime toujours (MISSION.md, 10/12).
  if (prefs.ficheFacts !== "off" && sourceKey !== "demo") {
    followFacts(i, interfaceLocale.slice(0, 2), tmdbKey(storeGet("tmdb-key", "")))
      .then(facts => {
        if (!facts || job.signal.aborted || !detail.open || shownItem !== i) return;
        let changed = false;
        if (facts.synopsis && !series.synopsis) { series.synopsis = facts.synopsis; changed = true; }
        if (facts.backdrop && !series.backdrop) { series.backdrop = facts.backdrop; changed = true; }
        if (facts.art && !series.art) { series.art = facts.art; changed = true; }
        for (const ep of entries) {
          const fact = episodeOf(facts.episodes, ep);
          if (!fact) continue;
          if (!ep.art && fact.image) { ep.art = fact.image; changed = true; }
          if (!ep.synopsis && fact.synopsis) { ep.synopsis = fact.synopsis; changed = true; }
        }
        if (!changed) return;
        dress();
        display(shown.season, shown.episode, true);
      })
      .catch(() => {});
  }
}
/** `family`: "function" for what filters or does something, "starred" for the favourites. */
function sideRow(label, fn, sym, selected = false, n = null, family = "") {
  const b = button(label, fn, sym, "side-row" + (selected ? " selected" : "") + (family ? " " + family : ""));
  if (n !== null) b.append(el("small", String(n)));
  if (selected) b.append(icon("check"));
  return b;
}
async function browse(path, previousRow) {
  catalogGrid?.destroy(); catalogGrid = null;
  gridObserver?.disconnect();
  clearCatalogFront();
  // The control that was pressed is drawn again, or gone: the remote goes to `place`.
  function keepRemote(place) {
    if (tvRemote && route() === path && document.activeElement === document.body)
      (main.querySelector(place) || roomEntry())?.focus();
  }
  const gen = ++viewGeneration,
    scope = rooms[path]?.kind ? path : activeScope,
    r = rooms[scope],
    kind = r.kind;
  const windows = !!globalThis.dockWindows, windowsRoom = windows && !!rooms[path]?.kind;
  const grouping = windowsRoom && kind!=="live" ? prefs.catalogGrouping : "provider";
  const facets = catalogGroups(grouping,windows && prefs.catalogGroupOrder==="list",windows ? interfaceLocale : "fr",uiText);
  if (windows) sortOrder = kind==="live" ? "" : prefs.catalogOrder;
  const frame = el(
      "section",
      null,
      "workbench catalog" + (folded ? " folded" : ""),
    ),
    side = el("aside", null, "sidebar glass");
  const content = el("section", null, "catalog-content"),
    top = el("div", null, "catalog-top"),
    titles = el("div", null, "title-block");
  const header = el(
      "h1",
      path === "favoris"
        ? uiText("Favoris") + " · " + (scope === "direct" ? uiText("Chaînes TV") : r.title)
        : path === "recherche"
          ? uiText("Recherche")
          : r.screen,
    ),
    summary = el("small");
  titles.append(header, summary);
  // The catalogue can finish indexing while someone is typing. Restore the
  // editing position only when we redraw the same room in the same library.
  frame.dataset.catalogLocation = JSON.stringify([path, scope, library.activeProfileID, sourceScope()]);
  const editing = document.activeElement;
  const keepCaret = editing?.matches(".catalog-search input") &&
    editing.closest(".catalog")?.dataset.catalogLocation === frame.dataset.catalogLocation;
  const caret = keepCaret ? [editing.selectionStart, editing.selectionEnd, editing.selectionDirection] : null;
  const search = el("input");
  search.type = "search";
  search.value = query;
  let redrawSearch;
  search.oninput = () => {
    query = search.value;
    page = 0;
    redrawSearch?.();
  };
  const placeholder = uiText({
    direct: "Rechercher une chaîne",
    films: "Rechercher un film",
    series: "Rechercher une série",
  }[scope]);
  search.placeholder = placeholder;
  search.setAttribute("aria-label", placeholder);
  const searchBox = el("label", null, "catalog-search");
  searchBox.append(icon("search"), search);
  const reveal = namedButton(
    uiText("Afficher les catégories"),
    () => {
      folded = false;
      browse(path).then(() => keepRemote(".side-row.selected"));
    },
    "layout",
  );
  reveal.className = "reveal";
  reveal.hidden = !folded;
  if (folded) top.append(screenNavigation(leaveScreen, backLabel()));
  top.append(reveal, titles, searchBox);
  // The Mac keeps one line above its catalogue: the filters belong to the search screen there, and
  // what is rarer to the menu of a title and to the settings.
  const filters = namedButton(uiText("Filtres de recherche"), () => openFilters(kind, path), windows ? "filter" : "search");
  if (!windows || path === "recherche") top.append(filters);
  if (path === "recherche" && kind === "live") top.append(namedButton(uiText("Rechercher dans le guide"),programmeSearch,"clock"));
  if (!library.activeProfile.isChild && (!windows || resultSelection)) {
    const several = namedButton(uiText("Sélection multiple"), () => {
      if (resultSelection) selectionTools();
      else { resultSelection = new Map(); browse(path).then(() => keepRemote("[data-several]")); }
    }, "list");
    several.dataset.several = "";
    top.append(several);
  }
  if (windows) {
    showDisplay = () => {
      const dialog=$("#message-dialog"), body=$("#message-body"), selected=lastFocus;
      body.replaceChildren(el("h2",uiText("Affichage")));
      let update;
      displayPanel(body,prefs,(key,value)=>{
        if (prefs[key]===value || route()!==path) return;
        savePref(key,value);
        update=browse(path);
      },{live:kind==="live",grouped:windowsRoom});
      body.append(namedButton(uiText("Terminé"),()=>dialog.close(),"check"));
      dialog.addEventListener("close",async()=>{
        await update;
        if(route()!==path || dialog.open) return;
        await gridDrawn;
        lastFocus=selected; catalogGrid?.focusSelected();
      },{once:true});
      showDialog(dialog);
    };
    selectSeveral = () => { resultSelection = new Map(); browse(path).then(() => main.querySelector("[data-several]")?.focus()); };
    top.oncontextmenu = event => {
      if (event.target.closest("input")) return;
      event.preventDefault(); showDisplay();
    };
  } else if (scope !== "direct") {
    // The list of the provider, A to Z, then the latest added first when the provider dates its
    // titles (« recupere le max d'informations depuis le flux iptv », David, 10/12).
    const dated = (projection?.byKind[kind] || []).some(item => item.added);
    const orders = ["", "az", ...(dated ? ["recent"] : [])];
    if (projection && !orders.includes(sortOrder)) sortOrder = "";
    const orderNames = { "": "liste du fournisseur", az: "A à Z", recent: "les plus récents" };
    const order = namedButton(uiText("Changer l’ordre des titres"), () => {
      sortOrder = orders[(orders.indexOf(sortOrder) + 1) % orders.length];
      page = 0;
      named();
      redrawSearch?.();
    }, "list");
    const named = () => order.title = uiText("Ordre des titres : %@", uiText(orderNames[sortOrder]));
    named();
    top.append(order);
  }
  const again = namedButton(uiText("Actualiser"), refresh, "refresh");
  again.dataset.refresh = "";
  top.append(again);
  const axisButton = button("", () => {
    savePref("catalogScrollAxis", prefs.catalogScrollAxis === "horizontal" ? "vertical" : "horizontal");
    syncAxisButton();
    catalogGrid?.setAxis(prefs.catalogScrollAxis);
    axisButton.focus();
  }, windows ? "direction" : "grid", "catalog-axis");
  axisButton.dataset.catalogAxis = "true";
  const axisLabel = el("span");
  axisButton.append(axisLabel);
  function syncAxisButton() {
    const horizontal = prefs.catalogScrollAxis === "horizontal";
    axisLabel.textContent = uiText(horizontal ? "Horizontal" : "Vertical");
    axisButton.setAttribute("aria-label", uiText("Défilement du catalogue") + " · " + axisLabel.textContent);
    if(windows) {
      axisButton.title = axisButton.getAttribute("aria-label");
      axisButton.querySelector(".symbol").replaceWith(icon(horizontal ? "across" : "direction"));
    }
    axisButton.setAttribute("aria-pressed", String(horizontal));
  }
  axisButton.addEventListener("keydown", event => {
    if (event.key !== "ArrowDown" || event.ctrlKey || event.altKey || event.metaKey) return;
    event.preventDefault(); event.stopPropagation(); catalogGrid?.focusSelected();
  });
  syncAxisButton();
  if (windows) top.insertBefore(axisButton, again); else top.append(axisButton);
  const zones = namedButton(uiText("Parcourir les zones"), cycleZone, "layout");
  zones.className = "pill catalog-zones";
  if (windows && globalThis.dockLook) zones.replaceChildren(...globalThis.dockLook.zones(["top", "column", "content", "dock"]));
  else zones.append(icon("remote"));
  top.append(zones);
  const banner = el("div", null, "catalog-banner");
  const grid = el(
    "div",
    null,
    "media-grid " + (kind === "live" ? "channels" : "posters"),
  );
  if (windows && kind !== "live") grid.dataset.look = prefs.catalogLook;
  const stage = el("div", null, "grid-stage glass");
  stage.append(grid);
  content.append(top, banner, stage);
  frame.append(side, content);
  main.replaceChildren(frame);
  if (caret) {
    search.focus({preventScroll:true});
    search.setSelectionRange(...caret);
  }
  const sideTop = el("div", null, "side-title");
  sideTop.append(
    screenNavigation(leaveScreen, backLabel()),
    el(
      "h2",
      path === "recherche"
        ? uiText("Recherche")
        : path === "favoris"
          ? uiText("Favoris")
          : r.title,
      "eyebrow",
    ),
    namedButton(
      uiText("Replier la colonne"),
      () => {
        folded = true;
        browse(path).then(() => keepRemote(".reveal"));
      },
      "layout",
    ),
  );
  side.append(sideTop);
  function sayLoading() {
    if (gen !== viewGeneration || grid.childNodes.length) return;
    grid.classList.add("empty-grid");
    grid.append(icon("refresh"), el("h2", uiText("Chargement du catalogue…")));
  }
  // Without its catalogue a room has no list to offer: an empty one would say « Aucun titre », and
  // forget the countries and the category that were kept for it.
  if (!projection) {
    frame.classList.add("awaits-catalog");
    sayLoading();
    if (path === "recherche" && !query) search.focus();
    return;
  }
  setTimeout(sayLoading, 500);
  const items = projection.byKind[kind] || [];
  let subset = items;
  if (windows && autoShelf(sublist) && autoPlace(prefs, autoShelf(sublist)) === "off") sublist = "";
  const shelf = windows && (windowsRoom || path === "favoris") && autoShelf(sublist)?.kind === kind ? autoShelf(sublist) : null;
  const resume = windowsRoom && kind === "movie" && sublist === ":recents";
  const personalFolder = sublist.startsWith("personal:") && (path === "favoris" || windowsRoom);
  const keysNeeded = !shelf && !resume && !personalFolder && (Boolean(sublist) || path === "favoris");
  const listRows = el("div");
  let rows = [];
  side.append(listRows);
  function choose(fn) {
    stopPreview();
    page = 0;
    lastFocus = "";
    fn();
    const active=document.activeElement;
    const anchor=listRows.classList.contains("guide-scopes") && listRows.contains(active)
      ? active.getBoundingClientRect().top-listRows.getBoundingClientRect().top : undefined;
    browse(path, anchor)
      .then(() => keepRemote(".side-row.selected"));
  }
  /** Favourites on Windows: the name of the list on screen and, as on the Mac, the keys that put it in
      the dock, rename it or remove it. */
  function favoriteTop() {
    const room = scope === "direct" ? uiText("Chaînes TV") : r.title, name = sublist || "Favoris";
    const rule = personalFolder && [...library.activeProfile.smartShelves, ...library.activeProfile.collections].find(one => "personal:" + one.id === sublist);
    const list = !shelf && Object.hasOwn(favorites, name), own = list && name !== "Favoris";
    if (sublist.startsWith("dock:")) { header.textContent = "Dock · " + folderPath(whole(readSections()), sublist.slice(5)); return; }
    header.textContent = [shelf ? uiText(shelf.title) : rule ? rule.name : list && !own ? uiText("Favoris") : name, room].join(" · ");
    const id = shelf ? sublist : rule ? rule.id : list ? "list:" + stackID(kind, name) : "";
    if (!id) return;
    const row = el("div", null, "list-keys");
    again.before(row);
    const named = (label, sign, run) => {
      const key = namedButton(uiText(label), run, sign);
      key.classList.add("list-key");
      return key;
    };
    const show = focus => {
      const shown = inDock(id);
      const dockKey = named(shown ? "Retirer du dock" : "Dossier dans le dock", "dockbar", () => { setStack(id, !shown); show(0); });
      dockKey.setAttribute("aria-pressed", String(shown));
      row.replaceChildren(dockKey, ...own ? [named("Renommer", "pencil", rename), named("Supprimer", "trash", remove)] : []);
      if (focus !== undefined) row.children[focus]?.focus();
    };
    function rename() {
      const form = el("form"), field = el("input");
      field.value = name; field.maxLength = 45; field.placeholder = uiText("Nom de la liste");
      field.setAttribute("aria-label", field.placeholder);
      const save = named("Enregistrer", "check", () => form.requestSubmit());
      save.type = "button";
      const cancel = named("Annuler", "close", () => show(1), true);
      cancel.type = "button";
      form.append(field, save, cancel);
      form.onkeydown = event => { if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); show(1); } };
      field.oninput = () => { field.removeAttribute("aria-invalid"); field.title = ""; };
      form.onsubmit = event => {
        event.preventDefault();
        const next = field.value.trim();
        if (next === name) { show(1); return; }
        if (!renameList(name, next)) { field.setAttribute("aria-invalid", "true"); field.title = uiText("Nom déjà utilisé ou trop long."); field.focus(); return; }
        choose(() => { sublist = next; });
      };
      row.replaceChildren(form);
      field.focus(); field.select();
    }
    function remove() {
      const elsewhere = savedKeys(name).some(key => { const held = favoriteIndex.get(key); return held && held.kind !== kind; });
      const cancel = named("Annuler", "close", () => show(2));
      const sure = named("Supprimer", "trash", () => { if (deleteList(name)) choose(() => { sublist = ""; }); else show(2); });
      sure.setAttribute("aria-pressed", "true");
      row.replaceChildren(el("strong", uiText(elsewhere ? "Supprimer cette liste et ses titres des autres catalogues ?" : "Supprimer cette liste ?")), cancel, sure);
      cancel.focus();
    }
    show();
  }
  const favoriteKeys = new Map(Object.keys(favorites).map(name => [name, savedKeys(name)]));
  const hasFavorites = [...favoriteKeys.values()].some(keys => keys.length);
  // The keys of a whole list take seconds on a box: a room opens without them, and says how many
  // favourites it holds when they are read.
  const keysFirst = path === "favoris" || keysNeeded || shelf || resume || activeQuery.watched !== "any";
  const begun = windows && (recent.length > 0 || Object.keys(viewed).length > 0);
  const favoriteIndex = keysFirst && (hasFavorites || begun) ? await indexItems() : new Map();
  if (gen !== viewGeneration || route() !== path) return;
  // A list counts all it holds, whatever the languages kept of its kind: three Spanish series
  // kept, the series filtered on French, and every list said 0 (David, 10/12 : « gros souci
  // favoris zero dans serie-favoris et dans menu favoris full »).
  const listCount = (keys, mediaKind, index = favoriteIndex) => keys.reduce((count, key) =>
    count + Number(index.get(key)?.kind === mediaKind), 0);
  if (windows && path === "favoris") favoriteTop();
  if (path === "recherche" || path === "favoris") {
    for (const [k, which] of Object.entries(rooms).filter(([, v]) => v.kind)) {
      if (path === "recherche") {
        listRows.append(
          sideRow(
            k === "direct" ? uiText("Chaînes") : which.title,
            () =>
              choose(() => {
                activeScope = k;
                subgroup = "";
                sublist = "";
              }),
            which.icon,
            k === scope,
            null,
            "function",
          ),
        );
      } else {
        listRows.append(
          el("h3", k === "direct" ? uiText("Chaînes TV") : which.title, "eyebrow"),
        );
        for (const [name, ids] of favoriteKeys)
          listRows.append(
            sideRow(
              name,
              () =>
                choose(() => {
                  activeScope = k;
                  sublist = name;
                  subgroup = "";
                }),
              windows && name !== "Favoris" ? "liststar" : "star",
              k === scope && (sublist || "Favoris") === name,
              listCount(ids, which.kind),
              name === "Favoris" ? "starred" : "",
            ),
          );
        listRows.append(
          sideRow(
            uiText("Nouvelle liste"),
            () => {
              const dialog = $("#message-dialog");
              const f = el("form");
              const name = el("input");
              name.placeholder = uiText("Nom de la liste");
              name.required = true;
              name.maxLength = 45;
              name.oninput = () => name.setCustomValidity("");
              f.append(
                el("h2", uiText("Nouvelle liste")),
                name,
                renameKey(el("button", null, "sign-key"), uiText("Créer"), "check"),
                namedButton(uiText("Annuler"), () => dialog.close(), "close", "action-cancel"),
              );
              f.onsubmit = (e) => {
                e.preventDefault();
                const n = name.value.trim();
                if (!n) return;
                if (["__proto__", "constructor", "prototype"].includes(n) || /^(auto:|dock:|personal:|:)/.test(n) || Object.hasOwn(favorites, n)) {
                  name.setCustomValidity(uiText("Nom déjà utilisé ou trop long."));
                  name.reportValidity();
                  return;
                }
                Object.defineProperty(favorites, n, {
                  value: [],
                  writable: true,
                  configurable: true,
                  enumerable: true,
                });
                if (!keptOrTold(storePut("collections", favorites))) delete favorites[n];
                dialog.close();
                choose(() => {
                  sublist = n;
                  activeScope = k;
                });
              };
              $("#message-body").replaceChildren(f);
              showDialog(dialog);
            },
            "plus",
            false,
            null,
            "function",
          ),
        );
        // The libraries that fill themselves, as on the Mac.
        if (windows) for (const one of autoShelves) {
          const id = "auto:" + one.name;
          if (one.kind !== which.kind || autoPlace(prefs, one) === "off") continue;
          const count = autoRows(one, favoriteIndex).length;
          if (!count && sublist !== id) continue;
          listRows.append(sideRow(uiText(one.title), () => choose(() => { activeScope = k; sublist = id; subgroup = ""; }),
            one.sign, k === scope && sublist === id, count));
        }
        // What the dock keeps, section by section: a folder opened from
        // its fan stays here, selected, even when it holds none of the
        // kind (David, 6/12).
        const shelves = windows ? whole(readSections()) : readSections();
        for (const dockSection of windows ? treeOf(shelves).map(one => one.section) : shelves) {
          const dockID = "dock:" + dockSection.id;
          const dockCount = listCount(windows ? keysUnder(shelves, dockSection.id) : dockSection.keys, which.kind);
          if (!dockCount && sublist !== dockID) continue;
          listRows.append(
            sideRow(
              "Dock · " + (windows ? folderPath(shelves, dockSection.id) : dockSection.name),
              () =>
                choose(() => {
                  activeScope = k;
                  sublist = dockID;
                  subgroup = "";
                }),
              windows ? folderSign(dockSection) : dockSection.folder ? "folder" : "layout",
              k === scope && sublist === dockID,
              dockCount,
            ),
          );
        }
      }
    }
    if (path === "recherche")
      listRows.append(
        sideRow(
          uiText("Effacer la recherche"),
          () => {
            query = "";
            search.value = "";
            draw();
            search.focus();
          },
          "refresh",
          false,
          null,
          "function",
        ),
      );
  } else {
    const regions = [...new Set(items.map(localeFor))].sort((a,b) =>
      localeName(a, kind).localeCompare(localeName(b, kind), "fr"));
    selectedRegions = selectedRegions.filter(code => regions.includes(code));
    subset = selectedRegions.length ? items.filter(i => selectedRegions.includes(localeFor(i))) : items;
    const counts = new Map();
    for (let at=0; at<subset.length; at++) {
      if (grouping!=="provider" && at && at%1024===0) {
        await pause();
        if (gen!==viewGeneration || route()!==path) return;
      }
      const key=facets.key(subset[at]);
      if (key) counts.set(key,(counts.get(key)||0)+1);
    }
    if (subgroup && !counts.has(subgroup)) subgroup = "";
    const allRegions = kind === "live" ? uiText("Tous les pays") : uiText("Toutes les langues");
    const lang = button(
      selectedRegions.length ? selectedRegions.map(code => localeName(code, kind)).join(", ") : allRegions,
      () => {
        const d = $("#message-dialog"), b = $("#message-body");
        b.replaceChildren(el("h2", kind === "live" ? uiText("Pays") : uiText("Langues")));
        const original = [...selectedRegions];
        const rows = new Map();
        const search=el("input");
        search.type="search";
        search.placeholder=kind==="live" ? uiText("Rechercher un pays") : uiText("Rechercher une langue");
        search.setAttribute("aria-label",search.placeholder);
        b.append(search);
        const firstMatch=()=>[...rows.values()].find(row=>!row.hidden) || b.querySelector(".action-confirm");
        search.oninput=()=>{
          const term=normalized(search.value.trim());
          for(const [code,row] of rows) row.hidden=!!term && (!code || !normalized(code+" "+row.textContent).includes(term));
        };
        d.exitRegionSearch=()=>{
          if(document.activeElement!==search) return false;
          firstMatch()?.focus();return true;
        };
        search.onkeydown=event=>{
          if(event.isComposing || !["ArrowDown","Escape","BrowserBack","GoBack"].includes(event.key)) return;
          event.preventDefault();event.stopPropagation();d.exitRegionSearch();
        };
        const keyboardBack=event=>{if(d.exitRegionSearch()) event.preventDefault();};
        d.addEventListener("cancel",keyboardBack);
        function mark() {
          for (const [code, row] of rows) {
            const on = code ? selectedRegions.includes(code) : !selectedRegions.length;
            row.setAttribute("aria-pressed", String(on));
            row.firstElementChild.style.visibility = on ? "visible" : "hidden";
          }
        }
        for (const code of ["", ...regions]) {
          const row = button(code ? localeName(code, kind) : allRegions, () => {
            if (!code) selectedRegions = [];
            else if (selectedRegions.includes(code)) selectedRegions = selectedRegions.filter(value => value !== code);
            else selectedRegions = [...selectedRegions, code];
            mark();
          }, "check", "assign-row");
          rows.set(code, row); b.append(row);
        }
        mark();
        b.append(namedButton(uiText("Terminé"), () => d.close(), "check", "action-confirm"));
        d.addEventListener("close", () => {
          d.removeEventListener("cancel",keyboardBack); delete d.exitRegionSearch;
          if (route() !== path || gen !== viewGeneration) return;
          if (original.join() !== selectedRegions.join()) {
            regionPreferences[scope] = selectedRegions;
            if (source.filterID) storePut("regions." + source.filterID, regionPreferences);
            categoryQuery = ""; page = 0; lastFocus = "";
            browse(path).then(() => main.querySelector(".region")?.focus());
          } else lang.focus();
        }, {once: true});
        showDialog(d);
        (rows.get(selectedRegions[0]) || rows.get("")).focus();
      }, windows && kind !== "live" ? "bubble" : "globe", "region",
    );
    const catInput = el("input");
    catInput.type = "search";
    catInput.placeholder = uiText("Filtrer les catégories");
    catInput.value = categoryQuery;
    catInput.setAttribute("aria-label", catInput.placeholder);
    // The filter above the countries: "filtre au-dessus de langue" (David, 2/12). The remote
    // goes from the list to the countries and back without crossing a field of text.
    if (path==="direct" && (windowsRoom || tvRemote)) {
      side.classList.add("guide-column");
      listRows.classList.add("guide-scopes");
      const guide=guideShortcuts(frame,()=>desktopGuide(rows,lastFocus),windowsRoom);
      sideTop.after(guide);
    }
    if (windows) {
      const box = el("label", null, "side-filter");
      box.append(icon("search"), catInput);
      sideTop.parentNode.insertBefore(box, listRows);
      // Titles without any known language leave nothing to choose: the Mac shows no row then.
      if (kind === "live" || regions.some(code => code !== "unclassified")) {
        if (selectedRegions.length > 1) {
          lang.lastChild.textContent = localeName(selectedRegions[0], kind);
          lang.append(el("small", "+" + (selectedRegions.length - 1)));
        }
        lang.classList.toggle("selected", selectedRegions.length > 0);
        lang.append(icon("updown"));
        side.insertBefore(lang, listRows);
      }
    } else listRows.append(catInput, lang);
    const starred = sideRow(
      uiText("Favoris"),
      () =>
        choose(() => {
          sublist = "Favoris";
          subgroup = "";
        }),
      "star",
      sublist === "Favoris",
      listCount(favoriteKeys.get("Favoris"), kind),
      "function starred",
    );
    if (hasFavorites && !keysFirst) {
      const held = starred.querySelector("small");
      held.textContent = "";
      void indexItems().then(index => { held.textContent = String(listCount(favoriteKeys.get("Favoris"), kind, index)); });
    }
    listRows.append(
      sideRow(
        r.all,
        () =>
          choose(() => {
            subgroup = "";
            sublist = "";
          }),
        "grid",
        !subgroup && !sublist,
        subset.length,
        "function",
      ),
      starred,
    );
    if (windowsRoom) {
      // The lists of the Mac, under the favourites: those that hold titles of this kind, then the
      // libraries that fill themselves, the rules and the collections. None before it holds anything.
      const listed = (id, label, sign, family = "") => {
        const row = sideRow(label, () => choose(() => { sublist = id; subgroup = ""; }), sign, sublist === id, 0, "function" + family);
        const count = row.querySelector("small");
        row.told = held => { count.textContent = String(held); row.hidden = !held && sublist !== id; };
        row.told(0);
        listRows.append(row);
        return row;
      };
      const own = [...favoriteKeys].filter(([name]) => name !== "Favoris").map(([name, keys]) => [listed(name, name, "liststar"), keys]);
      const filled = autoShelves.filter(one => one.kind === kind && one.name !== "resumeFilms" && autoPlace(prefs, one) !== "off")
        .map(one => [listed("auto:" + one.name, uiText(one.title), one.sign, " watched"), one]);
      const profile = library.activeProfile;
      const ruled = [...profile.smartShelves.filter(one => one.enabled !== false && one.kind === kind && (!one.sourceID || one.sourceID === sourceScope())), ...kind === "live" ? [] : profile.collections]
        .map(one => [listed("personal:" + one.id, one.name, "liststar"), one]);
      const tell = async () => {
        if (hasFavorites || begun) {
          const index = await indexItems();
          if (gen !== viewGeneration || route() !== path) return;
          for (const [row, keys] of own) row.told(listCount(keys, kind, index));
          for (const [row, one] of filled) row.told(autoRows(one, index).length);
        }
        for (const [row, one] of ruled) {
          const held = await folderItems(one.id);
          if (gen !== viewGeneration || route() !== path) return;
          row.told(held.filter(item => item.kind === kind).length);
        }
      };
      void tell().catch(() => {});
      if (shelf) header.textContent = uiText(shelf.title);
      else if (resume) header.textContent = uiText("À reprendre");
      else if (personalFolder) header.textContent = ruled.find(([, one]) => "personal:" + one.id === sublist)?.[1].name || header.textContent;
      else if (sublist) header.textContent = sublist === "Favoris" ? uiText("Favoris") : sublist;
    }
    if (kind === "movie")
      listRows.append(
        sideRow(
          uiText("À reprendre"),
          () =>
            choose(() => {
              sublist = ":recents";
              subgroup = "";
            }),
          windows ? "history" : "clock",
          sublist === ":recents",
          null,
          "function",
        ),
      );
    listRows.append(el("h3", uiText(headings[grouping]||headings.provider), "eyebrow"));
    const cats = el("div");
    listRows.append(cats);
    function categories() {
      cats.replaceChildren();
      const needle = normalized(categoryQuery);
      const ordered = [...counts].sort(windows ? facets.compare : ([a],[b])=>a.localeCompare(b,"fr"));
      for (const [g,n] of ordered) {
        const label=facets.label(g);
        if (!normalized(label).includes(needle)) continue;
        cats.append(
          sideRow(
            label,
            () =>
              choose(() => {
                subgroup = g;
                sublist = "";
              }),
            "folder",
            g === subgroup,
            n,
          ),
        );
      }
    }
    catInput.oninput = () => {
      categoryQuery = catInput.value;
      categories();
    };
    categories();
  }
  if (keysNeeded) {
    const ids =
      sublist === ":recents" ? recent : savedKeys(sublist || "Favoris");
    // An empty list needs no key: the screen shows at once.
    const map = ids.length ? await indexItems() : new Map();
    if (gen !== viewGeneration || route() !== path) return;
    // What was kept, or begun, is shown whole: the languages sort the catalogue, not a list.
    subset = ids.map(k => map.get(k)).filter(i => i && i.kind === kind);
  }
  if (shelf) subset = autoRows(shelf, favoriteIndex);
  if (resume) subset = historyRows(kind, favoriteIndex, recent, viewed, true);
  if (personalFolder) subset = (await folderItems(sublist.slice(9))).filter(i=>i.kind === kind);
  if (gen !== viewGeneration || route() !== path) return;
  const bannerEnabled =
    kind !== "live" && path !== "recherche" && path !== "favoris";
  banner.hidden = !bannerEnabled;
  let raisedTile;
  // The place of the lifted tile comes from the geometry of the grid: asking the page for it
  // forced a layout at every key (24 ms of the 51 ms of JS of 40 keys, 10/12).
  function positionZoom() {
    if (!raisedTile || !catalogFront || !catalogGrid) return;
    const r = catalogGrid.rectOf(raisedTile.dataset.catalogId), viewport = catalogGrid.frame;
    if (!r) return;
    const hidden = r.top + r.height <= viewport.top || r.top >= viewport.bottom || r.left + r.width <= viewport.left || r.left >= viewport.right;
    if (catalogFront.hidden !== hidden) catalogFront.hidden = hidden;
    Object.assign(catalogFront.style, {
      width: r.width + "px", height: r.height + "px", left: r.left + "px", top: r.top + "px"
    });
  }
  function raise(tile) {
    if (tile === raisedTile && catalogFront?.isConnected) return;
    clearCatalogFront();
    if (windows) { raisedTile?.classList.remove("lifted"); tile?.classList.add("lifted"); }
    raisedTile = tile;
    // Fluide lifts nothing above the grid: the selection is a plain outline (David, 10/12).
    if (!tile || fluid()) return;
    const layer = el("div", null, "catalog-foreground " + (kind === "live" ? "channels" : "posters"));
    if (grid.dataset.look) layer.dataset.look=grid.dataset.look;
    layer.setAttribute("aria-hidden", "true");
    const face = el("div", null, "media-item" + (tile.classList.contains("is-favorite") ? " is-favorite" : ""));
    if (tile.classList.contains("panorama")) face.classList.add("panorama");
    for (const node of tile.children) face.append(node.cloneNode(true));
    face.querySelector(".channel-preview")?.remove();
    layer.append(face);
    if (windows && kind !== "live") liftActions(layer, tile);
    document.body.append(layer);
    catalogFront = layer;
    positionZoom();
  }
  /** The star and the options of the sleeve under the pointer, as on the Mac. */
  function liftActions(layer, tile) {
    const item = rows.find(i => i.id === tile.dataset.catalogId);
    if (!item) return;
    const keys = el("div", null, "lift-actions");
    for (const sign of [tile.classList.contains("is-favorite") ? "star" : "staroutline", "ellipsis"]) {
      const key = namedButton(uiText("Favoris et listes"), () => openCollection(item), sign);
      key.tabIndex = -1;
      keys.append(key);
    }
    onHold(keys.firstChild, () => void addGeneralFavorite(item));
    layer.append(keys);
    layer.onmouseleave = event => { if (raisedTile === tile && !tile.contains(event.relatedTarget)) raise(null); };
  }
  grid.onscroll = positionZoom;
  let selectedTile;
  function selectItem(i) {
    lastFocus = i.id;
    catalogGrid?.select(i.id);
    const tile = tileMap.get(i.id);
    if (!tile || tile === selectedTile) return;
    selectedTile?.removeAttribute("aria-selected");
    selectedTile = tile;
    tile.setAttribute("aria-selected", "true");
    if (!bannerEnabled) return;
    banner.replaceChildren(
      el("p", i.group || r.title, "eyebrow"),
      el("h2", i.title),
    );
    const meta = [i.year, i.duration, windows ? String(i.genre || "").split(/\s*[·,/|;]\s*/).slice(0, 3).filter(Boolean).join(", ") : i.genre]
      .filter(Boolean).join(windows ? "\u2002·\u2002" : " · ");
    if (windows) {
      const facts = el("p", meta, "facts"), note = Number(String(i.rating || "").replace(",", "."));
      if (note) facts.append(el("span", uiText("Note %@", note.toLocaleString(interfaceLocale, {maximumFractionDigits:1})), "note"));
      if (tile.classList.contains("is-favorite")) facts.append(icon("star"));
      if (facts.childNodes.length) banner.append(facts);
    } else if (meta) banner.append(el("p", meta));
    if (i.synopsis) banner.append(el("p", i.synopsis, "synopsis"));
    // In Fluide the picture of the screen stays still: a new picture behind the whole screen at
    // every key is most of what a box draws (David, 10/12).
    if (!fluid()) dress(scope, i.backdrop || i.art, i.backdrop ? "wide" : "soft");
  }
  const tileMap = new Map();
  let drawRequest=0, previousSearch;
  async function draw() {
    const request=++drawRequest, catalog=projection;
    const current=()=>request===drawRequest && gen===viewGeneration && projection===catalog;
    stopPreview();
    raise(null);
    const needle = normalized(query.trim());
    const filtersActive = hasFilters();
    const preordered=catalog && subset===catalog.byKind[kind] && (sortOrder==="az" || sortOrder==="recent");
    const base=preordered ? await catalog.sortedKind(kind,sortOrder,pause,current) : subset;
    if (!current()) return;
    const candidates=needle && previousSearch && needle.startsWith(previousSearch.needle) ? previousSearch.results : base;
    // Nothing to sort out — a search just cleared — is no pass over the whole list: the grid comes
    // back at once, and the key pressed after it finds its titles.
    const sorting=Boolean(subgroup || needle || queryLanguages.length || filtersActive);
    const matches=sorting ? [] : candidates;
    for (let at=0; sorting && at<candidates.length; at++) {
      if (at && at % 768 === 0) { await pause(); if (!current()) return; }
      const i=candidates[at];
      if ((!subgroup || facets.key(i)===subgroup) && (!needle || catalog?.searchKey(i).includes(needle)) && (!queryLanguages.length || queryLanguages.includes(localeFor(i))) && (!filtersActive || matchesQuery(i))) matches.push(i);
    }
    if (!current()) return;
    previousSearch={needle,results:matches};
    let ordered=catalog?.collapse(matches) || [];
    if (!preordered && (sortOrder==="az" || sortOrder==="recent")) {
      const compare=sortOrder==="az" ? catalog.compare : (a,b)=>(b.added || 0)-(a.added || 0);
      ordered=await sortedCatalogRows(ordered,compare,pause,current);
      if (!current()) return;
    }
    if (windows && (sortOrder==="rating" || sortOrder==="year")) {
      ordered=await sortedCatalogRows(ordered,catalogComparator(sortOrder),pause,current);
      if (!current()) return;
    }
    rows=ordered; currentRows=rows;
    // Read a legacy in-memory page only once, then keep the title by stable ID.
    const active = rows.find(i => i.id === lastFocus) ||
      rows[Math.min(rows.length - 1, Math.max(0, page) * (kind === "live" ? 100 : 84))] || rows[0];
    page = 0;
    const filterValues=Object.entries(activeQuery).filter(([k,v])=>k==="watched" ? v!=="any" : !!v).map(([,v])=>String(v));
    summary.textContent = [textCount(rows.length,r.one,r.many),source.label,...filterValues,...queryLanguages.map(code=>localeName(code,kind))].join(" · ");
    catalogGrid?.destroy(); catalogGrid = null;
    grid.replaceChildren(); tileMap.clear(); selectedTile = null;
    if (!rows.length) {
      banner.hidden = true;
      grid.classList.add("empty-grid");
      grid.append(
        icon("search"),
        el(
          "h2",
          query
            ? uiText("Rien pour « %@ »", query)
            : path === "favoris"
              ? uiText("Aucun favori")
              : uiText("Aucun titre"),
        ),
        el(
          "p",
          query
            ? uiText("Essayez un autre mot, ou cherchez ailleurs dans la colonne.")
            : uiText("Choisissez une autre catégorie ou une autre source."),
        ),
      );
      return;
    }
    grid.classList.remove("empty-grid");
    banner.hidden = !bannerEnabled;
    const kept = new Set([...Object.values(favorites).flat(), ...pinnedKeys()]);
    function createTile(i, j) {
      const b = button("", () => {
        if (!resultSelection) return openItem(i);
        const id = reference(i);
        if (resultSelection.has(id)) resultSelection.delete(id); else resultSelection.set(id, i);
        b.setAttribute("aria-pressed", String(resultSelection.has(id)));
        summary.textContent = uiText("%@ sélectionnés", resultSelection.size);
      }, null, "media-item");
      if (resultSelection) b.setAttribute("aria-pressed", String(resultSelection.has(reference(i))));
      b.setAttribute("aria-label", i.title);
      const wide = grid.dataset.look==="wide" && i.backdrop;
      const cover = sleeve(wide ? {...i, art:i.backdrop} : i);
      b.append(cover);
      if (windows && kind!=="live" && (["list","wide"].includes(prefs.catalogLook) || prefs.sleeveNames==="shown")) {
        const info=el("span",null,"poster-info");
        info.append(el("strong",i.title),el("small",[i.year,i.duration,String(i.genre||"").split(/\s*[·,/|;]\s*/).slice(0,2).filter(Boolean).join(", ")].filter(Boolean).join(" · ") || i.group || ""));
        if (prefs.catalogLook==="wide" && !wide && i.synopsis) info.append(el("span",i.synopsis));
        b.classList.toggle("panorama",!!wide);
        b.append(info);
      }
      cover.append(el("span", "★", "saved-star"));
      keyFor(i).then((key) => {
        if (i.kind === "movie") markItem(cover, key);
        b.dataset.favoriteKey = key;
        b.classList.toggle("is-favorite", kept.has(key));
      });
      if (kind === "live") {
        // The number the provider gives the channel, else its place in the list; and the days it
        // can be watched again.
        cover.append(el("span", String(i.number ?? j + 1), "channel-no"));
        if (i.catchup) cover.append(el("span", "⟲ " + uiText("%@ j", String(i.catchup)), "channel-catchup"));
        b.append(el("strong", i.title), el("small", i.group || ""));
      }
      b.onfocus = () => {
        selectItem(i);
        if (!b.matches(focusSelector) && !b.matches(":hover")) return;
        raise(b);
        if (kind === "live") previewItem(i, catalogFront?.querySelector(".sleeve") || cover);
      };
      b.onblur = () => { if (raisedTile === b) { raise(null); stopPreview(); } };
      // Recycling or scrolling tiles under a stationary pointer must not steal
      // the keyboard selection (especially while changing the scroll axis).
      b.onpointermove = event => {
        if (event.pointerType === "touch" || (!event.movementX && !event.movementY)) return;
        selectItem(i);
        raise(b);
        previewItem(i, catalogFront?.querySelector(".sleeve") || cover);
      };
      b.onmouseleave = event => {
        if (catalogFront?.contains(event.relatedTarget)) return;
        stopPreview();
        if (raisedTile === b) raise(null);
      };
      b.oncontextmenu = (e) => {
        e.preventDefault();
        openCollection(i);
      };
      onHold(b, () => openCollection(i));
      tileMap.set(i.id, b);
      return b;
    }
    grid.setAttribute("aria-label", header.textContent);
    catalogGrid = mountContinuousGrid(grid, {
      kind, axis:prefs.catalogScrollAxis, createItem:createTile, onViewport:positionZoom,
      presentation:windows ? (width,height)=>{
        const scale=deskScale(innerWidth,innerHeight);
        if (kind==="live") return channelLayout(width,height,scale);
        const tiles=posterLayout({width,height:height+banner.offsetHeight,scale,prefs,banner:bannerEnabled,
          textScale:Number(document.body.style.getPropertyValue("--profile-text"))||1});
        const target=Math.round(tiles.header)+"px";
        if (bannerEnabled && banner.style.height!==target) banner.style.height=target;
        return tiles;
      } : null,
      removeItem(id, tile) {
        tileMap.delete(id);
        if (tile === selectedTile) selectedTile = null;
        if (tile === raisedTile) { raise(null); stopPreview(); }
      },
      onExit(zone) {
        if (zone === "top") { axisButton.focus(); return; }
        if (!folded) (side.querySelector("button.selected") || side.querySelector("button"))?.focus();
        else {
          folded = false;
          browse(path).then(() => (main.querySelector(".sidebar button.selected") || roomEntry())?.focus());
        }
      },
    });
    catalogGrid.setItems(rows, active?.id);
    if (active) selectItem(active);
  }
  gridObserver?.disconnect();
  gridObserver = new ResizeObserver(positionZoom);
  gridObserver.observe(stage);
  redrawSearch = draw;
  gridDrawn = draw();
  if (typeof previousRow==="number" && listRows.classList.contains("guide-scopes")) {
    // Off-screen rows have estimated heights. Keep the chosen button at the
    // same screen coordinate as its neighbours acquire their real heights.
    const row=listRows.querySelector(".side-row.selected");
    if (row && document.activeElement===document.body) {
      row.focus({preventScroll:true});
      const align=()=>{
        if (document.activeElement!==row) return;
        listRows.scrollTop+=row.getBoundingClientRect().top-listRows.getBoundingClientRect().top-previousRow;
      };
      align();
      requestAnimationFrame(align);
    }
  }
  if (path === "recherche" && !query) search.focus();
}
function preferredDockItem() {
  return dock.querySelector("[aria-current]") || keptIcon() || dock.querySelector('[data-room="' + homeRoom + '"]') || dock.querySelector(".dock-item");
}
function roomEntry() {
  return (route() === "accueil" && homeShelf?.entry()) || main.querySelector(".welcome-load") || main.querySelector('.media-item[aria-selected="true"]') ||
    main.querySelector(".media-item") || main.querySelector(".sidebar button.selected") || main.querySelector("button");
}
let drawnRoute, gridDrawn;
/** `entry` finds the key the remote was on, when the same screen is drawn again. */
function render(returnToDock = false, entry = undefined) {
  catalogGrid?.destroy(); catalogGrid = null;
  clearTimeout(homeRest); homeRestJob?.abort();
  homeShelf = null;
  document.body.classList.remove("remote-dock-open"); remoteDockOrigin = null;
  clearCatalogFront();
  gridObserver?.disconnect();
  stopPreview();
  viewGeneration++;
  const p = route();
  document.title =
    (p === "accueil" ? uiText("Accueil") : rooms[p].title) + " · Dock IPTV";
  const deskHome = p === "accueil" && Boolean(source);
  const initial = !source && p !== "reglages";
  document.body.classList.toggle("room-home", deskHome || initial);
  document.body.classList.toggle("is-welcome", initial);
  $("#home-bar").hidden = !deskHome;
  $("#zones").hidden = deskHome || initial || p === "reglages";
  dress(initial ? "accueil" : p);
  // A list that has just been read again draws the same screen: the remote stays where it is in the dock.
  drawDock(p === drawnRoute);
  drawnRoute = p;
  if (p === "reglages") {
    if (library.activeProfile.isChild) section = "Profils";
    main.replaceChildren(
      settings(
        {
          source,
          profiles: profilePanel, audioPreferences:profileAudio, diagnostic:()=>diagnosticPanel(player.report(),globalThis.dockWindows ? ()=>player.report() : null), desk:deskSettings,
          child: library.activeProfile.isChild,
          prefs,
          quality: qualityState,
          television,
          remoteControls,
          devicePlayers: devicePlayers(),
          vlcGuarded: devicePlayerGuarded(),
          trustVlc() { trustDevicePlayer(); render(); },
          listDate: canSaveSource && listDate ? listDay(listDate) : "",
          restoreCause: restoreCause(),
          goBack: leaveScreen,
          backLabel: backLabel(),
          save: savePref,
          open: openSource,
          refresh,
          demo,
          disconnect: disconnectSource,
          ...(globalThis.dockWindows ? {waiting: listedSources, use: useSource, edit: editSource, drop: dropSource} : {}),
        },
        section,
        (n) => {
          section = n;
          render();
        },
      ),
    );
  } else if (initial) {
    welcome();
  } else if (deskHome) {
    home();
  } else {
    if (rooms[p]?.kind) activeScope = p;
    browse(p).then(async () => {
      const held = () => route() === p && entry?.();
      let key = held();
      // The titles of a category are sorted out behind the room: the one that had the remote comes with them.
      if (!key && entry?.tile) { await gridDrawn; key = held(); }
      if (key) key.focus({ preventScroll: true });
      else if (tvRemote && route() === p && document.activeElement === document.body) roomEntry()?.focus();
    });
  }
  if (p === "reglages") entry?.()?.focus({ preventScroll: true });
  if (tvRemote && p === "reglages" && document.activeElement === document.body) roomEntry()?.focus();
  if (deskHome && returnToDock && document.activeElement === document.body) preferredDockItem()?.focus();
  if (androidTV && document.activeElement === document.body) {
    if (deskHome || (initial && returnToDock)) preferredDockItem()?.focus();
    else if (initial || p === "reglages") roomEntry()?.focus();
  }
}
function cycleZone() {
  const nodes = [
    main.querySelector(".sidebar button"),
    main.querySelector(".catalog-search input"),
    main.querySelector(".media-item"),
    dock.querySelector("[aria-current]") || dock.querySelector("a"),
  ].filter(node => node && node.getClientRects().length);
  const active = document.activeElement;
  let n = nodes.findIndex(
    (e) => e === active || e.parentElement?.contains(active),
  );
  nodes[(n + 1) % nodes.length]?.focus();
}
$("#zones").onclick = cycleZone;
document
  .querySelectorAll("[data-dismiss]")
  .forEach((b) => (b.onclick = () => b.closest("dialog").close()));
detail.addEventListener("close", () => {
  if (detail.open) return;
  detailJob?.abort();
  shownItem = null;
  restoreLauncher(detailLauncher);
  detailLauncher = null;
});
playDialog.addEventListener("close", () => {
  if(playDialog.open) return;
  globalThis.dockWindows?.playback(false);
  // A channel asked for just before the player was left does not open it again.
  playRequest++;
  sleepTimer.cancel();clearTimeout(timerAlarm);thumbnails.clear();playbackPolicy=null;
  cancelNextEpisode();
  closeEpisodePanel();
  closeEpisodeOffer();
  recordPosition();
  resumeKey = "";
  // The page comes back from under the picture of the device before the remote is given its place.
  player.stop();
  if(detail.open) detail.dispatchEvent(new Event("flux-playback-return"));
  restoreLauncher(playerLauncher);
  playerLauncher = null;
  nowPlaying = null;
  showProgramme(null);
  drawDock(true);
  if (homeShelf) void readHome();
});
const video = $("#player");
if (globalThis.dockWindows?.rolledBack) {
  notice(uiText("Dock IPTV"),uiText("La mise à jour a échoué. La version précédente a été restaurée."));
}
video.addEventListener("ended", recordPosition);
video.addEventListener("ended",()=>{
  if (!playDialog.open || !nowPlaying || !video.ended) return;
  if(sleepTimer.end(playbackSerial,nowPlaying.seriesKey)) { cancelNextEpisode();playDialog.close(); }
  else offerNextEpisode();
});
document.addEventListener("visibilitychange",()=>{if(document.visibilityState==="visible") syncSleep();});
// Back while the next episode is told cancels it and leaves the player as it is: the key is
// taken before the player, the remote or the dialog sees it.
// The list of the episodes and the offer close the same way, before the player.
function closeOverPlayer() {
  if (!playDialog.open || frontDialog()!==playDialog) return false;
  if (closeEpisodePanel()) return true;
  if (!$("#next-episode").hidden) { cancelNextEpisode(); return true; }
  return closeEpisodeOffer();
}
window.addEventListener("keydown", event => {
  if (!(event.key === "Escape" || event.key === "BrowserBack" || event.key === "GoBack" || event.keyCode === 461)) return;
  if (!closeOverPlayer()) {
    if (event.key !== "Escape" || !globalThis.dockWindows || !playDialog.open ||
        frontDialog() !== playDialog || !playDialog.classList.contains("native-fullscreen")) return;
    globalThis.dockWindows.exitFullscreen();
  }
  event.preventDefault();
  event.stopImmediatePropagation();
}, true);
// The Back of the Android application asks the page first, with an event it may refuse.
document.addEventListener("flux-remote-back", event => {
  if (closeOverPlayer()) event.preventDefault();
});
playDialog.addEventListener("cancel", event => {
  if ($("#next-episode").hidden) return;
  event.preventDefault();
  cancelNextEpisode();
}, true);
$("#player-next").onclick = () => { const next = nextEpisode(); if (next) { cancelNextEpisode(); openPlayer(next); } };

video.addEventListener("timeupdate", () => {
  if(nowPlaying && !document.documentElement.classList.contains("device-video")) thumbnails.capture(video);
  if (Date.now() - lastProgressWrite > 15000) {
    recordPosition();
    lastProgressWrite = Date.now();
  }
});
window.addEventListener("pagehide", recordPosition);
mountControls(
  playDialog,
  video,
  {
    liveRange: player.liveRange,
    retry: retryStream,
    tracks: () => player.tracks(),
    selectTrack: manualTrack,
  },
  {
    timer:()=>timerPanel(sleepTimer,nowPlaying,syncSleep),timerLabel:sleepLabel,
    archive:archiveGuide,canArchive:()=>!!nowPlaying?.parentalChannel || (nowPlaying?.kind==="live" && !!source?.programmes),
    recoveryVersion:offerVersion,canChangeVersion:()=>remainingVersions().length>0,seekPreview:t=>thumbnails.nearest(t),
    skipSeconds: () => Number(prefs.skipSeconds) || 15,
    remote: tvRemote,
    channels: () => {
      if (globalThis.dockWindows) return channelPicker();
      playDialog.close(); if (route() !== "direct") location.hash = "direct";
    },
    guide:()=>desktopGuide(playingChannels(),nowPlaying?.id),
    adjacent: step=>!!nextEpisode(nowPlaying,step),
    changeEpisode: step=>{
      const item=nextEpisode(nowPlaying,step);
      if (item) { cancelNextEpisode(); void openPlayer(item); }
    },
    changeChannel(step) {
      const pool = playingChannels();
      const index = pool.findIndex(i => i.id === nowPlaying?.id);
      if (index >= 0 && pool.length > 1) openPlayer(pool[(index + step + pool.length) % pool.length]);
    },
    quickFavorite: () => addGeneralFavorite(nowPlaying),
    episodes: () => { if ($("#episode-panel").hidden) void openEpisodePanel(); else closeEpisodePanel(); },
    hasEpisodes: () => nowPlaying?.kind === "episode" && Array.isArray(nowPlaying.sequence),
    favorites: () => {
      if (nowPlaying) openCollection(nowPlaying);
    },
    settings: () => {
      const d = $("#message-dialog"),
        b = $("#message-body");
      b.replaceChildren(el("h2", uiText("Réglages de lecture")));
      const row = el("label", uiText("Vitesse de lecture"), "setting-row"),
        rate = el("select");
      for (const n of [0.5, 0.75, 1, 1.25, 1.5, 2])
        rate.add(new Option(n + " ×", String(n)));
      rate.value = String(video.playbackRate);
      rate.onchange = () => (video.playbackRate = Number(rate.value));
      row.append(rate);
      if (globalThis.dockWindows) {
        const close=()=>d.close();
        const playback={video,row,item:nowPlaying,timer:sleepTimer,timed:syncSleep};
        const change=section=>{
          const layout=settings({playback,prefs,save:savePref,goBack:close,source,quality:qualityState,television,
            child:library.activeProfile.isChild,profiles:profilePanel,restoreCause:restoreCause(),desk:deskSettings},section,change);
          b.replaceChildren(layout);
          layout.querySelector(".sidebar .selected")?.focus({preventScroll:true});
        };
        change("Vidéo");
        showDialog(d);
        b.querySelector(".sidebar .selected")?.focus({preventScroll:true});
        d.addEventListener("close",()=>{if(!d.open) b.replaceChildren();},{once:true});
        return;
      }
      b.append(
        row,
        namedButton(uiText("Fermer"), () => d.close(), "close"),
      );
      showDialog(d);
    },
  },
);
video.addEventListener("loadedmetadata", () => {
  if (nowPlaying && nowPlaying.kind==="movie" && !nowPlaying.parentalChannel && projection && Number.isFinite(video.duration) && video.duration>0) {
    const id=itemReference(sourceScope(),projection.exactID(nowPlaying.id));
    if(measuredDurations[id]!==video.duration) {delete measuredDurations[id];measuredDurations[id]=video.duration;measuredDurations=keptMarks(measuredDurations,500);storePut("measuredDurations",measuredDurations);}
  }
  for (const track of video.textTracks || []) if(["captions","subtitles"].includes(track.kind))
    track.mode = prefs.subs === "on" ? "showing" : "disabled";
  player.applyPolicy();
});
window.addEventListener("hashchange", () => {
  for (const d of document.querySelectorAll("dialog[open]")) d.close();
  if (location.hash === "#demo") {
    demo();
    return;
  }
  const p = route();
  const left = originRoute;
  rememberRoom(left);
  const moved = transitionRoomHistory(roomHistory, left, p);
  roomHistory = moved.history;
  if (moved.homeRoom) homeRoom = moved.homeRoom;
  originRoute = p;
  readRoom(p);
  render(p === "accueil");
});
document.addEventListener("flux-remote-back", e => {
  if (e.defaultPrevented) return;
  if (androidTV && (document.querySelector("dialog[open]") || route() !== "accueil")) {
    e.preventDefault();
    goBack();
  }
});
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented || e.isComposing) return;
  if (e.target.closest(".continuous-grid")?.fluxCatalog?.handleKey(e)) return;
  if (homeShelf?.handleKey(e)) return;
  // What the remote was on has left the screen: the next press gives it a place, never nothing.
  if (tvRemote && document.activeElement === document.body &&
      ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Enter"].includes(e.key) && placeRemote()) { e.preventDefault(); return; }
  if (tvRemote && (e.keyCode === 461 || e.key === "BrowserBack" || e.key === "GoBack")) {
    e.preventDefault();
    if (e.repeat) return;
    if (!document.querySelector("dialog[open]") && route() === "accueil") history.back();
    else goBack();
    return;
  }
  if ((tvRemote || e.target.closest(".remote-config,[data-remote-dialog]")) && !e.altKey && !e.ctrlKey && !e.metaKey) {
    const modal = e.target.closest("dialog[open]") || Array.from(document.querySelectorAll("dialog[open]")).at(-1);
    const inRoom = route() !== "accueil" && !document.body.classList.contains("is-welcome") && !e.target.closest("#dock");
    if (modal ? modal.id !== "source-dialog" && !modal.classList.contains("dock-fan") : inRoom) {
      if (navigateTV(e, { main, dialog: modal, roomEntry, showCategories() {
        folded = false;
        browse(route()).then(() => (main.querySelector(".sidebar button.selected") || roomEntry())?.focus());
      }})) return;
    }
  }
  if (
    e.altKey ||
    e.metaKey ||
    e.ctrlKey ||
    e.target.closest("input,textarea,select")
  ) {
    // Escape leaves the field, as on the Mac; the next one is Back.
    if (globalThis.dockWindows && e.key === "Escape" && e.target.closest(".catalog-search,.side-filter")) {
      e.preventDefault();
      main.querySelector(".screen-navigation button")?.focus();
    }
    return;
  }
  if (e.key === "Escape" && !document.querySelector("dialog[open]")) {
    e.preventDefault();
    goBack();
    return;
  }
  if (e.key === "/" && !document.querySelector("dialog[open]")) {
    e.preventDefault();
    location.hash = "recherche";
    return;
  }
  const dialog = e.target.closest("dialog");
  if (tvRemote && dialog?.id === "source-dialog") return;
  if (dialog && ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)) {
    const buttons = [...dialog.querySelectorAll("button:not(:disabled),a[href],input,select,summary")].filter(b => b.getClientRects().length);
    const active = buttons.indexOf(e.target);
    if (!buttons.length) return;
    e.preventDefault();
    const previousArrow = document.documentElement.dir === "rtl" ? "ArrowRight" : "ArrowLeft";
    const direction = [previousArrow, "ArrowUp"].includes(e.key) ? -1 : 1;
    buttons[Math.max(0, Math.min(buttons.length - 1, active + direction))].focus();
    return;
  }
  const horizontalKey = document.documentElement.dir === "rtl"
    ? ({ ArrowLeft: "ArrowRight", ArrowRight: "ArrowLeft" }[e.key] || e.key)
    : e.key;
  if (androidTV && e.target.matches(".welcome-load") && e.key.startsWith("Arrow")) {
    e.preventDefault();
    if (e.key === "ArrowDown") preferredDockItem()?.focus();
    return;
  }
  const list = e.target.closest(".media-grid,.season-grid,#dock,.sidebar");
  if (
    !list ||
    ![
      "ArrowUp",
      "ArrowDown",
      "ArrowLeft",
      "ArrowRight",
      "Home",
      "End",
    ].includes(e.key)
  )
    return;
  // Every direct child of a populated catalogue grid is a visible media button.
  // Read its page index without measuring the other 83–99 tiles on each press.
  const mediaGrid = list.classList.contains("media-grid") && e.target.parentNode === list && e.target.hasAttribute("data-page-index");
  const a = mediaGrid ? list.children : Array.from(list.querySelectorAll("a,button:not(:disabled)"))
    .filter(x => x.getClientRects().length);
  const at = mediaGrid ? Number(e.target.dataset.pageIndex) : a.indexOf(e.target);
  if (at < 0) return;
  if (list === dock) {
    e.preventDefault();
    const side = dockSide();
    const vertical = side === "leading" || side === "trailing";
    const previous = vertical ? "ArrowUp" : "ArrowLeft";
    const next = vertical ? "ArrowDown" : "ArrowRight";
    const key = vertical ? e.key : horizontalKey;
    if (key === previous || key === next) {
      const index = at + (key === previous ? -1 : 1);
      if (!e.repeat || (index >= 0 && index < a.length)) a[(index + a.length) % a.length].focus();
    } else if (key === "Home" || key === "End") {
      a[key === "Home" ? 0 : a.length - 1].focus();
    } else {
      const inward = {leading:"ArrowRight", trailing:"ArrowLeft", top:"ArrowDown"}[side] || "ArrowUp";
      if (e.key === inward) roomEntry()?.focus();
    }
    return;
  }
  const isGrid = list.matches(".media-grid,.season-grid"),
    cols = isGrid
      ? getComputedStyle(list).gridTemplateColumns.split(" ").length
      : 1;
  if (isGrid && horizontalKey === "ArrowLeft" && at % cols === 0) {
    e.preventDefault();
    if (!folded) {
      (
        main.querySelector(".sidebar button.selected") ||
        main.querySelector(".sidebar button")
      )?.focus();
    } else {
      folded = false;
      browse(route()).then(() =>
        (
          main.querySelector(".sidebar button.selected") ||
          main.querySelector(".sidebar button")
        )?.focus(),
      );
    }
    return;
  }
  if (list.matches(".sidebar") && horizontalKey === "ArrowRight") {
    e.preventDefault();
    if (main.querySelector(".settings-panel")) {
      main.querySelector(".settings-panel :is(button,input,select):not(:disabled)")?.focus();
      return;
    }
    const focusGrid = () =>
      (
        main.querySelector('.media-item[aria-selected="true"]') ||
        main.querySelector(".media-item")
      )?.focus();
    focusGrid();
    return;
  }
  if (isGrid && horizontalKey === "ArrowRight" && at % cols === cols - 1) {
    e.preventDefault();
    return;
  }
  const step = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -cols,
    ArrowDown: cols,
    Home: -at,
    End: a.length - at - 1,
  }[horizontalKey];
  e.preventDefault();
  a[Math.max(0, Math.min(a.length - 1, at + step))]?.focus();
});
applyPrefs();
clock();
setInterval(clock, 15000);
originRoute = route();
if (location.hash === "#demo") demo();
else {
  // Whether a source is kept is known before the first screen: its list loads over the home
  // picture, and the page of a new installation does not pass before it.
  const draw = () => { if (!main.contains(document.querySelector("#boot-status"))) return; render(); };
  const late = setTimeout(draw, 1000);
  void (async () => {
    void persistStorage();
    const state = await savedSourceState();
    clearTimeout(late);
    draw();
    if (state === "error") {
      // An unreadable storage is not an empty one: the page says it and offers to try again
      // instead of showing the welcome screen as if nothing had ever been kept (David, 5/12).
      recordRestoreCause("stockage-illisible");
      restoreFailed(new Error(uiText("Dock IPTV n’arrive pas à lire la liste gardée sur cet appareil. Réessayez, ou chargez une liste.")));
      return;
    }
    if (state === "kept") { void restoreSource(); return; }
    // The data of the page may have been evicted at once; on Android the application kept the
    // source in its private file. Without it, a device that once had a source says so.
    const fromVault = vaultReadSource();
    if (fromVault) {
      try { await saveSource(fromVault); } catch {}
      void restoreSource();
      return;
    }
    // The active one was not to be kept, or was lost: another that waits opens.
    const waiting = globalThis.dockWindows ? await otherSources().catch(() => []) : [];
    if (waiting.length) { void useSource(waiting[0].id); return; }
    if (hadSourceOnce()) recordRestoreCause("aucune-liste");
  })();
}
