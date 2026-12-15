// How a channel is opened: the order of its attempts, how long each is waited for, and what is
// said when none shows a picture. The same rules as the native applications (LiveOpening.swift):
// "certaines chaines tv sont très longues a arriver, ecran noir pendant 1 min puis image. ou
// alors ecran noir infini" (David, 3/12).

/** The form of a stream: it holds no part of its address. */
export function formOf(url) {
  const path = url.pathname.toLowerCase(), output = (url.searchParams.get("output") || "").toLowerCase();
  if (path.endsWith(".m3u8") || /^(m3u8|hls)$/.test(output)) return "hls";
  if (/\.(?:ts|m2ts)$/.test(path) || output === "ts") return "ts";
  return "other";
}

const audioOnly = /\.(?:aac|mp3|m4a|flac|ogg|wav|opus)$/i;
export const isRadio = url => audioOnly.test(url.pathname);

/** What an attempt is remembered by: its form, and what reads it. */
export const choiceOf = ({ url, method, player = "" }) => [formOf(url), method, player].join("/");

/** Each form with what reads it first, before any of them with a second reader: a form the
    server does not deliver is not waited for twice. What this channel, or its category, was last
    seen with comes before everything. */
export function liveOrder(attempts, remembered) {
  const seen = new Set(), first = [], rest = [];
  for (const attempt of attempts) {
    const key = attempt.url.href + "\n" + (attempt.method === "device" ? attempt.player : "page");
    (seen.has(key) ? rest : first).push(attempt);
    seen.add(key);
  }
  const plan = [...first, ...rest];
  if (!remembered) return plan;
  const known = [], others = [];
  for (const attempt of plan) (choiceOf(attempt) === remembered ? known : others).push(attempt);
  return [...known, ...others];
}

/** Seconds without one byte received. The last attempt has all its time. */
export function silencePatience(timeout, form, last, floor = 4) {
  return last ? timeout : Math.min(timeout, Math.max(floor, timeout * (form === "ts" ? 0.5 : 0.35)));
}
/** Seconds of a stream that comes in, but does not play yet. */
export function startPatience(timeout, another) {
  return another ? Math.min(timeout, Math.max(6, timeout * 0.5)) : timeout;
}
/** Seconds of a stream that plays with no picture yet. */
export function picturePatience(hasVideo, another) {
  return !another ? 12 : hasVideo ? 8 : 4;
}
/** The wait is told on screen from this many seconds on. */
export const toldAfter = 6;
export const waitingNote = last => last ? "Toujours rien : dernier essai…" : "La chaîne met du temps à répondre…";
export const soundOnlyNote = "Cette chaîne n’envoie que du son pour le moment.";

/** Why a channel shows nothing, in words its viewer can use. `failures` says of each attempt
    whether anything came from its server, and what it was answered. */
export function liveFailure(failures) {
  const refusals = failures.map(failure => failure.status).filter(status => status >= 400 && status <= 599);
  if (refusals.length) {
    if (refusals.every(status => status === 404 || status === 410)) return "Cette chaîne n’existe plus chez le fournisseur.";
    return refusals.some(status => status < 500)
      ? "Le serveur refuse cette chaîne. L’abonnement est peut-être déjà utilisé ailleurs."
      : "Le serveur de cette chaîne est en panne.";
  }
  if (failures.length && failures.every(failure => failure.silent)) return "Cette chaîne n’envoie rien pour le moment.";
  if (failures.some(failure => failure.pictureless)) return "Cette chaîne n’envoie pas d’image pour le moment.";
  return "Cette chaîne n’a pas pu être lue.";
}

// FNV-1a, twice: the identity of a channel of a playlist can be its address, which is not kept.
export function digest(text) {
  let one = 0x811c9dc5, two = 0x811c9dc5 ^ 0x5bd1e995;
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    one = Math.imul(one ^ code, 0x01000193);
    two = Math.imul(two ^ (code + i), 0x01000193);
  }
  return (one >>> 0).toString(36) + (two >>> 0).toString(36);
}

/** What each channel, and its category, was last seen with. `keep` and `read` are the storage. */
export function liveMemory(read = () => null, keep = () => {}, limit = 500) {
  const kept = read();
  if (!Number.isInteger(limit) || limit < 0) limit = 500;
  const restore = entries => {
    const table = new Map();
    if (Array.isArray(entries)) for (let n = Math.max(0, entries.length - limit); n < entries.length; n++) {
      const pair = entries[n];
      if (Array.isArray(pair) && typeof pair[0] === "string" && typeof pair[1] === "string")
        table.set(pair[0], pair[1]);
    }
    return table;
  };
  const tables = { channels: restore(kept?.channels), groups: restore(kept?.groups) };
  const put = (table, key, choice) => {
    table.delete(key);
    table.set(key, choice);
    while (table.size > limit) table.delete(table.keys().next().value);
  };
  const keys = channel => [digest(channel.source + "\n" + channel.id), digest(channel.source + "\n\n" + channel.group)];
  return {
    choice(channel) {
      if (!channel) return null;
      const [own, group] = keys(channel);
      return tables.channels.get(own) || tables.groups.get(group) || null;
    },
    remember(channel, choice) {
      if (!channel) return false;
      const [own, group] = keys(channel);
      if (tables.channels.get(own) === choice && tables.groups.get(group) === choice) return false;
      put(tables.channels, own, choice);
      put(tables.groups, group, choice);
      keep({ channels: [...tables.channels], groups: [...tables.groups] });
      return true;
    },
  };
}
