//! Country and language picker. A pending selection lives in the dialog until confirmation.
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
    let names = value
        .split(',')
        .map(|s| tr(code_name(s)))
        .collect::<Vec<_>>();
    if names.len() > 2 {
        return format!("{} · +{}", names[0], names.len() - 1);
    }
    names.join(" · ")
}
fn focus(id: &str) {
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
    for i in 0..nodes.length() {
        let el = nodes.item(i).unwrap().unchecked_into::<HtmlElement>();
        el.set_hidden(!fold(&el.inner_text()).contains(needle.trim()))
    }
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
        region_title(&val("locale"), self.active_kind() == "live")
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
                let root = dialog(if live { "Pays" } else { "Langues" });
                let search = with_id(&root, "input", "region-search", "");
                attr(&search, "type", "search");
                attr(&search, "placeholder", &tr(title));
                attr(&search, "aria-label", &tr(title));
                button(&root, "region-all", &region_title("", live));
                let list = with_id(&root, "div", "pick-regions", "");
                let codes = val("locale");
                let mut names = BTreeSet::new();
                let children = element("locale").children();
                for k in 0..children.length() {
                    let Some(value) = children
                        .item(k)
                        .and_then(|v| v.get_attribute("value"))
                        .filter(|v| !v.is_empty() && !v.contains(','))
                    else {
                        continue;
                    };
                    names.insert((tr(code_name(&value)), value));
                }
                for (label, code) in names {
                    let id = format!("region-code-{code}");
                    let row = button(&list, &id, &format!("{label} · {}", code.to_uppercase()));
                    row.set_class_name("assign-row");
                    attr(&row, "data-code", &code);
                    pressed(&id, codes.split(',').any(|a| a == code))
                }
                button(&root, "region-apply", "Valider").set_class_name("action-confirm");
                focus("region-search");
            }
            "region-all" | "region-apply" => {
                let nodes = element("pick-regions").children();
                let mut codes = Vec::new();
                for i in 0..nodes.length() {
                    let el = nodes.item(i).unwrap();
                    if id == "region-all" {
                        pressed(&el.id(), false)
                    } else if el.get_attribute("aria-pressed").as_deref() == Some("true") {
                        codes.push(el.get_attribute("data-code").unwrap_or_default())
                    }
                }
                if id == "region-apply" {
                    let codes = codes.join(",");
                    close();
                    self.save_region(codes);
                    self.filters();
                    focus("regions");
                }
            }
            _ if id.starts_with("region-code-") => {
                let checked = element(id).get_attribute("aria-pressed").as_deref() == Some("true");
                pressed(id, !checked)
            }
            _ => return false,
        }
        true
    }
}
