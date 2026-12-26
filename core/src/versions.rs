//! Group only dated and unambiguous alternative encodes. The provider may use
//! the same name for a remake, an episode or a longer cut.
use super::{fold, Catalog, Item, Kind};
use std::collections::HashMap;

fn identity(it: &Item) -> Option<(String, u16)> {
    if it.kind != Kind::Movie || it.title.len() > 800 {
        return None;
    }
    let mut stamp = None;
    let mut words = vec![];
    let normalized = fold(&it.title);
    for w in normalized
        .split(|c: char| !c.is_alphanumeric())
        .filter(|v| !v.is_empty())
    {
        if let Ok(y @ 1800..=2199) = w.parse::<u16>() {
            if stamp.replace(y).is_some() {
                return None;
            }
            continue;
        }
        if matches!(
            w,
            "episode"
                | "saison"
                | "season"
                | "special"
                | "directors"
                | "imax"
                | "extended"
                | "remastered"
                | "integrale"
                | "longue"
        ) || w
            .strip_prefix('s')
            .and_then(|v| v.split_once('e'))
            .is_some_and(|(s, e)| s.parse::<u16>().is_ok() && e.parse::<u16>().is_ok())
        {
            return None;
        }
        if !matches!(
            w,
            "uhd"
                | "4k"
                | "hd"
                | "fhd"
                | "sd"
                | "hdr"
                | "hdr10"
                | "x264"
                | "x265"
                | "h264"
                | "h265"
                | "hevc"
                | "avc"
                | "480p"
                | "720p"
                | "1080p"
                | "2160p"
                | "vf"
                | "vostfr"
                | "vff"
                | "vfq"
                | "multi"
                | "vost"
                | "truefrench"
                | "vo"
                | "bluray"
                | "webdl"
                | "web"
                | "dl"
                | "atmos"
                | "dts"
                | "aac"
        ) {
            words.push(w)
        }
    }
    let key = words.join(" ");
    if key.len() < 2 {
        return None;
    }
    Some((key, stamp?))
}

#[derive(Default)]
pub struct Versions {
    groups: Vec<Vec<usize>>,
    lookup: HashMap<usize, usize>,
}
impl Versions {
    pub fn new(catalog: &Catalog) -> Self {
        let mut dated: HashMap<_, Vec<_>> = HashMap::new();
        for (i, item) in catalog.items.iter().enumerate() {
            if let Some(key) = identity(item) {
                dated.entry(key).or_default().push(i);
            }
        }
        let groups: Vec<_> = dated.into_values().filter(|v| v.len() > 1).collect();
        let lookup = groups
            .iter()
            .enumerate()
            .flat_map(|(i, g)| g.iter().map(move |&n| (n, i)))
            .collect();
        Self { groups, lookup }
    }
    pub fn others(&self, n: usize) -> impl Iterator<Item = usize> + '_ {
        self.lookup
            .get(&n)
            .into_iter()
            .flat_map(|i| self.groups[*i].iter().copied())
            .filter(move |&j| j != n)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dated_encodes_exclude_remakes_specials_and_episodes() {
        let mut c = Catalog::default();
        for title in [
            "Soleil (2021) VFF 4K",
            "Soleil (1980) HD",
            "Soleil",
            "Soleil 2021 [1080p] VOSTFR",
            "Soleil (2021) extended",
            "Soleil S01E02 2021",
            "Soleil (2021) IMAX",
            "Soleil 2 (2021)",
        ] {
            c.items.push(Item {
                title: title.into(),
                kind: Kind::Movie,
                ..Default::default()
            });
        }
        let versions = Versions::new(&c);
        assert_eq!(versions.others(0).collect::<Vec<_>>(), [3]);
        assert_eq!(versions.others(3).collect::<Vec<_>>(), [0]);
        for n in [1, 2, 4, 5, 6, 7] {
            assert!(versions.others(n).next().is_none())
        }
    }
}
