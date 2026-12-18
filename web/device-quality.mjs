// The graphics presets of the page are those of the Apple application (FluxQualityPreset): Fluide,
// Équilibré, Qualité, and « Automatique », which chooses by the machine as DeviceQuality.swift does.
// « rapide doit etre vraiment rapide meme sur les boitier android ancienne gen » (David, 10/12): in
// doubt a box or a television starts in Fluide, Qualité is for a machine clearly able to carry it,
// and a computer starts in Qualité.
export const qualityPresets = ["fluid", "balanced", "quality"];

const televisions = new Set(["androidtv", "tv"]);
export const isTelevision = platform => televisions.has(platform);

/** The kind of machine: from the page address the applications open (`?platform=`), else from the
    name the browser gives. Neither a phone nor an LG television since the 0.9.73 (David, 15/12): the
    page goes only in the applications of Windows, Linux and Android TV. */
export function machinePlatform(search = "", agent = "") {
  const asked = new URLSearchParams(search).get("platform");
  if (asked === "androidtv" || /Android TV|Google[ -]?TV|BRAVIA|SHIELD Android TV|\bAFT[A-Z0-9]+\b|\bMiTV/i.test(agent)) return "androidtv";
  if (/Smart[ -]?TV|HbbTV|Tizen|\bweb[o0]s\b|\bCrKey\b/i.test(agent)) return "tv";
  return "desktop";
}

// The best of two runs of the speed probe below takes about 4 ms on a recent Mac (V8, 10/12). A box
// ten times slower is one of the « ancienne gen » that David names; the limits keep Qualité for a
// box within three times the Mac, and Équilibré within six.
export const speedLimits = { quality: 12, balanced: 24 };

/** The preset « Automatique » chooses. `memory` is in gigabytes (navigator.deviceMemory), `cores` the
    processors (navigator.hardwareConcurrency), `speed` the milliseconds of the probe, measured once at
    rest: unknown values never raise a television above Fluide. */
export function automaticPreset({ platform = "desktop", memory, cores, speed } = {}) {
  if (isTelevision(platform)) {
    const measured = Number.isFinite(speed) && speed > 0;
    if (measured && speed <= speedLimits.quality && memory >= 4 && cores >= 6) return "quality";
    if (measured && speed <= speedLimits.balanced && memory >= 2 && cores >= 4) return "balanced";
    return "fluid";
  }
  return "quality";
}

/** The preset that applies: the one chosen, or the automatic one. */
export function effectivePreset(chosen, machine) {
  return qualityPresets.includes(chosen) ? chosen : automaticPreset(machine);
}

/** The detailed switches of Réglages › Graphismes as a preset sets them. On a television Fluide also
    stops the automatic preview of the channels, which opens a stream at every rest of the remote; the
    switch stays there to turn it on again. `desk`: the Windows application has those of the Mac one,
    with the mark of the part that holds the keyboard and the pictures behind the screens. */
export function presetSettings(preset, television = false, desk = false) {
  const light = preset === "fluid";
  return { glass: light ? "off" : "on", motion: light ? "off" : "on", preview: light && television ? "off" : "on",
    ...(desk ? { panelGlint: preset === "quality" ? "glint" : "edge", backdrops: "on" } : {}) };
}

/** Whether the switches are those of the preset that applies, or a « Personnalisé » made of them. */
export function followsPreset(prefs, preset, desk = false) {
  const wanted = presetSettings(preset, false, desk);
  return (desk ? Object.keys(wanted) : ["glass", "motion"]).every(key => prefs[key] === wanted[key]);
}

/** The choice kept by an earlier version, which had only the two switches: both on is the default
    and becomes « Automatique »; both off is Fluide; one of them off keeps Équilibré and the switches. */
export function migratedChoice(prefs) {
  if (qualityPresets.includes(prefs.quality) || prefs.quality === "auto") return prefs.quality;
  if (prefs.glass === "off" && prefs.motion === "off") return "fluid";
  if (prefs.glass === "off" || prefs.motion === "off") return "balanced";
  return "auto";
}

/** A small fixed piece of the work of a catalogue (sorting numbers and names), timed. */
export function speedProbe(now = () => performance.now()) {
  const start = now();
  let seed = 7;
  const values = [];
  for (let i = 0; i < 20000; i++) {
    seed = (seed * 16807) % 2147483647;
    values.push(seed);
  }
  values.sort((a, b) => a - b);
  const names = values.slice(0, 3000).map(value => "Titre " + value.toString(36));
  names.sort();
  return now() - start;
}

/** The speed of the machine: the best of two runs, the first one paying for the compilation. */
export function measureSpeed(now) {
  return Math.round(Math.min(speedProbe(now), speedProbe(now)) * 10) / 10;
}
