// XMLTV is read only after a channel asks for its guide. Keep only the channels in this
// playlist, bounded text and dated programmes. Source URLs never enter the profile backup.
const cap=8*1024*1024;
export function declaredGuide(text, base) {
  const header=typeof text==="string" ? text.slice(0,8192).split(/\r?\n/,1)[0] : "";
  if(!/^#EXTM3U\b/i.test(header)) return null;
  const value=/\b(?:url-tvg|x-tvg-url)\s*=\s*"([^"]+)"/i.exec(header)?.[1];
  if(!value || value.includes(",")) return null;
  try {const url=new URL(value,base); return ["https:","http:"].includes(url.protocol) && !url.username && !url.password ? url.href : null;}catch{return null;}
}
export function xmltvTime(raw) {
  const m=/^(\d{4})(\d\d)(\d\d)(\d\d)(\d\d)(\d\d)\s*(Z|[+-]\d{4})$/.exec(raw || "");
  if(!m) return NaN;
  const [year,month,day,hour,minute,second]=m.slice(1,7).map(Number);
  const local=Date.UTC(year,month-1,day,hour,minute,second), parsed=new Date(local);
  if(parsed.getUTCMonth()!==month-1 || parsed.getUTCDate()!==day || hour>23 || minute>59 || second>59) return NaN;
  if(m[7]==="Z") return local;
  const hours=Number(m[7].slice(1,3)),mins=Number(m[7].slice(3));if(hours>14 || mins>59) return NaN;
  return local-(m[7][0]==="-" ? -1 : 1)*(hours*60+mins)*60000;
}
async function load(url, channels, signal) {
  const response=await fetch(url,{signal,credentials:"omit",referrerPolicy:"no-referrer",redirect:"error"});
  if(!response.ok || Number(response.headers.get("content-length"))>cap) throw Error("Guide indisponible.");
  let text="";
  if(response.body?.getReader) {
    const reader=response.body.getReader(), decoder=new TextDecoder();let bytes=0;
    try {
      for(;;) {const part=await reader.read();if(part.done) break;bytes+=part.value.length;
        if(bytes>cap) {await reader.cancel();throw Error("Guide trop grand.");}text+=decoder.decode(part.value,{stream:true});}
      text+=decoder.decode();
    } finally {reader.releaseLock();}
  } else {
    const size=Number(response.headers.get("content-length"));if(!size || size>cap) throw Error("Guide trop grand.");
    text=await response.text();if(text.length>cap) throw Error("Guide trop grand.");
  }
  if(!/<tv(?:\s|>)/i.test(text) || !/<\/tv\s*>/i.test(text)) throw Error("Guide illisible.");
  const found=new Map(), parser=new DOMParser();
  let count=0;
  for(const match of text.matchAll(/<programme\b[^>]*>[\s\S]*?<\/programme\s*>/gi)) {
    if(++count%128===0) {await new Promise(r=>setTimeout(r,0));if(signal.aborted) throw new DOMException("Aborted","AbortError");}
    if(count>75000 || match[0].length>32768) continue;
    const row=parser.parseFromString(match[0],"application/xml").documentElement, id=row.getAttribute("channel");
    if(!channels.has(id) || row.localName!=="programme") continue;
    const start=xmltvTime(row.getAttribute("start")),end=xmltvTime(row.getAttribute("stop")),title=row.querySelector("title")?.textContent?.trim().slice(0,300);
    if(!title || !Number.isFinite(start) || end<=start || !Number.isFinite(end)) continue;
    if(!found.has(id)) found.set(id,[]);
    const rows=found.get(id);
    if(rows.length<1500) rows.push({title,description:(row.querySelector("desc")?.textContent || "").slice(0,1500),start,end,archiveClock:true});
  }
  for(const rows of found.values()) rows.sort((a,b)=>a.start-b.start);
  return found;
}
export function playlistGuide(url, items) {
  if(!url) return {};
  const mapping=new Map(items.filter(i=>i.kind==="live" && i.guide).map(i=>[i.id,i.guide])), channels=new Set(mapping.values());
  if(!mapping.size) return {};
  let cache, pending, validUntil=0;
  return {guideURL:url,async programmes(id,signal) {
    const channel=mapping.get(id);if(!channel) return [];
    if(signal?.aborted) throw new DOMException("Aborted","AbortError");
    if(!cache || Date.now()>validUntil) {
      if(!pending || pending.job.signal.aborted) {
        const job=new AbortController(), read={job,users:0};pending=read;
        read.promise=load(url,channels,job.signal).then(result=>{if(!job.signal.aborted) {cache=result;validUntil=Date.now()+3600000;}return result;}).finally(()=>{if(pending===read) pending=null;});
      }
      const request=pending;request.users++;
      let released=false;const release=()=>{if(released)return;released=true;if(--request.users===0 && pending===request)request.job.abort();};
      signal?.addEventListener("abort",release,{once:true});try {await request.promise;} finally {signal?.removeEventListener("abort",release);release();}
      if(signal?.aborted) throw new DOMException("Aborted","AbortError");
    }
    return cache?.get(channel) || [];
  }};
}
