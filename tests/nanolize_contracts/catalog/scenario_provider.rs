use dock_iptv_sdk::catalog::{
    episodes_with, load_with, movie_info_with, parse_xmltv, parse_xtream_guide, Catalog, Item,
    Programme, Source,
};

pub fn scenarios() -> Vec<(&'static str, fn() -> String)> {
    vec![
        ("proxy_url_and_punctuation", proxy),
        ("mixed_season_keys", seasons),
        ("movie_extension_fallback", movie),
        ("vod_info_transport_error", unavailable),
        ("xtream_bom_and_base64", portal),
        ("xmltv_partial_dates", dates),
        ("xmltv_offset_limits", offsets),
    ]
}

fn source() -> Source {
    Source::Xtream {
        server: "https://TV.invalid:9443/p/player_api.php?old=1#top".into(),
        username: "  a b  ".into(),
        password: "c+#".into(),
    }
}

fn catalogue(source: &Source) -> Result<Catalog, String> {
    load_with(source, |url| {
        let text = match url.split_once("&action=") {
            None => r#"{"user_info":{"auth":"1"}}"#,
            Some((_, "get_vod_streams")) => {
                r#"{"data":[
                {"stream_id":"a?1","name":"One","container_extension":"WEBM12"},
                {"stream_id":"b","name":"Two","container_extension":"WEBM123"},
                {"stream_id":"c","name":"Three","info":{"direct_source":"https://cdn.invalid/m%203?x=y"}}
            ]}"#
            }
            Some((_, "get_series")) => r#"[{"series_id":"winter","title":"Winter"}]"#,
            _ => "[]",
        };
        Ok((url.into(), text.as_bytes().to_vec()))
    })
}

fn render(items: &[Item]) -> String {
    items
        .iter()
        .map(|item| {
            format!(
                "{} | {} | {} | {} | {}",
                item.id, item.group, item.title, item.url, item.description
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn proxy() -> String {
    let source = source();
    match catalogue(&source) {
        Ok(list) => format!(
            "{}\n{}\n{}",
            source.id(),
            list.guide_url.unwrap_or_default(),
            render(&list.items)
        ),
        Err(error) => error,
    }
}

fn seasons() -> String {
    let source = source();
    let result=catalogue(&source).and_then(|list|{
        let show=list.items.iter().find(|item|item.title=="Winter").ok_or("missing series")?;
        episodes_with(&source,show,|url|Ok((url.into(),br#"{"episodes":{
            "specials":[{"episode_id":32,"name":"Bonus","season":"3","episode_num":"8"},{"id":7}],
            "0":[{"id":2,"title":"Teaser","episode_num":"1"}],
            "2":[{"stream_id":"t","name":"Return","season":"4","episode_num":1,"info":{"storyline":"Next"}}],
            "empty":null
        }}"#.to_vec())))
    });
    match result {
        Ok(entries) => render(&entries),
        Err(error) => error,
    }
}

fn movie() -> String {
    let source = source();
    let result=catalogue(&source).and_then(|list|{
        let film=list.items.first().ok_or("missing movie")?;
        movie_info_with(&source,film,|url|Ok((url.into(),br#"{
            "movie_data":{"container_extension":"toolong","direct_source":"https://cdn.invalid/file"},
            "info":{"container_extension":"TS","direct_source":"https://cdn.invalid/file",
                    "tmdb_id":"18446744073709551615","releasedate":"2002-03","rating":"9,9",
                    "trailer":"https://m.youtube.com/shorts/A_b-cDE1234?feature=share"}
        }"#.to_vec())))
    });
    match result {
        Ok(info) => format!(
            "{}\n{}\n{}\n{}\n{}",
            info.tmdb_id.map(|n| n.to_string()).unwrap_or_default(),
            info.release_date,
            info.rating.map(|r| format!("{r:.2}")).unwrap_or_default(),
            info.trailer.unwrap_or_default(),
            info.playback_urls.join("\n")
        ),
        Err(error) => error,
    }
}

fn unavailable() -> String {
    let source = source();
    let result = catalogue(&source).and_then(|list| {
        let film = list.items.first().ok_or("missing movie")?;
        movie_info_with(&source, film, |_| Err("Service indisponible.".into()))
    });
    match result {
        Ok(info) => info.playback_urls.join("\n"),
        Err(error) => error,
    }
}

fn schedule(rows: &[Programme]) -> String {
    rows.iter()
        .map(|p| {
            format!(
                "{}..{} | {} | {} | {}",
                p.start, p.end, p.title, p.category, p.description
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn portal() -> String {
    let input = "\u{feff}".to_owned()
        + r#"{"epg_listings":[
        {"title":" Q2Fmw6k= ","description":"TGlnbmUgMQpMaWduZSAy","category":"Info!",
         "start_timestamp":"-1","start":"1969-12-31T23:59:00Z","stop_timestamp":"0","stop":"1970-01-01 00:00:00"},
        {"title":"////","start_timestamp":"30","stop_timestamp":"90","description":"AA=="},
        {"title":"QQ==","start_timestamp":"10","stop_timestamp":"20","category":" RmlsbQ== "}
    ]}"#;
    match parse_xtream_guide(input.as_bytes()) {
        Ok(rows) => schedule(&rows),
        Err(error) => error,
    }
}

fn xml(input: &str) -> String {
    match parse_xmltv(input.as_bytes()) {
        Ok(guide) => guide
            .schedules
            .get("n")
            .map(|rows| schedule(rows))
            .unwrap_or_default(),
        Err(error) => error,
    }
}

fn dates() -> String {
    xml(r#"<tv>
        <programme channel="n" start="2024"><title>Year</title></programme>
        <programme channel="n" start="202402"><title>Month</title></programme>
        <programme channel="n" start="20240229"><title>Leap day</title></programme>
        <programme channel="n" start="2024022901"><title>Hour</title></programme>
        <programme channel="n" start="202402290101"><title>Minute</title></programme>
        <programme channel="n" start="20240229010101" stop="20240301"><title>Second</title></programme>
        <programme channel="n" start="20230229" stop="20230301"><title>Non-leap day</title></programme>
    </tv>"#)
}

fn offsets() -> String {
    xml(r#"<tv>
        <programme channel="n" start="19700102 +23:59" stop="19700102"><title>East</title></programme>
        <programme channel="n" start="19700102 -2359" stop="19700103"><title>West</title></programme>
        <programme channel="n" start="19700102 +2400" stop="19700103"><title>Invalid hour</title></programme>
        <programme channel="n" start="19700102 -10:60" stop="19700103"><title>Invalid minute</title></programme>
        <programme channel="n" start="19700102 jst" stop="19700102 GMT"><title>Japan</title></programme>
        <programme channel="n" start="19700102 XYZ" stop="19700103"><title>Unknown zone</title></programme>
    </tv>"#)
}
