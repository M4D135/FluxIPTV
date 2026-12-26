use dock_iptv_sdk::catalog::{load_with, parse_m3u, Catalog, Source};

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("http_to_signed_https", signed),
        ("two_headers_and_extgrp", headers),
        ("mixed_group_separators", categories),
        ("unicode_line_breaks", breaks),
        ("lowercase_endlist", lowercase),
        ("query_only_media_links", query_only),
    ]
}

fn render(result: Result<Catalog, String>) -> String {
    let list = match result {
        Ok(list) => list,
        Err(error) => return error,
    };
    let mut lines = vec![list.guide_url.unwrap_or_default()];
    for item in list.items {
        lines.push(format!(
            "{} | {:?} | {} | {} | {} | {} | {} | {}",
            item.id,
            item.kind,
            item.group,
            item.title,
            item.guide_id,
            item.logo,
            item.url,
            item.description
        ));
    }
    lines.join("\n")
}

fn signed() -> String {
    let source = Source::Playlist("http://entry.invalid:80/menu".into());
    let result = load_with(&source, |_| {
        Ok((
            "https://cdn.invalid/p/music/list.m3u?signature=ab%2Bz".into(),
            b"#EXTM3U x-tvg-url='../tv/guide.xml'\n\
        #EXTINF:-1 tvg-logo='//img.invalid/pic.png',First\ntrack%20one.ts?a=1&b=2\n\
        #EXTINF:-1,Second\n./track one.ts?a=1&b=2\n\
        #EXTINF:-1,Third\ntrack%20one.ts?b=2&a=1"
                .to_vec(),
        ))
    });
    format!("{}\n{}", source.id(), render(result))
}

fn headers() -> String {
    render(parse_m3u(
        "#EXTM3U url-tvg='one.xml'\n#EXTM3U url-tvg='two.xml'\n\
        #EXTGRP:News\n#EXTINF:-1 group-title='' tvg-name=alpha TVG-NAME='Beta',Fallback\n1\n\
        #EXTM3U url-tvg='three.xml'\n#EXTGRP:Films\n#EXTGRP:\n#EXTINF:-1,Next\n2",
        "https://example.invalid/list",
    ))
}

fn categories() -> String {
    render(parse_m3u(
        "#EXTINF:-1 group-title='Chaînes TV:VOD / Séries',A\n1\n\
         #EXTINF:-1 group-title='FR - Épisodes | Films',B\n2\n\
         #EXTINF:-1 group-title='Films » Séries' type=other tvg-type=live,C\n3\n\
         #EXTINF:-1 group-title='Films' type=other,D\n/archive/series/u/p/4\n\
         #EXTINF:-1 group-title='Films',E\n/p/live/u/p/5",
        "https://tv.invalid/catalog",
    ))
}

fn breaks() -> String {
    render(parse_m3u(
        "#EXTM3U\u{000b}#EXTINF:-1 tvg-id='T' group-title='Été',A\u{000c}a.ts\u{0085}\
        #EXTINF:-1,B\u{2028}b.ts\u{2029}\u{feff}#EXTINF:-1,C\rc.ts",
        "https://tv.invalid/catalog",
    ))
}

fn lowercase() -> String {
    render(parse_m3u(
        "#EXTM3U\n#EXTINF:4,\nchunk.ts\n#ext-x-endlist",
        "https://tv.invalid/live/index.m3u8",
    ))
}

fn query_only() -> String {
    render(parse_m3u(
        "#EXTM3U url-tvg='?guide=1'\n#EXTINF:-1 tvg-logo='?logo=2',\n?stream=2\n\
        #EXTINF:-1,Encore\n?stream=2#replay\n?stream=3",
        "https://tv.invalid/base/index.php?menu=1#top",
    ))
}
