// The pictures that the computer keeps, so that they show without waiting, even when the provider
// does not answer (ArtworkReserve.swift on the Mac). Each is a file named by the print of its
// address; the oldest leave first when the room given to them is full.
const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash } = require("node:crypto");

const rooms = [0, 200, 500, 1000, 2000], largest = 16 * 1024 * 1024;
const name = address => createHash("sha256").update(address).digest("hex");

/** What a file begins with says what it is: a page of error is never kept for a picture. */
function typeOf(bytes) {
  const head = bytes.subarray(0, 16).toString("latin1");
  if (head.startsWith("\xff\xd8\xff")) return "image/jpeg";
  if (head.startsWith("\x89PNG")) return "image/png";
  if (head.startsWith("GIF8")) return "image/gif";
  if (head.startsWith("RIFF") && head.slice(8, 12) === "WEBP") return "image/webp";
  if (head.slice(4, 8) === "ftyp" && /^(avif|avis|mif1)/.test(head.slice(8))) return "image/avif";
  if (head.startsWith("BM")) return "image/bmp";
  if (head.startsWith("\0\0\x01\0")) return "image/x-icon";
  if (/^\s*(?:<\?xml[^>]*>\s*)?(?:<!--[^]*?-->\s*)*(?:<!DOCTYPE svg[^>]*>\s*)?<svg[\s>]/i.test(bytes.subarray(0, 1024).toString("utf8").replace(/^\ufeff/, ""))) return "image/svg+xml";
}

/** `fetch` is the one of the application; `dir` is made when the first picture comes. */
exports.pictureStore = (dir, fetch) => {
  let room = 500, held, bytes = 0, turn = Promise.resolve();
  const coming = new Map();
  /** What the folder holds, read once: the name of each, its size and when it came. */
  async function open() {
    held ||= (async () => {
      const found = [];
      for (const file of await fs.readdir(dir).catch(() => [])) {
        if (file.endsWith(".part")) { await fs.rm(path.join(dir, file), { force: true }).catch(() => {}); continue; }
        const stat = /^[0-9a-f]{64}$/.test(file) && await fs.stat(path.join(dir, file)).catch(() => null);
        if (stat) found.push([file, { size: stat.size, at: stat.mtimeMs }]);
      }
      found.sort((a, b) => a[1].at - b[1].at);
      bytes = found.reduce((sum, [, one]) => sum + one.size, 0);
      return new Map(found);
    })();
    return held;
  }
  async function drop(files, file) {
    bytes -= files.get(file)?.size || 0;
    files.delete(file);
    await fs.rm(path.join(dir, file), { force: true }).catch(() => {});
  }
  const limit = () => room * 1000 * 1000;
  /** One writer at a time: the tally stays true. */
  const write = work => (turn = turn.then(work, work));
  const keep = (file, data) => write(async () => {
    const files = await open();
    if (!room || data.length > limit() / 4) return false;
    try {
      await fs.mkdir(dir, { recursive: true });
      const part = path.join(dir, file + ".part");
      await fs.writeFile(part, data);
      await fs.rename(part, path.join(dir, file));
    } catch { return false; }
    bytes += data.length - (files.get(file)?.size || 0);
    files.delete(file);
    files.set(file, { size: data.length, at: Date.now() });
    if (bytes > limit()) for (const old of [...files.keys()]) { if (bytes <= limit() * .95) break; await drop(files, old); }
    return true;
  });
  async function ask(address, quietly) {
    const response = await fetch(address, { credentials: "omit", referrerPolicy: "no-referrer", signal: AbortSignal.timeout(quietly ? 20000 : 30000) });
    if (!response.ok) { await response.body?.cancel().catch(() => {}); return { status: response.status }; }
    const parts = [];
    let size = 0;
    for await (const part of response.body) {
      size += part.length;
      if (size > largest) return { status: 413 };
      parts.push(part);
    }
    const data = Buffer.concat(parts), type = typeOf(data);
    return type ? { status: 200, data, type } : { status: 415 };
  }
  /** The bytes of a picture: from the folder, or from its server, which is asked once at a time. */
  async function read(address, quietly = false) {
    const file = name(address), files = await open();
    if (files.has(file)) {
      const data = await fs.readFile(path.join(dir, file)).catch(() => null), type = data && typeOf(data);
      if (type) return { status: 200, data, type, kept: true };
      await write(() => drop(files, file));
    }
    if (!coming.has(file)) {
      coming.set(file, ask(address, quietly).then(async said => said.data ? { ...said, kept: await keep(file, said.data) } : said)
        .finally(() => coming.delete(file)));
    }
    return coming.get(file);
  }
  const usable = address => { try { return typeof address === "string" && address.length < 4096 && ["http:", "https:"].includes(new URL(address).protocol); } catch { return false; } };
  return {
    /** The answer to a page that shows a picture. */
    async answer(address) {
      if (!usable(address)) return new Response(null, { status: 400 });
      const said = await read(address).catch(() => ({ status: 502 }));
      if (!said.data) return new Response(null, { status: said.status });
      return new Response(said.data, { headers: { "Content-Type": said.type, "X-Content-Type-Options": "nosniff",
        "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'; sandbox", "Cache-Control": "private, max-age=86400" } });
    },
    /** Those of `addresses` that the folder lacks. */
    async missing(addresses) { const files = await open(); return addresses.filter(address => usable(address) && !files.has(name(address))); },
    /** One picture, asked behind the screen: "kept", "absent", "busy" when the server asks for fewer questions, "silent". */
    async ahead(address) {
      if (!usable(address)) return "absent";
      if (!room) return "silent";
      const said = await read(address, true).catch(() => null);
      if (said?.kept) return "kept";
      return !said ? "silent" : [403, 429, 503].includes(said.status) ? "busy" : said.data ? "silent" : "absent";
    },
    async full() { await open(); return !room || bytes > limit() * .94; },
    async census() { await turn; return { count: (await open()).size, bytes }; },
    async give(megabytes) {
      if (!rooms.includes(megabytes)) return;
      room = megabytes;
      await write(async () => { const files = await open(); for (const old of [...files.keys()]) { if (bytes <= limit()) break; await drop(files, old); } });
    },
    empty: () => write(async () => { const files = await open(); for (const old of [...files.keys()]) await drop(files, old); }),
  };
};
