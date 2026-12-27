//! Public catalogue lookups only see human titles, years and public identifiers.
//! Match before accepting metadata so a remake, series or sequel cannot provide the trailer.
use serde_json::Value;
use std::collections::BTreeSet;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use url::Url;

const MARKS:&str="4k uhd fhd hd sd hdr hdr10 dv hevc h264 h265 x264 x265 avc 2160p 1080p 720p 480p bluray bdrip brrip webrip webdl web dvdrip hdtv cam ts multi vf vff vfq vo vost vostfr truefrench french english subfrench dual audio aac ac3 dts atmos extended remastered imax";
const ARTICLES: &str = "the a an le la les l un une el los las il lo i gli der die das o os as";
fn member(list: &str, s: &str) -> bool {
    list.split_ascii_whitespace().any(|w| w == s)
}
fn words(s: &str) -> Vec<String> {
    fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}
fn untitled(s: &str) -> (String, Option<u16>) {
    let mut text = String::new();
    let mut part = String::new();
    let mut depth = 0;
    let mut stamp = None;
    for c in s.chars() {
        match c {
            '[' | '(' => {
                depth += 1;
                if depth == 1 {
                    part.clear();
                    text.push(' ');
                }
            }
            ']' | ')' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    stamp = year(&part).or(stamp);
                }
            }
            _ if depth > 0 => part.push(c),
            _ => text.push(c),
        }
    }
    if depth > 0 {
        text.push_str(&part)
    }
    (text, stamp)
}
pub fn title(s: &str) -> Option<(String, Option<u16>)> {
    if s.len() > 800
        || s.contains(['/', '\\', '@', '=', '?', '#'])
        || s.chars().any(char::is_control)
    {
        return None;
    }
    let mut bare = s.trim();
    while bare.starts_with(['[', '(', '|']) {
        let end = bare[1..].find([']', ')', '|']).map(|i| i + 2);
        let Some(end) = end.filter(|&i| i <= 16 && i < bare.len()) else {
            break;
        };
        bare = bare[end..].trim();
    }
    for sep in [" - ", " – ", " — ", "| ", ": "] {
        if let Some((tag, rest)) = bare.split_once(sep) {
            if (2..=14).contains(&tag.len())
                && tag
                    .chars()
                    .all(|c| c.is_uppercase() || c.is_numeric() || c == ' ' || c == '+')
            {
                bare = rest.trim();
                break;
            }
        }
    }
    let (outside, y) = untitled(bare);
    let mut parts: Vec<_> = outside.split_whitespace().collect();
    let noise = |p: &&str| words(p).iter().all(|w| member(MARKS, w));
    while parts.len() > 1 && parts.last().is_some_and(noise) {
        parts.pop();
    }
    while parts.len() > 1 && parts.first().is_some_and(noise) {
        parts.remove(0);
    }
    let clean = parts.join(" ");
    ((2..=200).contains(&clean.chars().count()) && !words(&clean).is_empty()).then_some((clean, y))
}
pub fn comparable(s: &str) -> String {
    let mut all = words(s);
    all.retain(|w| !member("and et y e und", w));
    if all.len() > 1 && member(ARTICLES, &all[0]) {
        all.remove(0);
    }
    all.join(" ")
}
pub fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.trim().to_owned();
    }
    if let Some(n) = v.as_number() {
        return n.to_string();
    }
    if let Some(a) = v.as_array().and_then(|a| a.first()) {
        return text(a);
    }
    String::new()
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn integer(v: &Value) -> Option<u64> {
    text(v).parse().ok()
}
pub fn movie_id(v: &Value) -> Option<u64> {
    integer(v).filter(|n| (1..=999999999).contains(n))
}
pub fn code(v: &str) -> &str {
    v.split(['-', '_']).next().unwrap_or_default()
}
pub fn lang(v: &str) -> Option<&str> {
    let v = code(v);
    ((2..=3).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())).then_some(v)
}
pub fn image_host(address: &str, domain: &str) -> bool {
    Url::parse(address).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str() == Some(domain)
            && u.username().is_empty()
            && u.password().is_none()
            && u.port().is_none()
    })
}
pub fn url(base: &str, params: &[(&str, &str)]) -> String {
    let Ok(mut url) = Url::parse(base) else {
        return String::new();
    };
    url.query_pairs_mut().extend_pairs(params.iter().copied());
    url.into()
}

