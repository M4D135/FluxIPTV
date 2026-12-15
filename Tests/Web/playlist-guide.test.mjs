import test from "node:test";
import assert from "node:assert/strict";
import { declaredGuide, playlistGuide, xmltvTime } from "../../web/playlist-guide.mjs";

test("le guide M3U suit les dates XMLTV du cœur, y compris au changement d’heure", () => {
  const utc = Date.UTC(2024, 1, 29, 22, 50);
  for (const raw of ["202402292250","20240229225000 UTC"," 202402292250Z ","202403010020 +01:30","202402292350 CET","202402291750 -0500"])
    assert.equal(xmltvTime(raw), utc, raw);
  assert.equal(xmltvTime("202510260230 +0100") - xmltvTime("202510260230 +0200"), 3600000);
  for (const invalid of ["202502300900 +0000","202503040990","202503040900 +2661","20250304090000 +1460",
    "20250304090000 -1401","202503040900 IST","202500010900Z","000003040900","20261011090000+01:2","20250304",null])
    assert.ok(Number.isNaN(xmltvTime(invalid)), invalid);
});

test("la déclaration du guide suit la syntaxe de l’en-tête M3U", () => {
  const base = "https://provider.invalid/lists/list.m3u", target = "https://provider.invalid/lists/tv.xml";
  for (const header of ['\uFEFF#EXTM3U url-tvg="tv.xml"', "\n #EXTM3U x-tvg-url='tv.xml'", "#EXTM3U URL-TVG=tv.xml",
    '#EXTM3U name="test" x-tvg-url = "tv.xml"\r#EXTINF:0,A'])
    assert.equal(declaredGuide(header, base), target, header);
  for (const value of ['#EXTM3U other-url-tvg="tv.xml"', '#EXTM3U url-tvg="tv.xml,b.xml"', '#EXTM3U url-tvg="file:///guide"',
    '#EXTM3U\n#EXTINF:-1 url-tvg="tv.xml"', '#EXTM3U url-tvg="tv.xml', '#EXTM3U url-tvg="  "'])
    assert.equal(declaredGuide(value, base), null);
});

const items = ["A","B"].map(id => ({ id, kind:"live", guide:id }));
const guideURL = "https://provider.invalid/tv.xml";
function fakeParser(t) {
  let count = 0;
  globalThis.DOMParser = class {
    parseFromString(xml) {
      count++;
      return {documentElement: {
        localName:"programme",
        getAttribute: name => new RegExp(name + '="([^"]*)"').exec(xml)?.[1]?.replace(/&amp;/g, "&") ?? null,
        querySelector: name => ({textContent: new RegExp("<"+name+">([^<]+)").exec(xml)?.[1]}),
      }};
    }
  };
  t.after(() => { delete globalThis.DOMParser; });
  return () => count;
}
const row = (id, title, start="20261215100000 Z", end="20261215110000 Z") =>
  '<programme channel="'+id+'" start="'+start+'"'+(end == null ? "" : ' stop="'+end+'"')+'><title>'+title+'</title></programme>';

test("un abonné quitte le guide immédiatement, le second garde le téléchargement et le cache", async t => {
  fakeParser(t);
  let deliver, request;
  const fetch = t.mock.method(globalThis,"fetch",(_url, {signal}) => new Promise(resolve => { deliver=resolve; request=signal; }));
  const guide = playlistGuide(guideURL,items), first = new AbortController();
  const a = guide.programmes("A",first.signal).then(() => "completed", e => e.name);
  const b = guide.programmes("B");
  first.abort();
  const outcome = await Promise.race([a, new Promise(r=>setImmediate(()=>r("waiting")))]);
  assert.equal(request.aborted,false);
  deliver(new Response("<tv>"+row("B","Journal")+"</tv>"));
  assert.equal((await b)[0].title,"Journal");
  assert.equal((await guide.programmes("B"))[0].title,"Journal");
  assert.equal(fetch.mock.callCount(),1);
  assert.equal(outcome,"AbortError");
});

