//! An explicit Windows hand-off. A provider URL may contain account details:
//! only reconstruct a YouTube watch link or use a known public preview.
use super::{facts, Route};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Link(String);

impl Link {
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

    #[cfg(windows)]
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use dock_core::discovery::{route, Clip};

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
