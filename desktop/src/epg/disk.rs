//! Optional encrypted snapshot for a remembered account. Only the last
//! successful schedule is durable. Retries and connection errors stay local.
use super::*;
use std::sync::Arc;

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    title: String,
    guide_id: String,
    zone: String,
    schedule: Schedule,
}

type Snapshot = HashMap<String, Entry>;
type File = Arc<storage::GuideFile>;

fn restore(
    mut saved: Snapshot,
    catalog: &Catalog,
    rows: &mut HashMap<String, Schedule>,
    time: i64,
) {
    for it in catalog.items.iter().filter(|it| it.kind == Kind::Live) {
        if saved.is_empty() {
            break;
        }
        let Some(mut item) = saved.remove(&it.id) else {
            continue;
        };
        // The permitted simulcasts are profile-specific and may change
        // between sessions. A source-wide snapshot cannot validate them.
        if dock_core::national_station(it).is_some()
            || item.title != it.title
            || item.guide_id != it.guide_id
            || item.zone != it.schedule_zone()
        {
            continue;
        }
        let row = &mut item.schedule;
        if row.retry < time - 86400 || row.retry > time + 14400 || row.failed {
            continue;
        }
        row.used = time;
        rows.entry(it.id.clone()).or_insert(item.schedule);
    }
}

fn snapshot(catalog: &Catalog, rows: &HashMap<String, Schedule>) -> Snapshot {
    let mut list = Vec::new();
    for it in catalog.items.iter().filter(|it| it.kind == Kind::Live) {
        if let Some(row) = rows
            .get(&it.id)
            .filter(|s| !s.failed && dock_core::national_station(it).is_none())
        {
            list.push((it, row));
        }
    }
    list.sort_unstable_by_key(|(_, r)| std::cmp::Reverse(r.used));
    let mut out = Snapshot::new();
    let mut budget = 4_000_000usize;
    for (it, row) in list.into_iter().take(MAX_CHANNELS) {
        let bytes = row
            .rows
            .iter()
            .map(|p| 128 + p.title.len() + p.category.len() + p.description.len())
            .sum::<usize>();
        let Some(left) = budget.checked_sub(bytes) else {
            continue;
        };
        budget = left;
        out.insert(
            it.id.clone(),
            Entry {
                title: it.title.clone(),
                guide_id: it.guide_id.clone(),
                zone: it.schedule_zone().to_owned(),
                schedule: row.clone(),
            },
        );
    }
    out
}

#[derive(Default)]
pub(super) struct Cache {
    started: bool,
    wait_until: i64,
    file: Option<File>,
    read: Pending<(File, Snapshot)>,
    write: Pending<()>,
    pub(super) changed: bool,
    next_save: i64,
}

impl Cache {
    pub fn reading(&self, time: i64) -> bool {
        time < self.wait_until && self.read.is_some()
    }

    pub fn sync(
        &mut self,
        ctx: &Context,
        id: &str,
        catalog: &Catalog,
        rows: &mut HashMap<String, Schedule>,
        time: i64,
    ) {
        if !self.started {
            self.started = true;
            // A slow vault must not hold up the provider indefinitely.
            self.wait_until = time + 2;
            ctx.request_repaint_after(Duration::from_secs(2));
            let id = id.to_owned();
            self.read = Some(task(ctx, move || {
                let file = Arc::new(storage::GuideFile::unlock_for(id)?);
                let stored = file.read();
                Ok((file, stored))
            }));
        }
        if let Some(Ok((file, saved))) = finished(&mut self.read) {
            self.file = Some(file);
            restore(saved, catalog, rows, time);
        }
        let _ = finished(&mut self.write);
        if !self.changed || self.write.is_some() {
            return;
        }
        let Some(file) = self.file.clone() else {
            return;
        };
        if time < self.next_save {
            ctx.request_repaint_after(Duration::from_secs((self.next_save - time) as u64));
            return;
        }
        self.changed = false;
        self.next_save = time + 5;
        let saved = snapshot(catalog, rows);
        self.write = Some(task(ctx, move || file.write(&saved)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_programmes_keep_their_expiry_and_never_follow_reassigned_numbers() {
        let mut c = Catalog {
            items: vec![Item {
                id: "ch:1".into(),
                title: "Canal".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut loaded = HashMap::from([(
            "ch:1".into(),
            Schedule {
                retry: 45,
                used: 10,
                rows: vec![Programme {
                    start: 10,
                    end: 100,
                    title: "Info".into(),
                    ..Default::default()
                }],
                failed: false,
            },
        )]);
        let mut restored = HashMap::new();
        restore(snapshot(&c, &loaded), &c, &mut restored, 95);
        assert_eq!(restored["ch:1"].retry, 45);
        assert_eq!(restored["ch:1"].rows[0].title, "Info");
        restored.clear();
        let data = snapshot(&c, &loaded);
        c.items[0].title = "Autre chaîne".into();
        restore(data, &c, &mut restored, 95);
        assert!(restored.is_empty());
        restore(snapshot(&c, &loaded), &c, &mut restored, 86500);
        assert!(restored.is_empty());
        loaded.get_mut("ch:1").unwrap().failed = true;
        assert!(snapshot(&c, &loaded).is_empty());
    }
}
