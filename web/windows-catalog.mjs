import {displayChoices} from "./windows-display.mjs";
import {button,el,showDialog} from "./desktop.mjs";
import {interfaceLocale,t} from "./interface-language.mjs";

// Keys can refer to an episode, a series or a particular cut of a film.
// Only resolve entries from this profile's current catalogue.
export function historyRows(kind, index, recent, viewed, unfinished=false) {
  const rows=[], known=new Set();
  const marks=Object.keys(viewed).sort((a,b)=>(viewed[b]?.time||0)-(viewed[a]?.time||0));
  for (const key of unfinished ? marks : [...recent,...marks]) {
    const mark=viewed[key];
    if (unfinished && (!mark?.resumable || mark.completed)) continue;
    const item=index.get(key) || index.get(mark?.seriesKey);
    if (item?.kind!==kind || known.has(item.id)) continue;
    known.add(item.id);
    rows.push(item);
    if (!unfinished && rows.length===15) break;
  }
  return rows;
}

const hour=3600000, span=2*hour;
export function guideWindow(rows, start) {
  const end=start+span, cells=[];
  let cursor=start;
  for (const entry of rows) {
    if (!(entry.end>cursor && entry.start<end && entry.end>entry.start)) continue;
    const left=Math.max(cursor,entry.start), right=Math.min(end,entry.end);
    cells.push({entry,left:(left-start)/span,width:(right-left)/span});
    cursor=right;
  }
  return cells;
}

