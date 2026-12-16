// Windows uses the units and rows of DeskScale, CatalogLook and DeskChannelTiles.
import { bareTitle } from "./film-names.mjs";

export const displayDefaults = {
  catalogLook:"sleeves", catalogSpacing:"tight", sleeveNames:"hidden",
  catalogDensity:"cinema", catalogGrouping:"provider", catalogGroupOrder:"name", catalogOrder:"",
};

export function displayChoices(choice, {live = false, grouped = true} = {}) {
  if (!live) {
    choice("Présentation des films et des séries", "catalogLook", [
      ["sleeves","Jaquettes"], ["large","Grandes jaquettes"], ["wide","Cartes larges"], ["list","Liste"]]);
    choice("Noms sous les jaquettes", "sleeveNames", [["hidden","Masqués"],["shown","Affichés"]]);
    choice("Taille des cartes", "catalogDensity", [["cinema","Grand écran"],["compact","Compacte"]]);
    choice("Espace entre les titres", "catalogSpacing", [["tight","Serré"],["airy","Normal"],["wide","Large"]]);
    choice("Ordre des titres", "catalogOrder", [["","Liste du fournisseur"],["az","A à Z"],
      ["recent","Les plus récents"],["year","Année de sortie"],["rating","Mieux notés"]]);
    if (grouped) choice("Regroupement", "catalogGrouping", [["provider","Catégories du fournisseur"],
      ["letter","Première lettre"],["year","Année de sortie"],["genre","Genre"],["rating","Note"],["added","Date d’ajout"]]);
  }
  if (grouped) choice("Ordre des catégories", "catalogGroupOrder", [["name","A à Z"],["list","Ordre de la liste"]]);
}

export function deskScale(w, h) {
  return Math.max(.5, Math.min(1.8, Math.round(100 * Math.min(w/1920,h/1080)) / 100));
}

const looks = {
  sleeves:[240,210,2], large:[340,300,1], wide:[440,345,2], list:[620,450,3],
};

export function posterLayout({width, height, scale:s, prefs, banner = true, textScale = 1}) {
  const look = Object.hasOwn(looks,prefs.catalogLook) ? prefs.catalogLook : "sleeves";
  const compact = prefs.catalogDensity === "compact";
  const sleeve = look === "sleeves" || look === "large";
  const spaces = sleeve ? [[2,6],[18,22],[42,44]] : [[14,14],[24,24],[44,40]];
  const [gap,rowGap] = spaces[prefs.catalogSpacing==="wide" ? 2 : prefs.catalogSpacing==="airy" ? 1 : 0].map(v=>v*s);
  const x = 10*s, y = rowGap/2+6*s, ratio = look==="wide" ? 9/16 : 1.5;
  const caption = sleeve && prefs.sleeveNames==="shown" ? 70*s*textScale : 0;
  const [regular,dense,least] = looks[look];
  const aim = (compact ? dense : regular)*s;
  const floor = banner ? (228*textScale + 6*1.35)*s : 0;
  const room = Math.max(1,height-floor);
  const across = Math.max(1,width-2*x)+gap;
  let columns = Math.max(2,Math.min(10,Math.floor(across/(aim+gap)+.02)));
  if (look!=="list") {
    const tallest = (room-(least-1)*rowGap-2*y)/least;
    const widest = (tallest-4*s-caption)/ratio+2*s;
    columns = Math.max(columns, widest>60*s ? Math.ceil(across/(widest+gap)) : 10);
  }
  const tile = Math.max(1,across/columns-gap);
  const tall = look==="list" ? (compact ? 92 : 112)*s : Math.max(1,tile-2*s)*ratio+4*s+caption;
  const rows = Math.max(1, Math.floor((room-2*y+rowGap+.01)/(tall+rowGap)));
  const used = rows*(tall+rowGap)+12*s;
  // Keep the first row reachable even in a short resizable window.
  const header = banner ? Math.max(0, height-used) : 0;
  return {columns, rows, width:tile, height:tall, gap, rowGap, x, y, header};
}

export function channelLayout(width,height,s) {
  const x=18*s, available=Math.max(1,width-2*x), gap=4*s, rowGap=18*s;
  const min=255*s, max=374*s, caption=44.75*s;
  let best, area=0, nearest, distance=Infinity;
  function fit(columns,rows,tile) {
    const tall=tile*9/16+caption;
    const shared=Math.max(rowGap,(height-rows*tall)/(rows+1));
    return {columns,rows,width:tile,height:tall,rowGap:shared,
      gap:columns>1 ? Math.max(gap,(available-columns*tile)/(columns-1)) : gap, x,y:shared,header:0};
  }
  for(let n=1;n<=12;n++) {
    const across=(available-(n-1)*gap)/n;
    if (across<1) break;
    const diff=Math.max(0,min-across,across-max);
    if (diff<distance) {
      nearest=fit(n,Math.max(1,Math.floor((height-rowGap)/(across*9/16+caption+rowGap)+1e-9)),across);
      distance=diff;
    }
    for(let r=1;r<=24;r++) {
      const tile=Math.min(across,((height-(r+1)*rowGap)/r-caption)*16/9,max);
      if (tile<min-1e-9) break;
      const layout=fit(n,r,tile);
      if ((n===1 ? available-tile : layout.gap)>gap*3+1e-9) break;
      const score=n*r*tile*tile;
      if (score>area+1e-9) { best=layout; area=score; }
    }
  }
  return best || nearest;
}

