use super::*;
impl UI<'_> {
    pub(super) fn movie_backdrop(&self, item: &Item) -> Option<String> {
        if !self.member.settings.visuals || item.kind != Kind::Movie {
            return None;
        }
        // Only use a cached, validated local image. Never embed a provider URL.
        if self.browser.extra_for(item, self.member).is_some() {
            if let Some(path) = self
                .art
                .get(&format!("back:{}", item.id))
                .map(|s| escape_url(s))
                .filter(|s| !s.is_empty())
            {
                return Some(path.to_owned());
            }
        }
        if self.scope != "demo" {
            return None;
        }
        let i = item.id.strip_prefix("demo-film-")?.parse::<usize>().ok()?;
        (i < 4).then(|| format!("assets/demo/wide-{i}.png"))
    }

    pub(super) fn film(
        &self,
        title: &str,
        subtitle: &str,
        rows: &[&str],
        selected: usize,
        hint: &str,
        metadata: Option<&dock_core::MovieInfo>,
    ) -> String {
        let item = self.browser.effective(self.member, self.scope);
        let extra = item.and_then(|it| self.browser.extra_for(it, self.member));
        let cached = |name: &str| {
            let id = &item?.id;
            extra?;
            if !self.member.settings.visuals {
                return None;
            }
            let key = match name {
                "poster" => format!("{name}:{id}"),
                actor => format!("cast:{id}:{actor}"),
            };
            self.art
                .get(&key)
                .map(|s| escape_url(s))
                .filter(|s| !s.is_empty())
        };
        let demo = item
            .and_then(|it| it.id.strip_prefix("demo-film-"))
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|_| self.scope == "demo");
        let mut panel = String::from("<div id='details' data-layout='film'>");
        if let Some(background) = item.and_then(|it| self.movie_backdrop(it)) {
            let _ = write!(panel, "<img class='detail-bg' alt='' src='{background}'>");
        }
        let options = rows.get(selected) == Some(&"Options du titre");
        let _=write!(panel,"<div class='detail-top'><button class='sign-key'>{}</button><span class='show-label'>{} {}</span><button class='sign-key {}' aria-label='{}'>{}</button></div><section class='detail-copy'><h1>{}</h1><div class='tags'>",icon("back"),icon(ROOMS[room(self.browser)].3),self.t(ROOMS[room(self.browser)].2),if options{"tv-focus"}else{""},self.t("Options du titre"),icon("ellipsis"),escape(title));
        let tags = match demo {
            Some(i) if i % 4 == 1 => "1994 · 1 h 48 · Aventure · Drame",
            Some(_) => "2011 · 1 h 48 · Aventure · Drame",
            None => subtitle,
        };
        for tag in tags.split(['·', '•']).filter(|x| !x.trim().is_empty()) {
            let _ = write!(panel, "<span class='badge'>{}</span>", escape(tag.trim()));
        }
        panel.push_str(
            "</div><div class='inline film-actions'><div class='detail-primary-actions'>",
        );
        let mut trailer = false;
        let mut primary = true;
        for (n, &row) in rows.iter().enumerate() {
            let (glyph, kind) = if row.contains("favori") {
                ("star", "favorite-control")
            } else if row.starts_with("Synopsis") {
                ("list", "")
            } else if row.starts_with("Rechercher") {
                trailer = true;
                ("search", "trailer-key")
            } else if row.starts_with("Bande") {
                trailer = true;
                ("playbox", "trailer-key")
            } else if row.starts_with("Lire")
                || row.starts_with("Reprendre")
                || row.starts_with("Regarder")
            {
                ("play", "accent")
            } else if row == "Options du titre" {
                continue;
            } else {
                ("ellipsis", "")
            };
            if primary && !matches!(glyph, "play" | "star") {
                panel.push_str("</div>");
                primary = false;
            }
            let active = if n == selected { "tv-focus" } else { "" };
            let label = if row == "Lire" && item.is_some_and(|it| it.kind == Kind::Movie) {
                "Voir le film"
            } else {
                row
            };
            let _ = write!(
                panel,
                "<button class='sign-key {kind} {active}' aria-label='{}'>{}</button>",
                escape(self.t(label)),
                icon(glyph)
            );
        }
        if primary {
            panel.push_str("</div>");
        }
        if !trailer && item.is_some_and(|it| it.kind == Kind::Movie) {
            let _=write!(panel,"<div class='film-action-slot'><div class='preview-actions'><button disabled class='sign-key trailer-key'>{}</button><span class='preview-note'>{}</span></div></div>", icon("playbox"), self.t("Pas de bande-annonce"));
        }
        let _=write!(panel,"</div><section class='film-synopsis'><h3 class='eyebrow'>{}</h3><p>{}</p></section></section>",self.t("Synopsis"),escape(hint));
        if let Some(it) = item {
            let _ = write!(
                panel,
                "<aside class='detail-poster'><strong>{}</strong>{}</aside>",
                escape(title),
                cached("poster").map_or_else(
                    || self.cover(it, false, ""),
                    |src| format!("<img src='{src}' alt=''>")
                )
            );
        }
        let mut cast = vec![];
        panel.push_str("<section class='credits'>");
        if demo == Some(0) {
            let _ = write!(
                panel,
                "<p>{}   Alexandre Laurent</p><p>{}   Marion Dumas</p>",
                self.t("Réalisation"),
                self.t("Production")
            );
            cast.extend([
                ("Camille Morel", "La projectionniste"),
                ("Gabriel Martin", "Le musicien"),
                ("Louise Perrin", "L’ancienne comédienne"),
            ]);
        } else if let Some(info) = metadata {
            for (label, text) in [
                ("Titre original", &info.original_title),
                ("Réalisation", &info.director),
            ] {
                if !text.trim().is_empty() && text != title {
                    let _ = write!(panel, "<p>{}   {}</p>", self.t(label), escape(text));
                }
            }
            cast.extend(
                info.cast
                    .split([',', ';'])
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .take(10)
                    .map(|name| {
                        (
                            name,
                            extra
                                .and_then(|e| e.roles.get(name))
                                .map_or("", String::as_str),
                        )
                    }),
            );
        }
        if !cast.is_empty() {
            let _=write!(panel,"<div class='film-cast-heading'><h3 class='eyebrow'>{}</h3></div><div class='cast-row'>",self.t("Distribution"));
            for (name, role) in cast {
                let initials: String = name
                    .split_whitespace()
                    .take(2)
                    .filter_map(|s| s.chars().next())
                    .collect();
                let portrait = cached(name).map_or_else(
                    || escape(&initials),
                    |src| format!("<img src='{src}' alt=''>"),
                );
                let _=write!(panel,"<div><div class='cast-photo'>{portrait}</div><strong>{}</strong><small>{}</small></div>",escape(name),escape(role));
            }
            panel.push_str("</div>");
        }
        panel.push_str("</section></div>");
        panel
    }
}