// Each page has a bounded number of channels. Changing days reuses their
// schedules instead of asking the server once for each day or time slot.
export function showGuide({channels, selected, programmes, play, replay, remember}) {
  const dialog=el("dialog",null,"sheet desktop-guide");
  dialog.setAttribute("aria-label",t("Guide TV"));
  const header=el("header"), days=el("div",null,"guide-days"), timeline=el("div",null,"guide-hours");
  const grid=el("div",null,"guide-rows"), footer=el("footer"), range=el("span");
  const pageSize=9, cache=new Map();
  let first=Math.floor(Math.max(0,channels.findIndex(i=>i.id===selected))/pageSize)*pageSize;
  let step=0, job;
  const today=new Date();
  const stamps=Array.from({length:8},(_,d)=>new Date(today.getFullYear(),today.getMonth(),today.getDate()+d).getTime());
  const time=new Intl.DateTimeFormat(interfaceLocale,{hour:"2-digit",minute:"2-digit"});
  const dayName=new Intl.DateTimeFormat(interfaceLocale,{weekday:"long"});
  const now=()=>Math.floor(Date.now()/(hour/2))*hour/2;
  let start=now();
  const close=()=>dialog.close();
  function choose(channel,entry) {
    const archive=entry && entry.end<=Date.now() && entry.archiveClock!==false && replay(channel,entry);
    close();
    play(archive || channel);
  }
  function showDay(d) {
    step=d;
    start=d===0 ? now() : stamps[d];
    render();
  }
  function shift(delta) {
    start=Math.max(stamps[0],Math.min(stamps[7]-hour, start+delta*hour));
    step=stamps.findIndex(date=>date>start)-1;
    render();
  }
  function page(delta) {
    const offset=first+delta*pageSize;
    if(offset<0 || offset>=channels.length) return;
    first=offset;
    render();
  }
  const before=button(t("Heure précédente"),()=>shift(-1),"back");
  const after=button(t("Heure suivante"),()=>shift(1),"next");
  const previous=button(t("Précédente"),()=>page(-1),"back");
  const next=button(t("Suivante"),()=>page(1),"next");
  header.append(button(t("Retour"),close,"back"),el("h2",t("Guide TV")),before,
    button(t("Maintenant"),()=>showDay(0),"clock"),after);
  for(let d=0;d<7;d++) days.append(button(d===0?t("Aujourd’hui"):d===1?t("Demain"):dayName.format(stamps[d]),()=>showDay(d)));
  footer.append(previous,range,next);
  dialog.append(header,days,timeline,grid,footer);
  function draw(track,item,list) {
    const cells=guideWindow(list,start);
    track.replaceChildren();
    if (!cells.length) track.append(el("span",t("Programme non communiqué")));
    for (const {entry,left,width} of cells) {
      const live=entry.start<=Date.now() && Date.now()<entry.end;
      const key=button("",()=>choose(item,entry),null,live?"on-air":"");
      key.style.left=left*100+"%";
      key.style.width=width*100+"%";
      const clock=time.format(entry.start);
      key.title=clock+" · "+entry.title+(entry.description?"\n"+entry.description:"");
      key.append(el("small",clock),el("span",entry.title));
      track.append(key);
    }
  }
  function render() {
    job?.abort();
    const {signal}=job=new AbortController();
    for(const [d,b] of [...days.children].entries()) b.setAttribute("aria-pressed",String(d===step));
    before.disabled=start<=stamps[0]; after.disabled=start>=stamps[7]-hour;
    previous.disabled=!first; next.disabled=first+pageSize>=channels.length;
    const shown=channels.slice(first,first+pageSize);
    range.textContent=(shown.length ? first+1 : 0)+" – "+(first+shown.length)+" / "+channels.length;
    timeline.replaceChildren(el("strong",t("Chaînes")),...[0,1,2,3].map(n=>el("span",time.format(start+n*hour/2))));
    grid.replaceChildren();
    if(!shown.length) grid.append(el("p",t("Aucun programme dans le guide disponible.")));
    const pending=[];
    for(const item of shown) {
      const row=el("div",null,"guide-row"), track=el("div",null,"guide-track");
      const channel=button(item.title,()=>choose(item));
      channel.title=item.title;
      row.append(channel,track); grid.append(row);
      if(cache.has(item.id) || !programmes) draw(track,item,cache.get(item.id)||[]);
      else { track.append(el("span",t("Chargement…"))); pending.push({item,track}); }
    }
    async function read() {
      while(pending.length && !signal.aborted) {
        const {item,track}=pending.shift();
        try {
          const list=await programmes(item.id,signal,true);
          if(signal.aborted) return;
          if(cache.size>=54) cache.delete(cache.keys().next().value);
          cache.set(item.id,list);
          remember(item,list);
          draw(track,item,list);
        } catch { if(!signal.aborted) draw(track,item,[]); }
      }
    }
    for(let i=0;i<3;i++) void read();
  }
  grid.addEventListener("wheel", event=>{
    if (!event.deltaY || grid.scrollHeight>grid.clientHeight) return;
    event.preventDefault();
    const direction=Math.sign(event.deltaY);
    if (Date.now()-(grid.lastPage||0)>240) { grid.lastPage=Date.now(); page(direction); }
  },{passive:false});
  dialog.addEventListener("keydown",event=>{
    const key=event.key;
    if(!["ArrowUp","ArrowDown","ArrowLeft","ArrowRight","PageDown","PageUp"].includes(key)) return;
    event.preventDefault(); event.stopPropagation();
    const row=event.target.closest(".guide-row");
    const controls=[header,days,...grid.querySelectorAll(".guide-row"),footer];
    const section=row || controls.find(s=>s.contains(event.target));
    const focus=(block,n)=>{const keys=block?.querySelectorAll("button:enabled"); keys?.[Math.min(n,keys.length-1)]?.focus();};
    if(key==="PageDown" || key==="PageUp") {
      page(key==="PageDown"?1:-1); focus(grid,0); return;
    }
    const keys=[...section?.querySelectorAll("button:enabled")||[]], index=keys.indexOf(event.target);
    if(key==="ArrowLeft" || key==="ArrowRight") {
      const delta=key==="ArrowLeft"?-1:1;
      if(keys[index+delta]) keys[index+delta].focus();
      else if(row) {const n=[...grid.children].indexOf(row);shift(delta);focus(grid.children[n],1);}
    } else {
      const block=controls[controls.indexOf(section)+(key==="ArrowUp"?-1:1)];
      if(block===days) days.children[step].focus();
      else focus(block, Math.max(0,index));
    }
  });
  dialog.addEventListener("close",()=>{job?.abort();dialog.remove();},{once:true});
  document.body.append(dialog);
  render(); showDialog(dialog); days.firstChild.focus();
}

export function displayPanel(body, prefs, save, options) {
  function row(label, key, values) {
    const group=el("fieldset",null,"prefs-choice");
    group.dataset.choice=key;
    group.append(el("legend",t(label)));
    for (const [value,name] of values) {
      const control=button(t(name),()=>{
        save(key,value);
        for (const peer of group.querySelectorAll("button"))
          peer.setAttribute("aria-pressed",String(peer===control));
        update();
      });
      control.setAttribute("aria-label",t(label)+" · "+t(name));
      control.setAttribute("aria-pressed",String(prefs[key]===value));
      group.append(control);
    }
    body.append(group);
  }
  function update() {
    const names=body.querySelector('[data-choice=sleeveNames]');
    if (names) names.hidden=!["sleeves","large"].includes(prefs.catalogLook);
    const order=body.querySelector('[data-choice=catalogGroupOrder]');
    if (order && options) order.hidden=!options.live && prefs.catalogGrouping!=="provider";
  }
  if (options) row("Défilement du catalogue","catalogScrollAxis",[["vertical","Vertical"],["horizontal","Horizontal"]]);
  displayChoices(row,options);
  update();
}