#[derive(Default, Clone)]
pub struct Film {
    pub names: Vec<String>,
    pub year: Option<u16>,
    pub series: bool,
    pub imdb: String,
    pub tmdb: Option<u64>,
    pub original: String,
}
impl Film {
    pub fn add(&mut self, s: &str) {
        if let Some((s, y)) = title(s) {
            if self.year.is_none() {
                self.year = y
            }
            if !self.names.contains(&s) {
                self.names.push(s)
            }
        }
    }
    pub fn matches(&self, s: &str) -> bool {
        let key = comparable(s);
        !key.is_empty() && self.names.iter().any(|n| comparable(n) == key)
    }
    pub fn dated(&self, y: Option<u16>) -> bool {
        self.year
            .is_none_or(|a| y.is_some_and(|b| a.abs_diff(b) <= 1))
    }
    pub fn one<'a>(&self, mut candidates: impl Iterator<Item = &'a Value>) -> Option<&'a Value> {
        let v = candidates.next()?;
        if self.year.is_none() && candidates.next().is_some() {
            None
        } else {
            Some(v)
        }
    }
    pub fn match_tmdb(&self, v: &Value) -> Option<u64> {
        let hit = self.one(list(&v["results"]).iter().filter(|r| {
            ["title", "name", "original_title", "original_name"]
                .iter()
                .any(|k| self.matches(&text(&r[k])))
                && self.dated(
                    year(&text(&r["release_date"])).or_else(|| year(&text(&r["first_air_date"]))),
                )
        }))?;
        movie_id(&hit["id"])
    }
    pub fn match_tvmaze(&self, v: &Value) -> Option<u64> {
        let hit = self.one(list(v).iter().map(|r| &r["show"]).filter(|s| {
            self.matches(&text(&s["name"]))
                && self.dated(year(&text(&s["premiered"])))
                && movie_id(&s["id"]).is_some()
        }))?;
        movie_id(&hit["id"]).filter(|n| *n < 100000000)
    }
    pub fn match_store(&self, v: &Value) -> Option<Route> {
        let hit = self.one(list(&v["results"]).iter().filter(|s| {
            s["kind"] == "feature-movie"
                && self.matches(&text(&s["trackName"]))
                && self.dated(year(&text(&s["releaseDate"])))
                && s["previewUrl"].is_string()
        }))?;
        let address = text(&hit["previewUrl"]);
        let u = Url::parse(&address).ok()?;
        if u.scheme() != "https"
            || !u
                .host_str()
                .is_some_and(|h| h.ends_with(".apple.com") || h.ends_with(".mzstatic.com"))
        {
            return None;
        }
        route(&address)
    }
    pub fn store_terms(&self) -> Vec<String> {
        let mut out: Vec<_> = self.names.iter().take(2).cloned().collect();
        if let Some(head) = out
            .first()
            .and_then(|n| n.split([':', '-']).next())
            .map(str::trim)
            .filter(|s| s.len() >= 2)
        {
            if !out.iter().any(|n| n == head) {
                out.push(head.into())
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Route {
    Youtube(String),
    Stream(String),
}
pub fn video_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
pub fn route(raw: &str) -> Option<Route> {
    let raw = raw.trim();
    if video_id(raw) {
        return Some(Route::Youtube(raw.to_owned()));
    }
    if !remote(raw) {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    let host = url.host_str()?;
    let short = matches!(host, "youtu.be" | "www.youtu.be");
    let watch = matches!(
        host,
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    );
    let embed = matches!(host, "youtube-nocookie.com" | "www.youtube-nocookie.com");
    if short || watch || embed {
        if url.port().is_some() {
            return None;
        }
        let pieces = url
            .path_segments()?
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let id = match pieces.as_slice() {
            [id] if short => id.to_string(),
            ["watch"] if watch => {
                let mut q = url.query_pairs().filter(|(k, _)| k == "v");
                let id = q.next()?.1;
                if q.next().is_some() {
                    return None;
                }
                id.into_owned()
            }
            ["embed", id] if !short => id.to_string(),
            ["v" | "shorts" | "live", id] if watch => id.to_string(),
            _ => return None,
        };
        return video_id(&id).then_some(Route::Youtube(id));
    }
    let extension = url
        .path()
        .rsplit('/')
        .next()?
        .split(';')
        .next()?
        .rsplit_once('.')?
        .1
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "mp4" | "m3u8" | "mov" | "m4v" | "webm" | "mkv"
    )
    .then_some(Route::Stream(raw.into()))
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Speech {
    pub spoken: String,
    pub subtitled: bool,
}
impl Speech {
    pub fn said(s: &str) -> Self {
        Self {
            spoken: lang(s).unwrap_or_default().into(),
            subtitled: false,
        }
    }
    pub fn sub(s: &str) -> Self {
        Self {
            spoken: s.into(),
            subtitled: true,
        }
    }
    pub fn rank(&self, language: &str, own: &str) -> u32 {
        if self.subtitled {
            return if self.spoken == language { 1 } else { 3 };
        }
        match self.spoken.as_str() {
            "" => {
                if language == own {
                    0
                } else {
                    2
                }
            }
            s if s == language => 0,
            s if s == own => 2,
            "en" => {
                if own.is_empty() {
                    2
                } else {
                    4
                }
            }
            _ => 6,
        }
    }
    pub fn read(title: &str) -> Self {
        let all = words(title);
        let raw = title.to_lowercase();
        let has = |s: &str| all.iter().any(|w| member(s, w));
        let says = |s: &str| s.split_ascii_whitespace().any(|w| raw.contains(w));
        let pair = |a: &str, b: &str| all.windows(2).any(|p| member(a, &p[0]) && member(b, &p[1]));
        let sub = Self::sub;
        let say = Self::said;
        if has("vostfr vostf vost")
            || pair("vo", "st")
            || has("sous") && all.iter().any(|w| w.starts_with("titre"))
        {
            return sub("fr");
        }
        if has("vf vff vfq vfi truefrench")
            || pair("version trailer", "francaise french francais")
            || pair("en", "francais")
            || pair("french", "trailer dub dubbed version")
        {
            return say("fr");
        }
        if pair("bande", "annonce annonces") {
            return if has("vo") {
                Self::default()
            } else {
                say("fr")
            };
        }
        if has("subtitulado subtitulada subtitulos vose") {
            return sub("es");
        }
        if has("doblado doblada castellano")
            || pair("trailer en", "espanol")
            || pair("espanol", "latino")
            || says("tráiler")
            || pair("avance", "oficial espanol")
        {
            return say("es");
        }
        if has("legendado legendada") {
            return sub("pt");
        }
        if has("dublado dublada") || pair("trailer em", "portugues") {
            return say("pt");
        }
        if has("omu") {
            return sub("de");
        }
        if pair("german deutsch", "deutsch german trailer") || pair("trailer", "german deutsch") {
            return say("de");
        }
        if pair("sub", "ita") {
            return sub("it");
        }
        if pair("trailer ufficiale", "italiano ita") {
            return say("it");
        }
        for (tags, code, subtitle) in [
            ("субтитр", "ru", true),
            ("трейлер тизер", "ru", false),
            ("吹替 吹き替え", "ja", false),
            ("予告 特報", "ja", true),
            ("国语 國語 配音", "zh", false),
            ("预告 預告 中文字幕 中字", "zh", true),
            ("예고", "ko", true),
            ("مدبلج", "ar", false),
            ("مترجم إعلان اعلان تريلر برومو", "ar", true),
            ("fragman", "tr", !says("dublaj")),
            ("zwiastun", "pl", !has("dubbing")),
        ] {
            if says(tags) {
                return if subtitle { sub(code) } else { say(code) };
            }
        }
        for (s, c) in [
            ("hindi", "hi"),
            ("tamil", "ta"),
            ("telugu", "te"),
            ("malayalam", "ml"),
            ("kannada", "kn"),
            ("bengali", "bn"),
            ("punjabi", "pa"),
        ] {
            if has(s) {
                return say(c);
            }
        }
        if pair("eng english", "sub subs subtitles subtitled") || has("vosta") {
            return sub("en");
        }
        if pair("english", "dub dubbed version trailer") {
            return say("en");
        }
        Self::default()
    }
}
#[derive(Clone)]
pub struct Clip {
    pub route: Route,
    pub speech: Speech,
    pub source: &'static str,
}
pub fn ranked(mut clips: Vec<Clip>, provider: Option<Route>, lang: &str, own: &str) -> Vec<Clip> {
    let has_local = clips.iter().any(|c| c.speech.rank(lang, own) <= 1);
    clips.retain(|c| c.speech.rank(lang, own) <= 4);
    if let Some(route) = provider {
        clips.push(Clip {
            route,
            speech: Speech::default(),
            source: "Fournisseur",
        })
    }
    clips.sort_by_key(|c| {
        let rank = c.speech.rank(lang, own) as i32 * 1000;
        match (&c.route, c.source) {
            (Route::Stream(_), "Fournisseur") => {
                if has_local {
                    1700
                } else {
                    -1
                }
            }
            (Route::Youtube(_), "Fournisseur") => rank,
            (Route::Youtube(_), _) => rank + 100,
            _ => rank + 500,
        }
    });
    let mut seen = BTreeSet::new();
    clips.retain(|c| seen.insert(c.route.clone()));
    clips
}
pub fn tmdb_clips(v: &Value, language: &str) -> Vec<Clip> {
    let own = text(&v["original_language"]);
    let mut clips = vec![];
    for video in list(&v["videos"]["results"]) {
        let id = text(&video["key"]);
        let speech = Speech::said(&text(&video["iso_639_1"]));
        if !video_id(&id)
            || video["site"] != "YouTube"
            || !(video["type"] == "Trailer" || video["type"] == "Teaser")
        {
            continue;
        }
        if !speech.spoken.is_empty() && speech.spoken != language && speech.spoken != own {
            continue;
        }
        clips.push((
            video["type"] == "Teaser",
            Clip {
                route: Route::Youtube(id),
                speech,
                source: "TMDB",
            },
        ))
    }
    clips.sort_by_key(|(teaser, c)| (*teaser, c.speech.rank(language, &own)));
    let mut seen = BTreeSet::new();
    clips
        .into_iter()
        .map(|(_, c)| c)
        .filter(|c| seen.insert(c.route.clone()))
        .collect()
}
pub fn kino(film: &Film, language: &str) -> Option<(&'static str, String, String)> {
    let key = if matches!(language, "en" | "de") {
        language
    } else if matches!(film.original.as_str(), "en" | "de") {
        &film.original
    } else {
        return None;
    };
    if !film.imdb.is_empty() {
        Some(("imdb_id", film.imdb.clone(), key.into()))
    } else {
        Some(("tmdb_id", film.tmdb?.to_string(), key.into()))
    }
}
pub fn kino_clips(v: &Value, film: &Film, language: &str) -> Vec<Clip> {
    let Some((k, id, _)) = kino(film, language) else {
        return vec![];
    };
    if text(&v[k]) != id || year(&text(&v["release_year"])).is_some_and(|n| !film.dated(Some(n))) {
        return vec![];
    }
    std::iter::once(&v["trailer"])
        .chain(list(&v["videos"]))
        .filter(|video| {
            list(&video["categories"])
                .iter()
                .any(|s| s == "Trailer" || s == "Teaser Trailer")
        })
        .filter_map(|video| {
            let id = text(&video["youtube_video_id"]);
            video_id(&id).then(|| Clip {
                route: Route::Youtube(id),
                speech: Speech::said(&text(&video["language"])),
                source: "KinoCheck",
            })
        })
        .take(4)
        .collect()
}

pub fn wiki_ids(v: &Value) -> Vec<String> {
    list(&v["search"])
        .iter()
        .map(|r| &r["id"])
        .chain(list(&v["query"]["search"]).iter().map(|r| &r["title"]))
        .map(text)
        .filter(|s| {
            s.strip_prefix('Q').is_some_and(|id| {
                (1..=11).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_digit())
            })
        })
        .take(20)
        .collect()
}
fn values(v: &Value) -> impl Iterator<Item = &Value> {
    list(v)
        .iter()
        .filter(|s| s["rank"] != "deprecated")
        .map(|s| &s["mainsnak"]["datavalue"]["value"])
}
const WIKI_LANGUAGES:&str="1860:en 150:fr 1321:es 5146:pt 7737:ru 5287:ja 7850:zh 9192:zh 9186:zh 727694:zh 13955:ar 29919:ar 188:de 652:it 9176:ko 1568:hi 256:tr 9027:sv 9035:da 9043:no 1412:fi 7411:nl 809:pl 9168:fa 9288:he 9217:th 5885:ta 8097:te 36236:ml 33673:kn 9610:bn 58635:pa 9129:el 7913:ro 9067:hu 9056:cs 8798:uk 7918:bg 9299:sr 6654:hr 7026:ca 9240:id 9199:vi 294:is 1617:ur";
fn wiki_lang(v: &Value) -> Option<&'static str> {
    let id = v["id"].as_str()?.strip_prefix('Q')?;
    WIKI_LANGUAGES
        .split_whitespace()
        .filter_map(|s| s.split_once(':'))
        .find_map(|(n, c)| (n == id).then_some(c))
}
const SERIES_TYPES: &str = "Q5398426 Q1259759 Q526877 Q63952888 Q581714 Q117467246 Q15416";
const OTHER:&str="Q24856 Q7889 Q5398426 Q1259759 Q482994 Q15416 Q196600 Q7725634 Q8261 Q105543609 Q134556 Q4167410 Q21191270 Q1983062 Q3464665";
pub fn wiki_choice<'a>(
    film: &Film,
    v: &'a Value,
    ids: &[String],
    trusted: bool,
) -> Option<&'a Value> {
    let mut best = None;
    let mut rivals = 0;
    for (position, id) in ids.iter().enumerate() {
        let e = &v["entities"][id];
        let claims = &e["claims"];
        if !claims.is_object() {
            continue;
        }
        if trusted {
            return Some(e);
        }
        let has = |types: &str| values(&claims["P31"]).any(|k| member(types, &text(&k["id"])));
        if film.series && !has(SERIES_TYPES)
            || !film.series && (claims.get("P57").is_none() || has(OTHER) || has(SERIES_TYPES))
        {
            continue;
        }
        let labels = e["labels"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .map(|r| &r["value"])
            .chain(values(&claims["P1476"]).map(|r| &r["text"]));
        let aliases = e["aliases"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
            .flat_map(list)
            .map(|r| &r["value"]);
        let mut rank = position;
        if !labels.into_iter().any(|name| film.matches(&text(name))) {
            if !aliases.into_iter().any(|name| film.matches(&text(name))) {
                continue;
            }
            rank += 1000;
        }
        if let Some(y) = film.year {
            let nearest = values(&claims["P577"])
                .chain(values(&claims["P580"]).filter(|_| film.series))
                .filter_map(|r| year(&text(&r["time"])))
                .map(|yr| yr.abs_diff(y))
                .min();
            rank += match nearest {
                Some(0) => 0,
                Some(1) => 2000,
                Some(_) => continue,
                None => 4000,
            };
        }
        rivals += 1;
        if best.is_none_or(|(n, _)| rank < n) {
            best = Some((rank, e))
        }
    }
    if rivals > 1 && film.year.is_none() {
        None
    } else {
        best.map(|(_, v)| v)
    }
}
pub fn wiki_read(f: &mut Film, v: &Value, language: &str) -> (Option<String>, Vec<Clip>) {
    let c = &v["claims"];
    if f.original.is_empty() {
        f.original = values(&c["P364"])
            .find_map(wiki_lang)
            .map(String::from)
            .or_else(|| {
                values(&c["P1476"]).find_map(|r| lang(&text(&r["language"])).map(String::from))
            })
            .unwrap_or_default();
    }
    if f.tmdb.is_none() {
        f.tmdb = values(&c[if f.series { "P4983" } else { "P4947" }]).find_map(movie_id)
    }
    f.imdb = values(&c["P345"])
        .map(text)
        .find(|s| {
            s.strip_prefix("tt").is_some_and(|id| {
                (6..=9).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
            })
        })
        .unwrap_or_default();
    for r in values(&c["P1476"]).take(3) {
        f.add(&text(&r["text"]));
    }
    for key in ["en", "mul"] {
        f.add(&text(&v["labels"][key]["value"]))
    }
    let page = text(&v["sitelinks"][format!("{language}wiki")]["title"]);
    let article = ((2..=200).contains(&page.chars().count())
        && lang(language).is_some_and(|s| s.len() == 2))
    .then_some(page);
    let clips = list(&c["P1651"])
        .iter()
        .filter(|r| r["rank"] != "deprecated")
        .filter_map(|r| {
            let id = text(&r["mainsnak"]["datavalue"]["value"]);
            let Route::Youtube(id) = route(&id)? else {
                return None;
            };
            let code = list(&r["qualifiers"]["P407"])
                .iter()
                .find_map(|q| wiki_lang(&q["datavalue"]["value"]))
                .unwrap_or_default();
            Some(Clip {
                route: Route::Youtube(id),
                speech: Speech::said(code),
                source: "Wikidata",
            })
        })
        .take(12)
        .collect();
    (article, clips)
}
fn archive_speech(title: &str, declared: &str) -> Speech {
    let said = Speech::read(title);
    if !said.spoken.is_empty() {
        return said;
    }
    let s = fold(declared);
    for (codes, lang) in [
        ("eng english en", "en"),
        ("fre fra french francais fr", "fr"),
        ("spa spanish espanol es", "es"),
        ("por portuguese pt", "pt"),
        ("rus russian ru", "ru"),
        ("jpn ja japanese", "ja"),
        ("chi zho chinese zh", "zh"),
        ("ara ar arabic", "ar"),
        ("ger deu german de", "de"),
        ("ita italian it", "it"),
    ] {
        if member(codes, &s) {
            return Speech::said(lang);
        }
    }
    Speech::default()
}
pub fn archive_query(f: &Film, all: bool) -> Option<String> {
    let queries = f
        .names
        .iter()
        .map(|s| comparable(s))
        .filter(|n| n.len() >= 2)
        .map(|name| format!("title:({name})"))
        .collect::<Vec<_>>();
    if queries.is_empty() {
        return None;
    }
    let mut q = queries.join(" OR ");
    if queries.len() > 1 {
        q = format!("({q})")
    }
    let q = if all {
        format!("mediatype:(movies) AND {q} AND title:(trailer OR teaser OR \"bande annonce\")")
    } else {
        format!("collection:(movie_trailers) AND {q}")
    };
    Some(url(
        "https://archive.org/advancedsearch.php",
        &[
            ("q", &q),
            ("fl[]", "identifier"),
            ("fl[]", "title"),
            ("fl[]", "year"),
            ("fl[]", "language"),
            ("rows", "50"),
            ("sort[]", "downloads desc"),
            ("output", "json"),
        ],
    ))
}
pub fn archive_candidates(f: &Film, v: &Value, language: &str, all: bool) -> Vec<(String, Speech)> {
    const TAIL:&str="trailer trailers teaser official theatrical international intl final imax original bande annonce officielle anuncio avance oficial ufficiale offizieller prores open matte red band movie film version us uk domestic francaise francais sous titree titre titres st deutsch german italiano espanol";
    let mut out = vec![];
    for item in list(&v["response"]["docs"]) {
        let id = text(&item["identifier"]);
        if id.is_empty()
            || id.len() > 160
            || id == "."
            || id == ".."
            || !id.chars().all(|c| c.is_alphanumeric() || "._-".contains(c))
        {
            continue;
        }
        let title = text(&item["title"]);
        let (outside, stamp) = untitled(&title);
        let bare = comparable(&outside);
        let Some(tail) = f.names.iter().find_map(|n| {
            bare.strip_prefix(&comparable(n))
                .filter(|rest| rest.is_empty() || rest.starts_with(' '))
        }) else {
            continue;
        };
        if !tail.split_whitespace().all(|w| {
            member(TAIL, w)
                || member(MARKS, w)
                || w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit())
                || f.year.is_some() && year(w).is_some()
        }) {
            continue;
        }
        if all
            && (f.year.is_none()
                || !tail
                    .split_whitespace()
                    .any(|w| member("trailer teaser annonce trailers", w)))
        {
            continue;
        }
        if let Some(y) = f.year {
            if let Some(y2) = stamp.or_else(|| year(tail)) {
                if y.abs_diff(y2) > 1 {
                    continue;
                }
            } else if year(&text(&item["year"])).is_none_or(|yr| yr + 3 < y || yr > y + 1) {
                continue;
            }
        }
        let speech = archive_speech(&title, &text(&item["language"]));
        let rank = speech.rank(language, &f.original);
        if rank <= 4 {
            out.push((rank, tail.contains("teaser"), id, speech))
        }
    }
    out.sort_by_key(|(rank, teaser, _, _)| (*rank, *teaser));
    out.into_iter()
        .map(|(_, _, id, speech)| (id, speech))
        .collect()
}
pub fn archive_stream(id: &str, v: &Value) -> Option<Route> {
    let files = v.get("result").unwrap_or(&v["files"]);
    let mut best = None;
    for r in list(files) {
        let name = text(&r["name"]);
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".mp4") || lower.ends_with(".m4v"))
            || name.split('/').any(|p| matches!(p, "" | "." | ".."))
            || [
                "x265", "h.265", "h265", "hevc", "av1", "vp9", "10bit", "10-bit",
            ]
            .iter()
            .any(|code| lower.contains(code))
        {
            continue;
        }
        let format = text(&r["format"]).to_ascii_lowercase();
        let Some(order) = ["h.264 ia", "h.264", "h.264 hd", "mpeg4", "512kb mpeg4"]
            .iter()
            .position(|k| *k == format)
        else {
            continue;
        };
        let height = integer(&r["height"]).unwrap_or(0);
        if height > 1080 || !integer(&r["size"]).is_some_and(|n| (200001..400000000).contains(&n)) {
            continue;
        }
        let rank = order as u64 * 10000 + 1080 - height;
        if best.as_ref().is_none_or(|(n, _)| rank < *n) {
            best = Some((rank, name))
        }
    }
    let mut u = Url::parse("https://archive.org/download").ok()?;
    u.path_segments_mut()
        .ok()?
        .push(id)
        .extend(best?.1.split('/'));
    Some(Route::Stream(u.into()))
}

pub(crate) fn fold(s: &str) -> String {
    s.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .replace('œ', "oe")
        .replace('ß', "ss")
}
pub(crate) fn year(detail: &str) -> Option<u16> {
    detail
        .split(|c: char| !c.is_ascii_digit())
        .filter(|v| v.len() == 4)
        .filter_map(|s| s.parse().ok())
        .find(|n| (1800..=2199).contains(n))
}
fn remote(s: &str) -> bool {
    if s.len() > 32768 || s.chars().any(char::is_control) {
        return false;
    }
    url::Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
