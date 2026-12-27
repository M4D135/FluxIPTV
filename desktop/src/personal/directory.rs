//! One explicit pairing per catalogue. Keep only the identifiers requested
//! by the backup. A second cached catalogue can be dropped before loading
//! the next, and no credentials or provider URLs survive the indexing pass.
use super::*;
use std::collections::HashSet;
#[derive(Default)]
pub struct Directory {
    scopes: BTreeMap<String, String>, // remote alias -> local source ID
    refs: HashMap<String, Option<String>>,
    entries: HashMap<String, Option<Entry>>,
    requested: HashSet<String>,
    importing: bool,
}
pub(super) struct Entry {
    pub key: String,
    pub kind: Kind,
    pub title: String,
}
impl Directory {
    pub fn for_export(profiles: &Profiles, home: &Home) -> Self {
        let mut requested = HashSet::new();
        for name in profiles.names() {
            if let Some(l) = profiles.get(name) {
                requested.extend(l.favorites.iter().chain(l.history.keys()).cloned());
            }
            if let Some(p) = home.people.get(name) {
                requested.extend(
                    p.allowed
                        .iter()
                        .chain(&p.hidden)
                        .chain(&p.pinned)
                        .chain(p.credits.keys())
                        .chain(p.shelves.iter().flat_map(|s| &s.items))
                        .chain(p.followed.keys())
                        .chain(p.followed.values().flatten())
                        .cloned(),
                );
            }
        }
        let parents: Vec<_> = requested
            .iter()
            .filter_map(|s: &String| s.split_once(":episode:").map(|r| r.0.to_owned()))
            .collect();
        requested.extend(parents);
        Self {
            requested,
            ..Self::default()
        }
    }
    pub fn for_import(data: &Value) -> Self {
        fn visit(node: &Value, keys: &mut HashSet<String>) {
            match node {
                Value::String(s) if s.contains(':') => {
                    keys.insert(s.clone());
                }
                Value::Array(a) => a.iter().for_each(|n| visit(n, keys)),
                Value::Object(o) => o.values().for_each(|n| visit(n, keys)),
                _ => {}
            }
        }
        let mut d = Self {
            importing: true,
            ..Self::default()
        };
        visit(data, &mut d.requested);
        d
    }
    pub fn add(&mut self, alias: &str, source: &Source, catalog: &Catalog) -> Result<(), String> {
        let local = source.id();
        if self.scopes.values().any(|id| *id == local)
            || self
                .scopes
                .keys()
                .any(|key| key.eq_ignore_ascii_case(alias))
        {
            return Err("Associez chaque catalogue à une seule source.".into());
        }
        self.scopes.insert(alias.into(), local.clone());
        let episodes: HashMap<_, _> = self
            .requested
            .iter()
            .filter_map(|id| {
                let (native, portable) = if self.importing {
                    if !id.contains(":episode-") {
                        return None;
                    }
                    (wire::paired(source, alias, id)?, id.clone())
                } else {
                    if !id.starts_with(&local) || !id.contains(":episode:") {
                        return None;
                    }
                    (id.clone(), wire::reference(source, id)?)
                };
                native.contains(":episode:").then_some((native, portable))
            })
            .collect();
        let mut series = HashSet::new();
        for it in &catalog.items {
            if !episodes.is_empty() && it.kind == Kind::Series {
                series.insert(it.id.as_str());
            }
            if !self.importing && !self.requested.contains(&it.id) {
                continue;
            }
            let Some(key) = item_reference(alias, it) else {
                continue;
            };
            if self.importing && !self.requested.contains(&key) {
                continue;
            }
            self.push(&it.id, key, it.kind, &it.title);
        }
        for (native, key) in episodes {
            if let Some((parent, _)) = native.split_once(":episode:") {
                if series.contains(parent) && !self.entries.contains_key(&native) {
                    self.push(&native, key, Kind::Episode, "");
                }
            }
        }
        Ok(())
    }
    fn push(&mut self, id: &str, key: String, kind: Kind, title: &str) {
        self.refs
            .entry(key.clone())
            .and_modify(|v| *v = None)
            .or_insert_with(|| Some(id.into()));
        self.entries
            .entry(id.into())
            .and_modify(|v| *v = None)
            .or_insert_with(|| {
                Some(Entry {
                    key,
                    kind,
                    title: if kind == Kind::Series {
                        title.into()
                    } else {
                        String::new()
                    },
                })
            });
    }
    pub(super) fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.get(id)?.as_ref()
    }
    pub(super) fn reference(&self, id: &str) -> Option<String> {
        let row = self.entry(id)?;
        (self.refs.get(&row.key)?.as_deref() == Some(id)).then(|| row.key.clone())
    }
    pub(super) fn resolve(&self, key: &str) -> Option<String> {
        let id = self.refs.get(key)?.as_ref()?;
        (self.entry(id)?.key == key).then(|| id.clone())
    }
    pub(super) fn local(&self, alias: &str) -> Option<&str> {
        self.scopes.get(alias).map(String::as_str)
    }
    pub(super) fn alias(&self, id: &str) -> Option<&str> {
        self.scopes
            .iter()
            .find(|(_, s)| s.as_str() == id)
            .map(|(a, _)| a.as_str())
    }
    pub(super) fn hidden(&self, person: &Person) -> Vec<Value> {
        self.scopes
            .iter()
            .flat_map(|(alias, id)| {
                person
                    .hidden_groups
                    .iter()
                    .chain(person.groups_by_source.get(id).into_iter().flatten())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .map(move |name| json!({"sourceID":alias,"name":name}))
            })
            .collect()
    }
}
