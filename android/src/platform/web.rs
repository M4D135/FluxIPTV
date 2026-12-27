//! Android's system WebView is only a local renderer. All user input stays in
//! NativeActivity. Do not enable script, file reads, cookies or HTTP loading.
use super::super::scene::{Screen, UI};
use super::*;
use std::cell::Cell;
pub(super) struct Surface {
    pub view: GlobalRef,
    legacy: bool,
    loading: crate::import::LoadingPage,
    pub(super) broken: Cell<bool>,
}
impl Surface {
    pub fn create(env: &mut JNIEnv, ctx: &JObject, root: &JObject) -> Result<Self> {
        let view = component(env, ctx, "android/webkit/WebView")?;
        let settings = env
            .call_method(&view, "getSettings", "()Landroid/webkit/WebSettings;", &[])?
            .l()?;
        for (name, enabled) in [
            ("setJavaScriptEnabled", false),
            ("setAllowFileAccess", false),
            ("setAllowContentAccess", false),
            ("setBlockNetworkLoads", true),
            ("setDomStorageEnabled", false),
            ("setSupportZoom", false),
        ] {
            env.call_method(&settings, name, "(Z)V", &[enabled.into()])?;
        }
        let agent = JString::from(
            env.call_method(&settings, "getUserAgentString", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let agent: String = env.get_string(&agent)?.into();
        let legacy = agent
            .split("Chrome/")
            .nth(1)
            .and_then(|a| a.split('.').next())
            .and_then(|s| s.parse::<u32>().ok())
            .is_some_and(|v| v < 105);
        int(env, &settings, "setCacheMode", 2)?;
        for method in [
            "setFocusableInTouchMode",
            "setFocusable",
            "setClickable",
            "setLongClickable",
            "setVerticalScrollBarEnabled",
            "setHorizontalScrollBarEnabled",
        ] {
            env.call_method(&view, method, "(Z)V", &[false.into()])?;
        }
        int(env, &view, "setBackgroundColor", 0xff090a0cu32 as i32)?;
        int(env, &view, "setVisibility", 8)?;
        let params = frame(env, MATCH, MATCH, 17)?;
        add(env, root, &view, &params)?;
        Ok(Self {
            view,
            legacy,
            loading: Default::default(),
            broken: Cell::new(false),
        })
    }
    fn render(&self, env: &mut JNIEnv, mut html: String) -> Result<()> {
        if self.legacy {
            html = html.replacen("href='style.css'", "href='tv-compat.css'", 1);
        }
        let base = env.new_string("file:///android_asset/")?;
        let data = env.new_string(html)?;
        let mime = env.new_string("text/html")?;
        let encoding = env.new_string("UTF-8")?;
        let null = JObject::null();
        env.call_method(&self.view,"loadDataWithBaseURL","(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",&[(&base).into(),(&data).into(),(&mime).into(),(&encoding).into(),(&null).into()])?;
        int(env, &self.view, "setVisibility", 0)
    }
}
fn local(stamp: i64) -> Option<libc::tm> {
    let now = libc::time_t::try_from(stamp).ok()?;
    let mut dt = std::mem::MaybeUninit::uninit();
    unsafe {
        if libc::localtime_r(&now, dt.as_mut_ptr()).is_null() {
            None
        } else {
            Some(dt.assume_init())
        }
    }
}
pub(super) fn day(stamp: i64) -> i64 {
    local(stamp).map_or_else(
        || stamp.div_euclid(86400),
        |tm| i64::from(tm.tm_year) * 400 + i64::from(tm.tm_yday),
    )
}
fn guide_time(stamp: i64) -> (String, String) {
    let Some(t) = local(stamp) else {
        return ("—".into(), "—".into());
    };
    let d = [
        "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
    ][t.tm_wday.clamp(0, 6) as usize];
    (
        format!("{d} {:02}/{:02}", t.tm_mday, t.tm_mon + 1),
        format!("{:02}:{:02}", t.tm_hour, t.tm_min),
    )
}
fn local_time() -> String {
    let now = epoch() as libc::time_t;
    let mut dt = std::mem::MaybeUninit::uninit();
    unsafe {
        if libc::localtime_r(&now, dt.as_mut_ptr()).is_null() {
            return String::new();
        }
        let date = dt.assume_init();
        let day = [
            "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
        ][date.tm_wday.clamp(0, 6) as usize];
        let month = [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ][date.tm_mon.clamp(0, 11) as usize];
        format!(
            "{} {} {}  {:02}:{:02}",
            day, date.tm_mday, month, date.tm_hour, date.tm_min
        )
    }
}
impl App {
    pub(super) fn web_draw(
        &self,
        env: &mut JNIEnv,
        lines: &[String; WIDTH],
        selected: Option<usize>,
    ) -> Result<bool> {
        let Some(web) = self.view.web.as_ref() else {
            return Ok(false);
        };
        let visible = !(self.blocked || self.play.is_some() || web.broken.get());
        if web
            .loading
            .unchanged((visible && self.waiting.is_some()).then_some(self.loading))
        {
            int(env, &self.view.list, "setVisibility", 8)?;
            int(env, &web.view, "setVisibility", 0)?;
            return Ok(true);
        }
        if !visible {
            int(env, &web.view, "setVisibility", 8)?;
            return Ok(false);
        }
        let member = &self.house.current;
        let ui = UI {
            bar: &self.bar,
            member,
            browser: &self.browser,
            scope: &self.scope,
            note: &self.note,
            art: &self.art,
            group: &self.selection.group,
            folder: match self.selection.deck {
                Deck::Folder(n) if !self.browser.episodes => {
                    member.folders.get(n).map(|f| f.name.as_str())
                }
                _ => None,
            },
        };
        let text = if self.scope == "demo" {
            "Catalogue local de démonstration".to_string()
        } else {
            self.house
                .slot
                .map(|i| self.source_name(i))
                .unwrap_or_else(|| member.name.clone())
        };
        let time = local_time();
        let rows: Vec<&str> = lines[2..8]
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        let sel = selected.unwrap_or(2).saturating_sub(2);
        let all: Vec<&str> = self
            .menu
            .last()
            .map(|m| m.rows.iter().map(|(s, _)| s.as_str()).collect())
            .unwrap_or_default();
        let screen = if self.waiting.is_some() {
            Screen::Loading(self.loading)
        } else if let Some(editor) = &self.entry {
            Screen::Typing(&lines[0], &lines[1], editor)
        } else if let Some(m) = self.menu.last() {
            let quick = self
                .menu
                .iter()
                .rev()
                .find(|m| matches!(m.page, Page::Quick))
                .map(|m| m.selected.saturating_sub(1));
            match m.page {
                Page::Quick => Screen::Quick(m.selected.saturating_sub(1), None),
                Page::Fan(_) if quick.is_some() => {
                    Screen::Quick(quick.unwrap_or_default(), Some((&all, m.selected)))
                }
                Page::Dock if self.browser.catalog.items.is_empty() => {
                    Screen::Welcome(m.selected.checked_sub(1))
                }
                Page::Dock => Screen::Home(m.selected.saturating_sub(1), &text, &time, self.shelf),
                Page::Order => Screen::Order(&all, m.selected),
                Page::Fan(_) => Screen::Fan(
                    self.menu
                        .iter()
                        .find(|m| matches!(m.page, Page::Dock))
                        .map_or(0, |m| m.selected.saturating_sub(1)),
                    &text,
                    &time,
                    &all,
                    m.selected,
                ),
                Page::Add => Screen::Source(self.format, sel),
                Page::Settings => Screen::Preferences(&text, &all, m.selected),
                Page::Item => Screen::Details(
                    &m.title,
                    &m.subtitle,
                    &all,
                    m.selected,
                    &m.hint,
                    self.movie
                        .as_ref()
                        .filter(|(id, _)| self.browser.current().is_some_and(|it| &it.id == id))
                        .map(|(_, info)| info),
                ),
                _ => Screen::Settings(&m.title, &lines[1], &rows, sel, &m.hint),
            }
        } else if let Some(channel) = self
            .parent
            .as_ref()
            .and_then(Browser::current)
            .filter(|it| it.kind == Kind::Live && !self.browser.broadcasts.is_empty())
        {
            Screen::Guide(channel, epoch() as i64, guide_time)
        } else if let Some(series) = self.parent.as_ref().and_then(Browser::current).filter(|i| {
            i.kind == Kind::Series
                && self
                    .browser
                    .current()
                    .is_some_and(|it| it.kind == Kind::Episode)
        }) {
            Screen::Episodes(series)
        } else {
            Screen::Catalog
        };
        if web.render(env, ui.render(screen)).is_err() {
            env.exception_clear()?;
            web.broken.set(true);
            int(env, &web.view, "setVisibility", 8)?;
            return Ok(false);
        }
        int(env, &self.view.list, "setVisibility", 8)?;
        Ok(true)
    }
}