// Group keys are stable across UI languages. The unknown group always sorts last.
export const headings = {provider:"Catégories",letter:"DE A À Z",year:"PAR ANNÉE",genre:"PAR GENRE",rating:"PAR NOTE",added:"PAR DATE D’AJOUT"};
const unknown = {letter:"Autres",year:"Année inconnue",genre:"Genre inconnu",rating:"Sans note",added:"Date inconnue"};

export function releaseYear(item) {
  const valid = value => value>=1880 && value<=2100;
  for (const n of String(item.year||"").match(/\d+/g)||[]) if(n.length===4 && valid(n)) return Number(n);
  let year=0;
  for (const match of String(item.title||"").matchAll(/[([](\d{4})(?: [a-zA-Z0-9+ .-]{1,15})?[\])]/g))
    if (valid(match[1])) year=Number(match[1]);
  return year;
}
export function score(item) {
  return item.ratingMillis || Math.round(Number(String(item.rating||0).replace(",","."))*1000) || 0;
}
export function catalogComparator(order) {
  const value = order==="year" ? releaseYear : score;
  const cache = new Map();
  function get(item) {
    if(!cache.has(item)) cache.set(item,value(item));
    return cache.get(item);
  }
  return (a,b)=>get(b)-get(a);
}
function initial(title) {
  const name=bareTitle(title).replace(/^[\s"'(«¡¿“‘\[]+/u,"").replace(/^(?:(?:le|la|les|un|une|des|the|a|an)\s+|l['’])(?=\S)/i,"");
  const first=name.normalize("NFKD").toLowerCase().match(/[\p{L}\p{N}]/u)?.[0] || "#";
  if (/[0-9]/.test(first)) return "0–9";
  if (/[a-z]/.test(first)) return first.toUpperCase();
  return {"œ":"O","æ":"A","ß":"S","ø":"O","đ":"D","ł":"L","þ":"T"}[first] || "#";
}
function genreRank(text) { return Number(/\p{Ll}/u.test(text))*2+Number(/^\p{Lu}/u.test(text)); }

export function catalogGroups(grouping, listOrder, locale, t) {
  const titles = new Map(), keys = new WeakMap();
  const collator = new Intl.Collator(locale,{sensitivity:"base",numeric:true});
  const month = grouping==="added" && new Intl.DateTimeFormat(locale,{month:"long",year:"numeric",timeZone:"UTC"});
  function derive(i) {
    switch (grouping) {
      case "letter": return initial(i.title);
      case "year": return String(releaseYear(i)||"?");
      case "genre": {
        const genre=String(i.genre||"").split(/[,;·|/]/,1)[0].trim();
        if (!genre) return "?";
        const key=genre.normalize("NFKD").replace(/\p{M}/gu,"").toLowerCase(), old=titles.get(key);
        if (!old || genreRank(genre)>genreRank(old) || (genreRank(genre)===genreRank(old) && genre<old)) titles.set(key,genre);
        return key;
      }
      case "rating": {
        const points=Math.floor((score(i)+50)/100);
        if (!points || points>100) return "?";
        const low=Math.min(9,Math.floor(points/10));
        return low<5 ? "★ 0 – 5" : "★ "+low+" – "+(low+1);
      }
      case "added": {
        const date=new Date(i.added||NaN);
        if (!Number.isFinite(date.getTime())) return "?";
        const key=date.toISOString().slice(0,7);
        if(!titles.has(key)) titles.set(key,month.format(date));
        return key;
      }
      default:return i.group;
    }
  }
  return {
    key(i) {
      if (grouping==="provider") return i.group;
      if (!keys.has(i)) keys.set(i,derive(i));
      return keys.get(i);
    },
    label(key) { return key==="?" && grouping!=="provider" ? t(unknown[grouping]) : titles.get(key)||key; },
    compare([a],[b]) {
      if (grouping==="provider") return listOrder ? 0 : collator.compare(a,b);
      if (a===b) return 0;
      if (a==="?" || b==="?") return a==="?" ? 1 : -1;
      if (grouping==="letter" && (a==="#" || b==="#")) return a==="#" ? 1 : -1;
      return collator.compare(a,b)*(["year","added","rating"].includes(grouping) ? -1 : 1);
    }
  };
}
