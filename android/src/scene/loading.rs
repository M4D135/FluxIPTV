//! The Mac list loader shows the three media collections and their guide.
//! Android imports the whole catalogue atomically. During that operation we
//! cannot infer intermediate counts, nor display totals from the old source.
use super::*;

impl UI<'_> {
    pub(super) fn loading(&self, status: &str) -> String {
        let active = match status {
            "Ouverture du guide TV et des replays…" | "Enregistrement du guide XMLTV…" => {
                Some(3)
            }
            "Chargement de la fiche du film…" => Some(1),
            "Recherche des saisons et des épisodes…" => Some(2),
            _ => None,
        };
        let details = matches!(
            status,
            "Searching online…"
                | "Recherche en ligne…"
                | "Lecture du dossier…"
                | "Lecture de la sauvegarde…"
                | "Écriture de la sauvegarde…"
        );
        let title = if active.is_none() && !details {
            self.t("Chargement de la liste…")
        } else {
            self.t(status)
        };
        let mut html = format!("<section class='loading-screen' role='dialog' aria-modal='true' aria-labelledby='load-title'><div class='loading-panel'><h1 id='load-title'>{}</h1>", escape(title));
        if !details {
            html.push_str("<div class='load-columns'>");
            for (i, (name, glyph)) in [
                ("TV", "live"),
                ("Films", "movie"),
                ("Séries", "series"),
                ("Guide", "guide"),
            ]
            .into_iter()
            .enumerate()
            {
                let pending = active.map_or(i < 3, |index| index == i);
                let current = if active.is_some() && i < 3 {
                    self.bar
                        .tiles
                        .iter()
                        .find(|t| t.key == Key::Room(i))
                        .map(|t| t.total)
                } else {
                    None
                };
                let (state, label) = if pending {
                    ("active", self.t("Chargement…").into())
                } else if let Some(n) = current {
                    ("ready", format!("{} {}", icon("check"), n))
                } else {
                    ("waiting", self.t("En attente").into())
                };
                let _ = write!(html,"<div class='load-step' data-state='{state}'><span>{}</span><strong>{}</strong><small>{label}</small></div>",icon(glyph),self.t(name));
            }
            html.push_str("</div>");
        }
        let _ = write!(
            html,
            "<progress aria-label='{}'></progress>",
            escape(self.t(status))
        );
        if title != self.t(status) {
            let _ = write!(
                html,
                "<small class='load-status'>{}</small>",
                escape(self.t(status))
            );
        }
        if status == "Écriture de la sauvegarde…" {
            html.push_str("</div></section>");
            return html;
        }
        let _=write!(html,"<button class='cancel-load' aria-label='{}'>{}</button><small>{}</small></div></section>", self.t("Annuler"),icon("close"), self.t("Retour   Annuler le chargement"));
        html
    }
}