test("un zapping immédiat partage la lecture, puis le dernier départ annule le flux", async t => {
  const calls = [];
  t.mock.method(globalThis,"fetch",(_url, {signal}) => new Promise((resolve,reject) => {
    calls.push(signal);
    signal.addEventListener("abort",()=>reject(new DOMException("Aborted","AbortError")));
  }));
  const guide = playlistGuide(guideURL,items), first = new AbortController(), second = new AbortController();
  const a = assert.rejects(guide.programmes("A",first.signal), {name:"AbortError"});
  first.abort();
  const b = assert.rejects(guide.programmes("B",second.signal), {name:"AbortError"});
  await a;
  second.abort();
  await b;
  assert.equal(calls.length,1);
  assert.ok(calls[0].aborted);
});

test("un guide de plusieurs dizaines de Mio ne crée un DOM que pour les chaînes de la liste", async t => {
  const count = fakeParser(t);
  const batch = new TextEncoder().encode(row("absente","X".repeat(220)).repeat(250));
  const tail = new TextEncoder().encode(row("A","Été")+"</tv>");
  let n=0;
  t.mock.method(globalThis,"fetch", async () => new Response(new ReadableStream({
    start(c) { c.enqueue(new TextEncoder().encode("<tv>")); },
    pull(c) {
      if (++n <= 320) c.enqueue(batch);
      else { c.enqueue(tail); c.close(); }
    },
  }), {headers: {"content-length": String(batch.length*320+tail.length+4)}}));
  const guide=playlistGuide(guideURL,items);
  assert.equal((await guide.programmes("A"))[0].title, "Été");
  assert.equal(count(),1);
});

test("les découpes UTF-8, les commentaires et une émission démesurée ne déplacent pas le programme", async t => {
  const count = fakeParser(t);
  const xml = "<tv><!--"+row("A","Masqué")+"--><![CDATA["+row("B","Faux")+"]]>" +
    row("A","X".repeat(40000))+row("A","Été")+"<programme".repeat(500)+"</tv>";
  const bytes = new TextEncoder().encode(xml);
  t.mock.method(globalThis, "fetch", async () => new Response(new ReadableStream({start(c) {
    for(let i=0;i<bytes.length;i+=7) c.enqueue(bytes.slice(i,i+7));
    c.close();
  }})));
  const guide = playlistGuide(guideURL,items);
  assert.deepEqual((await guide.programmes("A")).map(p=>p.title),["Été"]);
  assert.deepEqual(await guide.programmes("B"),[]);
  assert.equal(count(),1);
});

test("un guide annoncé hors limite est interrompu avant lecture", async t => {
  let cancelled = false;
  t.mock.method(globalThis,"fetch",async () => new Response(new ReadableStream({cancel(){ cancelled=true; }}),{headers:{"content-length":"999999999"}}));
  await assert.rejects(playlistGuide(guideURL,items).programmes("A"),/Guide/);
  assert.ok(cancelled);
});

test("un serveur de guide muet n’immobilise pas les prochaines demandes", async t => {
  t.mock.timers.enable({apis:["setTimeout"]});
  let first = true;
  fakeParser(t);
  t.mock.method(globalThis,"fetch",async (_url,{signal}) => {
    if (!first) return new Response("<tv>"+row("A","Journal")+"</tv>");
    first=false;
    return new Promise((resolve,reject) => signal.addEventListener("abort",()=>reject(new DOMException("Aborted","AbortError"))));
  });
  const guide = playlistGuide(guideURL,items);
  const outcome = guide.programmes("A").then(() => "ok",e=>e.name);
  t.mock.timers.tick(31000);
  assert.equal(await Promise.race([outcome,new Promise(r=>setImmediate(()=>r("waiting")))]),"AbortError");
  assert.equal((await guide.programmes("A"))[0].title, "Journal");
});

