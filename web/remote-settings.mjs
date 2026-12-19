import { t } from "./interface-language.mjs";
import { el, button, icon, showDialog, namedButton, captionedKey } from "./desktop.mjs";
import { remoteProfiles, remoteActions, describeRemoteKey } from "./remote-controls.mjs";

export function remoteSettings(remote) {
  const panel = el("div", null, "remote-config");
  const status = el("p", "", "remote-status");
  status.setAttribute("role", "status");
  const profileCard = el("section", null, "prefs-card");
  profileCard.append(el("h2", t("Profil de télécommande")), el("p", t("Chaque profil conserve ses propres touches.")));
  const profiles = el("div", null, "remote-profiles");
  function failed() { status.textContent = t("Impossible d’enregistrer les touches sur cet appareil."); }
  const actionRows = el("section", null, "prefs-card remote-actions");
  for (const [id, label] of remoteProfiles) {
    const choice = button(t(label), () => {
      if (!remote.selectProfile(id)) { failed(); return; }
      refresh(); status.textContent = t("Profil actif : %@", t(label));
    });
    choice.dataset.remoteProfile = id;
    profiles.append(choice);
  }
  profileCard.append(profiles,
    el("p", t("Seules les touches reçues par Dock IPTV peuvent être affectées. Les touches du système restent réservées.")),
    el("p", t("Dans ce menu, les flèches, OK et Retour restent disponibles pour corriger une affectation.")));
  panel.append(profileCard, status, actionRows);

  function dialogFor(title, launcher) {
    const dialog = el("dialog", null, "glass remote-key-dialog");
    dialog.dataset.remoteDialog = "true";
    const heading = el("h2", title);
    heading.id = "remote-dialog-title";
    dialog.setAttribute("aria-labelledby", heading.id);
    const body = el("div", null, "remote-dialog-body");
    const actions = el("div", null, "inline remote-dialog-actions");
    dialog.append(heading, body, actions);
    doc().body.append(dialog);
    dialog.addEventListener("close", () => {
      remote.cancelCapture();
      dialog.remove();
      if (launcher?.isConnected) launcher.focus();
    }, {once:true});
    dialog.addEventListener("cancel", () => remote.cancelCapture());
    return {dialog, heading, body, actions};
  }
  function doc() { return panel.ownerDocument; }
  function capture(action, launcher) {
    const label = remoteActions.find(([id]) => id === action)?.[1];
    const {dialog, heading, body, actions} = dialogFor(action ? t("Affecter : %@", t(label)) : t("Détecter une touche"), launcher);
    body.append(el("p", t("Appuyez sur une touche"), "remote-capture-prompt"),
      el("p", t("Retour ou Échap pour annuler. Expiration après 10 secondes.")));
    const cancel = namedButton(t("Annuler"), () => dialog.close(), "close");
    actions.append(cancel);
    showDialog(dialog);
    remote.capture(result => {
      if (!dialog.open) return;
      if (result.type === "cancelled") { dialog.close(); return; }
      if (result.type === "reserved") {
        body.lastElementChild.textContent = t("Cette touche est réservée au système. Choisissez une autre touche.");
        return;
      }
      if (result.type === "timeout") {
        status.textContent = t("Aucune touche reçue. L’affectation n’a pas changé."); dialog.close(); return;
      }
      const described = describeRemoteKey(result.token, t);
      if (!action) {
        heading.textContent = t("Touche détectée");
        body.replaceChildren(el("kbd", described, "remote-detected"), el("p", result.action
          ? t("Action actuelle : %@", t(remoteActions.find(([id]) => id === result.action)[1])) : t("Cette touche n’est pas affectée.")));
        actions.replaceChildren(namedButton(t("Fermer"), () => dialog.close(), "close"));
        actions.firstChild.focus();
        return;
      }
      function save(replace = false) {
        const result = remote.assign(action, resultToken, replace);
        if (result.saved) {
          refresh(); status.textContent = t("%@ : %@", t(label), described); dialog.close();
          actionRows.querySelector('[data-remote-action="' + action + '"]')?.focus();
        }
        else failed();
      }
      const resultToken = result.token;
      if (result.action && result.action !== action) {
        heading.textContent = t("Touche déjà utilisée");
        body.replaceChildren(el("kbd", described, "remote-detected"),
          el("p", t("Cette touche commande « %@ ». La réaffecter à « %@ » ?",
            t(remoteActions.find(([id]) => id === result.action)[1]), t(label))));
        actions.replaceChildren(namedButton(t("Annuler"), () => dialog.close(), "close"), namedButton(t("Réaffecter"), () => save(true), "check"));
        actions.firstChild.focus();
      } else save();
    });
  }
  function refresh() {
    for (const choice of profiles.children) choice.setAttribute("aria-pressed", String(choice.dataset.remoteProfile === remote.state.profile));
    actionRows.replaceChildren(el("h2", t("Affectation des touches")), el("p", t("Choisissez une action, puis appuyez sur la touche souhaitée.")));
    for (const [id, label] of remoteActions) {
      const row = el("div", null, "remote-action-row");
      const key = button("", () => capture(id, key), null, "remote-binding");
      key.dataset.remoteAction = id;
      const bound = remote.state.profiles[remote.state.profile][id]
        .map(token => describeRemoteKey(token, t)).join(" · ") || t("Non affectée");
      // The name read aloud takes the place of what the key shows: it says both.
      key.setAttribute("aria-label", t("Affecter : %@", t(label)) + " · " + bound);
      key.append(el("span", t(label)), el("kbd", bound));
      if (globalThis.dockWindows) key.append(icon("keyboard"));
      row.append(key);
      if (id !== "back") {
        const clear = namedButton(t("Effacer"), () => {
          if (!remote.assign(id, null).saved) { failed(); return; }
          refresh(); actionRows.querySelector('[data-remote-action="' + id + '"]')?.focus();
        }, "close");
        clear.setAttribute("aria-label", t("Effacer la touche : %@", t(label)));
        clear.disabled = !remote.state.profiles[remote.state.profile][id].length;
        row.append(clear);
      }
      actionRows.append(row);
    }
  }
  const tools = el("section", null, "prefs-card");
  const detect = captionedKey(t("Détecter une touche"), () => capture(null, detect.key), "search");
  const reset = captionedKey(t("Rétablir ce profil"), () => {
    const {dialog, body, actions} = dialogFor(t("Rétablir ce profil"), reset.key);
    body.append(el("p", t("Les touches de ce profil retrouveront leurs valeurs par défaut. Les autres profils sont conservés.")));
    actions.append(namedButton(t("Annuler"), () => dialog.close(), "close"), namedButton(t("Rétablir"), () => {
      if (!remote.resetProfile()) { failed(); return; }
      refresh(); status.textContent = t("Profil rétabli."); dialog.close();
    }, "check"));
    showDialog(dialog);
  }, "restart");
  tools.append(detect, reset,
    el("p", t("Le mode pointeur est géré par l’appareil ; Dock IPTV ne peut pas le réaffecter ici.")));
  panel.append(tools);
  refresh();
  return panel;
}
