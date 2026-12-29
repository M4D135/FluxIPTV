//! Interactive Xtream sign-in. Only a foreground login can ask to change
//! origin. Never expose a Location header or an account URL to the UI.
use super::*;

const BLOCKED: &str = "Redirection Xtream refusée. Vérifiez le serveur auprès du fournisseur.";

fn destination(from: &Url, location: &str) -> Option<Url> {
    if location.len() > 32768 || location.chars().any(char::is_control) {
        return None;
    }
    let mut next = from.join(location).ok()?;
    let path = next.path().to_ascii_lowercase();
    if !approved(&next)
        || matches!(next.host_str(), Some("http" | "https"))
        || next.fragment().is_some()
        || from.scheme() == "https" && next.scheme() != "https"
        || !next.path().ends_with("/player_api.php")
        || path.contains("%2f")
        || path.contains("%5c")
    {
        return None;
    }
    if next.query().is_some_and(|q| !q.is_empty()) {
        let pairs = |url: &Url| {
            let mut all: Vec<_> = url
                .query_pairs()
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            all.sort();
            all
        };
        if pairs(from) != pairs(&next) {
            return None;
        }
    }
    next.set_query(from.query());
    Some(next)
}

enum Response {
    Redirect(String),
    Account(Vec<u8>),
}

fn sign_in(
    mut url: Url,
    mut request: impl FnMut(&Url) -> Result<Response, String>,
    mut confirm: impl FnMut(&str, &str) -> bool,
) -> Result<(Url, Vec<u8>), String> {
    let mut seen = std::collections::HashSet::from([url.clone()]);
    loop {
        let location = match request(&url)? {
            Response::Account(bytes) => return Ok((url, bytes)),
            Response::Redirect(location) => location,
        };
        let next = destination(&url, &location).ok_or(BLOCKED)?;
        if seen.len() >= 5 || !seen.insert(next.clone()) {
            return Err(BLOCKED.into());
        }
        let upgrade = url.scheme() == "http"
            && next.scheme() == "https"
            && url.host() == next.host()
            && url.port().is_none()
            && next.port().is_none();
        if url.origin() != next.origin()
            && !upgrade
            && !confirm(
                &url.origin().ascii_serialization(),
                &next.origin().ascii_serialization(),
            )
        {
            return Err(BLOCKED.into());
        }
        url = next;
    }
}

/// Like load(), except an interactive caller can approve a provider's new
/// origin at login. Return the effective source for subsequent streams/guide.
pub fn load_interactive(
    source: Source,
    confirm: impl FnMut(&str, &str) -> bool,
) -> Result<(Source, Catalog), String> {
    load_interactive_progress(source, confirm, |_| true)
}

/// Returning false from the observer prevents the next batch from starting.
pub fn load_interactive_progress(
    mut source: Source,
    confirm: impl FnMut(&str, &str) -> bool,
    progress: impl FnMut(CatalogStep) -> bool,
) -> Result<(Source, Catalog), String> {
    if !matches!(source, Source::Xtream { .. }) {
        return load(&source).map(|catalog| (source, catalog));
    }
    let initial = xtream::login_url(&source)?;
    let http = client_with(reqwest::redirect::Policy::none())?;
    let (api, account) = sign_in(
        initial.clone(),
        |url| {
            let response = http.get(url.clone()).send().map_err(connection_error)?;
            if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or(BLOCKED)?;
                return Ok(Response::Redirect(location.to_owned()));
            }
            response_bytes(response, MAX_LIST).map(|(_, data)| Response::Account(data))
        },
        confirm,
    )
    .map_err(|e| format!("Vérification du compte impossible. {e}"))?;
    if initial != api {
        let mut base = api.clone();
        base.set_query(None);
        base.path_segments_mut().map_err(|_| BLOCKED)?.pop();
        if let Source::Xtream { server, .. } = &mut source {
            *server = base.as_str().trim_end_matches('/').to_owned();
        }
    }
    let mut account = Some(account);
    let other = client()?;
    let cat = xtream::catalog_progress(
        &source,
        false,
        |url| {
            if let Some(data) = account.take() {
                if url != api.as_str() {
                    return Err(BLOCKED.into());
                }
                return Ok((url.to_owned(), data));
            }
            fetch(&other, url, MAX_LIST)
        },
        progress,
    )?;
    Ok((source, cat))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn first() -> Url {
        Url::parse("https://a.invalid/base/player_api.php?username=test&password=example").unwrap()
    }
    #[test]
    fn permission_precedes_credentials_and_the_prompt_receives_only_origins() {
        for allow in [true, false] {
            let mut requests = 0;
            let mut prompts = 0;
            let result = sign_in(
                first(),
                |url| {
                    requests += 1;
                    if requests == 1 {
                        return Ok(Response::Redirect(
                            "https://b.invalid:88/tv/player_api.php".into(),
                        ));
                    }
                    assert!(allow);
                    assert_eq!(url.query(), first().query());
                    Ok(Response::Account(vec![]))
                },
                |a, b| {
                    prompts += 1;
                    assert_eq!((a, b), ("https://a.invalid", "https://b.invalid:88"));
                    allow
                },
            );
            assert_eq!(prompts, 1);
            assert_eq!(requests, if allow { 2 } else { 1 });
            assert_eq!(result.is_ok(), allow);
        }
    }
    #[test]
    fn unsafe_or_looping_login_never_prompts() {
        for location in [
            "http://a.invalid/player_api.php",
            "https://u@b.invalid/player_api.php",
            "/player_api.php?username=test&username=test",
            "/player_api.php?username=test&password=other",
            "/player_api.php?username=test&password=example&action=epg",
            "/player_api.php#x",
            "/a%2fb/player_api.php",
            "/a%5Cb/player_api.php",
            "/other.php",
            "/base/player_api.php",
        ] {
            let err = sign_in(
                first(),
                |_| Ok(Response::Redirect(location.into())),
                |_, _| panic!(),
            )
            .unwrap_err();
            assert_eq!(err, BLOCKED);
        }
    }
    #[test]
    fn bounded_redirects_and_unchanged_query_after_upgrade() {
        let mut start = first();
        start.set_scheme("http").unwrap();
        let mut n = 0;
        let err = sign_in(
            start,
            |url| {
                n += 1;
                assert_eq!(url.query(), first().query());
                Ok(Response::Redirect(format!(
                    "https://a.invalid/{n}/player_api.php?password=example&username=test"
                )))
            },
            |_, _| panic!(),
        )
        .unwrap_err();
        assert_eq!((err.as_str(), n), (BLOCKED, 5));
    }
}
