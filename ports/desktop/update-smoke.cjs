// Windows CI only. Exercise the packaged native helper with a disposable old
// "application" (Node), a signed miniature ZIP and a marker executable.
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const crypto = require("node:crypto");
const {execFileSync} = require("node:child_process");
const {setTimeout:wait} = require("node:timers/promises");
const assert = require("node:assert/strict");

async function prepare() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(),"Dock mise à jour "));
  const app = path.join(root,"ancienne version"), profile=path.join(root,"profile");
  const next=path.join(root,"Dock IPTV");
  try {
    for (const dir of [app,next]) {
      fs.mkdirSync(path.join(dir,"resources"),{recursive:true});
      fs.copyFileSync(path.resolve(process.argv[2]),path.join(dir,"resources","DockUpdate.exe"));
      fs.writeFileSync(path.join(dir,"resources","app.asar"),dir===next?"new":"old");
    }
    fs.mkdirSync(profile);
    fs.writeFileSync(path.join(profile,"history"),"intact");
    fs.writeFileSync(path.join(app,"personal.m3u"),"intact");
    fs.copyFileSync(process.execPath,path.join(app,"Dock IPTV.exe"));
    fs.writeFileSync(path.join(root,"marker.go"),'package main\nimport "os"\nfunc main(){os.WriteFile("restarted.ok",[]byte("yes"),0600)}\n');
    execFileSync("go",["build","-o",path.join(next,"Dock IPTV.exe"),"marker.go"],{cwd:root});
    // The production archive only contains files, not separate directory records.
    const expanded=Number(execFileSync("python",["-c",
      'import pathlib,zipfile\nwith zipfile.ZipFile("release.zip","w",zipfile.ZIP_DEFLATED) as z:\n for f in pathlib.Path("Dock IPTV").rglob("*"):\n  if f.is_file(): z.write(f)\n print(sum(i.file_size for i in z.infolist()))'],{cwd:root}));
    const blob=fs.readFileSync(path.join(root,"release.zip"));
    const {publicKey,privateKey}=crypto.generateKeyPairSync("ed25519");
    const data={version:"1.2.4",build:2,size:blob.length,expanded,sha256:crypto.createHash("sha256").update(blob).digest("hex")};
    data.signature=crypto.sign(null,Buffer.from(["Dock IPTV Windows x64",...Object.values(data),""].join("\n")),privateKey).toString("base64");
    fs.writeFileSync(path.join(root,"release.json"),JSON.stringify(data));
    const key=publicKey.export({format:"der",type:"spki"}).subarray(-32).toString("base64");
    fs.writeFileSync(path.join(root,"windows-key.json"),JSON.stringify(key));
    fs.mkdirSync(path.join(root,"web"));
    fs.writeFileSync(path.join(root,"web","version.json"),JSON.stringify({version:"1.2.3",build:1}));
    fs.copyFileSync(path.join(__dirname,"windows-update.cjs"),path.join(root,"windows-update.cjs"));
    execFileSync(path.join(app,"Dock IPTV.exe"),[__filename,"child",root],{cwd:root,stdio:"inherit",timeout:65000});
    for(let i=0;i<200 && !fs.existsSync(path.join(app,"restarted.ok"));i++) await wait(100);
    assert.equal(fs.readFileSync(path.join(app,"restarted.ok"),"utf8"),"yes");
    assert.equal(fs.readFileSync(path.join(app,"resources","app.asar"),"utf8"),"new");
    assert.equal(fs.readFileSync(path.join(profile,"history"),"utf8"),"intact");
    assert.equal(fs.readFileSync(path.join(app,"personal.m3u"),"utf8"),"intact");
    console.log("Mise à jour Windows signée, fermeture, installation, redémarrage et conservation des données vérifiés.");
  } finally { fs.rmSync(root,{recursive:true,force:true,maxRetries:10,retryDelay:250}); }
}
async function child(root) {
  assert.equal(path.dirname(process.execPath),path.join(root,"ancienne version"));
  process.resourcesPath=path.join(path.dirname(process.execPath),"resources");
  const {install}=require(path.join(root,"windows-update.cjs"));
  const expected=require(path.join(root,"release.json"));
  const result=await install({app:{getPath:()=>path.join(root,"profile"),quit:()=>process.exit(0)},
    expected,signal:new AbortController().signal,notify:()=>{},canRestart:()=>true,
    fetch:async url=>url.endsWith("/windows-update.json") ? Response.json(expected) :
      new Response(fs.readFileSync(path.join(root,"release.zip")))});
  throw Error("Installation interrompue : "+result);
}
if (process.platform !== "win32") throw Error("Windows required");
(process.argv[2]==="child" ? child(process.argv[3]) : prepare()).catch(error=>{console.error(error);process.exitCode=1;});
