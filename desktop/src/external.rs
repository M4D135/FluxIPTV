//! Explicit hand-off after an error on macOS. Never put a playlist URL on
//! the command line, clipboard, in logs, or in the system's Recent Items.
use super::*;
use block2::RcBlock;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};

pub fn supported(value: &str) -> bool {
    !value.chars().any(char::is_control)
        && url::Url::parse(value)
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
}

// Like PlaybackPlan.variants, labels must not reveal even a filename
// or an unrecognised extension from the authenticated stream address.
pub fn variants<'a>(
    item: &'a Item,
    others: &'a [String],
    child: bool,
    english: bool,
) -> Vec<(&'a str, String)> {
    if child {
        return vec![];
    }
    let mut seen = BTreeSet::new();
    let addresses: Vec<_> = std::iter::once(&item.url)
        .chain(others)
        .map(String::as_str)
        .filter(|s| supported(s) && seen.insert(*s))
        .take(4)
        .collect();
    addresses
        .iter()
        .enumerate()
        .map(|(n, &value)| {
            let title = if english {
                "Open in external VLC"
            } else {
                "Ouvrir dans VLC externe"
            };
            if addresses.len() == 1 {
                return (value, title.to_string());
            }
            let ext = url::Url::parse(value)
                .ok()
                .and_then(|u| {
                    let file = u.path_segments()?.next_back()?;
                    Some(file.rsplit_once('.')?.1.to_ascii_uppercase())
                })
                .unwrap_or_default();
            let kind = match ext.as_str() {
                "M3U8" => "HLS",
                "MP4" | "M4V" | "MOV" | "MKV" | "AVI" | "TS" | "M2TS" | "WEBM" | "FLV" | "WMV"
                | "MPG" | "MPEG" | "VOB" | "AC3" | "MP3" | "AAC" | "M4A" | "OGG" | "WAV"
                | "FLAC" => &ext,
                _ if english => "unknown format",
                _ => "format non indiqué",
            };
            let label = if english { "Address" } else { "Adresse" };
            (value, format!("{title} · {label} {} · {kind}", n + 1))
        })
        .collect()
}

pub fn request(ctx: &Context, value: &str, english: bool) -> Result<Receiver<bool>, &'static str> {
    let bad = if english {
        "Could not open this stream in VLC."
    } else {
        "Impossible d’ouvrir le flux dans VLC."
    };
    if !supported(value) {
        return Err(bad);
    }
    let (send, recv) = channel();
    let ctx = ctx.clone();
    let callback = RcBlock::new(move |app: *mut NSRunningApplication, error: *mut NSError| {
        let _ = send.send(!app.is_null() && error.is_null());
        ctx.request_repaint();
    });
    // The player calls this only from the main AppKit thread. NSWorkspace
    // copies the completion block. No native handles escape the callback.
    unsafe {
        let workspace = NSWorkspace::sharedWorkspace();
        let vlc = workspace
            .URLForApplicationWithBundleIdentifier(&NSString::from_str("org.videolan.vlc"))
            .ok_or(if english {
                "VLC is not installed on this Mac."
            } else {
                "VLC n’est pas installé sur ce Mac."
            })?;
        let url = NSURL::URLWithString(&NSString::from_str(value)).ok_or(bad)?;
        let config = NSWorkspaceOpenConfiguration::configuration();
        config.setActivates(true);
        config.setAddsToRecentItems(false);
        workspace.openURLs_withApplicationAtURL_configuration_completionHandler(
            &NSArray::from_id_slice(&[url]),
            &vlc,
            &config,
            Some(&callback),
        );
    }
    Ok(recv)
}
#[cfg(test)]
mod tests {
    #[test]
    fn external_choices_match_the_supplied_urls_but_only_show_known_formats() {
        let mut item = super::Item::default();
        item.url
            .push_str("https://media.invalid/channel.M3u8?x=sample");
        let others = [
            item.url.clone(),
            "file:///tmp/fixture".into(),
            "https://media.invalid/a.private".into(),
            "https://media.invalid/movie.mkv".into(),
        ];
        let list = super::variants(&item, &others, false, false);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].1, "Ouvrir dans VLC externe · Adresse 1 · HLS");
        assert_eq!(
            list[1].1,
            "Ouvrir dans VLC externe · Adresse 2 · format non indiqué"
        );
        assert_eq!(list[2].1, "Ouvrir dans VLC externe · Adresse 3 · MKV");
        assert_eq!(list[2].0, others[3]);
        assert!(super::variants(&item, &others, true, true).is_empty());
    }
    #[test]
    fn only_explicit_http_media_can_be_sent_to_vlc() {
        for value in [
            "file:///tmp/fixture",
            "data:text/plain,abc",
            "dock-demo://transport",
            "vlc://option",
            "https://example.invalid/\nvideo",
        ] {
            assert!(!super::supported(value));
        }
        assert!(super::supported("https://media.invalid/channel.ts"));
    }
}