test("les balises à cheval sur deux blocs et les identifiants échappés restent lisibles", async t => {
  fakeParser(t);
  const bytes = new TextEncoder();
  const fragments = ["<tv>", "<!--", "-->", "<![CDATA[", "]]>", "<programme", "</programme>", "</tv>"];
  let xml = "";
  const pad = (s, n) => { xml += " ".repeat(65536*n-xml.length-2)+s; };
  pad(fragments[0],1);
  pad(fragments[1],2);
  xml += row("A","Commentaire");
  pad(fragments[2],3);
  pad(fragments[3],4);
  xml += row("A","Texte");
  pad(fragments[4],5);
  pad(row("A","Journal"),6);
  const last = row("A","Soir","20261215110000 Z","20261215120000 Z");
  xml += " ".repeat(7*65536-xml.length-last.indexOf(fragments[6])-2)+last;
  xml += row("A&amp;B","Choix");
  pad(fragments[7],8);
  t.mock.method(globalThis,"fetch",async () => new Response(bytes.encode(xml)));
  const guide=playlistGuide(guideURL,[...items,{kind:"live",id:"AB",guide:"A&B"}]);
  assert.deepEqual((await guide.programmes("A")).map(p=>p.title), ["Journal","Soir"]);
  assert.equal((await guide.programmes("AB"))[0].title,"Choix");
});

test("une réponse tronquée ne remplace jamais le guide", async t => {
  fakeParser(t);
  let xml="<tv>"+row("A","Interrompu");
  t.mock.method(globalThis,"fetch",async () => new Response(xml));
  const guide=playlistGuide(guideURL,items);
  await assert.rejects(guide.programmes("A"),/illisible/);
  xml="<tv>"+row("A","Complet")+"</tv>";
  assert.deepEqual((await guide.programmes("A")).map(p=>p.title),["Complet"]);
});

test("le dernier départ libère aussi un lecteur déjà ouvert", async t => {
  fakeParser(t);
  let cancelled = false;
  t.mock.method(globalThis,"fetch",async () => new Response(new ReadableStream({cancel(){ cancelled=true; }})));
  const job = new AbortController();
  const result = assert.rejects(playlistGuide(guideURL,items).programmes("B",job.signal),{name:"AbortError"});
  await new Promise(resolve=>setImmediate(resolve));
  job.abort();
  await result;
  assert.ok(cancelled);
});

test("la prochaine émission distincte termine une ligne sans stop, jamais une date invalide", async t => {
  fakeParser(t);
  const a="202612151000 Z", b="202612151030 Z", c="202612151100 Z", d="202612151130 Z";
  const xml="<tv>"+row("A","Suite",b,c)+row("B","Autre chaîne",a,d)+row("A","Journal",a,null)+
    row("A","Doublon",a,null)+row("A","Dernière",d,null)+row("A","Invalide",c,"invalide")+
    row("A","Sans fin",b,null)+"</tv>";
  t.mock.method(globalThis,"fetch",async () => new Response(xml));
  const rows=await playlistGuide(guideURL,items).programmes("A");
  assert.deepEqual(rows.map(p=>[p.title,p.end]),[["Journal",xmltvTime(b)],["Suite",xmltvTime(c)]]);
});

test("le guide respecte l’encodage XML même lorsque la déclaration arrive en plusieurs morceaux", async t => {
  fakeParser(t);
  const xml="<tv>"+row("A","Cinéma d’été".replace("’","'"))+"</tv>";
  const bytes = [
    Buffer.from('<?xml version="1.0" encoding="ISO-8859-1"?>'+xml,"latin1"),
    Buffer.from("\uFEFF"+xml,"utf16le"),
    Buffer.from(xml,"utf8"),
  ];
  t.mock.method(globalThis,"fetch",async () => new Response(new ReadableStream({start(c) {
    const next=bytes.shift();
    for(let n=0;n<next.length;n+=3) c.enqueue(next.subarray(n,n+3));
    c.close();
  }})));
  while(bytes.length) {
    const result = await playlistGuide(guideURL,items).programmes("A");
    assert.equal(result[0].title,"Cinéma d'été");
  }
});

