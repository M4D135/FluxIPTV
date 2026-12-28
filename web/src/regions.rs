//! Country and language picker. Apply each toggle without closing or rebuilding the picker.
use super::*;
use render::code_name;

fn region_title(value: &str, live: bool) -> String {
    if value.is_empty() {
        return tr(if live {
            "Tous les pays"
        } else {
            "Toutes les langues"
        });
    }
    value
        .split(',')
        .map(|s| tr(code_name(s)))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn check(row: &Element, on: bool) {
    attr(row, "aria-checked", if on { "true" } else { "false" });
    pressed(&row.id(), on);
}

fn option(parent: &Element, label: &str, code: &str, count: usize, active: bool) {
    let id = if code.is_empty() {
        "region-all".to_string()
    } else {
        format!("region-code-{code}")
    };
    let row = button(parent, &id, &format!("{label} · {count}"));
    row.set_class_name("assign-row");
    attr(&row, "role", "checkbox");
    attr(&row, "data-code", code);
    if !matches!(code, "" | "unclassified") {
        append(&row, "small", code);
    }
    check(&row, active);
}

pub fn focus(id: &str) {
    if let Some(el) = doc().get_element_by_id(id) {
        let _ = el.unchecked_into::<HtmlElement>().focus();
    }
}
fn first() {
    if let Ok(Some(row)) = doc().query_selector("#pick-regions .assign-row:not([hidden])") {
        let _ = row.unchecked_into::<HtmlElement>().focus();
    } else {
        focus("region-apply")
    }
}
pub fn search() {
    let needle = fold(&val("region-search"));
    let nodes = element("pick-regions").children();
    let mut any = false;
    for i in 0..nodes.length() {
        let el = nodes.item(i).unwrap().unchecked_into::<HtmlElement>();
        let visible = needle.trim().is_empty()
            || (el.id() != "region-all"
                && fold(&el.text_content().unwrap_or_default()).contains(needle.trim()));
        el.set_hidden(!visible);
        any |= visible;
    }
    show("region-empty", !any);
}
pub fn search_key(raw: &str) -> bool {
    if !matches!(raw, "Escape" | "ArrowDown" | "Enter")
        || !shown("modal")
        || doc()
            .active_element()
            .is_none_or(|el| el.id() != "region-search")
    {
        return false;
    }
    if raw == "Escape" && val("region-search").is_empty() {
        return false;
    }
    first();
    true
}
impl App {
    pub fn room_key(&self) -> String {
        format!("{}:{}:{}", self.alias(), self.mode, self.active_kind())
    }
    pub fn saved_region(&self) -> String {
        self.family
            .options
            .get(&self.me().id)
            .and_then(|o| o.regions.get(&self.room_key()))
            .cloned()
            .unwrap_or_default()
    }
    pub fn save_region(&mut self, codes: String) {
        let key = self.room_key();
        let prefs = self.family.options();
        if codes.is_empty() {
            prefs.regions.remove(&key);
        } else {
            prefs.regions.insert(key, codes);
        }
        self.save();
    }
    pub fn show_region(&self) -> String {
        region_title(
            val("locale").split(',').next().unwrap_or_default(),
            self.active_kind() == "live",
        )
    }
    pub fn region_option(&self, value: &str) {
        if value.contains(',') {
            add_option(
                "locale",
                value,
                &region_title(value, self.active_kind() == "live"),
            )
        }
    }
    pub fn region_action(&mut self, id: &str) -> bool {
        let live = self.active_kind() == "live";
        match id {
            "regions" => {
                let title = if live {
                    "Rechercher un pays"
                } else {
                    "Rechercher une langue"
                };
                let bounds = element("regions").get_bounding_client_rect();
                let style = element("modal").style();
                let _ = style.set_property("--region-left", &format!("{}px", bounds.left()));
                let _ = style.set_property("--region-top", &format!("{}px", bounds.bottom()));
                let root = dialog(title);
                let line = styled(&root, "div", "region-search", "");
                let search = with_id(&line, "input", "region-search", "");
                attr(&search, "type", "search");
                attr(&search, "placeholder", &tr("Rechercher"));
                attr(&search, "aria-label", &tr(title));
                let dismiss = button(&line, "region-apply", "×");
                attr(&dismiss, "aria-label", &tr("Fermer"));
                attr(&dismiss, "title", &tr("Fermer"));
                let list = with_id(&root, "div", "pick-regions", "");
                let codes = val("locale");
                option(
                    &list,
                    &region_title("", live),
                    "",
                    self.region_counts.values().sum(),
                    codes.is_empty(),
                );
                let mut names = self
                    .region_counts
                    .iter()
                    .map(|(&code, &count)| (tr(code_name(code)), code, count))
                    .collect::<Vec<_>>();
                names.sort_by_cached_key(|(name, code, _)| (*code == "unclassified", fold(name)));
                for (label, code, count) in names {
                    option(
                        &list,
                        &label,
                        code,
                        count,
                        codes.split(',').any(|a| a == code),
                    );
                }
                with_id(&root, "p", "region-empty", &tr("Aucun résultat")).set_hidden(true);
                focus("region-search");
            }
            "region-apply" => close(),
            _ if id == "region-all" || id.starts_with("region-code-") => {
                let nodes = element("pick-regions").children();
                let mut codes = Vec::new();
                for i in 1..nodes.length() {
                    let row = nodes.item(i).unwrap();
                    let checked = row.get_attribute("aria-checked").as_deref() == Some("true");
                    let on = id != "region-all" && (checked != (id == row.id()));
                    if checked != on {
                        check(&row, on)
                    }
                    if on {
                        codes.push(row.get_attribute("data-code").unwrap_or_default());
                    }
                }
                check(&element("region-all"), codes.is_empty());
                self.save_region(codes.join(","));
                self.filters();
            }
            _ => return false,
        }
        true
    }
}
