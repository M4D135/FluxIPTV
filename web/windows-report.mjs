// What the player measured, said as on the Mac (PlaybackDiagnostics.swift, PlaybackSettingsView.swift),
// and the last eight streams of the device, without a word on which they were.
import { t, interfaceLocale } from "./interface-language.mjs";

const limit = 8;
/** Watched for long enough to say something of it. */
export const tells = report => report?.firstFrameMs != null && report.openSeconds >= 30;
/** What went wrong: the stream that came late, or pictures that the device loses (one in fifty). */
export function findings(report) {
  const found = [];
  if (report.reconnections > 0 || report.freezes > 0) found.push("waited");
  if (report.droppedFrames > 0) {
    const sent = report.displayedFrames != null ? report.displayedFrames + report.droppedFrames : Math.trunc(report.openSeconds * 25);
    if (sent >= 500 && report.droppedFrames * 50 >= sent) found.push("behind");
  }
  return found;
}
/** The journal with this stream at its head; a stream told twice is kept once. */
export function journalWith(reports, report) {
  if (!tells(report)) return reports;
  return [report, ...reports.filter(one => one.openedAt !== report.openedAt)].slice(0, limit);
}

const number = (value, digits = 1) => value.toLocaleString(interfaceLocale, { maximumFractionDigits: digits });
export const advice = {
  waited: "L’image a attendu la suite du flux : le serveur ou la connexion coupe, ou ne suit pas.",
  behind: "L’appareil perd des images : cette version est trop lourde pour lui. Essayez-en une plus légère.",
};
const engines = { native: "HTML vidéo", hls: "HLS.js", ts: "MPEG-TS" };
export const engineName = report => t(engines[report?.engine] || "Automatique");
const frozen = report => report.freezes > 0 ? t("%@ fois, %@ s", String(report.freezes), number(report.frozenMs / 1000, 0)) : t("jamais");

/** Only what has been measured. */
export const measures = report => [
  ["Première image", report.firstFrameMs != null && number(report.firstFrameMs / 1000) + " s"],
  ["Résolution", report.width && report.width + " × " + report.height],
  ["Débit observé", report.bitrateKbps && number(report.bitrateKbps / 1000) + " Mbit/s"],
  ["Tampon disponible", report.bufferSeconds != null && number(report.bufferSeconds) + " s"],
  ["Image figée", report.freezes != null && frozen(report)],
  ["Images affichées", report.displayedFrames != null && number(report.displayedFrames, 0)],
  ["Images perdues", report.droppedFrames != null && number(report.droppedFrames, 0)],
].filter(([, value]) => value).map(([name, value]) => t(name) + " · " + value);

function lasted(seconds) {
  const unit = (value, name) => new Intl.NumberFormat(interfaceLocale, { style: "unit", unit: name, unitDisplay: "short" }).format(value);
  if (seconds < 60) return unit(seconds, "second");
  const minutes = Math.round(seconds / 60);
  return [minutes >= 60 && unit(Math.floor(minutes / 60), "hour"), (minutes % 60 || minutes < 60) && unit(minutes % 60, "minute")].filter(Boolean).join(" ");
}
/** When, what kind, with which engine, and for how long. */
export function heading(report) {
  const opened = new Date(report.openedAt), today = opened.toDateString() === new Date().toDateString();
  return [opened.toLocaleString(interfaceLocale, { ...(today ? {} : { dateStyle: "medium" }), timeStyle: "short" }), t(report.live ? "Direct" : "À la demande"),
    engineName(report), report.width && report.width + " × " + report.height, lasted(report.openSeconds)].filter(Boolean).join(" · ");
}
export function summary(report) {
  const parts = [];
  const add = (name, value) => parts.push(t("%@ : %@", t(name), value));
  if (report.freezes > 0) add("Image figée", frozen(report));
  if (report.reconnections > 0) add("Reconnexions", String(report.reconnections));
  if (findings(report).includes("behind")) add("Images perdues", number(report.droppedFrames, 0));
  return parts.join(" · ") || t("Lecture régulière.");
}
