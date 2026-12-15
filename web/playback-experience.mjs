import { specialAudio, trackLanguage as lang } from "./stream-policy.mjs";

const finite = value => typeof value === "number" && Number.isFinite(value);
export function createSleepTimer(now = Date.now) {
  let deadline = 0, count = 0, series = "", consumed;
  function cancel() { deadline=0; count=0; series=""; consumed=undefined; }
  return {
    cancel,
    get state() { return {deadline,count}; },
    minutes(value) { if (!Number.isInteger(value) || value<1 || value>1440) return false; cancel(); deadline=now()+value*60000;return true; },
    episodes(value, parent) { if (!Number.isInteger(value) || value<1 || value>100 || !parent) return false; cancel(); count=value;series=parent;return true; },
    enter(parent) { if (count && parent!==series) cancel(); },
    expired() { if (!deadline || deadline>now()) return false;cancel();return true; },
    end(session, parent) {
      if (!count || parent!==series || consumed===session) return false;
      consumed=session;if (--count) return false;cancel();return true;
    },
  };
}

export function recoveryDelay(attempt, {transient, status, wanted, ended, remaining}) {
  if (!wanted || ended || !transient || (finite(remaining) && remaining<2)) return null;
  // Match OnDemandRecovery for explicit HTTP errors, including the relay's 421.
  const code = Number(status);
  if (code >= 400 && code <= 599 && ![408,429,500,502,503,504].includes(code)) return null;
  return [1000,2500,5000][attempt] ?? null;
}

// A title retains its shared bookmark for equal cuts. A known or unmeasured
// alternative must never overwrite that bookmark after an incompatible switch.
export function sameCut(a, b) {
  return finite(a) && finite(b) && a>0 && b>0 && Math.abs(a-b)<=1;
}
export function movieResumeKey({shared, separate, physical, history, progress, duration}) {
  if (Object.hasOwn(history,separate) || Object.hasOwn(progress,separate)) return separate;
  const previous=history[shared];
  if (!previous && !Object.hasOwn(progress,shared)) return shared;
  if (previous?.physicalID===physical || sameCut(previous?.duration,duration)) return shared;
  return separate;
}

let clockZone, clockFormat;
function clockParts(epoch, zone) {
  try {
    if (clockZone !== zone) {
      clockZone = zone;
      clockFormat = null;
      clockFormat = new Intl.DateTimeFormat("en-GB",{timeZone:zone,year:"numeric",month:"2-digit",day:"2-digit",hour:"2-digit",minute:"2-digit",second:"2-digit",hourCycle:"h23"});
    }
    if (!clockFormat) return null;
    return Object.fromEntries(clockFormat.formatToParts(new Date(epoch)).map(p=>[p.type,p.value]));
  } catch { return null; }
}
function offset(epoch, zone, p=clockParts(epoch,zone)) {
  if (!p) return NaN;
  return Date.UTC(+p.year,+p.month-1,+p.day,Number(p.hour)%24,+p.minute,+p.second)-Math.floor(epoch/1000)*1000;
}
function repeatedTime(time, zone, parts) {
  const current = offset(time, zone, parts);
  for (const delta of [-86400000,86400000]) {
    const other = offset(time + delta, zone);
    if (other !== current && offset(time + current - other, zone) === other) return true;
  }
  return false;
}
export function archiveItem(channel, programme, now=Date.now()) {
  const cap=channel?.archive, start=programme?.start,end=programme?.end;
  if (channel?.kind!=="live" || !cap || !finite(start) || !finite(end) || start>=now || end<=start || end-start>86400000 ||
      !Number.isInteger(cap.days) || cap.days<1 || cap.days>90 || start<now-cap.days*86400000) return null;
  const seconds=Math.floor(start/1000)+(cap.correctionSeconds || 0), length=Math.ceil((Math.min(end,now)-start)/1000);
  if (length<1 || !Number.isInteger(seconds)) return null;
  let live;
  try {live=new URL(cap.liveURL || channel.url);}catch{return null;}
  if (!["http:","https:"].includes(live.protocol) || live.username || live.password) return null;
  let url;
  if (cap.mode==="xc") {
    if (!cap.zone) return null;
    const p=clockParts(seconds*1000,cap.zone);
    if (!p) return null;
    const parts=live.pathname.split("/"), leaf=parts.pop(), pass=parts.pop(), user=parts.pop();
    const id=/^(\d+)(?:\.[A-Za-z0-9]+)?$/.exec(leaf || "")?.[1];
    if(parts.pop()!=="live" || !id || !user || !pass || (channel.streamId!=null && String(channel.streamId)!==id)) return null;
    if (repeatedTime(seconds*1000,cap.zone,p)) return null;
    const stamp=p.year+"-"+p.month+"-"+p.day+":"+p.hour+"-"+p.minute;
    live.pathname=parts.concat(["timeshift",user,pass,String(Math.ceil(length/60)),stamp,id+".ts"]).join("/");
    live.search="";live.hash="";url=live;
  } else {
    if(!["default","append","shift"].includes(cap.mode) || typeof cap.template!=="string" || cap.template.length>8192 || !cap.template.includes("{")) return null;
    const local = /\{[YmdHMS]\}/.test(cap.template);
    const p = local ? cap.zone && clockParts(seconds*1000,cap.zone) : {};
    if (!p) return null;
    if (local && !/\{(?:utc|start|end|utcend)\}/.test(cap.template) && repeatedTime(seconds*1000,cap.zone,p)) return null;
    const subs={utc:seconds,start:seconds,utcend:seconds+length,end:seconds+length,lutc:Math.floor(now/1000),now:Math.floor(now/1000),timestamp:Math.floor(now/1000),duration:length,Y:p.year,m:p.month,d:p.day,H:p.hour,M:p.minute,S:p.second};
    const built=cap.template.replace(/\$?\{([a-zA-Z]+)(?::([1-9]\d{0,5}))?\}/g,(token,key,divisor)=>{
      if(divisor) return key==="duration" ? String(Math.ceil(length/Number(divisor))) : token;
      return Object.hasOwn(subs,key) ? String(subs[key]) : token;
    });
    if(/[{}\r\n]/.test(built)) return null;
    try {
      if(cap.mode==="default") url=new URL(built,live);
      else {
        if(!/^[?&]/.test(built)) return null;
        url=new URL(live);url.hash="";url.search+=(url.search?"&":"?")+built.slice(1);
      }
    }catch{return null;}
    if(url.origin!==live.origin || url.username || url.password) return null;
  }
  return {id:"replay:"+channel.id+":"+Math.floor(start/1000),kind:"movie",title:programme.title,group:channel.group,art:channel.art,
    url:url.href,parentalChannel:channel.id,synopsis:programme.description || ""};
}