impl UI<'_> {
    /// Match the original personal-dialog panel, with rows directly operable
    /// from a TV remote when WebView scripting and native selects are disabled.
    pub(super) fn versions(&self, rows: &[&str], selected: usize, recovery: bool) -> String {
        let heading = if recovery {
            self.t("Autre version")
        } else {
            self.t("Version")
        };
        let hint = if recovery {
            self.t("Ce choix s’applique à cette lecture.")
        } else {
            self.t("Employer cette version")
        };
        let first = selected / PAGE * PAGE;
        let mut html=format!("<div class='guide-underlay' aria-hidden='true'>{}</div><div class='guide-dimmer'></div><dialog class='personal-dialog glass tv-versions' open aria-label='{heading}'><h2>{heading}</h2><button class='sign-key' aria-label='{}'>{}</button><div class='personal-fields'><p>{hint}</p>",self.catalog(),self.t("Retour"),icon("back"));
        for (i, row) in rows.iter().enumerate().skip(first).take(PAGE) {
            let focus = if selected == i { "tv-focus" } else { "" };
            let _ = write!(
                html,
                "<button class='{focus}'><span>{}</span></button>",
                escape(row)
            );
        }
        html.push_str("</div><p class='personal-error' role='alert'></p></dialog>");
        html
    }
}
