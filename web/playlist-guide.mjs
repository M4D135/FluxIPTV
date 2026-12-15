// XMLTV is read only after a channel asks for its guide. Keep only the channels in this
// playlist, bounded text and dated programmes. Source URLs never enter the profile backup.
const cap = 8*1024*1024, streamCap = 96*1024*1024;
export function declaredGuide(text, base) {
  const header=typeof text==="string" ? text.slice(0,8192).trimStart().split(/[\r\n]/,1)[0] : "";
  if(!/^#EXTM3U\b/i.test(header)) return null;
  let value;
  for (const attr of header.matchAll(/\s([\w-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"']+))(?=\s|$)/g)) {
    if (!/^(url-tvg|x-tvg-url)$/i.test(attr[1])) continue;
    value = (attr[2] ?? attr[3] ?? attr[4]).trim();
    break;
  }
  if(!value || value.includes(",")) return null;
  return guideAddress(value,base);
}
function guideAddress(value,base) {
  try {const url=new URL(value,base); return ["https:","http:"].includes(url.protocol) && !url.username && !url.password ? url.href : null;}catch{return null;}
}
// The same unambiguous zone names as ProgrammeGuide.swift. XMLTV defaults to UTC.
const zones = {
  Z:0, UTC:0, GMT:0, BST:1, WET:0, WEST:1, CET:1, CEST:2, EET:2, EEST:3,
  MSK:3, TRT:3, EAT:3, WAT:1, CAT:2, SAST:2, EST:-5, EDT:-4, CST:-6, CDT:-5,
  MST:-7, MDT:-6, PST:-8, PDT:-7, AKST:-9, AKDT:-8, HST:-10, BRT:-3, ART:-3,
  WIB:7, ICT:7, SGT:8, HKT:8, AWST:8, JST:9, KST:9, AEST:10, AEDT:11, NZST:12, NZDT:13,
};
export function xmltvTime(raw) {
  const m=/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)?\s*(?:([a-z]{1,4})|([+-])(\d\d):?(\d\d))?$/i.exec(String(raw || "").trim());
  if(!m) return NaN;
  const year=+m[1], month=+m[2], day=+m[3], hour=+m[4], minute=+m[5], second=+(m[6] || 0);
  if (!year || hour>23 || minute>59 || second>59) return NaN;
  const parsed=new Date(0);
  parsed.setUTCFullYear(year,month-1,day);
  if(parsed.getUTCMonth()!==month-1 || parsed.getUTCDate()!==day) return NaN;
  const local=parsed.setUTCHours(hour,minute,second);
  if (!m[8]) return local - zones[(m[7] || "UTC").toUpperCase()] * 3600000;
  const hours=+m[9], mins=+m[10];
  if(hours>14 || mins>59 || (hours===14 && mins)) return NaN;
  return local-(m[8]==="-" ? -1 : 1)*(hours*60+mins)*60000;
}
// Scan each chunk once, retaining at most one unfinished programme between chunks.
// Comments and CDATA can contain literal programme tags.
function guideReader(channels, signal) {
  const found = new Map(), parser = new DOMParser();
  const token = /<(?:!--|!\[CDATA\[|programme(?=[\s/>])|tv(?=[\s>])|\/(?:programme|tv)\s*>)/g;
  const maxRow = 32768;
  const total = 75000, perChannel = 1500, now = Date.now(), donors = [];
  const batch = [];
  let batchSize = 0;
  let text = "", cursor = 0, from = -1, skip = "", opened = false, closed = false;
  let count = 0, used = 0, deadline = performance.now() + 8;

  function add(xml) {
    // Leave escaped identifiers and less usual attribute syntax to the XML parser.
    const raw = /^<programme(?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*?\s+channel\s*=\s*(?:"([^"]*)"|'([^']*)')/.exec(xml);
    const key = (raw?.[1] ?? raw?.[2])?.trim();
    if (key && !key.includes("&")) {
      if (!channels.has(key)) return;
      const schedule = found.get(key);
      if (schedule && (count >= total || schedule.rows.size >= perChannel)) {
        const attr = /^<programme(?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*?\s+start\s*=\s*(?:"([^"]*)"|'([^']*)')/.exec(xml);
        const start = xmltvTime(attr?.[1] ?? attr?.[2]);
        if (start < schedule.before || start > schedule.after) {
          if (!schedule.rows.has(start)) gap(schedule,start,false);
          return;
        }
      }
    }
    if (batchSize + xml.length > maxRow) flush();
    batch.push(xml);
    batchSize += xml.length;
    if (batch.length === 16) flush();
  }
  // Amortize XML document creation, keeping each synchronous parse small.
  function flush() {
    if (!batch.length) return;
    const root = batch.length > 1 && parser.parseFromString("<tv>"+batch.join("")+"</tv>", "application/xml").documentElement;
    if (root?.localName === "tv" && root.children.length === batch.length && !root.querySelector("parsererror")) {
      for (let n = 0; n < batch.length; n++) keep(root.children[n]);
    } else {
      // One malformed row must not hide its neighbours.
      for (const xml of batch) {
        const row = parser.parseFromString(xml, "application/xml").documentElement;
        if (row?.localName === "programme" && row.querySelector("parsererror")?.localName !== "parsererror") keep(row);
      }
    }
    batch.length = batchSize = 0;
  }
  // Bound missing ranges on either side of the live slot, even for unordered feeds.
  function gap(schedule,start,valid) {
    const key = start <= now ? "pastGap" : "futureGap";
    const range = schedule[key] ||= {first:Infinity,last:-Infinity};
    if (start < range.first) { range.first = start; range.valid = valid; }
    range.last = Math.max(start,range.last);
  }
  // At capacity protect the starts immediately before and after the current time.
  // A donor with at least three entries has a spare among its first three.
  function makeRoom(schedule, side) {
    if (schedule.rows.size <= 2 && schedule.rows.has(schedule[side])) {
      gap(schedule,schedule[side],true);
      return schedule.rows.delete(schedule[side]);
    }
    const donor = schedule.rows.size >= 3 ? schedule : donors.at(-1);
    if (!donor) return false;
    for (const start of donor.rows.keys()) {
      if (start === donor.before || start === donor.after) continue;
      gap(donor,start,true);
      donor.rows.delete(start);
      if (donor !== schedule && donor.rows.size === 2) donors.pop();
      return true;
    }
    return false;
  }
  function keep(row) {
    if (row.localName !== "programme") return;
    const id = row.getAttribute("channel")?.trim();
    if (!channels.has(id)) return;
    const start = xmltvTime(row.getAttribute("start")), stop = row.getAttribute("stop");
    const end = stop === null ? null : xmltvTime(stop);
    const title = row.querySelector("title")?.textContent?.trim().slice(0,300);
    if (!title || !Number.isFinite(start) || (end !== null && !(end > start))) return;
    const schedule = found.get(id) || {rows:new Map(), before:-Infinity, after:Infinity};
    const {rows} = schedule;
    const description = (row.querySelector("desc")?.textContent || "").slice(0,1500);
    // Duplicates share one slot. Prefer a known stop, then a summary.
    const previous = rows.get(start);
    if (previous) {
      const betterStop = previous.end === null && end !== null;
      const samePrecision = (previous.end === null) === (end === null);
      if (!betterStop && !(samePrecision && !previous.description && description)) return;
    } else {
      const size = rows.size;
      const side = start <= now ? "before" : "after";
      const nearer = start > schedule.before && start < schedule.after;
      if (count >= total || rows.size >= perChannel) {
        if (!nearer || !makeRoom(schedule,side)) {
          gap(schedule,start,true);
          return;
        }
      } else count++;
      if (nearer) schedule[side] = start;
      if (!size) found.set(id,schedule);
      if (size === 2 && rows.size === 2) donors.push(schedule);
    }
    rows.set(start, {title, description, start, end, archiveClock:true});
  }

  async function feed(chunk) {
    text += chunk;
    while (!closed) {
      if ((used++ & 31) === 0 && performance.now() >= deadline) {
        await new Promise(resolve => setTimeout(resolve, 0));
        deadline = performance.now() + 8;
      }
      if (signal.aborted) throw new DOMException("Aborted","AbortError");
      if (skip) {
        const end = text.indexOf(skip, cursor);
        if (end < 0) break;
        cursor = end + skip.length;
        skip = "";
      }
      token.lastIndex = cursor;
      const match = token.exec(text);
      if (!match) break;
      cursor = token.lastIndex;
      const tag = match[0];
      if (tag === "<!--") skip = "-->";
      else if (tag === "<![CDATA[") skip = "]]>";
      else if (tag === "<tv") opened = true;
      else if (!opened) continue;
      else if (tag.startsWith("</tv")) closed = true;
      else if (tag === "<programme") from = match.index;
      else if (from >= 0) {
        if (cursor - from <= maxRow) add(text.slice(from, cursor));
        from = -1;
      }
    }
    // A delimiter can straddle two chunks.
    cursor = Math.max(cursor, text.length - 16);
    if (from >= 0 && text.length - from > maxRow) from = -1;
    const drop = from >= 0 ? from : cursor;
    text = text.slice(drop);
    cursor -= drop;
    if (from >= 0) from = 0;
  }
  return { feed, result() {
    if (!closed) throw Error("Guide illisible.");
    flush();
    return found;
  }};
}

// Sort only the channels actually opened, at most 1,500 rows at a time.
function orderSchedule(schedule) {
  const rows = [...schedule.rows.values()];
  rows.sort((a,b) => a.start-b.start);
  let kept = 0;
  for (let n = 0; n < rows.length; n++) {
    const row = rows[n];
    if (row.end === null) {
      const gap = row.start < schedule.before ? schedule.pastGap : schedule.futureGap;
      const next = rows[n+1]?.start ?? Infinity;
      if (gap && row.start < gap.last && next > gap.first) {
        if (!gap.valid || row.start >= gap.first) continue;
        row.end = gap.first;
      } else if (next !== Infinity) row.end = next;
      else continue;
    }
    rows[kept++] = row;
  }
  rows.length = kept;
  return rows;
}

function xmlDecoder(bytes) {
  if (bytes[0] === 0xff && bytes[1] === 0xfe) return new TextDecoder("utf-16le");
  if (bytes[0] === 0xfe && bytes[1] === 0xff) return new TextDecoder("utf-16be");
  if (bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) return new TextDecoder();
  const head = new TextDecoder().decode(bytes.subarray(0,512));
  const encoding = /^<\?xml\s[^?]*?\bencoding\s*=\s*["']([\w.:-]+)["']/i.exec(head)?.[1];
  return new TextDecoder(encoding || "utf-8");
}

async function load(url, channels, job) {
  const { signal } = job;
  // Limit network silence, not the time spent decoding a large guide.
  const wait = async promise => {
    const timer = setTimeout(() => job.abort(), 30000);
    try { return await promise; } finally { clearTimeout(timer); }
  };
  const response = await wait(fetch(url,{signal,credentials:"omit",referrerPolicy:"no-referrer",redirect:"error"}));
  const size = Number(response.headers.get("content-length"));
  const body = response.body, streamed = !!body?.getReader;
  if (signal.aborted || !response.ok || size > (streamed ? streamCap : cap) || (!streamed && !(size > 0))) {
    await body?.cancel?.();
    throw Error("Guide indisponible.");
  }
  const guide = guideReader(channels, signal), block = 65536;
  if (streamed) {
    const reader = body.getReader(), buffer = new Uint8Array(block);
    const cancel = () => reader.cancel().catch(() => {});
    signal.addEventListener("abort", cancel, {once:true});
    let bytes = 0, filled = 0, decoder;
    try {
      for (;;) {
        const part = await wait(reader.read());
        if (part.done) break;
        bytes += part.value.length;
        if (bytes > streamCap) throw Error("Guide trop grand.");
        // Group small network reads before inspecting the declaration or decoding.
        for (let at = 0; at < part.value.length;) {
          const length = Math.min(block-filled, part.value.length-at);
          buffer.set(part.value.subarray(at, at+length), filled);
          at += length;
          filled += length;
          if (filled === block) {
            decoder ||= xmlDecoder(buffer);
            await guide.feed(decoder.decode(buffer, {stream:true}));
            filled = 0;
          }
        }
      }
      const last = buffer.subarray(0,filled);
      decoder ||= xmlDecoder(last);
      await guide.feed(decoder.decode(last));
    } catch (error) {
      if (!signal.aborted) await cancel();
      throw error;
    } finally {
      signal.removeEventListener("abort", cancel);
      reader.releaseLock();
    }
  } else if (response.arrayBuffer) {
    const bytes = new Uint8Array(await wait(response.arrayBuffer()));
    if (bytes.length > cap) throw Error("Guide trop grand.");
    const decoder = xmlDecoder(bytes);
    for (let at=0; at<bytes.length; at+=block)
      await guide.feed(decoder.decode(bytes.subarray(at, at+block), {stream:at+block<bytes.length}));
  } else {
    const text = await wait(response.text());
    if (text.length > cap) throw Error("Guide trop grand.");
    for (let at=0; at<text.length; at+=block) await guide.feed(text.slice(at, at+block));
  }
  return guide.result();
}
export function playlistGuide(url, items) {
  // Restored catalogues bypass the playlist header.
  url = guideAddress(url);
  if (!url || !Array.isArray(items)) return {};
  const mapping = new Map();
  for (const item of items) if (item?.kind === "live" && typeof item.guide === "string" && item.guide) mapping.set(item.id, item.guide);
  if (!mapping.size) return {};
  const channels = new Set(mapping.values());
  let cache, pending, cachedAt = 0;
  const aborted = () => new DOMException("Aborted", "AbortError");

  function start() {
    cache = null; // Release the expired grid before decoding its replacement.
    const job = new AbortController(), users = new Set();
    const read = pending = { job, users };
    function finish(error, result) {
      if (pending === read) pending = null;
      if (job.signal.aborted) error = aborted();
      if (!error) { cache = result; cachedAt = Date.now(); }
      for (const done of users) done(error);
      users.clear();
    }
    load(url, channels, job).then(result => finish(null, result), error => finish(error || Error("Guide indisponible.")));
  }
  return { guideURL:url, async programmes(id, signal) {
    const channel = mapping.get(id);
    if (!channel) return [];
    if (signal?.aborted) throw aborted();
    const age = Date.now() - cachedAt;
    if (!cache || age < 0 || age >= 3600000) {
      if (!pending || pending.job.signal.aborted) start();
      const request = pending;
      await new Promise((resolve, reject) => {
        function done(error) {
          signal?.removeEventListener("abort", leave);
          if (error) reject(error);
          else resolve();
        }
        function leave() {
          request.users.delete(done);
          done(aborted());
          // The next channel can join in the same turn.
          if (!request.users.size) Promise.resolve().then(() => {
            if (pending === request && !request.users.size) request.job.abort();
          });
        }
        request.users.add(done);
        signal?.addEventListener("abort", leave, {once:true});
      });
      if (signal?.aborted) throw aborted();
    }
    const schedule = cache?.get(channel);
    if (!schedule) return [];
    if (Array.isArray(schedule)) return schedule;
    const rows = orderSchedule(schedule);
    cache.set(channel, rows);
    return rows;
  }};
}
