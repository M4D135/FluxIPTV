//! Only public, validated targets may leave the player. A provider's stream
//! address, catalogue ID and profile nickname never enter a browser search.
use super::{facts, Item, Kind, MovieInfo, Route};
use dock_core::discovery;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Link(String);

#[cfg(test)]
thread_local! {
    static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(super) fn take_opened() -> Vec<String> {
    OPENED.with(|links| links.take())
}

impl Link {
    pub(super) fn search(item: &Item, info: Option<&MovieInfo>, english: bool) -> Option<Self> {
        let kind = match (item.kind, english) {
            (Kind::Series, true) => "TV series official trailer",
            (Kind::Movie, true) => "movie official trailer",
            (Kind::Series, false) => "série bande-annonce officielle VF",
            (Kind::Movie, false) => "film bande-annonce officielle VF",
            _ => return None,
        };
        let (title, year) =
            discovery::title(&item.title).or_else(|| discovery::title(&info?.original_title))?;
        if title.contains('%')
            || title.split_whitespace().any(|word| {
                word.len() > 48
                    || matches!(
                        word.trim_end_matches(':').to_ascii_lowercase().as_str(),
                        "token" | "password" | "username" | "authorization" | "bearer" | "apikey"
                    )
            })
        {
            return None;
        }
        let year = year
            .or_else(|| info.and_then(|m| discovery::year(&m.release_date)))
            .or(item.year)
            .filter(|n| (1800..2200).contains(n));
        let mut query = title;
        if let Some(year) = year {
            if !query.ends_with(&format!(" {year}")) {
                query.push_str(&format!(" {year}"));
            }
        }
        query.push(' ');
        query.push_str(kind);
        let mut url = url::Url::parse("https://www.youtube.com/results").ok()?;
        url.query_pairs_mut().append_pair("search_query", &query);
        Some(Self(url.into()))
    }

    pub(super) fn youtube(id: &str) -> Option<Self> {
        dock_core::discovery::video_id(id)
            .then(|| Self(format!("https://www.youtube.com/watch?v={id}")))
    }

    pub(super) fn after_error(failed: &str, extra: &facts::Extra) -> Option<Self> {
        if let Some(link) = extra.clips.iter().find_map(|clip| match &clip.route {
            Route::Youtube(id) => Self::youtube(id),
            _ => None,
        }) {
            return Some(link);
        }
        let source = extra
            .clips
            .iter()
            .find(|clip| matches!(&clip.route, Route::Stream(url) if url == failed))?
            .source;
        let url = url::Url::parse(failed).ok()?;
        if url.scheme() != "https"
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || !matches!(dock_core::discovery::route(failed), Some(Route::Stream(_)))
        {
            return None;
        }
        let host = url.host_str()?;
        let public = match source {
            "iTunes Store" => host.ends_with(".apple.com") || host.ends_with(".mzstatic.com"),
            "Internet Archive" => host == "archive.org" && url.path().starts_with("/download/"),
            _ => false,
        };
        public.then(|| Self(url.into()))
    }

    #[cfg(test)]
    pub(super) fn open(&self) -> bool {
        OPENED.with(|links| links.borrow_mut().push(self.0.clone()));
        true
    }

    #[cfg(all(windows, not(test)))]
    pub(super) fn open(&self) -> bool {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let target: Vec<_> = self.0.encode_utf16().chain([0]).collect();
        // One HTTPS target for the OS association. No executable, argument list or interpreter.
        unsafe {
            (ShellExecuteW(
                null_mut(),
                windows_sys::w!("open"),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as isize)
                > 32
        }
    }

    #[cfg(all(target_os = "macos", not(test)))]
    pub(super) fn open(&self) -> bool {
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSString, NSURL};
        // Called from the UI thread after an explicit click.
        unsafe {
            NSURL::URLWithString(&NSString::from_str(&self.0))
                .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
        }
    }

    #[cfg(not(any(windows, target_os = "macos", test)))]
    pub(super) fn open(&self) -> bool {
        use std::process::{Command, Stdio};
        for (program, args) in [("xdg-open", &[][..]), ("gio", &["open"][..])] {
            if let Ok(mut child) = Command::new(program)
                .args(args)
                .arg(&self.0)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dock_core::discovery::{route, Clip};

    #[test]
    fn public_queries_contain_only_normalized_title_year_and_kind() {
        let mut item = Item {
            id: "local:series:888".into(),
            kind: Kind::Series,
            title: "[FR] L'été & la nuit (2024) 4K".into(),
            url: "https://private.invalid/video".into(),
            group: "group".into(),
            ..Default::default()
        };
        let query = |item: &Item, info, english| {
            let link = Link::search(item, info, english).unwrap();
            let url = url::Url::parse(&link.0).unwrap();
            assert_eq!(
                url.origin().ascii_serialization(),
                "https://www.youtube.com"
            );
            assert_eq!(url.path(), "/results");
            assert_eq!(url.query_pairs().count(), 1);
            let (key, text) = url.query_pairs().next().unwrap();
            assert_eq!(key, "search_query");
            text.into_owned()
        };
        assert_eq!(
            query(&item, None, false),
            "L'été & la nuit 2024 série bande-annonce officielle VF"
        );
        item.kind = Kind::Movie;
        item.title = "The Fall HD".into();
        let info = MovieInfo {
            release_date: "2006-09-09".into(),
            ..Default::default()
        };
        assert_eq!(
            query(&item, Some(&info), true),
            "The Fall 2006 movie official trailer"
        );
        for bad in [
            "https://private.invalid/video",
            "login@example.invalid",
            "token=abc",
            "TV\nvideo",
            "C:\\folder\\file.mp4",
        ] {
            item.title = bad.into();
            assert!(Link::search(&item, None, false).is_none());
        }
    }

    #[test]
    fn only_a_valid_id_reaches_the_official_watch_page() {
        for raw in [
            "abc123DEF_0",
            "https://youtu.be/abc123DEF_0?t=4",
            "https://www.youtube.com/watch?v=abc123DEF_0&list=ignored",
            "https://www.youtube-nocookie.com/embed/abc123DEF_0",
        ] {
            let Some(Route::Youtube(id)) = route(raw) else {
                panic!()
            };
            assert_eq!(
                Link::youtube(&id).unwrap().0,
                "https://www.youtube.com/watch?v=abc123DEF_0"
            );
        }
        for bad in [
            "abc123DEF_0?x",
            "abc123DEF_0\n",
            "a;start.exe",
            "abc/23DEF_0",
            "ébc123DEF_0",
        ] {
            assert!(Link::youtube(bad).is_none());
        }
    }

    #[test]
    fn a_failed_stream_never_sends_the_provider_address_to_the_browser() {
        let link = |source, url: &str| {
            let mut extra = facts::Extra::default();
            extra.clips.push(Clip {
                source,
                speech: Default::default(),
                route: Route::Stream(url.into()),
            });
            Link::after_error(url, &extra)
        };
        assert!(link("iTunes Store", "https://video.apple.com/preview.mp4").is_some());
        assert!(link(
            "Internet Archive",
            "https://archive.org/download/movie/trailer.mp4"
        )
        .is_some());
        for url in [
            "file:///preview.mp4",
            "https://video.apple.com.invalid/preview.mp4",
            "https://name@video.apple.com/preview.mp4",
            "https://video.apple.com/preview.mp4?private=1",
            "https://video.apple.com:9443/preview.mp4",
            "https://video.apple.com/watch.html",
            "http://video.apple.com/preview.mp4",
            "https://video.apple.com/preview.mp4#x",
        ] {
            assert!(link("iTunes Store", url).is_none());
        }
        assert!(link("Fournisseur", "https://video.apple.com/preview.mp4").is_none());
    }
}
