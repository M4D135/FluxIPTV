// Windows: the guide of the Mac application (ProgrammeGuideView.swift), in the place of the
// channels beside their column, or above the picture that plays. Android TV and Linux keep the
// one of windows-catalog.mjs.
import {button,el,icon,namedButton,showDialog} from "./desktop.mjs";
import {interfaceLocale,t} from "./interface-language.mjs";
import {guideWindow} from "./windows-catalog.mjs";

const hour=3600000, span=2*hour, spare=4;
const fold=text=>text.normalize("NFD").replace(/[\u0300-\u036f]/g,"").toLowerCase();

/** @param beside the column of the catalogue the guide stays next to; none above the player. */
export function deskGuide({channels, selected, programmes, play, replay, remember, logo, favorite, filter, beside}) {
  const dialog=el("dialog",null,"desktop-guide desk-guide"+(beside ? "" : " over-player"));
  dialog.setAttribute("aria-label",t("Guide TV"));
  const places=new Map(channels.map((item,n)=>[item.id,n])), cache=new Map(), asked=new Set(), failed=new Set();
  const clock=new Intl.DateTimeFormat(interfaceLocale,{hour:"2-digit",minute:"2-digit"});
  const weekday=new Intl.DateTimeFormat(interfaceLocale,{weekday:"long"});
  const fullDay=new Intl.DateTimeFormat(interfaceLocale,{weekday:"long",day:"numeric",month:"long"});
  const capital=text=>text.charAt(0).toLocaleUpperCase(interfaceLocale)+text.slice(1);
  const midnight=(d=0,from=Date.now())=>{const date=new Date(from);return new Date(date.getFullYear(),date.getMonth(),date.getDate()+d).getTime();};
  const offsetOf=moment=>Math.round((midnight(0,moment)-midnight())/(24*hour));
  const halfHour=()=>Math.floor(Date.now()/(hour/2))*hour/2;
  const dayLabel=(moment,format=weekday)=>{const d=offsetOf(moment);return d===0 ? t("Aujourd’hui") : d===1 ? t("Demain") : capital(format.format(moment));};
  const listOf=item=>cache.get(item.id) || [];
  const shows=item=>guideWindow(listOf(item),start).map(cell=>cell.entry);
  const at=(item,moment)=>shows(item).find(e=>e.start<=moment && moment<e.end);
  let start=halfHour(), anchor=start, cursor=Date.now(), follows=false, moved=false, job=new AbortController(), running=0;
  // What is held: a channel, and one of its programmes or the channel itself.
  let held={item:channels[Math.max(0,places.get(selected) ?? 0)],entry:null};
  const watch=item=>{dialog.close();play(item);};

  // ---- The band above, then the days and the hours ----
  const band=el("header"), name=el("div",null,"guide-title"), subtitle=el("p");
  name.append(el("h2",t("Guide TV")),subtitle);
  const search=namedButton(t("Rechercher un programme"),openSearch,"search");
  search.classList.add("desk-key","guide-search");
  if(!beside) {
    const back=namedButton(t("Retour"),()=>dialog.close(),"back");
    back.classList.add("guide-close");
    band.append(back);
  }
  band.append(name,search);
  if(!beside && channels[places.get(selected)]) band.append(el("strong",channels[places.get(selected)].title,"guide-playing"));
  const panel=el("section",null,"guide-panel"), bar=el("div",null,"guide-bar"), days=el("div",null,"guide-days");
  const nowKey=namedButton(t("Maintenant"),showNow,"live","guide-pill");
  const earlier=namedButton(t("Plus tôt"),()=>shift(-span),"back"), later=namedButton(t("Plus tard"),()=>shift(span),"next");
  earlier.classList.add("guide-turn"); later.classList.add("guide-turn");
  bar.append(days,nowKey,earlier,later);
  const status=el("p",null,"guide-status"), hours=el("div",null,"guide-hours"), ticks=el("div",null,"guide-ticks"), line=el("i");
  hours.append(el("strong",t("Chaînes")),ticks);
  const rows=el("div",null,"guide-rows"), space=el("div",null,"guide-space"), preview=el("footer",null,"guide-preview");
  rows.append(space);
  panel.append(bar,status,hours,rows,preview);
  dialog.append(band,panel);
  if(!channels.length) {
    const empty=el("div",null,"guide-empty");
    empty.append(icon("live"),el("strong",t("Aucune chaîne dans cette sélection.")));
    rows.replaceWith(empty);
  }
  space.style.setProperty("--rows",channels.length);

  function drawBar() {
    const found=new Set([0]), step=offsetOf(start);
    const near=[held.item,...[...space.children].map(row=>row.item)].filter(Boolean).slice(0,16);
    let ahead=false;
    for(const item of near) for(const entry of listOf(item)) {
      const d=offsetOf(entry.start);
      if(d>0 && d<7) { found.add(d); ahead=true; }
      else if(d<0 && d>=-90 && item===held.item && entry.archiveClock!==false && replay(item,entry)) found.add(d);
    }
    if(!ahead) found.add(1);
    found.add(step);
    const order=[...found].sort((a,b)=>a-b), signature=order.join();
    if(days.dataset.days!==signature) {
      days.dataset.days=signature;
      const focused=days.contains(document.activeElement) ? document.activeElement.dataset.day : null;
      days.replaceChildren(...order.map(d=>{
        const key=button(dayLabel(midnight(d)),()=>chooseDay(d),null,"guide-pill");
        key.dataset.day=d;
        return key;
      }));
      if(focused!=null) (days.querySelector(`[data-day="${focused}"]`) || days.firstChild).focus();
    }
    for(const key of days.children) key.setAttribute("aria-pressed",String(+key.dataset.day===step));
    const inside=start<=Date.now() && Date.now()<start+span;
    nowKey.setAttribute("aria-pressed",String(inside));
    subtitle.textContent=[filter,dayLabel(start),channels.length.toLocaleString(interfaceLocale)+" "+t(channels.length===1 ? "chaîne" : "chaînes")].filter(Boolean).join(" · ");
    ticks.replaceChildren(...[0,1,2,3].map(n=>el("span",clock.format(start+n*hour/2))));
    if(inside) { ticks.append(line); line.style.setProperty("--at",(Date.now()-start)/span); }
  }
  function drawStatus() {
    const broken=failed.size && !cache.size;
    status.hidden=!!programmes && !broken;
    if(status.hidden) return;
    status.replaceChildren(icon("calendar"),el("span",t(broken ? "Le guide est momentanément indisponible." : "Aucun guide fourni pour cette source.")));
    if(broken) status.append(namedButton(t("Réessayer"),()=>{failed.clear();drawRows(true);},"refresh","guide-pill"));
  }
  function choice(item,entry) { return held.item===item && held.entry===entry; }
  function cell(item,entry,key) {
    key.item=item; key.entry=entry;
    key.addEventListener("focus",()=>{ if(choice(item,entry)) return; held={item,entry}; drawPreview(); });
    return key;
  }
  function drawRow(row) {
    const item=row.item, focused=row.contains(document.activeElement) && document.activeElement;
    const head=cell(item,null,el("button",null,"guide-channel")), mark=el("span",initials(item.title),"guide-logo");
    head.type="button";
    mark.append(logo(item));
    head.append(mark,el("strong",item.title));
    if(favorite(item)) head.append(icon("star"));
    if(item.id===selected) head.setAttribute("aria-current","true");
    head.addEventListener("click",()=>watch(item));
    const track=el("div",null,"guide-track"), list=listOf(item), cells=guideWindow(list,start);
    if(!cells.length) track.append(el("span",t(programmes && !cache.has(item.id) && !failed.has(item.id) ? "Chargement…" : "Programme non communiqué")));
    for(const {entry,left,width} of cells) {
      const live=entry.start<=Date.now() && Date.now()<entry.end, key=cell(item,entry,el("button",null,live ? "on-air" : ""));
      const from=Math.max(start,entry.start), until=Math.min(start+span,entry.end);
      key.type="button";
      key.style.setProperty("--left",left);
      key.style.setProperty("--width",width);
      if(live) key.style.setProperty("--done",Math.max(0,Math.min(1,(Date.now()-from)/(until-from))));
      key.setAttribute("aria-label",item.title+", "+clock.format(entry.start)+" – "+clock.format(entry.end)+", "+entry.title);
      key.append(el("small",clock.format(entry.start)),el("span",entry.title));
      key.addEventListener("click",()=>openDetail(item,entry));
      track.append(key);
    }
    row.replaceChildren(head,track);
    if(focused) (focused.entry && [...track.children].find(key=>key.entry===focused.entry) || (held.item===item && cellOf()) || head).focus({preventScroll:true});
  }
  const height=()=>space.offsetHeight/Math.max(1,channels.length);
  /** Only the rows in sight are drawn, and only their schedules are asked for. */
  function drawRows(all) {
    if(!channels.length) return;
    const tall=height() || 1, first=Math.max(0,Math.floor(rows.scrollTop/tall)-spare);
    const last=Math.min(channels.length,Math.ceil((rows.scrollTop+rows.clientHeight)/tall)+spare);
    const known=new Map([...space.children].map(row=>[row.index,row]));
    for(const [n,row] of known) if((n<first || n>=last) && !row.contains(document.activeElement)) { row.remove(); known.delete(n); }
    for(let n=first;n<last;n++) {
      let row=known.get(n);
      if(row && !all) continue;
      if(!row) {
        row=el("div",null,"guide-row");
        row.index=n; row.item=channels[n];
        row.style.setProperty("--row",n);
        const after=[...space.children].find(other=>other.index>n);
        space.insertBefore(row,after || null);
      }
      drawRow(row);
    }
    drawBar(); drawStatus(); drawPreview();
    void read();
  }
  async function read() {
    if(!programmes || running>=3) return;
    const top=rows.scrollTop/height(), waits=[...space.children].map(row=>row.item)
      .filter(item=>!cache.has(item.id) && !asked.has(item.id) && !failed.has(item.id));
    const item=waits.find(i=>i===held.item) || waits.sort((a,b)=>Math.abs(places.get(a.id)-top)-Math.abs(places.get(b.id)-top))[0];
    if(!item) return;
    asked.add(item.id); running++;
    void read();
    const {signal}=job;
    try {
      const list=await programmes(item.id,signal,true);
      if(signal.aborted) return;
      if(cache.size>=160) cache.delete(cache.keys().next().value);
      cache.set(item.id,list || []);
      remember(item,list);
    } catch { if(!signal.aborted) failed.add(item.id); }
    finally { asked.delete(item.id); running--; }
    if(signal.aborted) return;
    const row=[...space.children].find(r=>r.item===item);
    if(item===held.item && !held.entry && !moved) prefer();
    else if(row) drawRow(row);
    drawBar(); drawStatus(); drawPreview();
    void read();
  }
  function drawPreview() {
    const {item,entry}=held;
    preview.replaceChildren();
    if(!item) return;
    if(!entry) {
      preview.append(el("strong",item.title),el("p",t(programmes && !cache.has(item.id) && !failed.has(item.id) ? "Chargement…" : "Programme non communiqué")));
      return;
    }
    preview.append(about(item,entry,true),el("strong",entry.title),el("p",entry.description || ""));
  }
  function about(item,entry,named) {
    const facts=el("div",null,"guide-facts");
    if(named) facts.append(el("b",item.title)); else facts.append(el("span",dayLabel(entry.start,fullDay)));
    facts.append(el("span","·"),el("span",clock.format(entry.start)+" – "+clock.format(entry.end)));
    if(entry.start<=Date.now() && Date.now()<entry.end) facts.append(el("em",t("En direct")));
    return facts;
  }

  // ---- What is held, and the moves of the keyboard ----
  function cellOf() {
    const row=[...space.children].find(r=>r.item===held.item);
    return row && ([...row.querySelectorAll(".guide-track button")].find(key=>key.entry===held.entry) || row.querySelector(".guide-channel"));
  }
  function hold(item,entry) {
    held={item,entry:entry || null};
    const tall=height(), top=places.get(item.id)*tall;
    if(top<rows.scrollTop) rows.scrollTop=top;
    else if(top+tall>rows.scrollTop+rows.clientHeight) rows.scrollTop=top+tall-rows.clientHeight;
    drawRows();
    cellOf()?.focus({preventScroll:true});
    drawPreview();
  }
  function prefer() {
    cursor=Date.now();
    const entry=at(held.item,cursor), active=dialog.open && (space.contains(document.activeElement) || document.activeElement===dialog);
    held={item:held.item,entry:entry || null};
    const row=[...space.children].find(r=>r.item===held.item);
    if(row) drawRow(row);
    if(active) cellOf()?.focus({preventScroll:true});
  }
  function showNow() {
    if(!channels.length) return;
    cursor=Date.now(); anchor=midnight(); start=halfHour();
    held={item:held.item,entry:at(held.item,cursor) || null};
    drawRows(true);
    hold(held.item,held.entry);
  }
  function move(next,last) {
    const entry=held.entry;
    start=next;
    if(entry) {
      const list=shows(held.item);
      cursor=Math.max(start,Math.min(cursor,start+span-1));
      held.entry=(last ? list.at(-1) : at(held.item,cursor)) || null;
      if(held.entry) cursor=Math.max(start,held.entry.start);
    }
    const active=space.contains(document.activeElement);
    drawRows(true);
    if(active) cellOf()?.focus({preventScroll:true});
    drawPreview();
  }
  function shift(delta,last) { move(start+delta,last); }
  function chooseDay(d) {
    anchor=midnight(d);
    if(d===0) { cursor=Date.now(); move(halfHour()); return; }
    const from=new Date(start), date=new Date(anchor);
    cursor=date.setHours(from.getHours(),from.getMinutes());
    move(cursor);
  }
  function goTo(entry) {
    anchor=midnight(0,entry.start); cursor=entry.start;
    start=Math.floor(entry.start/(hour/2))*hour/2;
    held.entry=entry;
    drawRows(true); hold(held.item,entry);
  }
  const next=item=>listOf(item).find(entry=>entry.start>=start+span);
  function sideways(step) {
    const {item,entry}=held;
    if(!entry) {
      follows=false;
      if(step<0) { if(beside) { dialog.close(); beside.querySelector(".open-guide")?.focus({preventScroll:true}); } return; }
      const show=at(item,Math.max(start,Math.min(cursor,start+span-1))) || shows(item)[0];
      if(show) hold(item,show);
      else if(next(item)) goTo(next(item));
      return;
    }
    const list=shows(item), other=list[list.indexOf(entry)+step];
    if(other) { cursor=Math.max(start,other.start); hold(item,other); }
    else if(step<0) {
      if(start>anchor) shift(-span,true);
      else { follows=false; hold(item,null); }
    } else if(next(item)?.start>=start+2*span) goTo(next(item));
    else shift(span);
  }
  function vertical(step) {
    const n=places.get(held.item.id)+step;
    if(n<0) { if(places.get(held.item.id)) return hold(channels[0],null); return (days.querySelector('[aria-pressed="true"]') || days.firstChild).focus(); }
    const item=channels[Math.min(n,channels.length-1)];
    if(item===held.item) return;
    if(held.entry) follows=true;
    hold(item,follows ? at(item,cursor) : null);
  }
  const top=()=>[...dialog.querySelectorAll(".guide-close,.guide-bar button,.guide-search")].filter(key=>!key.disabled);
  dialog.addEventListener("keydown",event=>{
    if(event.target.closest("dialog")!==dialog || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const rtl=document.documentElement.dir==="rtl";
    const key=rtl ? ({ArrowLeft:"ArrowRight",ArrowRight:"ArrowLeft"}[event.key] || event.key) : event.key;
    const detail=dialog.querySelector(".guide-detail");
    const step={ArrowLeft:-1,ArrowRight:1,ArrowUp:-1,ArrowDown:1,PageUp:-1,PageDown:1}[key];
    if(!step) return;
    event.preventDefault(); event.stopPropagation();
    moved=true;
    if(detail) {
      const keys=[...detail.querySelectorAll("button")];
      if(/Left|Right/.test(key)) keys[keys.indexOf(event.target)+step]?.focus();
    } else if(space.contains(event.target)) {
      if(/Left|Right/.test(key)) sideways(step);
      else vertical(key.startsWith("Page") ? step*Math.max(1,Math.floor(rows.clientHeight/height())-1) : step);
    } else if(/Left|Right/.test(key)) top()[top().indexOf(event.target)+step]?.focus();
    else if(step>0 && channels.length) hold(held.item,held.entry);
  });

  // ---- A programme, then the search ----
  function openDetail(item,entry) {
    const veil=el("div",null,"guide-veil"), card=el("section",null,"guide-detail");
    const head=el("div",null,"guide-owner"), mark=el("span",initials(item.title),"guide-logo"), names=el("div");
    mark.append(logo(item));
    names.append(el("strong",item.title));
    if(item.group) names.append(el("small",item.group));
    head.append(mark,names);
    const keys=el("div",null,"guide-actions"), leave=()=>{veil.remove();panel.classList.remove("behind");for(const part of parts) part.inert=false;hold(item,entry);};
    const main=namedButton(t("Regarder la chaîne"),()=>watch(item),"play","main");
    keys.append(main);
    const archive=entry.end<=Date.now() && entry.archiveClock!==false && replay(item,entry);
    if(archive) keys.append(namedButton(t("Revoir"),()=>watch(archive),"refresh","main"));
    keys.append(namedButton(t("Retour au guide"),leave,"back"));
    card.append(head,el("h3",entry.title),about(item,entry),el("p",entry.description || t("Aucune description disponible.")),keys);
    const parts=[band,bar,status,hours,rows,preview];
    for(const part of parts) part.inert=true;
    veil.leave=leave;
    veil.addEventListener("click",event=>{if(event.target===veil) leave();});
    veil.append(card);
    panel.classList.add("behind");
    panel.append(veil);
    main.focus();
  }
  function openSearch() {
    const sheet=el("dialog",null,"sheet guide-finder"), field=el("input"), results=el("div",null,"guide-found"), say=el("p");
    sheet.setAttribute("aria-label",t("Rechercher un programme"));
    field.type="search"; field.placeholder=t("Titre, chaîne ou résumé");
    field.setAttribute("aria-label",field.placeholder);
    const known=channels.filter(item=>cache.has(item.id));
    const pool=known.flatMap(item=>shows(item).map(entry=>({item,entry,text:fold([entry.title,entry.description,item.title].filter(Boolean).join(" "))})));
    const moment=new Intl.DateTimeFormat(interfaceLocale,{day:"numeric",month:"short",year:"numeric",hour:"2-digit",minute:"2-digit"});
    let picked;
    field.addEventListener("input",()=>{
      const words=fold(field.value).split(/\s+/).filter(Boolean);
      const found=words.length ? pool.filter(({text})=>words.every(word=>text.includes(word))) : [];
      say.textContent=words.length && !found.length ? t("Aucun programme trouvé") : found.length>100 ? t("Affinez la recherche pour voir d’autres programmes.") : "";
      results.replaceChildren(...found.slice(0,100).map(({item,entry})=>{
        const key=button("",()=>{picked={item,entry};sheet.close();},null,"desk-key");
        key.append(el("span",entry.title),el("small",item.title+" · "+clock.format(entry.start)));
        return key;
      }));
    });
    sheet.append(el("h2",t("Rechercher un programme")),el("p",moment.format(start)+" – "+moment.format(start+span)),
      el("small",t("Guide partiel · %lld chaînes de cette page, programmes déjà chargés.").replace("%lld",known.length)),
      field,results,say,namedButton(t("Retour au guide"),()=>sheet.close(),"back","desk-key"));
    sheet.addEventListener("close",()=>{
      sheet.remove();
      if(picked) { hold(picked.item,picked.entry); openDetail(picked.item,picked.entry); } else search.focus();
    },{once:true});
    document.body.append(sheet);
    showDialog(sheet);
    field.focus();
  }

  // ---- Its place, its life ----
  function place() {
    const room=beside?.closest(".workbench");
    if(!room?.isConnected) return;
    const frame=room.getBoundingClientRect(), column=beside.getBoundingClientRect(), style=getComputedStyle(room);
    const left=column.width ? column.right+parseFloat(style.columnGap || 0) : frame.left+parseFloat(style.paddingLeft);
    Object.assign(dialog.style,{left:left+"px",top:column.width ? column.top+"px" : frame.top+"px",
      width:frame.right-parseFloat(style.paddingRight)-left+"px",height:(column.height || frame.height)+"px"});
  }
  const resized=()=>{place();drawRows(true);};
  const minute=setInterval(()=>{if(!document.hidden) drawRows(true);},60000);
  let frameAsked=0;
  rows.addEventListener("scroll",()=>{frameAsked ||= requestAnimationFrame(()=>{frameAsked=0;drawRows();});},{passive:true});
  // Back leaves a programme before the guide: goBack() of app.mjs asks this first.
  dialog.exitRegionSearch=()=>{
    const veil=dialog.querySelector(".guide-veil");
    veil?.leave();
    return !!veil;
  };
  dialog.addEventListener("cancel",event=>{ if(event.target===dialog && dialog.exitRegionSearch()) event.preventDefault(); });
  // Beside its column the guide leaves it at hand, as on the Mac: a click there closes the guide
  // and goes where it was meant to.
  dialog.addEventListener("click",event=>{
    if(event.target!==dialog) return;
    const box=dialog.getBoundingClientRect(), {clientX:x,clientY:y}=event;
    if(x>=box.left && x<=box.right && y>=box.top && y<=box.bottom) return;
    dialog.close();
    if(beside) document.elementFromPoint(x,y)?.closest("button,a,input,label")?.click();
  });
  dialog.addEventListener("close",()=>{
    job.abort(); clearInterval(minute); removeEventListener("resize",resized);
    document.body.classList.remove("guide-beside");
    dialog.remove();
  },{once:true});
  addEventListener("resize",resized);
  document.body.append(dialog);
  document.body.classList.toggle("guide-beside",!!beside);
  place(); showDialog(dialog);
  if(channels.length) {
    rows.scrollTop=Math.max(0,places.get(held.item.id)*height()-rows.clientHeight/2+height()/2);
    drawRows();
    hold(held.item,null);
  } else { drawBar(); drawStatus(); }
  return dialog;
}

function initials(title) {
  const words=title.split(/\s+/).filter(Boolean);
  return (words.length===1 ? words[0].slice(0,2) : words.slice(0,2).map(word=>word[0]).join("")).toUpperCase();
}
