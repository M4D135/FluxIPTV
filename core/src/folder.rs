//! Only a directory explicitly picked in the app can be traversed. A playlist
//! entry (including a nested playlist) never becomes a directory request.
use crate::{media, Catalog, Item, Kind, Source};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Category {
    Film,
    Series,
    #[default]
    Personal,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Folder {
    pub category: Category,
    pub recursive: bool,
}

impl Folder {
    pub fn source(self, path: &str, webdav: bool) -> Result<Source, String> {
        let path = path.trim();
        let kind = match self.category {
            Category::Film => "films",
            Category::Series => "series",
            Category::Personal => "videos",
        };
        let scheme = if webdav {
            let url = crate::remote(path)?;
            if url.query().is_some() || url.fragment().is_some() {
                return Err("Indiquez le dossier WebDAV sans paramètres.".into());
            }
            "dav"
        } else {
            if !std::path::Path::new(path).is_absolute() {
                return Err("Sélectionnez un dossier.".into());
            }
            "local"
        };
        Ok(Source::Playlist(format!(
            "dock-folder:{scheme}:{kind}:{}:{path}",
            u8::from(self.recursive)
        )))
    }

    pub fn decode(raw: &str) -> Option<(Self, bool, &str)> {
        let mut parts = raw.strip_prefix("dock-folder:")?.splitn(4, ':');
        let dav = match parts.next()? {
            "dav" => true,
            "local" => false,
            _ => return None,
        };
        let category = match parts.next()? {
            "films" => Category::Film,
            "series" => Category::Series,
            "videos" => Category::Personal,
            _ => return None,
        };
        let recursive = match parts.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        Some((
            Self {
                category,
                recursive,
            },
            dav,
            parts.next()?,
        ))
    }

    pub fn classify(self, item: &mut Item, parent: Option<&str>) {
        let category = match self.category {
            Category::Film => "Films",
            Category::Series => {
                item.kind = Kind::Series;
                "Séries"
            }
            Category::Personal => "Vidéos personnelles",
        };
        item.group = parent
            .filter(|p| !p.is_empty())
            .unwrap_or(category)
            .to_owned();
    }
}

pub fn catalog(items: BTreeMap<String, Item>) -> Result<Catalog, String> {
    let mut items: Vec<_> = items.into_values().collect();
    if items.is_empty() {
        return Err("Aucune vidéo lisible dans ce dossier.".into());
    }
    items.sort_by_cached_key(|i| (i.group.to_lowercase(), i.title.to_lowercase()));
    Ok(Catalog {
        items,
        guide_url: None,
    })
}

#[cfg(feature = "network")]
mod dav {
    use super::*;
    use quick_xml::{events::Event, Reader};
    use std::collections::BTreeSet;
    use url::Url;

    const INVALID: &str = "Réponse WebDAV invalide.";
    const LIMIT: &str = "Dossier trop volumineux. Choisissez un sous-dossier.";

    // A hostile directory must not send requests to other hosts, parent
    // folders, credential-bearing URLs or encoded path separators.
    fn child(parent: &Url, href: &str) -> Option<(Url, String)> {
        let u = parent.join(href.trim()).ok()?;
        if u.origin() != parent.origin()
            || !u.username().is_empty()
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
        {
            return None;
        }
        let segment = u.path().strip_prefix(parent.path())?.trim_end_matches('/');
        if segment.is_empty() || segment.contains('/') {
            return None;
        }
        let name = url::form_urlencoded::parse(
            format!("n={}", segment.replace('+', "%2B").replace('&', "%26")).as_bytes(),
        )
        .next()?
        .1
        .into_owned();
        if matches!(name.as_str(), "" | "." | "..")
            || name.starts_with('.')
            || name.contains(['/', '\\'])
            || name.chars().any(char::is_control)
        {
            return None;
        }
        Some((u, name))
    }

    fn entries(data: &[u8]) -> Result<Vec<(String, bool)>, String> {
        let mut reader = Reader::from_reader(data);
        let (mut depth, mut response, mut href) = (0u32, None, None);
        let mut out = Vec::new();
        let (mut path, mut dir) = (String::new(), false);
        loop {
            match reader.read_event().map_err(|_| INVALID)? {
                Event::Start(e) => {
                    depth += 1;
                    if depth > 64 {
                        return Err(INVALID.into());
                    }
                    match e.local_name().as_ref() {
                        b"response" if response.is_none() => {
                            response = Some(depth);
                            path.clear();
                            dir = false
                        }
                        b"href" if response == Some(depth - 1) && path.is_empty() => {
                            href = Some(depth)
                        }
                        b"collection" => dir = true,
                        _ => {}
                    }
                }
                Event::Empty(e) if e.local_name().as_ref() == b"collection" => dir = true,
                Event::Text(t) if href == Some(depth) => {
                    path.push_str(&t.decode().map_err(|_| INVALID)?)
                }
                Event::CData(t) if href == Some(depth) => {
                    path.push_str(&t.decode().map_err(|_| INVALID)?)
                }
                Event::GeneralRef(r) if href == Some(depth) => {
                    let key = r.decode().map_err(|_| INVALID)?;
                    let c = quick_xml::escape::resolve_predefined_entity(&key).ok_or(INVALID)?;
                    path.push_str(c)
                }
                Event::End(_) => {
                    if href == Some(depth) {
                        href = None
                    }
                    if response == Some(depth) {
                        if !path.is_empty() {
                            out.push((std::mem::take(&mut path), dir))
                        }
                        response = None;
                    }
                    depth = depth.checked_sub(1).ok_or(INVALID)?;
                }
                Event::DocType(_) => return Err(INVALID.into()),
                Event::Eof if depth == 0 => break,
                Event::Eof => return Err(INVALID.into()),
                _ => {}
            }
        }
        Ok(out)
    }
    fn directory(mut u: Url) -> Url {
        if !u.path().ends_with('/') {
            u.path_segments_mut().unwrap().push("");
        }
        u
    }
    pub(super) fn walk(
        folder: Folder,
        raw: &str,
        mut list: impl FnMut(&Url) -> Result<Vec<u8>, String>,
    ) -> Result<Catalog, String> {
        let root = directory(crate::remote(raw)?);
        if root.query().is_some() || root.fragment().is_some() {
            return Err(INVALID.into());
        }
        let mut queue = vec![(root, None::<String>)];
        let mut seen = BTreeSet::new();
        let mut items = BTreeMap::new();
        let mut bytes = 0;
        while let Some((parent, group)) = queue.pop() {
            if !seen.insert(parent.clone()) {
                continue;
            }
            if seen.len() > 128 {
                return Err(LIMIT.into());
            }
            let data = list(&parent)?;
            bytes += data.len();
            if bytes > 32 * 1024 * 1024 {
                return Err(LIMIT.into());
            }
            for (href, dir) in entries(&data)? {
                let Some((u, name)) = child(&parent, &href) else {
                    continue;
                };
                if dir || u.path().ends_with('/') {
                    if folder.recursive {
                        if queue.len() >= 1024 {
                            return Err(LIMIT.into());
                        }
                        queue.push((directory(u), Some(name)))
                    }
                } else if media::video_name(&name) {
                    let title = name.rsplit_once('.').unwrap().0;
                    let mut item = media::video_item(u.into(), title);
                    folder.classify(&mut item, group.as_deref());
                    items.insert(item.id.clone(), item);
                    if items.len() > 50_000 {
                        return Err(LIMIT.into());
                    }
                }
            }
        }
        catalog(items)
    }

    pub fn load(folder: Folder, raw: &str) -> Result<Catalog, String> {
        let http = crate::client_with(reqwest::redirect::Policy::none())?;
        walk(folder, raw, |parent| {
            let response = http
                .request(
                    reqwest::Method::from_bytes(b"PROPFIND").unwrap(),
                    parent.clone(),
                )
                .header("Depth", "1")
                .header("Content-Type", "application/xml; charset=utf-8")
                .body(
                    r#"<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/></d:prop></d:propfind>"#,
                )
                .send()
                .map_err(crate::connection_error)?;
            if response.status() != 207 {
                return Err(format!(
                    "Dossier WebDAV inaccessible (HTTP {}).",
                    response.status().as_u16()
                ));
            }
            crate::response_bytes(response, 4 * 1024 * 1024).map(|p| p.1)
        })
    }

    #[test]
    fn only_immediate_children_from_the_selected_share_are_indexed() {
        let folder = Folder {
            category: Category::Series,
            recursive: true,
        };
        let raw = "https://nas.local/usb";
        let Source::Playlist(spec) = folder.source(raw, true).unwrap() else {
            panic!()
        };
        assert_eq!(Folder::decode(&spec), Some((folder, true, raw)));
        let mut calls = 0;
        let c=walk(folder,raw,|u|{
            calls+=1;
            let data=match u.path(){
                "/usb/"=>r#"<x:multistatus xmlns:x="DAV:"><x:response><x:href>/usb/</x:href></x:response><x:response><x:href>/usb/Saison%201</x:href><x:propstat><x:prop><x:resourcetype><x:collection/></x:resourcetype></x:prop></x:propstat></x:response><x:response><x:href>https://autre.local/usb/v.mp4</x:href></x:response><x:response><x:href>../v.mp4</x:href></x:response><x:response><x:href>x%2Fy.mp4</x:href></x:response></x:multistatus>"#,
                "/usb/Saison%201/"=>"<response><href>Un+deux%20&amp;%20trois.mkv</href></response>",
                _=>panic!()
            };
            Ok(data.as_bytes().to_vec())
        }).unwrap();
        assert_eq!(calls, 2);
        assert_eq!(c.items.len(), 1);
        assert_eq!(c.items[0].title, "Un+deux & trois");
        assert_eq!(c.items[0].group, "Saison 1");
        assert_eq!(c.items[0].kind, Kind::Series);
        assert!(entries(b"<response><href>oops").is_err());
    }
}
#[cfg(feature = "network")]
pub use dav::load as webdav;
