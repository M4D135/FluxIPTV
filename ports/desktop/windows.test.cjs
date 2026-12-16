const test = require("node:test");
const assert = require("node:assert/strict");
const {createHash,generateKeyPairSync,sign} = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {verifyRelease,download} = require("./windows-update.cjs");
const {historyStore} = require("./history.cjs");

function scratch(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(),"dock-tests-"));
  t.after(() => fs.rmSync(dir,{recursive:true,force:true,maxRetries:5}));
  return dir;
}
test("history commits playback and position together, isolates profiles and survives restart", t => {
  const dir = scratch(t), put = historyStore(dir);
  const marks = {viewed:{film:{resumable:true}},progress:{film:53}};
  assert.equal(put("profile-A",marks), true);
  assert.equal(put("profile-A",{progress:{film:83},viewed:[]}),null);
  assert.equal(put("profile-A",{unknown:{}}),null);
  assert.deepEqual(put("profile-B"),{});
  assert.deepEqual(historyStore(dir)("profile-A"),marks);
  assert.equal(fs.readdirSync(dir).length,1);
  const file=path.join(dir,fs.readdirSync(dir)[0]);
  fs.writeFileSync(file,"unreadable");
  assert.equal(historyStore(dir)("profile-A",marks),null);
  assert.equal(fs.readFileSync(file,"utf8"),"unreadable");
});
test("signed Windows offer binds archive, version, sizes and target platform", () => {
  const {publicKey,privateKey} = generateKeyPairSync("ed25519");
  const raw = publicKey.export({format:"der",type:"spki"}).subarray(-32).toString("base64");
  const current={version:"0.9.80",build:124};
  const release={version:"0.9.81",build:125,size:123,expanded:456,sha256:"e".repeat(64)};
  const msg=["Dock IPTV Windows x64",...Object.values(release),""].join("\n");
  release.signature=sign(null,Buffer.from(msg),privateKey).toString("base64");
  assert.equal(verifyRelease(release,current,release,raw),"https://flux.estrasse.fr/telechargements/0.9.81/FLUX-Windows-x64.zip");
  for (const edit of [{build:126},{version:"0.9.82"},{size:124},{expanded:455},{sha256:"a".repeat(64)},{signature:""}]) {
    const changed={...release,...edit};
    assert.throws(()=>verifyRelease(changed,current,changed,raw),/proof/);
  }
  assert.throws(()=>verifyRelease(release,release,release,raw),/proof/);
  assert.throws(()=>verifyRelease(release,current,current,raw),/proof/);
  assert.throws(()=>verifyRelease(release,{...current,version:"0.10.0"},release,raw),/proof/);
});
test("download validates the exact bytes before handoff, refuses redirects and can be cancelled", async t => {
  const dir=scratch(t), manifest={size:4,sha256:createHash("sha256").update("test").digest("hex")};
  const fetch=text=>(_url,{redirect})=>{assert.equal(redirect,"error");return new Response(text);};
  const received=[];
  const get=(text,signal=new AbortController().signal)=>download(fetch(text),"unused",path.join(dir,text),manifest,x=>received.push(x),signal);
  await get("test");
  assert.equal(received.at(-1).received,4);
  for(const text of ["bad","nope","extra"]) await assert.rejects(get(text),/proof/);
  await assert.rejects(get("cancelled",AbortSignal.abort()),/abort/i);
});