test("le guide ne trie que la chaîne demandée et une seule fois", async t => {
  fakeParser(t);
  const a=row("A","Journal"), b=row("B","Plus tard","20261215120000 Z","20261215130000 Z")+row("B","Avant");
  t.mock.method(globalThis,"fetch",async()=>new Response("<tv>"+a+b+"</tv>"));
  const native=Array.prototype.sort;
  let sorted=0;
  t.after(()=>{ Array.prototype.sort=native; });
  Array.prototype.sort=function(...args){
    if (this[0]?.archiveClock && this.length===2) sorted++;
    return native.apply(this,args);
  };
  const guide=playlistGuide(guideURL,items);
  await guide.programmes("A");
  assert.equal(sorted,0);
  assert.deepEqual((await guide.programmes("B")).map(p=>p.title),["Avant","Plus tard"]);
  await guide.programmes("B");
  assert.equal(sorted,1);
});

test("des programmes XMLTV voisins partagent le parseur, une ligne invalide reste isolée", async t=>{
  const count=fakeParser(t), Single=DOMParser;
  let documents=0;
  globalThis.DOMParser=class extends Single {
    parseFromString(xml) {
      documents++;
      if (xml.includes("cassé")) return {documentElement:{localName:"parsererror",getAttribute:()=>null}};
      if (!xml.startsWith("<tv>")) return super.parseFromString(xml);
      const children=Array.from(xml.matchAll(/<programme .*?<\/programme>/g),m=>super.parseFromString(m[0]).documentElement);
      return {documentElement:{localName:"tv",children,querySelector:()=>null}};
    }
  };
  const time=n=>"2026121510"+String(n).padStart(2,"0")+" Z";
  const xml="<tv>"+Array.from({length:48},(_,n)=>row("A","Test "+n,time(n),time(n+1))).join("")+
    row("A","cassé",time(48),time(49))+row("A","Fin",time(49),time(50))+"</tv>";
  t.mock.method(globalThis,"fetch",async()=>new Response(xml));
  const result=await playlistGuide(guideURL,items).programmes("A");
  assert.equal(result.length,49);
  assert.equal(result.at(-1).title,"Fin");
  assert.equal(count(),49);
  assert.ok(documents<=20,"documents analysés : "+documents);
});

test("des doublons ne privent pas une chaîne de la suite de son programme", async t=>{
  fakeParser(t);
  const a="202612151000 Z",b="202612151030 Z",c="202612151100 Z";
  const xml="<tv>"+row("A","Sans fin",a,null).repeat(1500)+row("A","Journal",a,b)+
    row("A","Complet",a,b).replace("</programme>","<desc>Résumé</desc></programme>")+row("A","Suite",b,c)+"</tv>";
  t.mock.method(globalThis,"fetch",async()=>new Response(xml));
  const result=await playlistGuide(guideURL,items).programmes("A");
  assert.deepEqual(result.map(p=>p.title),["Complet","Suite"]);
  assert.equal(result[0].description,"Résumé");
});

test("au plafond XMLTV la dernière chaîne conserve le direct et la suite sans dépasser le budget",async t=>{
  fakeParser(t);
  const now=Date.UTC(2026,11,15,12,30);
  t.mock.method(Date,"now",()=>now);
  const stamp=offset=>new Date(now+offset*60000).toISOString().replace(/\D/g,"").slice(0,14)+" Z";
  const channels=Array.from({length:51},(_,n)=>({kind:"live",id:String(n),guide:String(n)}));
  const starts=Array.from({length:1501},(_,n)=>stamp(n-1499));
  const block=Array.from({length:1500},(_,n)=>row("ID","Émission",starts[n],starts[n+1])).join("");
  const xml="<tv>"+channels.slice(0,50).map(c=>block.replace(/ID/g,c.id)).join("")+
    row("50","Hier",stamp(-120),stamp(-60))+row("50","Demain",stamp(120),stamp(180))+
    row("50","Direct",stamp(-30),null)+row("50","Suite",stamp(30),stamp(90))+"</tv>";
  const fetch=t.mock.method(globalThis,"fetch",async()=>new Response(xml));
  const guide=playlistGuide(guideURL,channels);
  const result=await guide.programmes("50");
  assert.deepEqual(result.map(p=>p.title),["Direct","Suite"]);
  assert.equal(result[0].end,now+1800000);
  let count=result.length;
  for (const {id} of channels.slice(0,50)) {
    const rows=await guide.programmes(id);
    assert.ok(rows.some(p=>p.start===now));
    count+=rows.length;
  }
  assert.equal(count,75000);
  assert.equal(fetch.mock.callCount(),1);
});

