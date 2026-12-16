// One atomic snapshot per profile. No path, source URL or credentials cross this bridge.
const fs = require("node:fs");
const path = require("node:path");
const {createHash} = require("node:crypto");
const fields = new Set(["viewed", "progress", "recents", "episodeRefs", "measuredDurations", "trackChoices"]);
function historyStore(directory) {
  const cache = new Map();
  return (profile, changes) => {
    if (typeof profile !== "string" || !profile || profile.length > 512) return null;
    const name = createHash("sha256").update(profile).digest("hex") + ".json";
    const file = path.join(directory, name);
    try {
      if (!cache.has(profile)) {
        let current = {};
        try { current = JSON.parse(fs.readFileSync(file, "utf8")); }
        catch (error) { if (error.code !== "ENOENT") throw error; }
        if (!current || typeof current !== "object" || Array.isArray(current)) return null;
        cache.set(profile, current);
      }
      if (!changes) return cache.get(profile);
      if (typeof changes !== "object" || !Object.keys(changes).every(key =>
        fields.has(key) && changes[key] && typeof changes[key] === "object" &&
        Array.isArray(changes[key]) === (key === "recents"))) return null;
      const next = {...cache.get(profile), ...changes};
      const data = JSON.stringify(next);
      if (Buffer.byteLength(data) > 16 * 1024 * 1024) return null;
      fs.mkdirSync(directory, {recursive:true});
      const temp = fs.mkdtempSync(path.join(directory, ".save-"));
      try {
        const draft = path.join(temp, name);
        fs.writeFileSync(draft, data, {flush:true});
        fs.renameSync(draft, file);
      } finally { fs.rmSync(temp, {recursive:true, force:true}); }
      cache.set(profile, next);
      return true;
    } catch { return null; }
  };
}
module.exports = {historyStore};
