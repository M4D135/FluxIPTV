import { t } from "./interface-language.mjs";
import { el, button, showDialog } from "./desktop.mjs";
import { MAX_BACKUP_BYTES } from "./personal-library.mjs";
import { normalizeCatalogQuery } from "./catalog-discovery.mjs";

function dialog(title) {
  const box = el("dialog", null, "personal-dialog glass");
  box.setAttribute("aria-label", title);
  const close = () => box.close();
  box.append(el("h2", title), button(t("Retour"), close, "back"));
  const body = el("div", null, "personal-fields"), error = el("p", null, "personal-error");
  error.setAttribute("role","alert"); box.append(body, error);
  const origin = document.activeElement;
  box.addEventListener("close", () => { box.remove(); if (origin?.isConnected) origin.focus(); }, {once:true});
  document.body.append(box); showDialog(box);
  let busy = false;
  const action = (label, run, container = body) => {
    const b = button(label, async () => {
      if (busy || b.disabled) return;
      busy = true; box.setAttribute("aria-busy","true"); b.disabled = true; error.textContent = "";
      try { await run(); } catch (e) { error.textContent = t(e?.message || "Impossible de garder les modifications."); }
      finally { busy = false; box.removeAttribute("aria-busy"); b.disabled = false; if (box.open && document.activeElement === document.body) b.focus(); }
    });
    container.append(b); return b;
  };
  const field = (label, value = "", type = "text") => {
    const row = el("label", label), input = el("input");
    input.setAttribute("aria-label",label); input.type = type; input.value = value; row.append(input); body.append(row);
    if (type === "password") { input.inputMode = "numeric"; input.autocomplete = "off"; input.maxLength = 12; }
    return input;
  };
  const choice = (label, options, current) => {
    const row = el("label", label), select = el("select");
    select.setAttribute("aria-label",label);
    for (const [value,name] of options) select.add(new Option(name,value));
    select.value = current; row.append(select); body.append(row); return select;
  };
  return {box, body, close, action, field, choice, error};
}

const uid = () => crypto.randomUUID?.() || "r-" + Date.now().toString(36) + Math.random().toString(36).slice(2);
export function filterPanel({ query, kind, name = "", source, languages = [], selected = [], save, apply, manage = true }) {
  const panel = dialog(t("Filtres de recherche"));
  if(source) panel.body.append(el("p",source));
  const checked=new Set(selected);
  if(languages.length>1 || checked.size) {
    const group=el("fieldset");group.append(el("legend",t(kind==="live"?"Pays":"Langues")));
    for(const [code,label] of languages) {
      const row=el("label",label), box=el("input");box.type="checkbox";box.checked=checked.has(code);
      box.onchange=()=>{if(box.checked) checked.add(code);else checked.delete(code);}; row.append(box);group.append(row);
    }
    panel.body.append(group);
  }
  const fields = {};
  for (const [key,label] of [["text","Texte"],["genre","Genre"],["person","Acteur ou réalisateur"],["minYear","Année minimale"],["maxYear","Année maximale"],["minMinutes","Durée minimale (min)"],["maxMinutes","Durée maximale (min)"]]) {
    fields[key] = panel.field(t(label),query[key] ?? "", key.startsWith("min") || key.startsWith("max") ? "number" : "text");
  }
  fields.watched = panel.choice(t("Visionnage"), [["any",t("Tous")],["seen",t("Vu")],["unseen",t("Non vu")],["progress",t("À reprendre")]], query.watched);
  function values() {
    const q = normalizeCatalogQuery(Object.fromEntries(Object.entries(fields).map(([key,node]) => [key,node.value])));
    if (!q) throw Error(t("Vérifiez les bornes des filtres."));
    return q;
  }
  if(apply) {
    panel.action(t("Appliquer"), async () => { await apply(values(),[...checked]); panel.close(); });
    panel.action(t("Effacer les critères"), async () => { await apply(normalizeCatalogQuery(),[]); panel.close(); });
  }
  if (manage) {
    const title = panel.field(t("Nom du dossier intelligent"), name); title.maxLength = 60;
    panel.action(t("Enregistrer le dossier"), async () => {
      if (!title.value.trim()) throw Error(t("Donnez un nom au dossier."));
      await save({id:uid(), name:title.value.trim(), kind, query:values(), ...(checked.size ? {languageCodes:[...checked]} : {}), order:"provider"}); panel.close();
    });
  }
}

