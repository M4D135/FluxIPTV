const fs = require("node:fs/promises");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { createHash, createPublicKey, verify } = require("node:crypto");
const { once } = require("node:events");
const { Readable } = require("node:stream");
const { pipeline } = require("node:stream/promises");
const site = "https://flux.estrasse.fr/";
const options = {cache:"no-store", credentials:"omit", redirect:"error"};
function fail(reason) { throw Object.assign(new Error(reason), {reason}); }
function verifyRelease(data, current, expected, publicKey) {
  const {version,build,size,expanded,sha256,signature} = data || {};
  if (typeof version !== "string" || !/^\d{1,9}\.\d{1,9}\.\d{1,9}$/.test(version) ||
      version !== expected?.version || build !== expected?.build ||
      !Number.isSafeInteger(build) || build <= current.build ||
      !Number.isSafeInteger(size) || size <= 0 || size > 512*1024*1024 ||
      !Number.isSafeInteger(expanded) || expanded <= 0 || expanded > 1536*1024*1024 ||
      typeof sha256 !== "string" || !/^[0-9a-f]{64}$/.test(sha256) ||
      typeof signature !== "string" || !/^[A-Za-z0-9+/]{86}==$/.test(signature)) fail("proof");
  const from = current.version.split(".").map(Number), to = version.split(".").map(Number);
  const changed = to.findIndex((v,i) => v !== from[i]);
  if (changed >= 0 && to[changed] < from[changed]) fail("proof");
  const key = createPublicKey({type:"spki", format:"der", key:Buffer.concat([
    Buffer.from("302a300506032b6570032100","hex"), Buffer.from(publicKey,"base64")])});
  const message = ["Dock IPTV Windows x64",version,build,size,expanded,sha256,""].join("\n");
  if (!verify(null, Buffer.from(message), key, Buffer.from(signature,"base64"))) fail("proof");
  return site + "telechargements/" + version + "/FLUX-Windows-x64.zip";
}

async function download(fetch, url, file, manifest, notify, signal) {
  const response = await fetch(url, {...options,signal});
  if (response.status !== 200 || !response.body) fail("network");
  let received = 0, percent = -1;
  const hash = createHash("sha256");
  await pipeline(Readable.fromWeb(response.body), async function* (stream) {
    for await (const chunk of stream) {
      received += chunk.length;
      if (received > manifest.size) fail("proof");
      hash.update(chunk);
      const progress = Math.floor(100 * received / manifest.size);
      if (progress !== percent) notify({state:"downloading",received,size:manifest.size});
      percent = progress;
      yield chunk;
    }
  }, require("node:fs").createWriteStream(file,{flags:"wx"}), {signal});
  if (received !== manifest.size || hash.digest("hex") !== manifest.sha256) fail("proof");
}

async function install({app,fetch,expected,notify,signal,canRestart}) {
  const target = path.dirname(process.execPath);
  let stage, child, handedOff = false;
  try {
    const response = await fetch(site + "windows-update.json", {...options,
      signal:AbortSignal.any([signal, AbortSignal.timeout(15000)])});
    if (response.status !== 200) fail("network");
    const data = await response.json();
    const url = verifyRelease(data, require("./web/version.json"), expected, require("./windows-key.json"));
    stage = await fs.mkdtemp(path.join(path.dirname(target), ".dock-update-"));
    const {bavail,bsize} = await fs.statfs(stage);
    if (bavail*bsize < data.size + data.expanded + 32*1024*1024) fail("storage");
    const archive = path.join(stage, "update.zip");
    await download(fetch,url,archive,data,notify,AbortSignal.any([signal,AbortSignal.timeout(15*60*1000)]));
    notify({state:"verifying"});
    // The helper must live outside both the directory being updated and the staging directory.
    const helper = path.join(app.getPath("userData"), "DockUpdate.exe");
    await fs.copyFile(path.join(process.resourcesPath,"DockUpdate.exe"),helper);
    child = spawn(helper,[target,stage,data.sha256,String(data.expanded),String(process.pid)], {
      cwd:app.getPath("userData"),windowsHide:true,detached:true,stdio:["pipe","pipe","ignore"]
    });
    child.stdin.on("error", () => {});
    await new Promise((resolve,reject) => {
      const timer = setTimeout(() => reject(new Error("timeout")), 120000);
      const done = error => { clearTimeout(timer); error ? reject(error) : resolve(); };
      child.once("error", done);
      child.once("exit", () => done(new Error("extract")));
      child.stdout.once("data", chunk => done(chunk.toString().startsWith("READY") ? null : new Error("extract")));
    });
    if (signal.aborted || !canRestart()) fail("aborted");
    notify({state:"installing"});
    child.stdin.end("INSTALL\n");
    await once(child.stdin, "finish");
    handedOff = true;
    child.stdout.destroy();
    child.unref();
    app.quit();
    return "installing";
  } catch (error) {
    if (signal.aborted) return "aborted";
    if (error.code === "ENOSPC") return "storage";
    if (["EACCES","EPERM","EROFS","EBUSY"].includes(error.code)) return "permission";
    return error.reason || (child ? "installation" : "network");
  } finally {
    if (!handedOff) {
      child?.kill();
      if (stage) await fs.rm(stage,{recursive:true,force:true,maxRetries:5}).catch(()=>{});
    }
  }
}
module.exports = {install,verifyRelease,download};
