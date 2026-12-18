import {t} from "./interface-language.mjs";
import {el} from "./desktop.mjs";
import {personalDialog} from "./personal-panels.mjs";

export function timerPanel(timer, item, update) {
  const panel=personalDialog(t("Minuterie"));
  panel.body.append(el("p",t("La durée continue en pause. L’arrêt par épisodes suit la série en cours.")));
  const apply=accepted=>{if(!accepted) throw Error(t("Vérifiez la durée ou le nombre d’épisodes."));panel.close();update();};
  const minutes=panel.field(t("Durée (minutes)"),30,"number");
  panel.action(t("Arrêter après cette durée"),()=>apply(timer.minutes(Number(minutes.value))));
  if (item?.kind==="episode" && item.seriesKey) {
    const count=panel.field(t("Nombre d’épisodes"),timer.state.count || 1,"number");
    panel.action(t("Arrêter après ces épisodes"),()=>apply(timer.episodes(Number(count.value),item.seriesKey)));
  }
  panel.action(t("Annuler la minuterie"),()=>{timer.cancel();panel.close();update();});
}

export function diagnosticPanel(report, read) {
  const panel=personalDialog(t("Diagnostic de lecture"));
  if(!report) {panel.body.append(el("p",t("Aucune session de lecture.")));return;}
  const states={opening:"Chargement…",reconnecting:"Reconnexion…",playing:"Lecture",paused:"Pause",ended:"Terminé",failed:"Échec"};
  const engines={native:"HTML vidéo",hls:"HLS.js",ts:"MPEG-TS", "android-device":"Android","android-vlc":"VLC"};
  const unavailable=t("Indisponible");
  const entries=()=>[[t("Session"),report.session],[t("Moteur"),engines[report.engine]],[t("État"),t(states[report.state] || "Indisponible")],
    [t("Première image (ms)"),report.firstFrameMs],[t("Résolution"),report.width && report.height ? report.width+" × "+report.height : null],
    [t("Débit mesuré (kbit/s)"),report.bitrateKbps],[t("Tampon (s)"),report.bufferSeconds],[t("Interruptions"),report.interruptions],
    [t("Reconnexions"),report.reconnections],[t("Images perdues"),report.droppedFrames],[t("Décodage matériel observé"),null]];
  const lines=entries().map(()=>el("p"));
  panel.body.append(...lines);
  const refresh=()=>{
    entries().forEach(([name,value],index)=>{
      const text=name+" · "+(value ?? unavailable);
      if (lines[index].textContent!==text) lines[index].textContent=text;
    });
  };
  refresh();
  if (read) {
    const timer=setInterval(()=>{
      const latest=read();
      if (!panel.box.open || !latest || latest.session!==report.session) { clearInterval(timer); return; }
      report=latest;
      refresh();
    },1000);
    panel.box.addEventListener("close",()=>clearInterval(timer),{once:true});
  }
  panel.action(t("Exporter le diagnostic"),()=>exportReport(report));
}
export function exportReport(report) {
  const blob=new Blob([JSON.stringify(report,null,2)],{type:"application/json"}),url=URL.createObjectURL(blob),link=el("a");
  link.href=url;link.download="Dock-IPTV-diagnostic.json";document.body.append(link);link.click();link.remove();setTimeout(()=>URL.revokeObjectURL(url),1000);
}
export function audioPanel(preferences,save) {
  const p=personalDialog(t("Audio et sous-titres"));
  const languages=[["auto",t("Automatique")],["fr","Français"],["en","English"],["es","Español"],["it","Italiano"],["de","Deutsch"],["pt","Português"]];
  const audio=p.choice(t("Langue audio préférée"),languages,preferences.audioLanguage || "auto"), sub=p.choice(t("Langue des sous-titres"),languages,preferences.subtitleLanguage || "auto");
  const mode=p.choice(t("Sous-titres"),[["auto",t("Automatique")],["off",t("Désactivés")],["forced",t("Forcés uniquement")],["always",t("Activés")]],preferences.subtitleMode || "auto");
  p.action(t("Enregistrer"),()=>{save({audioLanguage:audio.value,subtitleLanguage:sub.value,subtitleMode:mode.value});p.close();});
}
