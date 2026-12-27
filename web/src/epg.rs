//! Programme grid shared by Direct, the player's guide and programme search.
use super::*;

const PAGE: usize = 9;
const HOUR: i64 = 3600;
const WINDOWS: [i64; 4] = [HOUR * 2, HOUR, 20 * 60, 4 * 60];
const DAYS: [&str; 7] = [
    "dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
];

const FAILED: &str = "Guide de cette chaîne indisponible.";
const LIMITED: &str = "Le fournisseur limite les requêtes. Réessayez dans quelques instants.";
const UNKNOWN: &str = "Programme non communiqué";

#[derive(Default)]
pub struct Limit {
    until: i64,
    delay: i64,
}
impl Limit {
    pub fn blocked(&self, ms: i64) -> bool {
        ms < self.until
    }
    pub fn throttle(&mut self, ms: i64) {
        // Several workers may receive a refusal in the same batch.
        if self.blocked(ms) {
            return;
        }
        self.delay = (self.delay * 2).clamp(20_000, 160_000);
        self.until = ms + self.delay;
    }
    fn success(&mut self, ms: i64) {
        if !self.blocked(ms) {
            self.delay = 0;
        }
    }
}

// A simulcast can supply its schedule only. The original catalogue item
// remains the sole source of URLs, channel numbers and catch-up rights.
pub struct Schedule {
    events: Vec<Programme>,
    variant: Option<usize>,
}
impl Schedule {
    fn original(events: Vec<Programme>) -> Self {
        Self {
            events,
            variant: None,
        }
    }
}

pub async fn read_channel(
    source: &Source,
    index: usize,
    item: &Item,
    task: &AbortController,
) -> Result<Schedule, String> {
    let events = provider::epg(source, item, task).await?;
    if !events.is_empty() || task.signal().aborted() || !matches!(source, Source::Xtream { .. }) {
        return Ok(Schedule::original(events));
    }
    let candidates = APP.with_borrow(|a| {
        if a.guide_limit.blocked(now()) || !a.visible(index) || a.list.items[index].id != item.id {
            return Vec::new();
        }
        dock_core::guide_variants(&a.list.items, item, |other| {
            a.me()
                .allows(&reference(a.alias(), other), a.alias(), &other.group)
        })
    });
    for other in candidates {
        if task.signal().aborted() {
            break;
        }
        let variant = APP.with_borrow(|a| {
            if a.guide_limit.blocked(now())
                || !a.visible(index)
                || a.list.items[index].id != item.id
            {
                return None;
            }
            a.list
                .items
                .iter()
                .position(|row| row.id == other.id)
                .filter(|&n| a.visible(n))
        });
        let Some(n) = variant else {
            break;
        };
        let events = provider::epg(source, &other, task).await?;
        if !events.is_empty() {
            return Ok(Schedule {
                events,
                variant: Some(n),
            });
        }
    }
    Ok(Schedule::original(events))
}

pub fn now_next(events: &[Programme], at: i64) -> (Option<&Programme>, Option<&Programme>) {
    let current = events.iter().find(|p| p.start <= at && at < p.end);
    let next_start = current.map_or(at, |p| p.end);
    // Channels sometimes start the next slot before the previous ends.
    // Keep the first slot on air, then show the unexpired part of the next
    // one, exactly as window_cells does. Ignore fully covered repeats.
    let next = events.iter().find(|p| p.end > next_start);
    (current, next)
}

fn watch_delay(events: &[Programme], ms: i64) -> i64 {
    let (current, next) = now_next(events, ms / 1000);
    let boundary = current.map(|p| p.end).or_else(|| next.map(|p| p.start));
    boundary.map_or(900_000, |t| {
        t.saturating_mul(1000)
            .saturating_sub(ms)
            .saturating_add(2000)
            .clamp(30_000, 3_600_000)
    })
}

