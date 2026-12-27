use super::*;
pub(super) use dock_core::online::{query, Query, ResultSet};
use serde_json::Value;
pub(super) fn run(q: Query, cancelled: Arc<AtomicBool>) -> Result<ResultSet, String> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .user_agent(concat!("DockIPTV/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Recherche indisponible")?;
    let key = if q.tmdb {
        storage::read_tmdb().unwrap_or_default()
    } else {
        String::new()
    };
    let start = Instant::now();
    let mut answered = false;
    let result = query(q, &key, |url| {
        if cancelled.load(Ordering::Acquire) || start.elapsed() >= Duration::from_secs(18) {
            return Value::Null;
        }
        let Ok(res) = client.get(url).send() else {
            return Value::Null;
        };
        if !res.status().is_success() {
            return Value::Null;
        }
        let Ok(doc) = serde_json::from_reader(res.take(4 * 1024 * 1024)) else {
            return Value::Null;
        };
        answered = true;
        doc
    })?;
    if !answered {
        return Err("Services de recherche indisponibles.".into());
    }
    Ok(result)
}