test("les archives anciennes ne repoussent pas le direct au-delà des 1 500 places d’une chaîne",async t=>{
  fakeParser(t);
  const now=Date.UTC(2026,11,15,12,30);
  t.mock.method(Date,"now",()=>now);
  const stamp=offset=>new Date(now+offset*60000).toISOString().replace(/\D/g,"").slice(0,14)+" Z";
  const xml="<tv>"+Array.from({length:1500},(_,n)=>row("A","Ancien",stamp(n-2000),stamp(n-1999))).join("")+
    row("A","Suite",stamp(30),stamp(60))+row("A","Direct",stamp(-30),stamp(30))+"</tv>";
  t.mock.method(globalThis,"fetch",async()=>new Response(xml));
  const result=await playlistGuide(guideURL,items).programmes("A");
  assert.equal(result.length,1500);
  assert.deepEqual(result.slice(-2).map(p=>p.title),["Direct","Suite"]);
});

test("une émission écartée au plafond XMLTV ne rallonge pas le replay voisin",async t=>{
  fakeParser(t);
  const now=Date.UTC(2026,11,15,12,30);
  t.mock.method(Date,"now",()=>now);
  const stamp=offset=>new Date(now+offset*60000).toISOString().replace(/\D/g,"").slice(0,14)+" Z";
  const xml="<tv>"+row("A","Court",stamp(-20),stamp(-10))+row("A","Avant",stamp(-30),null)+
    row("A","Direct",stamp(-10),null)+Array.from({length:1497},(_,n)=>row("A","Archive",stamp(n-2000),null)).join("")+
    row("A","Suite",stamp(5),stamp(60))+"</tv>";
  t.mock.method(globalThis,"fetch",async()=>new Response(xml));
  const result=await playlistGuide(guideURL,items).programmes("A");
  assert.ok(!result.some(p=>p.title==="Avant" && p.end>now-20*60000));
  assert.equal(result.find(p=>p.title==="Avant").end,now-20*60000);
  assert.equal(result.find(p=>p.title==="Direct").end,now+5*60000);
  assert.equal(result.find(p=>p.start===now-2000*60000).end,now-1999*60000);
});

test("le guide expire après une heure ou dès que la box corrige son horloge en arrière",async t=>{
  fakeParser(t);
  let now=Date.UTC(2026,11,15,12,30), reads=0;
  t.mock.method(Date,"now",()=>now);
  t.mock.method(globalThis,"fetch",async()=>new Response("<tv>"+row("A","Lecture "+ ++reads)+"</tv>"));
  const guide=playlistGuide(guideURL,items);
  const title=async()=>(await guide.programmes("A"))[0].title;
  assert.equal(await title(),"Lecture 1");
  now+=3599999;
  assert.equal(await title(),"Lecture 1");
  now-=86400000;
  assert.deepEqual(await Promise.all([title(),title()]),["Lecture 2","Lecture 2"]);
  now+=3600000;
  assert.equal(await title(),"Lecture 3");
});

test("la restauration du guide ignore les adresses invalides et les entrées de chaîne incomplètes", async t=>{
  fakeParser(t);
  const fetch=t.mock.method(globalThis,"fetch",async()=>new Response("<tv>"+row("A","Journal")+"</tv>"));
  for (const invalid of ["file:///guide","guide.xml","data:text/plain,abc",{}])
    assert.deepEqual(playlistGuide(invalid,items),{});
  const guide=playlistGuide(guideURL,[null,...items,{kind:"live",id:"A",guide:["invalide"]}]);
  assert.equal((await guide.programmes("A"))[0].title,"Journal");
  assert.equal(fetch.mock.callCount(),1);
});