export function openItemTools(ctx) {
  const { item, profile, library, ref, variants, current, onChoose, changed, scope } = ctx;
  const panel = dialog(item.title);
  if (variants.length > 1) {
    const v = panel.choice(t("Version"), [["",t("Automatique")],...variants.map(i => [i.id, i.title + (i.container ? " · " + i.container : "") + " · " + i.id])],current);
    panel.action(t("Employer cette version"), async () => { await onChoose(v.value || null); panel.close(); });
  }
  if (profile.isChild) return;
  if (!library.managementUnlocked) { panel.body.append(el("p",t("Déverrouillez la gestion dans Profils."))); return; }
  const done = async run => { await run(); panel.close(); await changed(); };
  if (item.kind === "series") {
    const follow = profile.followedSeries.find(f => f.id === ref);
    panel.action(t(follow ? "Ne plus suivre" : "Suivre cette série"), () => done(() => follow ? library.unfollowSeries(ref) : library.followSeries(ref, scope, item.title, ctx.episodes)));
    if (follow?.newEpisodeIDs.length) panel.action(t("Acquitter les nouveaux épisodes") + " (" + follow.newEpisodeIDs.length + ")", () => done(() => library.acknowledgeEpisodes(ref)));
  }
  if (item.kind !== "live") {
    const names = profile.collections.map(c => [c.id,c.name]);
    if (names.length) {
      const col = panel.choice(t("Collection"), names, names[0][0]);
      panel.action(t("Ajouter à la collection"), () => done(() => {
        const c = profile.collections.find(c => c.id === col.value); library.updateCollection(c.id,{itemIDs:[...c.itemIDs,ref]});
      }));
    }
    const name = panel.field(t("Nouvelle collection")); name.maxLength = 60;
    panel.action(t("Créer la collection"), () => done(() => library.createCollection(name.value,[ref])));
  }
  const patch = profile.overrides.find(o => o.id === ref) || {};
  const title = panel.field(t("Titre corrigé"), patch.title), synopsis = panel.field(t("Résumé corrigé"),patch.synopsis);
  const art = panel.field(t("Affiche publique"),patch.artworkURL), tmdb = panel.field(t("Identifiant TMDB"),patch.tmdbID);
  panel.action(t("Appliquer la correction"), () => done(() => library.setOverride(ref, Object.fromEntries(Object.entries({title:title.value.trim(), synopsis:synopsis.value.trim(), artworkURL:art.value.trim(), tmdbID:tmdb.value.trim()}).filter(([,v])=>v)))));
  if (patch.id) panel.action(t("Réinitialiser la correction"), () => done(() => library.setOverride(ref,null)));
  panel.action(t("Masquer ce titre"), () => done(() => library.hideItems([ref])));
  if (item.group) panel.action(t("Masquer cette catégorie") + " · " + item.group, () => done(() => library.hideGroup(scope,item.group)));
  for (const child of library.document.profiles.filter(p => p.isChild)) {
    const exact = ctx.exact, allowed = child.allowedIDs.includes(exact);
    panel.action(t(allowed ? "Retirer l’autorisation" : "Autoriser pour") + " · " + child.name, () => done(() => library.setAllowedIDs(child.id,allowed ? child.allowedIDs.filter(id=>id!==exact) : [...child.allowedIDs,exact])));
  }
}

function collectionEditor(ctx, collection) {
  const p = dialog(collection.name), ids = [...collection.itemIDs], rows = el("div"); p.body.append(rows);
  const summary=el("p");p.body.prepend(summary);
  const titles = new Map(), seen = new Set();
  function updateSummary() {
    const next = ids.find(id => titles.has(id) && !seen.has(id));
    summary.textContent = t("%@ vus sur %@", seen.size, titles.size) + (next ? " · " + t("À suivre") + " · " + titles.get(next) : "");
  }
  function focusRow(index) {
    updateSummary();
    if (index < 0) { save.focus(); return; }
    rows.children[index].replaceWith(makeRow(index));
    rows.children[index].querySelector("button:not(:disabled)")?.focus();
  }
  function makeRow(index) {
    const id = ids[index], row = el("div", null, "personal-order");
    row.append(el("span", titles.get(id) || t("Absent de cette source") + " · " + id));
    for (const [offset, label] of [[-1,"Monter"],[1,"Descendre"]]) {
      const b = p.action(t(label), () => {
        // A removal above this row may have changed its position.
        const from = ids.indexOf(id), at = from + offset;
        if (from < 0 || at < 0 || at >= ids.length) return;
        [ids[from], ids[at]] = [ids[at], id];
        row.replaceWith(makeRow(from));
        focusRow(at);
      }, row);
      b.disabled = index + offset < 0 || index + offset >= ids.length;
    }
    p.action(t("Retirer"), () => {
      const from = ids.indexOf(id);
      if (from < 0) return;
      ids.splice(from, 1); titles.delete(id); seen.delete(id); row.remove();
      focusRow(Math.min(from, ids.length - 1));
    }, row);
    return row;
  }
  ids.forEach((id, index) => {
    const title = ctx.title(id);
    if (title) { titles.set(id, title); if (ctx.completed(id)) seen.add(id); }
    rows.append(makeRow(index));
  });
  updateSummary();
  const save = p.action(t("Enregistrer"), async () => { ctx.library.updateCollection(collection.id,{itemIDs:ids}); p.close(); await ctx.changed(); });
  p.action(t("Supprimer cette collection"), async () => { ctx.library.deleteCollection(collection.id); p.close(); await ctx.changed(); });
}