#[derive(Default)]
pub struct Listing {
    fetched: i64,
    variant: Option<usize>,
    watch_at: i64,
    retry: i64,
    failed: bool,
    pub events: Vec<Programme>,
}
impl Listing {
    fn due(&self, ms: i64) -> bool {
        let ttl = if self.failed {
            20_000
        } else if self.events.is_empty() {
            1_800_000
        } else {
            3_600_000
        };
        ms < self.fetched || ms - self.fetched >= ttl
    }
    fn receive(&mut self, result: Result<Vec<Programme>, String>, limit: &mut Limit, ms: i64) {
        self.fetched = ms;
        self.failed = result.is_err();
        match result {
            Ok(events) => {
                self.retry = 0;
                self.watch_at = ms.saturating_add(watch_delay(&events, ms));
                self.events = events;
                limit.success(ms);
            }
            Err(error) => {
                // A temporary outage must not erase a good schedule.
                self.retry = (self.retry * 2).clamp(120_000, 1_800_000);
                self.watch_at = ms.saturating_add(self.retry);
                if error.contains("HTTP 429") {
                    limit.throttle(ms);
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Grid {
    channels: Vec<usize>,
    first: usize,
    zoom: usize,
    start: i64,
    dates: [i64; 8],
    job: Option<AbortController>,
    workers: usize,
    last_wheel: i64,
    return_to: Option<usize>,
    follow_now: bool,
    earliest: Cell<i64>,
    cursor: Option<i64>,
    await_focus: Cell<Option<(usize, i64)>>,
}

fn today() -> Date {
    Date::new(&JsValue::from_f64(Date::now()))
}
fn midnight(date: &Date, delta: i32) -> Date {
    // Civil days may last 23 or 25 hours. Compute each boundary locally.
    Date::new_with_year_month_day(
        date.get_full_year(),
        date.get_month() as i32,
        date.get_date() as i32 + delta,
    )
}
fn local_date(date: &Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    )
}
fn half_hour() -> i64 {
    floor_clock(&today())
}
fn floor_clock(date: &Date) -> i64 {
    // Floor the *local* clock without constructing an ambiguous civil time
    // during the repeated hour at the end of daylight saving.
    date.get_time() as i64 / 1000
        - i64::from(date.get_minutes() % 30) * 60
        - i64::from(date.get_seconds())
}
fn window_cells(
    events: &[Programme],
    start: i64,
    span: i64,
) -> impl Iterator<Item = (usize, i64, i64)> + '_ {
    let end = start.saturating_add(span);
    let mut cursor = start;
    events
        .iter()
        .enumerate()
        .take_while(move |(_, p)| p.start < end)
        .filter_map(move |(n, p)| {
            let left = p.start.max(cursor);
            let right = p.end.min(end);
            if left >= right {
                return None;
            }
            cursor = right;
            Some((n, left - start, right - left))
        })
}
fn programme_matches(channel: &str, p: &Programme, words: &[&str], descriptions: bool) -> bool {
    if words.is_empty() {
        return true;
    }
    let title = fold(&p.title);
    let mut desc = None;
    words.iter().all(|word| {
        title.contains(word)
            || channel.contains(word)
            || descriptions
                && desc
                    .get_or_insert_with(|| fold(&p.description))
                    .contains(word)
    })
}
fn disable(k: &str, disabled: bool) {
    let _ = element(k).toggle_attribute_with_force("disabled", disabled);
}
fn focus(id: &str) {
    if let Some(node) = doc().get_element_by_id(id) {
        let _ = node.unchecked_into::<HtmlElement>().focus();
    }
}

impl Grid {
    fn span(&self) -> i64 {
        WINDOWS[self.zoom]
    }
    fn current_window(&self) -> i64 {
        let start = half_hour();
        if self.span() >= HOUR {
            start
        } else {
            let step = self.span() / 2;
            start + (now() / 1000 - start).div_euclid(step) * step
        }
    }
    fn zoom_to(&mut self, zoom: usize, at: i64) {
        self.zoom = zoom;
        let increment = (self.span() / 4).min(1800);
        let origin = self.dates[0];
        let relative = at - origin;
        self.start = (origin + relative.div_euclid(increment) * increment - increment)
            .clamp(self.earliest.get(), self.dates[7] - self.span() / 2);
        self.cursor = Some(at);
        self.follow_now = false;
    }
    fn day(&self) -> usize {
        self.dates
            .partition_point(|&d| d <= self.start)
            .saturating_sub(1)
            .min(6)
    }
    fn page(&self) -> &[usize] {
        &self.channels[self.first..(self.first + PAGE).min(self.channels.len())]
    }
    fn shift(&mut self, delta: i64) {
        self.follow_now = false;
        self.cursor = None;
        let step = self.span() / 2;
        self.start = (self.start + delta * step).clamp(self.earliest.get(), self.dates[7] - step);
    }
}

impl App {
    pub fn close_grid(&mut self) {
        cancel(&mut self.grid.job);
        shut("guide-grid");
        self.grid = Grid::default();
        element("guide-grid").set_text_content(None);
    }
    pub fn open_grid(&mut self) {
        if self.head.is_none() {
            return;
        }
        self.stop_preview();
        shut("filters");
        if shown("modal") {
            close()
        }
        self.close_grid();
        let visible = |&i: &usize| self.visible(i) && self.list.items[i].kind == Kind::Live;
        let mut channels: Vec<_> = self.matches.iter().copied().filter(visible).collect();
        if self.mode != "live"
            || channels.is_empty()
            || shown("play-dialog") && self.selected.is_some_and(|i| !channels.contains(&i))
        {
            channels = (0..self.ids.len()).filter(visible).collect();
        }
        let selected = self.selected.or(self.focused);
        let first = channels
            .iter()
            .position(|&i| Some(i) == selected)
            .unwrap_or_default()
            / PAGE
            * PAGE;
        let date = today();
        self.grid = Grid {
            first,
            channels,
            start: half_hour(),
            follow_now: true,
            dates: std::array::from_fn(|i| midnight(&date, i as i32).get_time() as i64 / 1000),
            ..Default::default()
        };
        let root = element("guide-grid");
        attr(&root, "aria-label", &tr("Guide TV"));
        let header = append(&root, "header", "");
        sign(&header, "epg-exit", "back", "Retour");
        let heading = styled(&header, "div", "guide-title", "");
        append(&heading, "h2", &tr("Guide TV"));
        with_id(&heading, "small", "epg-heading", "");
        if let Some(i) = selected.filter(|_| shown("play-dialog")) {
            styled(&header, "strong", "guide-playing", self.title(i));
        }
        let search = sign(&header, "epg-search", "search", "Rechercher dans le guide");
        append(&search, "span", &tr("Rechercher"));
        let bar = styled(&root, "div", "guide-bar", "");
        let days = styled(&bar, "div", "guide-days", "");
        with_id(&days, "div", "epg-archives", "");
        for d in 0..7 {
            let label = match d {
                0 => "Aujourd’hui",
                1 => "Demain",
                _ => DAYS[midnight(&date, d).get_day() as usize],
            };
            button(&days, &format!("epg-day-{d}"), label);
        }
        let live = button(&bar, "epg-now", "Maintenant");
        icon(&live, "live");
        sign(&bar, "epg-before", "back", "Heure précédente");
        sign(&bar, "epg-after", "next", "Heure suivante");
        with_id(&root, "div", "epg-hours", "").set_class_name("guide-hours");
        with_id(&root, "div", "epg-rows", "").set_class_name("guide-rows");
        let footer = append(&root, "footer", "");
        sign(&footer, "epg-prev", "back", "Précédente");
        with_id(&footer, "span", "epg-range", "");
        let zoom = button(&footer, "epg-zoom", "");
        attr(&zoom, "aria-keyshortcuts", "+ - 0");
        let preview = with_id(&footer, "div", "epg-preview", "");
        attr(&preview, "aria-live", "polite");
        attr(&preview, "aria-atomic", "true");
        button(&footer, "epg-retry", "Réessayer");
        sign(&footer, "epg-next", "next", "Suivante");
        popup("guide-grid");
        self.grid_page();
        self.focus_now(selected);
    }
    fn focus_now(&mut self, selected: Option<usize>) {
        let grid = &mut self.grid;
        let i = selected
            .filter(|i| grid.page().contains(i))
            .or_else(|| grid.page().first().copied());
        if let Some(i) = i {
            let at = now() / 1000;
            grid.cursor = Some(at);
            self.focus_time(i, at);
        } else {
            focus("epg-day-0");
        }
    }
    fn grid_page(&mut self) {
        cancel(&mut self.grid.job);
        self.grid.await_focus.set(None);
        let grid = &self.grid;
        let total = grid.channels.len();
        let end = grid.first + grid.page().len();
        disable("epg-prev", grid.first == 0);
        disable("epg-next", end == total);
        text(
            "epg-range",
            &format!("{} – {end} / {total}", (grid.first + 1).min(total)),
        );
        let rows = element("epg-rows");
        rows.set_text_content(None);
        if grid.page().is_empty() {
            append(&rows, "p", &tr("Aucun programme dans le guide disponible."));
        }
        for &i in grid.page() {
            let line = styled(&rows, "div", "guide-row", "");
            attr(&line, "role", "group");
            attr(&line, "aria-label", self.title(i));
            let channel = button(&line, &format!("epg-channel-{i}"), "");
            attr(&channel, "title", self.title(i));
            let initials: String = self
                .title(i)
                .split_whitespace()
                .take(2)
                .filter_map(|s| s.chars().next())
                .collect();
            let mark = styled(&channel, "span", "guide-logo", &initials.to_uppercase());
            attr(&mark, "aria-hidden", "true");
            self.channel_art(&mark, Some(i));
            append(&channel, "strong", self.title(i));
            if self.me().fav(&self.ids[i]) {
                let star = styled(&channel, "span", "guide-star", "★");
                attr(&star, "aria-label", &tr("Favoris"));
            }
            if self.selected == Some(i) {
                attr(&channel, "aria-current", "true");
            }
            with_id(&line, "div", &format!("epg-track-{i}"), "").set_class_name("guide-track");
        }
        self.ensure_guide();
        self.grid_redraw();
        if self.guide_task.is_none() {
            self.grid_fetch();
        }
    }
    pub fn reset_guide_cache(&mut self) {
        self.channel_guide.clear();
        self.guide_error = false;
        self.guide_file = None;
        self.guide_limit = Limit::default();
    }
    pub fn ensure_guide(&mut self) {
        if self.guide_task.is_some() || self.guide_limit.blocked(now()) {
            return;
        }
        let url = self.head.as_ref().and_then(|h| h.guide.clone());
        let reload = self.guide_english != (self.language() == "en")
            || self
                .guide_expires
                .map_or(!self.epg_loaded, |ts| ts <= now());
        if reload && (url.is_some() || self.guide_file.is_some()) {
            self.load_guide(url, self.guide_file.clone());
        }
    }
    pub fn channel_listing(&self, i: usize) -> Option<&Listing> {
        self.channel_guide
            .get(&i)
            .filter(|entry| entry.variant.is_none_or(|n| self.visible(n)))
    }
    pub fn watch_guide(&mut self, i: usize, ms: i64) {
        if self.selected != Some(i)
            || self.guide_task.is_some()
            || self.reading_channel.is_some()
            || self.guide_limit.blocked(ms)
            || shown("guide-grid")
            || doc().hidden()
        {
            return;
        }
        if !self.guide_error && self.guide_expires.is_some_and(|t| t <= ms) {
            self.ensure_guide();
        } else if self
            .channel_listing(i)
            .is_some_and(|entry| entry.watch_at <= ms)
            && self.guide.schedule(&self.list.items[i]).is_empty()
        {
            self.load_selected_guide(true);
        }
    }
    pub fn channel_due(&self, i: usize) -> bool {
        self.reading_channel != Some(i)
            && !self.guide_limit.blocked(now())
            && self.guide.schedule(&self.list.items[i]).is_empty()
            && self.channel_listing(i).is_none_or(|entry| entry.due(now()))
    }
    pub fn channel_failure(&self, i: usize) -> String {
        if self.guide_limit.blocked(now()) {
            return format!("{} {}", tr(FAILED), tr(LIMITED));
        }
        if self.channel_guide.get(&i).is_some_and(|entry| entry.failed) {
            return tr(FAILED);
        }
        String::new()
    }
    pub fn cache_channel(&mut self, i: usize, result: Result<Schedule, String>) {
        if self.channel_guide.len() >= 128 && !self.channel_guide.contains_key(&i) {
            if let Some(index) = self
                .channel_guide
                .iter()
                .filter(|(k, _)| Some(**k) != self.selected && !self.grid.page().contains(k))
                .min_by_key(|(_, entry)| entry.fetched)
                .map(|(&k, _)| k)
            {
                self.channel_guide.remove(&index);
            }
        }
        let entry = self.channel_guide.entry(i).or_default();
        let data = result.map(|listing| {
            entry.variant = listing.variant;
            listing.events
        });
        entry.receive(data, &mut self.guide_limit, now());
    }
    pub fn grid_fetch(&mut self) {
        // A clock tick can coincide with opening a page. Only the page
        // change itself may cancel its batch of in-flight requests.
        if self.grid.job.is_some() || !shown("guide-grid") {
            return;
        }
        let Some(source) = self
            .head
            .as_ref()
            .map(|h| h.source.clone())
            .filter(|s| matches!(s, Source::Xtream { .. }))
        else {
            return;
        };
        let mut pending = Vec::new();
        for &i in self.grid.page() {
            if self.channel_due(i) {
                if self.programmes(i).is_empty() {
                    text(&format!("epg-track-{i}"), "Chargement…");
                }
                pending.push(i);
            }
        }
        if pending.is_empty() {
            return;
        }
        let task = ctrl();
        self.grid.job = Some(task.clone());
        // The original grid limits EPG concurrency to three requests.
        self.grid.workers = pending.len().min(3);
        for batch in 0..self.grid.workers {
            let source = source.clone();
            let task = task.clone();
            let jobs: Vec<_> = pending
                .iter()
                .skip(batch)
                .step_by(3)
                .map(|&i| (i, self.list.items[i].clone()))
                .collect();
            spawn_local(async move {
                for (i, item) in jobs {
                    if task.signal().aborted() || APP.with_borrow(|a| a.guide_limit.blocked(now()))
                    {
                        break;
                    }
                    let result = read_channel(&source, i, &item, &task).await;
                    update(|a| {
                        if a.grid.job.as_ref() != Some(&task)
                            || !a.visible(i)
                            || !shown("guide-grid")
                        {
                            return;
                        }
                        a.cache_channel(i, result);
                        if a.guide_limit.blocked(now()) {
                            a.grid_redraw();
                        } else {
                            a.grid_track(i);
                            a.retry_state();
                            a.archive_days();
                        }
                    });
                }
                update(|a| {
                    if a.grid.job.as_ref() == Some(&task) {
                        a.grid.workers -= 1;
                        if a.grid.workers == 0 {
                            a.grid.job = None;
                        }
                    }
                });
            });
        }
    }
    fn retry_state(&self) {
        let xtream = self
            .head
            .as_ref()
            .is_some_and(|h| matches!(h.source, Source::Xtream { .. }));
        let missing = self
            .grid
            .page()
            .iter()
            .any(|i| self.channel_guide.get(i).is_some_and(|entry| entry.failed));
        show(
            "epg-retry",
            self.guide_task.is_none()
                && (missing || self.guide_error && !xtream || self.guide_limit.blocked(now())),
        );
        disable("epg-retry", self.guide_limit.blocked(now()));
    }
    pub fn grid_tick(&mut self) {
        if !shown("guide-grid") || doc().hidden() || shown("modal") {
            return;
        }
        let date = today();
        if self.grid.dates[0] != midnight(&date, 0).get_time() as i64 / 1000 {
            self.grid.dates =
                std::array::from_fn(|i| midnight(&date, i as i32).get_time() as i64 / 1000);
            for d in 2..7 {
                text(
                    &format!("epg-day-{d}"),
                    DAYS[midnight(&date, d).get_day() as usize],
                );
            }
        }
        self.grid.start = if self.grid.follow_now {
            self.grid.current_window()
        } else {
            self.grid.start.max(self.grid.earliest.get())
        };
        if self.grid.job.is_none() {
            self.ensure_guide();
        }
        self.grid_redraw();
        if self.guide_task.is_none() && self.grid.page().iter().any(|&i| self.channel_due(i)) {
            self.grid_fetch();
        }
    }
    fn archive_days(&self) {
        let grid = &self.grid;
        let today = grid.dates[0];
        let mut days = BTreeMap::new();
        // Keep only dates with a playable replay on the selected page. A
        // simulcast supplying the guide cannot add catch-up to this channel.
        for &i in grid.page() {
            if !self.demo() && self.list.items[i].catchup.is_none() {
                continue;
            }
            let mut last_day_end = 0;
            for p in self.programmes(i).iter().take_while(|p| p.start < today) {
                if p.start < last_day_end
                    || p.start < today - 90 * 86_400
                    || p.end > now() / 1000
                    || self.replay(i, p).is_none()
                {
                    continue;
                }
                let date = Date::new(&JsValue::from_f64(p.start as f64 * 1000.));
                let day = midnight(&date, 0).get_time() as i64 / 1000;
                let start = floor_clock(&date);
                days.entry(day)
                    .and_modify(|v: &mut i64| *v = (*v).min(start))
                    .or_insert(start);
                last_day_end = midnight(&date, 1).get_time() as i64 / 1000;
            }
        }
        grid.earliest
            .set(days.keys().next().copied().unwrap_or(today).min(grid.start));
        let archives = element("epg-archives");
        let signature = days
            .values()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let changed = archives.get_attribute("data-days").as_deref() != Some(&signature);
        if changed {
            attr(&archives, "data-days", &signature);
            archives.set_text_content(None);
        }
        let viewed = midnight(&Date::new(&JsValue::from_f64(grid.start as f64 * 1000.)), 0)
            .get_time() as i64
            / 1000;
        for (day, start) in days {
            let id = format!("epg-history-{start}");
            if changed {
                button(&archives, &id, &local_time(day, true));
            }
            pressed(&id, day == viewed);
        }
        disable("epg-before", grid.start <= grid.earliest.get());
    }
    pub fn grid_redraw(&self) {
        if !shown("guide-grid") {
            return;
        }
        let grid = &self.grid;
        for d in 0..7 {
            pressed(
                &format!("epg-day-{d}"),
                grid.start >= grid.dates[0] && grid.day() == d,
            )
        }
        self.archive_days();
        let count = grid.channels.len();
        text(
            "epg-heading",
            &format!(
                "{} · {count} {}",
                local_time(grid.start, true),
                tr(if count == 1 { "chaîne" } else { "chaînes" })
            ),
        );
        let span = grid.span();
        disable("epg-after", grid.start >= grid.dates[7] - span / 2);
        let zoom = element("epg-zoom");
        let duration = ["2 h", "1 h", "20 min", "4 min"][grid.zoom];
        text("epg-zoom", duration);
        let hint = format!("{} · {duration} (+ / −)", tr("Échelle du guide"));
        attr(&zoom, "title", &hint);
        attr(&zoom, "aria-label", &hint);
        for (id, caption) in [("epg-before", "Reculer"), ("epg-after", "Avancer")] {
            transport::caption(id, &format!("{} · {} min", tr(caption), span / 120));
        }
        let during = (0..span).contains(&(now() / 1000 - grid.start));
        pressed("epg-now", during);
        self.retry_state();
        let times = element("epg-hours");
        times.set_text_content(None);
        append(&times, "strong", &tr("Chaînes"));
        let ticks = styled(&times, "div", "guide-ticks", "");
        for k in 0..4 {
            append(
                &ticks,
                "span",
                &local_time(grid.start + k * span / 4, false),
            );
        }
        if during {
            let mark = styled(&ticks, "i", "guide-now", "");
            attr(&mark, "aria-hidden", "true");
            let _ = mark.style().set_property(
                "width",
                &format!(
                    "{}%",
                    100. * (now() / 1000 - grid.start) as f64 / span as f64
                ),
            );
        }
        for &i in grid.page() {
            self.grid_track(i)
        }
        self.update_preview();
    }
    fn update_preview(&self) {
        if let Some(active) = doc().active_element() {
            Self::preview_label(&active);
        }
    }
    pub fn preview_label(active: &Element) {
        if active.id().starts_with("epg-cell-") || active.id().starts_with("epg-channel-") {
            let caption = active.get_attribute("title").unwrap_or_default();
            if let Some(field) = doc().get_element_by_id("epg-preview") {
                if field.get_attribute("data-caption").as_deref() != Some(&caption) {
                    field.set_text_content(None);
                    attr(&field, "data-caption", &caption);
                    let (label, desc) = caption.split_once('\n').unwrap_or((&caption, ""));
                    let facts = active.get_attribute("data-facts").unwrap_or_default();
                    let title = label
                        .strip_prefix(&facts)
                        .and_then(|s| s.strip_prefix(" · "))
                        .unwrap_or(label);
                    if !facts.is_empty() {
                        append(&field, "small", &facts);
                    }
                    append(&field, "strong", title);
                    if !desc.is_empty() {
                        append(&field, "p", desc);
                    }
                }
            }
        }
    }
    fn grid_track(&self, i: usize) {
        let track = element(&format!("epg-track-{i}"));
        let held = doc()
            .active_element()
            .filter(|el| track.contains(Some(el)))
            .and_then(|el| el.get_attribute("data-start"));
        track.set_text_content(None);
        let events = self.programmes(i);
        let t = now() / 1000;
        let mut restore = format!("epg-channel-{i}");
        let span = self.grid.span();
        for (n, left, width) in window_cells(events, self.grid.start, span) {
            let p = &events[n];
            let cell = button(&track, &format!("epg-cell-{i}-{n}"), "");
            attr(&cell, "data-start", &p.start.to_string());
            attr(&cell, "data-at", &(self.grid.start + left).to_string());
            attr(
                &cell,
                "data-until",
                &(self.grid.start + left + width).to_string(),
            );
            if held.as_deref() == Some(&p.start.to_string()) {
                restore = cell.id();
            }
            let on_air = (self.grid.start + left..self.grid.start + left + width).contains(&t);
            toggle_class(&cell, "on-air", on_air);
            let elapsed = (t - self.grid.start - left).clamp(0, width);
            cell.style().set_css_text(&format!(
                "--done:{}%;left:{}%;width:max(1px,calc({}% - 2px))",
                elapsed as f64 * 100. / width as f64,
                left as f64 * 100. / span as f64,
                width as f64 * 100. / span as f64
            ));
            let clock = local_time(p.start, false);
            let mut facts = format!("{} · {clock} – {}", self.title(i), local_time(p.end, false));
            if on_air {
                attr(&cell, "aria-current", "time");
                facts.push_str(" · ");
                facts.push_str(&tr("En direct"));
            }
            attr(&cell, "data-facts", &facts);
            let mut label = format!("{facts} · {}", p.title);
            attr(&cell, "aria-label", &label);
            if !self.me().preferences.hide_spoilers && !p.description.is_empty() {
                label.push('\n');
                label.push_str(&p.description);
            }
            attr(&cell, "title", &label);
            append(&cell, "small", &clock);
            append(&cell, "span", &p.title);
        }
        if track.child_element_count() == 0 {
            append(
                &track,
                "span",
                &tr(if self.guide_task.is_some() {
                    "Chargement…"
                } else if self.guide_limit.blocked(now()) {
                    LIMITED
                } else if self.channel_guide.get(&i).is_some_and(|entry| entry.failed)
                    || self.guide_error && !self.channel_guide.contains_key(&i)
                {
                    FAILED
                } else {
                    UNKNOWN
                }),
            );
        }
        // An unsuccessful global XMLTV lookup redraws the grid before
        // launching Xtream requests. Keep the requested time until that
        // channel's events arrive, unless the viewer moved in the meantime.
        if let Some((_, at)) = self
            .grid
            .await_focus
            .get()
            .filter(|(index, _)| *index == i && !events.is_empty())
        {
            self.grid.await_focus.set(None);
            if doc()
                .active_element()
                .is_some_and(|el| el.id() == format!("epg-channel-{i}"))
            {
                self.focus_time(i, at);
            }
        }
        if held.is_some() {
            focus(&restore);
            self.update_preview();
        }
    }
    fn focus_time(&self, i: usize, at: i64) {
        let held = window_cells(self.programmes(i), self.grid.start, self.grid.span()).find(
            |(_, left, width)| {
                (self.grid.start + left..self.grid.start + left + width).contains(&at)
            },
        );
        if let Some((n, _, _)) = held {
            focus(&format!("epg-cell-{i}-{n}"));
        } else {
            focus(&format!("epg-channel-{i}"));
            if self.programmes(i).is_empty()
                && (self.grid.job.is_some() || self.guide_task.is_some())
            {
                self.grid.await_focus.set(Some((i, at)));
            }
        }
        self.update_preview();
    }
    fn turn_grid(&mut self, forward: bool) {
        let first = self.grid.first.saturating_add_signed(if forward {
            PAGE as isize
        } else {
            -(PAGE as isize)
        });
        if first != self.grid.first && first < self.grid.channels.len() {
            self.grid.first = first;
            self.grid_page();
        }
    }
    pub fn grid_wheel(&mut self, forward: bool) {
        if now() - self.grid.last_wheel > 240 {
            self.grid.last_wheel = now();
            self.turn_grid(forward);
        }
    }
    fn change_zoom(&mut self, zoom: usize) {
        let grid = &mut self.grid;
        if zoom == grid.zoom {
            return;
        }
        let live = now() / 1000;
        let focused = doc().active_element().and_then(|el| {
            let from = el.get_attribute("data-at")?.parse::<i64>().ok()?;
            let to = el.get_attribute("data-until")?.parse::<i64>().ok()?;
            Some(if (from..to).contains(&live) {
                live
            } else {
                from
            })
        });
        let start = grid.start;
        let at = focused
            .or(grid.cursor)
            .filter(|v| (start..start + grid.span()).contains(v))
            .unwrap_or(if grid.follow_now {
                live
            } else {
                start + grid.span() / 2
            });
        grid.zoom_to(zoom, at);
        self.grid_redraw();
    }
    pub fn grid_action(&mut self, id: &str) {
        let index = |prefix: &str| id.strip_prefix(prefix)?.parse::<usize>().ok();
        match id {
            "epg-open" | "epg-launch" | "epg-advanced" => self.open_grid(),
            "epg-exit" => self.close_grid(),
            "epg-zoom" => self.change_zoom((self.grid.zoom + 1) % WINDOWS.len()),
            "epg-retry" if shown("guide-grid") && !self.guide_limit.blocked(now()) => {
                if self.guide_error {
                    self.guide_expires = Some(0);
                }
                for i in self.grid.page() {
                    if let Some(entry) = self.channel_guide.get_mut(i).filter(|e| e.failed) {
                        entry.fetched = 0;
                    }
                }
                self.grid_page();
                focus("epg-now");
            }
            "epg-return" => close(),
            "epg-search" | "epg-find" => self.programme_search(),
            "epg-submit" => self.search_results(),
            "epg-prev" | "epg-next" => self.turn_grid(id == "epg-next"),
            "epg-after" | "epg-before" => {
                self.grid.shift(if id == "epg-after" { 1 } else { -1 });
                self.grid_redraw();
            }
            _ if id.starts_with("epg-history-") => {
                if let Some(start) = index("epg-history-")
                    .map(|v| v as i64)
                    .filter(|&v| v >= self.grid.earliest.get() && v < self.grid.dates[0])
                {
                    self.grid.follow_now = false;
                    self.grid.cursor = None;
                    self.grid.start = start;
                    self.grid_redraw();
                }
            }
            _ if id == "epg-now" || id.starts_with("epg-day-") => {
                let d = index("epg-day-").unwrap_or(0);
                if d >= 7 {
                    return;
                }
                self.grid.follow_now = d == 0;
                self.grid.cursor = None;
                self.grid.start = if d == 0 {
                    self.grid.current_window()
                } else {
                    self.grid.dates[d]
                };
                self.grid_redraw();
                if id == "epg-now" {
                    self.focus_now(self.selected.or(self.focused));
                }
            }
            _ if id.starts_with("epg-cell-")
                || id.starts_with("epg-result-")
                || id.starts_with("epg-replay-") =>
            {
                let mut parts = id
                    .split('-')
                    .skip(2)
                    .filter_map(|s| s.parse::<usize>().ok());
                let (Some(i), Some(n)) = (parts.next(), parts.next()) else {
                    return;
                };
                if !self.visible(i) {
                    return;
                }
                let Some(p) = self.programmes(i).get(n) else {
                    return;
                };
                if doc()
                    .get_element_by_id(id)
                    .and_then(|el| el.get_attribute("data-start"))
                    != Some(p.start.to_string())
                {
                    return;
                }
                let archive = p.end <= now() / 1000 && self.replay(i, p).is_some();
                if !id.starts_with("epg-replay-") {
                    let root = dialog(self.title(i));
                    append(&root, "h3", &p.title);
                    append(
                        &root,
                        "strong",
                        &format!(
                            "{} · {} – {}",
                            local_time(p.start, true),
                            local_time(p.start, false),
                            local_time(p.end, false)
                        ),
                    );
                    if !self.me().preferences.hide_spoilers {
                        append(
                            &root,
                            "p",
                            &if p.description.is_empty() {
                                tr("Aucune description disponible.")
                            } else {
                                p.description.clone()
                            },
                        );
                    }
                    let keys = row(&root);
                    let live = button(&keys, &format!("epg-watch-{i}"), "Regarder la chaîne");
                    live.set_class_name("primary");
                    if archive {
                        let replay = button(&keys, &format!("epg-replay-{i}-{n}"), "Revoir");
                        attr(&replay, "data-start", &p.start.to_string());
                    }
                    button(&keys, "epg-return", "Retour au guide");
                    focus(&live.id());
                    return;
                }
                if !archive {
                    return;
                }
                close();
                self.close_grid();
                self.clear_selection();
                self.selected = Some(i);
                self.play_program(n);
            }
            _ => {
                if let Some(i) = index("epg-channel-").or_else(|| index("epg-watch-")) {
                    if shown("modal") {
                        close();
                    }
                    self.close_grid();
                    self.open(i);
                }
            }
        }
    }
    fn focus_day(&self) {
        if let Ok(Some(active)) =
            element("guide-grid").query_selector(".guide-days button[aria-pressed=true]")
        {
            focus(&active.id());
        } else {
            focus("epg-day-0");
        }
    }
    pub fn epg_key(&mut self, key: &str) -> bool {
        if let Some(zoom) = match key {
            "+" | "=" => Some((self.grid.zoom + 1).min(WINDOWS.len() - 1)),
            "-" => Some(self.grid.zoom.saturating_sub(1)),
            "0" => Some(0),
            _ => None,
        } {
            self.change_zoom(zoom);
            return true;
        }
        if key == "Escape" || key == "BrowserBack" {
            self.close_grid();
            return true;
        }
        if !matches!(
            key,
            "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "PageUp" | "PageDown"
        ) {
            return false;
        }
        let Some(active) = doc().active_element() else {
            return true;
        };
        let Ok(Some(row)) = active.closest(".guide-row") else {
            if (active.id().starts_with("epg-day-") || active.id().starts_with("epg-history-"))
                && key == "ArrowDown"
            {
                let row = self.grid.return_to.take().unwrap_or_default();
                if let Some(&i) = self.grid.page().get(row) {
                    focus(&format!("epg-channel-{i}"))
                }
            } else if matches!(key, "PageUp" | "PageDown") {
                self.turn_grid(key == "PageDown")
            } else {
                events::move_focus(key)
            }
            return true;
        };
        let Some(channel) = row.first_element_child() else {
            return true;
        };
        let Some(at) = self
            .grid
            .page()
            .iter()
            .position(|i| channel.id() == format!("epg-channel-{i}"))
        else {
            return true;
        };
        let keys = row.get_elements_by_tag_name("button");
        let k = (0..keys.length())
            .position(|i| keys.item(i).is_some_and(|v| v.id() == active.id()))
            .unwrap_or_default();
        let mut dest = at;
        let mut col = k;
        self.grid.await_focus.set(None);
        let read = |key| active.get_attribute(key)?.parse::<i64>().ok();
        self.grid.cursor = if matches!(key, "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown") {
            read("data-at").zip(read("data-until")).map(|(from, to)| {
                self.grid
                    .cursor
                    .filter(|t| (from..to).contains(t))
                    .unwrap_or(from)
            })
        } else {
            None
        };
        match key {
            "PageDown" | "PageUp" => self.turn_grid(key == "PageDown"),
            "ArrowLeft" if k == 0 => {
                self.grid.return_to = Some(at);
                self.focus_day();
                return true;
            }
            "ArrowLeft" => col -= 1,
            "ArrowRight" if k + 1 < keys.length() as usize => col += 1,
            "ArrowRight" => {
                let Some(at) = read("data-until") else {
                    self.grid.shift(1);
                    self.grid_redraw();
                    return true;
                };
                let edge = self.grid.start + self.grid.span();
                if let Some(p) = self
                    .programmes(self.grid.page()[dest])
                    .iter()
                    .find(|p| p.end > edge && p.start >= at)
                {
                    let tick = self.grid.span() / 4;
                    let anchor = p.start;
                    self.grid.follow_now = false;
                    self.grid.cursor = Some(anchor);
                    let offset = (anchor - self.grid.start).div_euclid(tick);
                    self.grid.start =
                        (self.grid.start + offset * tick).min(self.grid.dates[7] - tick * 2);
                    self.grid_redraw();
                } else if at >= edge && at < self.grid.dates[7] {
                    self.grid.shift(1);
                    self.grid.cursor = Some(at);
                    self.grid_redraw();
                } else {
                    return true;
                }
            }
            "ArrowUp" if at > 0 => dest -= 1,
            "ArrowUp" if self.grid.first > 0 => {
                self.turn_grid(false);
                dest = PAGE - 1
            }
            "ArrowUp" => {
                self.focus_day();
                return true;
            }
            "ArrowDown" if at + 1 < self.grid.page().len() => dest += 1,
            "ArrowDown" if self.grid.first + PAGE < self.grid.channels.len() => {
                self.turn_grid(true);
                dest = 0
            }
            _ => {
                events::move_focus(key);
                return true;
            }
        }
        if let Some(target) = element("epg-rows")
            .children()
            .item(dest.min(self.grid.page().len().saturating_sub(1)) as u32)
        {
            if let Some((i, at)) = self.grid.page().get(dest).copied().zip(self.grid.cursor) {
                self.focus_time(i, at);
                return true;
            }
            let nodes = target.get_elements_by_tag_name("button");
            if let Some(el) = nodes.item((col as u32).min(nodes.length().saturating_sub(1))) {
                focus(&el.id());
            }
        }
        true
    }
    fn programme_search(&mut self) {
        self.ensure_guide();
        let root = dialog("Rechercher dans le guide");
        if self
            .head
            .as_ref()
            .is_some_and(|h| matches!(h.source, Source::Xtream { .. }))
        {
            append(
                &root,
                "p",
                &tr("Guide partiel des chaînes consultées sur cette source."),
            );
        }
        let query = field(&root, "epg-query", "Programme", "search", "");
        attr(
            &query,
            "placeholder",
            &tr(if self.me().preferences.hide_spoilers {
                "Titre ou chaîne"
            } else {
                "Titre, chaîne ou résumé"
            }),
        );
        let date = today();
        let line = row(&root);
        field(&line, "epg-from", "Du", "date", &local_date(&date));
        field(
            &line,
            "epg-to",
            "Au",
            "date",
            &local_date(&midnight(&date, 1)),
        );
        button(&line, "epg-submit", "Rechercher");
        with_id(&root, "div", "epg-results", "").set_class_name("stack");
        if self.guide_task.is_some() {
            text("epg-results", "Chargement…");
        }
        focus("epg-query");
    }
    pub fn refresh_query(&self) {
        if shown("modal") && doc().get_element_by_id("epg-results").is_some() {
            self.search_results();
        }
    }
    fn search_results(&self) {
        let root = element("epg-results");
        root.set_text_content(None);
        let bound = |id: &str| Date::parse(&format!("{}T00:00:00", val(id)));
        let (lo, hi) = (bound("epg-from"), bound("epg-to"));
        if !lo.is_finite() || !hi.is_finite() || lo > hi {
            text("epg-results", "Vérifiez les bornes des filtres.");
            return;
        }
        let from = lo as i64 / 1000;
        let to = midnight(&Date::new(&JsValue::from_f64(hi)), 1).get_time() as i64 / 1000;
        let needle = fold(&val("epg-query"));
        let words = needle.split_whitespace().collect::<Vec<_>>();
        let descriptions = !self.me().preferences.hide_spoilers;
        for (i, it) in self.list.items.iter().enumerate() {
            if it.kind != Kind::Live || !self.visible(i) {
                continue;
            }
            let rows = self.programmes(i);
            if rows.is_empty() {
                continue;
            }
            let channel = fold(self.title(i));
            for (n, p) in rows.iter().enumerate().take_while(|(_, p)| p.start < to) {
                if p.end > from && programme_matches(&channel, p, &words, descriptions) {
                    let b = button(
                        &root,
                        &format!("epg-result-{i}-{n}"),
                        &format!(
                            "{} · {} {} · {}",
                            self.title(i),
                            local_time(p.start, true),
                            local_time(p.start, false),
                            p.title
                        ),
                    );
                    attr(&b, "data-start", &p.start.to_string());
                    if root.child_element_count() >= 200 {
                        append(&root,"p",&tr("Affichage limité aux 200 premiers résultats. Affinez votre recherche."));
                        return;
                    }
                }
            }
        }
        if root.child_element_count() == 0 {
            text(
                "epg-results",
                if self.guide_task.is_some() {
                    "Chargement…"
                } else {
                    "Aucun programme dans le guide disponible."
                },
            );
        }
    }
}

#[test]
fn grid_clips_overlap_and_uses_half_open_intervals() {
    let rows = [
        (-60, 0),
        (-8, 60),
        (20, 30),
        (40, 120),
        (6100, 8100),
        (8200, 9000),
    ]
    .map(|(start, end)| Programme {
        start,
        end,
        ..Default::default()
    });
    assert_eq!(
        window_cells(&rows, 0, WINDOWS[0]).collect::<Vec<_>>(),
        [(1, 0, 60), (3, 60, 60), (4, 6100, 1100)]
    );
}

#[test]
fn refusal_limits_all_workers_and_preserves_a_good_schedule() {
    let mut entry = Listing::default();
    let mut limit = Limit::default();
    let rows = vec![Programme {
        title: "Journal".into(),
        ..Default::default()
    }];
    entry.receive(Ok(rows), &mut limit, 0);
    assert!(!entry.due(3_599_999));
    assert!(entry.due(3_600_000));
    entry.receive(Err("HTTP 429.".into()), &mut limit, 3_600_000);
    assert_eq!(entry.events[0].title, "Journal");
    assert!(entry.failed && !entry.due(3_619_999));
    let mut other = Listing::default();
    other.receive(Err("HTTP 429.".into()), &mut limit, 3_600_005);
    other.receive(Ok(vec![]), &mut limit, 3_600_010);
    assert!(limit.blocked(3_619_999));
    assert!(!limit.blocked(3_620_000));
    assert!(entry.due(3_620_000));
    limit.throttle(3_620_000);
    assert!(limit.blocked(3_659_999));
    assert!(!limit.blocked(3_660_000));
    limit.success(3_660_000);
    limit.throttle(3_670_000);
    assert!(!limit.blocked(3_690_000));
}

#[test]
fn an_empty_guide_is_not_a_transport_failure() {
    let mut entry = Listing::default();
    let mut limit = Limit::default();
    entry.receive(Ok(vec![]), &mut limit, 1000);
    assert!(!entry.failed);
    assert!(!entry.due(1_800_999));
    assert!(entry.due(1_801_000));
    entry.receive(Err("HTTP 502".into()), &mut limit, 1_801_000);
    assert!(entry.failed);
    assert!(!limit.blocked(1_801_000));
    assert!(entry.due(1_821_000));
}

#[test]
fn programme_search_combines_fields_and_respects_hidden_synopses() {
    let p = Programme {
        title: "L'Été d'un jour".into(),
        description: "À la découverte des paysages".into(),
        ..Default::default()
    };
    assert!(programme_matches(
        "horizon",
        &p,
        &["horizon", "ete", "paysage"],
        true
    ));
    assert!(!programme_matches(
        "horizon",
        &p,
        &["horizon", "ete", "paysage"],
        false
    ));
    assert!(programme_matches(
        "horizon",
        &p,
        &["jour", "horizon"],
        false
    ));
    assert!(!programme_matches("horizon", &p, &["jour", "absent"], true));
}

#[test]
fn watch_follows_boundaries_and_skips_overlapping_schedules() {
    let events =
        [(100, 300), (200, 230), (310, 450), (450, 10_500)].map(|(start, end)| Programme {
            start,
            end,
            ..Default::default()
        });
    let (a, b) = now_next(&events, 220);
    assert_eq!(a.unwrap().start, 100);
    assert_eq!(b.unwrap().start, 310);
    let (a, b) = now_next(&events, 300);
    assert!(a.is_none());
    assert_eq!(b.unwrap().start, 310);
    assert_eq!(watch_delay(&events, 0), 102_000);
    assert_eq!(watch_delay(&events, 220_000), 82_000);
    assert_eq!(watch_delay(&events, 299_000), 30_000);
    assert_eq!(watch_delay(&events, 450_000), 3_600_000);
    assert_eq!(watch_delay(&events, 10_500_000), 900_000);
}

#[test]
fn watch_backs_off_until_provider_recovers() {
    let mut entry = Listing::default();
    let mut limit = Limit::default();
    let mut ms = 1_000;
    for delay in [120, 240, 480, 960, 1800, 1800] {
        entry.receive(Err("HTTP 503".into()), &mut limit, ms);
        assert_eq!(entry.watch_at, ms + delay * 1000);
        ms = entry.watch_at;
    }
    entry.receive(Ok(vec![]), &mut limit, ms);
    assert_eq!(entry.retry, 0);
    assert_eq!(entry.watch_at, ms + 900_000);
}

#[test]
fn short_shows_keep_their_time_slot_across_guide_scales() {
    let events = [(0, 600), (600, 720), (720, 900), (900, 7200)].map(|(start, end)| Programme {
        start,
        end,
        ..Default::default()
    });
    let mut grid = Grid {
        dates: std::array::from_fn(|d| d as i64 * 86400),
        ..Default::default()
    };
    for zoom in [0, 1, 2, 3, 2, 1, 0] {
        grid.zoom_to(zoom, 680);
        assert!(grid.start <= 680 && grid.start + grid.span() > 680);
        let (_, left, width) = window_cells(&events, grid.start, grid.span())
            .find(|cell| cell.0 == 1)
            .unwrap();
        assert_eq!((grid.start + left, width), (600, 120));
        if zoom == 2 {
            assert_eq!(width * 10, grid.span());
        } else if zoom == 3 {
            assert_eq!(width * 2, grid.span());
        }
    }
    grid.zoom_to(2, 7 * 86400 - 1);
    grid.shift(1);
    assert_eq!(grid.start, 7 * 86400 - 600);
}

#[test]
fn overlapping_slots_keep_one_live_show_and_the_unexpired_next_show() {
    let events = [(0, 120), (60, 80), (100, 180), (180, 240)].map(|(start, end)| Programme {
        start,
        end,
        ..Default::default()
    });
    for (at, expected, next) in [(110, 0, 100), (119, 0, 100), (120, 100, 180)] {
        let (current, following) = now_next(&events, at);
        assert_eq!(current.unwrap().start, expected);
        assert_eq!(following.unwrap().start, next);
        let airing: Vec<_> = window_cells(&events, 0, 240)
            .filter(|&(_, left, width)| (left..left + width).contains(&at))
            .map(|(i, _, _)| events[i].start)
            .collect();
        assert_eq!(airing, [expected]);
    }
}
