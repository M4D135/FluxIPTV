//! Android's system WebView is only a local renderer. All user input stays in
//! NativeActivity. Do not enable script, file reads, cookies or HTTP loading.
use super::super::scene::{Fan, Screen, UI};
use super::*;
use std::cell::Cell;
pub(super) struct Surface {
    pub view: GlobalRef,
    legacy: bool,
    pub slides: std::cell::RefCell<crate::scene::studio::Slides>,
    pub hint: std::cell::RefCell<crate::scene::KeyHint>,
    loading: crate::import::LoadingPage,
    document: crate::import::Document,
    pub(super) broken: Cell<bool>,
}
impl Surface {
    pub fn next_update(&self) -> Option<Instant> {
        self.slides
            .borrow()
            .next
            .into_iter()
            .chain(self.hint.borrow().next)
            .min()
    }
    pub fn create(env: &mut JNIEnv, ctx: &JObject, root: &JObject) -> Result<Self> {
        let view = component(env, ctx, "android/webkit/WebView")?;
        let client = vlc::load_class(env, ctx, "fr.estrasse.flux.rust.DockWebViewClient")?;
        env.register_native_methods(
            &client,
            &[jni::NativeMethod {
                name: "onRenderProcessGone".into(),
                sig: "(Landroid/webkit/WebView;Landroid/webkit/RenderProcessGoneDetail;)Z".into(),
                fn_ptr: lost as *mut _,
            }],
        )?;
        let listener = env.new_object(client, "()V", &[])?;
        env.call_method(
            &view,
            "setWebViewClient",
            "(Landroid/webkit/WebViewClient;)V",
            &[(&listener).into()],
        )?;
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
            slides: Default::default(),
            hint: Default::default(),
            loading: Default::default(),
            document: Default::default(),
            broken: Cell::new(false),
        })
    }
    fn render(&self, env: &mut JNIEnv, mut html: String) -> Result<()> {
        if self.legacy {
            html = html
                .replacen("href='style.css'", "href='tv-compat.css'", 1)
                .replacen(" tv-photo-ink' style=", "' style=", 1);
        }
        if self.document.unchanged(&html) {
            return int(env, &self.view, "setVisibility", 0);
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
pub(super) fn midnights(stamp: i64) -> [i64; 8] {
    // Use the box time zone at each midnight, including 23/25-hour days.
    let days = std::array::from_fn(|i| {
        local(stamp).map_or(0, |mut t| {
            t.tm_mday += i as i32;
            t.tm_hour = 0;
            t.tm_min = 0;
            t.tm_sec = 0;
            t.tm_isdst = -1;
            unsafe { libc::mktime(&mut t) as i64 }
        })
    });
    if days
        .windows(2)
        .all(|p| (20 * 3600..=28 * 3600).contains(&(p[1] - p[0])))
    {
        days
    } else {
        std::array::from_fn(|i| stamp.div_euclid(86400) * 86400 + (i as i64) * 86400)
    }
}
pub(super) fn day(stamp: i64) -> i64 {
    local(stamp).map_or_else(
        || stamp.div_euclid(86400),
        |tm| i64::from(tm.tm_year) * 400 + i64::from(tm.tm_yday),
    )
}
pub(super) fn guide_time(stamp: i64) -> (String, String) {
    programme_time(stamp, false)
}
pub(super) fn programme_time(stamp: i64, english: bool) -> (String, String) {
    let Some(t) = local(stamp) else {
        return ("—".into(), "—".into());
    };
    let d = if english {
        [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ]
    } else {
        [
            "Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi",
        ]
    }[t.tm_wday.clamp(0, 6) as usize];
    (
        format!("{d} {:02}/{:02}", t.tm_mday, t.tm_mon + 1),
        format!("{:02}:{:02}", t.tm_hour, t.tm_min),
    )
}
fn local_time(english: bool) -> String {
    let now = epoch() as libc::time_t;
    let mut dt = std::mem::MaybeUninit::uninit();
    unsafe {
        if libc::localtime_r(&now, dt.as_mut_ptr()).is_null() {
            return String::new();
        }
        let date = dt.assume_init();
        if english {
            let day = [
                "Sunday",
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
            ][date.tm_wday.clamp(0, 6) as usize];
            let month = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ][date.tm_mon.clamp(0, 11) as usize];
            return format!(
                "{day} {} {month}  {:02}:{:02}",
                date.tm_mday, date.tm_hour, date.tm_min
            );
        }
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
        let visible =
            !self.blocked && !web.broken.get() && (self.play.is_none() || self.grid.is_some());
        if web
            .loading
            .unchanged((visible && self.waiting.is_some()).then_some(self.loading))
        {
            int(env, &self.view.list, "setVisibility", 8)?;
            int(env, &web.view, "setVisibility", 0)?;
            return Ok(true);
        }
        if !visible {
            web.hint.replace(Default::default());
            int(env, &web.view, "setVisibility", 8)?;
            return Ok(false);
        }
        let member = &self.house.current;
        let archive = self.grid.as_ref().and_then(|g| g.archive.as_deref());
        let ui = UI {
            guide: Some((&self.guide, epoch() as i64)),
            bar: &self.bar,
            member,
            browser: archive
                .and_then(|a| a.list.as_ref())
                .unwrap_or(&self.browser),
            scope: &self.scope,
            note: &self.note,
            art: &self.art,
            group: &self.selection.group,
            folder: match self.selection.deck {
                Deck::Folder(n) if !self.browser.episodes => Some(n),
                _ => None,
            },
        };
        let text = if self.scope == "demo" {
            crate::locale::label(member.settings.language, "Catalogue local de démonstration")
                .to_string()
        } else {
            self.house
                .slot
                .map(|i| self.source_name(i))
                .unwrap_or_else(|| member.name.clone())
        };
        let english = crate::locale::english(member.settings.language);
        let time = local_time(english);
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
        let localized;
        let localized_rows;
        let screen = if self.waiting.is_some() {
            Screen::Loading(self.loading)
        } else if let Some(detail) = archive {
            if detail.list.is_none() {
                Screen::Loading(provider::GUIDE_LOADING)
            } else {
                Screen::Guide(
                    &detail.channel,
                    epoch() as i64,
                    if english {
                        |t| programme_time(t, true)
                    } else {
                        guide_time
                    },
                )
            }
        } else if let Some(grid) = &self.grid {
            Screen::Timeline(
                grid,
                if english {
                    |t| programme_time(t, true)
                } else {
                    guide_time
                },
            )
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
                _ if m.page.library().is_some() => Screen::Library(crate::scene::library::Sheet {
                    layout: m.page.library().unwrap(),
                    title: &m.title,
                    subtitle: &m.subtitle,
                    hint: &m.hint,
                    time: &time,
                    rows: &all,
                    selected: m.selected,
                    house: &self.house,
                    scan: self.scan.as_ref(),
                    preview: self.pending_backup.as_ref(),
                    preview_page: m.preview_page,
                }),
                Page::Quick => Screen::Quick(m.selected.saturating_sub(1), None),
                Page::Fan(folder) if quick.is_some() => Screen::Quick(
                    quick.unwrap_or_default(),
                    Some(Fan::new(folder, &all, m.selected)),
                ),
                Page::Dock if self.browser.catalog.items.is_empty() => {
                    Screen::Welcome(m.selected.checked_sub(1))
                }
                Page::Dock => Screen::Home(m.selected.saturating_sub(1), &text, &time, self.shelf),
                Page::Order => Screen::Order(&all, m.selected),
                Page::Facet(_) | Page::Categories | Page::Folder(_) | Page::Year | Page::Genre
                    if !self.browser.episodes =>
                {
                    Screen::Column(crate::scene::Column {
                        title: &m.title,
                        rows: &all,
                        selected: m.selected,
                        hint: &m.hint,
                        editing: matches!(m.page, Page::Categories),
                    })
                }
                Page::Fan(folder) => Screen::Fan(
                    self.menu
                        .iter()
                        .find(|m| matches!(m.page, Page::Dock))
                        .map_or(0, |m| m.selected.saturating_sub(1)),
                    &text,
                    &time,
                    Fan::new(folder, &all, m.selected),
                ),
                Page::Add => Screen::Source(self.format, sel),
                Page::Options => Screen::Options(self.format, sel, &self.options),
                Page::Studio(state) => Screen::Studio(state),
                Page::Settings => Screen::Preferences(&text, &all, m.selected),
                Page::Appearance if m.selected < 7 && !member.child => {
                    Screen::Focused(&m.title, m.selected)
                }
                Page::DockPreferences | Page::Diagnostic => Screen::Focused(&m.title, m.selected),
                Page::Graphics if m.selected < 6 => Screen::Focused(&m.title, m.selected),
                Page::Network | Page::Remote | Page::Sound if m.selected < 5 => {
                    Screen::Focused(&m.title, m.selected)
                }
                Page::Image if m.selected < 5 => Screen::Focused(&m.title, m.selected),
                Page::Versions | Page::RecoverVersion => {
                    Screen::Versions(&all, m.selected, matches!(m.page, Page::RecoverVersion))
                }
                Page::Item => Screen::Details(
                    &m.title,
                    &m.subtitle,
                    &all,
                    m.selected,
                    &m.hint,
                    self.movie
                        .as_ref()
                        .filter(|(id, _)| {
                            self.browser
                                .effective(member, &self.scope)
                                .is_some_and(|it| &it.id == id)
                        })
                        .map(|(_, info)| info),
                ),
                _ => {
                    let language = member.settings.language;
                    let known = matches!(
                        m.page,
                        Page::Appearance
                            | Page::Graphics
                            | Page::Image
                            | Page::Network
                            | Page::DockPreferences
                            | Page::Sound
                            | Page::Privacy
                            | Page::Diagnostic
                            | Page::Remote
                            | Page::Backup
                            | Page::Player
                            | Page::About
                            | Page::Filter
                    );
                    localized = if known {
                        rows.iter()
                            .map(|text| crate::locale::control(language, text))
                            .collect::<Vec<_>>()
                    } else {
                        vec![]
                    };
                    localized_rows = if known {
                        localized.iter().map(String::as_str).collect()
                    } else {
                        rows
                    };
                    Screen::Settings(
                        if known {
                            crate::locale::label(language, &m.title)
                        } else {
                            &m.title
                        },
                        &lines[1],
                        &localized_rows,
                        sel,
                        crate::locale::label(language, &m.hint),
                    )
                }
            }
        } else if let Some(channel) = self
            .parent
            .as_ref()
            .and_then(Browser::current)
            .filter(|it| it.kind == Kind::Live && !self.browser.broadcasts.is_empty())
        {
            Screen::Guide(
                channel,
                epoch() as i64,
                if english {
                    |t| programme_time(t, true)
                } else {
                    guide_time
                },
            )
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
        let before = web.next_update();
        let html = ui.document(
            screen,
            &mut web.slides.borrow_mut(),
            &mut web.hint.borrow_mut(),
        );
        if before.is_some() || web.next_update().is_some() {
            self.timer_mode();
        }
        self.show_document(env, web, html)
    }
    fn show_document(&self, env: &mut JNIEnv, web: &Surface, document: String) -> Result<bool> {
        if web.render(env, document).is_err() {
            env.exception_clear()?;
            web.broken.set(true);
            int(env, &web.view, "setVisibility", 8)?;
            return Ok(false);
        }
        int(env, &self.view.list, "setVisibility", 8)?;
        Ok(true)
    }
}

// The renderer is disposable. Android invokes this callback on its UI looper.
// The activity clears its handle before teardown. Never recreate the activity
// or submit a second import when WebView dies, even during the first layout.
unsafe extern "system" fn lost(
    mut env: JNIEnv,
    _client: JObject,
    view: JObject,
    _detail: JObject,
) -> jni::sys::jboolean {
    let result = env.with_local_frame(128, |env| -> Result<()> {
        let ctx = env
            .call_method(&view, "getContext", "()Landroid/content/Context;", &[])?
            .l()?;
        let handle = env.get_field(&ctx, "dockHandle", "J")?.j()?;
        if handle == 0 {
            return Ok(());
        }
        let activity = handle as *mut ANativeActivity;
        if (*activity).instance.is_null() {
            return Ok(());
        }
        let app = &mut *(*activity).instance.cast::<App>();
        let Some(surface) = &app.view.web else {
            return Ok(());
        };
        if !env.is_same_object(&app.view.activity, &ctx)?
            || !env.is_same_object(&surface.view, &view)?
        {
            return Ok(());
        }
        app.view.web = None;
        env.call_method(
            &app.view.surfaces.root,
            "removeView",
            "(Landroid/view/View;)V",
            &[(&view).into()],
        )?;
        env.call_method(&view, "destroy", "()V", &[])?;
        app.note = "Android a interrompu l’affichage.".into();
        app.draw(env)
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    jni::sys::JNI_TRUE
}