const sections = {continue:"À reprendre", followed:"Séries suivies", favorites:"Favoris", recent:"Films et découvertes", live:"En direct", collections:"Collections", smart:"Dossiers intelligents"};
export function openProfilePanel(ctx) {
  const lib = ctx.library, p = lib.activeProfile, panel = dialog(t("Profils") + " · " + p.name);
  const current = () => panel.box.open && lib.activeProfileID === p.id;
  const reopen = async () => {
    if (!current()) return;
    panel.close();
    await ctx.changed();
    if (lib.activeProfileID === p.id) ctx.open();
  };
  const profiles = lib.document.profiles, target = panel.choice(t("Profil"),profiles.map(p => [p.id,p.name]),p.id);
  const pin = panel.field(t("Code parental"),"", "password");
  panel.action(t("Ouvrir le profil"), () => ctx.switchProfile(target.value,pin.value));
  if (p.isChild) return;
  if (lib.hasParentalPIN && !lib.managementUnlocked) {
    panel.action(t("Déverrouiller"), async () => { if (!await lib.unlock(pin.value, current)) throw Error(t("Code parental incorrect.")); await reopen(); }); return;
  }
  const name = panel.field(t("Nom du profil")); name.maxLength = 60;
  const child = panel.choice(t("Type de profil"),[["adult",t("Adulte")],["child",t("Enfant")]],"adult");
  panel.action(t("Créer le profil"), async () => { lib.addProfile(name.value,child.value === "child"); await reopen(); });
  panel.action(t("Renommer le profil sélectionné"), async () => { lib.renameProfile(target.value,name.value); await reopen(); });
  panel.action(t("Supprimer le profil sélectionné"), async () => {
    const confirm = dialog(t("Supprimer le profil sélectionné") + " · " + target.selectedOptions[0].text);
    confirm.action(t("Confirmer la suppression"), async () => { lib.deleteProfile(target.value); confirm.close(); await reopen(); });
  });
  const newPIN = panel.field(t("Nouveau code parental (4 à 12 chiffres)"),"","password");
  panel.action(t("Enregistrer le code parental"), async () => { await lib.setParentalPIN(newPIN.value,pin.value,current); await reopen(); });
  panel.body.append(el("h3",t("Accueil")));
  const order = [...p.preferences.homeSections,...Object.keys(sections).filter(k=>!p.preferences.homeSections.includes(k))];
  const rows = el("div"), toggles = new Map(); panel.body.append(rows);
  for (const key of order) {
    const row = el("div",null,"personal-order"), label = el("label",t(sections[key])), on = el("input");
    row.dataset.section=key; on.type="checkbox"; on.checked = p.preferences.homeSections.includes(key); toggles.set(key,on); label.append(on); row.append(label);
    panel.action(t("Monter"), () => { if (row.previousElementSibling) rows.insertBefore(row,row.previousElementSibling); },row);
    panel.action(t("Descendre"), () => { if (row.nextElementSibling) rows.insertBefore(row.nextElementSibling,row); },row); rows.append(row);
  }
  const mins = panel.field(t("Temps disponible (min, 0 pour tous)"),p.preferences.availableMinutes,"number");
  const scale = panel.choice(t("Taille du texte"),[["1","100 %"],["1.2","120 %"],["1.4","140 %"],["1.6","160 %"]],String(p.preferences.textScale));
  const switches = {};
  for (const [key,label] of [["hideSpoilers","Masquer les spoilers"],["highContrast","Contraste renforcé"],["reduceMotion","Réduire les mouvements"]]) switches[key] = panel.choice(t(label),[["off",t("Non")],["on",t("Oui")]],p.preferences[key]?"on":"off");
  panel.action(t("Enregistrer les préférences"), async () => {
    lib.setPreferences({homeSections:[...rows.children].map(r=>r.dataset.section).filter(k=>toggles.get(k).checked),availableMinutes:Number(mins.value),textScale:Number(scale.value),...Object.fromEntries(Object.entries(switches).map(([k,v])=>[k,v.value==="on"]))});
    await reopen();
  });
  // Editors can save a new document while this panel stays open.
  for (const c of p.collections) panel.action(t("Organiser") + " · " + c.name, () => {
    if (!current()) return;
    const latest = lib.activeProfile.collections.find(value => value.id === c.id);
    if (latest) collectionEditor(ctx, latest);
    else return reopen();
  });
  for (const rule of p.smartShelves) {
    panel.action(t("Modifier") + " · " + rule.name, () => {
      if (!current()) return;
      const latest = lib.activeProfile.smartShelves.find(value => value.id === rule.id);
      return latest ? ctx.editRule(latest) : reopen();
    });
    panel.action(t(ctx.disabled.includes(rule.id) ? "Activer" : "Désactiver") + " · " + rule.name, async () => { await ctx.toggleRule(rule.id); await reopen(); });
    panel.action(t("Supprimer") + " · " + rule.name, async () => {
      if (!current()) return;
      lib.setSmartShelves(lib.activeProfile.smartShelves.filter(r => r.id !== rule.id));
      await reopen();
    });
  }
  for (const id of p.hiddenIDs) panel.action(t("Afficher de nouveau") + " · " + (ctx.rawTitle(id) || id), async () => { lib.hideItems([id],false); await reopen(); });
  for (const g of p.hiddenGroups) panel.action(t("Afficher de nouveau") + " · " + g.name, async () => { lib.hideGroup(g.sourceID,g.name,false); await reopen(); });
  if (lib.canUndo) panel.action(t("Annuler la dernière modification"), async () => { lib.undo(); await reopen(); });
  if (ctx.changes) {
    const {added,removed} = ctx.changes; panel.body.append(el("p", t("%@ ajouts · %@ retraits",added.length,removed.length)));
    if (added.length) panel.action(t("Voir les ajouts"), () => ctx.showAdditions());
    if (added.length || removed.length) panel.action(t("Acquitter le bilan"), async () => { await ctx.acknowledge(); await reopen(); });
  }
  panel.action(t("Exporter la sauvegarde"), () => ctx.exportBackup());
  const file = panel.field(t("Fichier de sauvegarde"),"","file"); file.accept="application/json,.json";
  panel.action(t("Aperçu avant import"), async () => {
    if (!file.files[0] || file.files[0].size > MAX_BACKUP_BYTES) throw Error(t("Choisissez un fichier de 2 Mio au maximum."));
    const reader = new FileReader(), cancel = () => reader.abort();
    panel.box.addEventListener("close", cancel, { once: true });
    const data = await new Promise((resolve, reject) => {
      reader.onload = () => resolve(reader.result);
      reader.onerror = () => reject(reader.error);
      reader.onabort = () => resolve(null);
      reader.readAsText(file.files[0]);
    }).finally(() => panel.box.removeEventListener("close", cancel));
    if (data === null || !current() || !lib.managementUnlocked) return;
    const preview = ctx.preview(data), inspect = dialog(t("Aperçu avant import"));
    const alias = inspect.choice(t("Source sauvegardée à associer à la source ouverte"),[["",t("Aucune")],...preview.aliases.map(id=>[id,id])],"");
    const summary = el("p"); inspect.body.append(summary,el("p",t("Les profils sont ajoutés. Les profils existants sont conservés.")));
    let chosen; const refresh = () => { chosen = alias.value ? ctx.preview(data,alias.value) : preview; summary.textContent=t("%@ profils · %@ correspondances · %@ absences",chosen.summary.profiles,chosen.found,chosen.missing); };
    alias.onchange=refresh; refresh(); inspect.action(t("Ajouter les profils"), async () => { if (!current()) return; lib.importBackup(chosen.text); inspect.close(); await reopen(); });
  });
}

export function openPersonalList(title, items, open, actions = []) {
  const p = dialog(title);
  if (!items.length && !actions.length) p.body.append(el("p",t("Aucun titre")));
  for (const item of items) p.action(item.title, () => { p.close(); open(item); });
  for (const [label,run] of actions) p.action(label, async () => { await run(); p.close(); });
  return p;
}

export { dialog as personalDialog };
