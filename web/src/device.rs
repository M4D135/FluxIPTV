//! Browser graphics presets. Unknown TV capabilities always pick the cheaper path.
use super::*;
use js_sys::Reflect;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Computer,
    Tv,
    AndroidTv,
}
fn platform(search: &str, agent: &str) -> Kind {
    let a = agent.to_ascii_lowercase().replace([' ', '-'], "");
    let asked = url::form_urlencoded::parse(search.trim_start_matches('?').as_bytes())
        .any(|(k, v)| k == "platform" && v == "androidtv");
    if asked
        || ["androidtv", "googletv", "bravia", "mitv"]
            .iter()
            .any(|key| a.contains(key))
        || agent
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|x| x.len() > 3 && x.starts_with("AFT"))
    {
        Kind::AndroidTv
    } else if ["smarttv", "hbbtv", "tizen", "webos", "web0s", "crkey"]
        .iter()
        .any(|key| a.contains(key))
    {
        Kind::Tv
    } else {
        Kind::Computer
    }
}
fn automatic(tv: bool, memory: f64, cores: f64, ms: f64) -> &'static str {
    if !tv || ms > 0. && ms <= 12. && memory >= 4. && cores >= 6. {
        "quality"
    } else if ms > 0. && ms <= 24. && memory >= 2. && cores >= 4. {
        "balanced"
    } else {
        "fluid"
    }
}
fn probe() -> f64 {
    let start = broadcast::clock();
    let mut n = 7u64;
    let mut values: Vec<_> = (0..20000)
        .map(|_| {
            n = n * 16807 % 2147483647;
            n
        })
        .collect();
    values.sort_unstable();
    let mut names: Vec<_> = values[..3000]
        .iter()
        .map(|n| format!("Titre {n:x}"))
        .collect();
    names.sort_unstable();
    std::hint::black_box(&names);
    (broadcast::clock() - start) * 1000.
}
thread_local! {
    static AUTO:(bool,&'static str)={
        let nav=window().navigator();
        let kind=platform(&window().location().search().unwrap_or_default(),&nav.user_agent().unwrap_or_default());
        let tv=kind!=Kind::Computer;
        let prop=|s:&str|Reflect::get(&nav,&s.into()).ok().and_then(|v|v.as_f64()).unwrap_or_default();
        let speed=if tv {(probe().min(probe())*10.).round()/10.}else{0.};
        (tv,automatic(tv,prop("deviceMemory"),prop("hardwareConcurrency"),speed))
    };
}
pub fn tv() -> bool {
    AUTO.with(|a| a.0)
}
fn choice(p: &Appearance) -> &str {
    if p.fluid {
        "fluid"
    } else {
        match p.graphics.as_str() {
            "balanced" => "balanced",
            "quality" => "quality",
            _ => AUTO.with(|a| a.1),
        }
    }
}
pub fn name(p: &Appearance) -> &str {
    choice(p)
}
pub fn apply(p: &mut Appearance, desired: &str) -> bool {
    p.graphics = desired.into();
    p.fluid = desired == "fluid";
    let fluid = choice(p) == "fluid";
    p.glass = !fluid;
    if tv() && fluid {
        p.delay = 0
    }
    fluid
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn television_identification_includes_old_smart_browsers() {
        assert_eq!(
            platform("?platform=androidtv", "Android 9"),
            Kind::AndroidTv
        );
        for agent in [
            "Android TV",
            "SHIELD Android TV",
            "Google-TV",
            "AFTM",
            "MiTV",
        ] {
            assert_eq!(platform("", agent), Kind::AndroidTv)
        }
        for agent in [
            "SMART-TV Tizen",
            "Web0S; Linux/SmartTV",
            "HbbTV/1.1",
            "CrKey",
        ] {
            assert_eq!(platform("", agent), Kind::Tv)
        }
        assert_eq!(
            platform("?platform=webos", "Windows Electron"),
            Kind::Computer
        );
        assert_eq!(platform("", "Android 12 Mobile"), Kind::Computer);
    }
    #[test]
    fn presets_require_known_cores_memory_and_speed_on_tv() {
        assert_eq!(automatic(false, 1., 2., 80.), "quality");
        for (r, c, t) in [
            (0., 0., 3.),
            (8., 8., 0.),
            (8., 8., f64::NAN),
            (1., 8., 4.),
            (2., 4., 25.),
        ] {
            assert_eq!(automatic(true, r, c, t), "fluid")
        }
        for (r, c, t) in [(3., 8., 5.), (2., 4., 24.), (8., 4., 5.), (4., 8., 13.)] {
            assert_eq!(automatic(true, r, c, t), "balanced")
        }
        assert_eq!(automatic(true, 4., 6., 12.), "quality");
    }
}