export function chooseTrack(tracks, {kind, manual, preference, mode}) {
  if (!Array.isArray(tracks) || !tracks.length) return undefined;
  const exact = manual && tracks.find(t=>manual.off ? t.id===-1 : t.id!==-1 && t.label===manual.label && lang(t.language)===lang(manual.language));
  if(exact) return exact.id;
  // Older device choices kept the translated language alone.
  if (manual?.label && !manual.off) {
    const matches=tracks.filter(t=>t.display===manual.label && lang(t.language)===lang(manual.language));
    if (matches.length===1) return matches[0].id;
  }
  const codes=new Set([lang(manual?.language),lang(preference)]);
  if (kind==="subtitles" && (manual?.off || mode==="off")) return -1;
  let choices=tracks.filter(t=>t.id!==-1);
  if (kind==="subtitles" && mode==="forced") choices=choices.filter(t=>t.forced===true);
  if (kind==="audio") choices=choices.filter(t=>!specialAudio(t));
  for (const code of codes) if (code && !["auto","original","off"].includes(code)) {
    const found=choices.find(t=>t.selected && lang(t.language)===code) || choices.find(t=>lang(t.language)===code);
    if(found) return found.id;
  }
  if(kind==="subtitles" && mode==="forced") return choices[0]?.id ?? -1;
  if(kind==="subtitles" && mode==="always") return (choices.find(t=>t.selected) || choices[0])?.id;
  return undefined;
}

export function framePreviews() {
  let points=[], last=-Infinity;
  return {
    clear(){points=[];last=-Infinity;},
    capture(video){
      const seconds=video.currentTime;
      if (!finite(seconds) || video.seeking || video.dataset.positioning==="true" || video.readyState<2 ||
          !video.videoWidth || !video.videoHeight || video.dataset.kind==="live" || Math.abs(seconds-last)<8) return;
      const cached=points.find(p=>Math.abs(p.seconds-seconds)<1);
      if (cached) { last=cached.seconds; return; }
      last=seconds;
      const canvas=document.createElement("canvas");canvas.width=144;canvas.height=Math.min(108,Math.max(1,Math.round(144*video.videoHeight/video.videoWidth)));
      try { const context=canvas.getContext("2d"); if(!context) return;context.drawImage(video,0,0,canvas.width,canvas.height); } catch{return;}
      points.push({seconds,canvas});if(points.length>32) points.shift();
    },
    nearest(seconds) {
      let best;for(const p of points) if(Math.abs(p.seconds-seconds)<=4 && (!best || Math.abs(p.seconds-seconds)<Math.abs(best.seconds-seconds))) best=p;
      return best;
    },
  };
}

// A failed player offers a position, never the key that belongs to the failed cut.
export function versionRecovery({from, to, position, saved, resumable}) {
  const compatible = sameCut(from, to) && finite(position) && position >= 1 && position < Math.min(from, to) - 2;
  const own = resumable && finite(saved) && saved >= 30 && (!finite(to) || (saved < to * 0.95 && to - saved >= 30));
  return { compatible, seconds: own ? saved : compatible ? position : 0 };
}
