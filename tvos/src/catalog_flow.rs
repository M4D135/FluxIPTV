//! Keep network, parsing, compression and disk I/O off the UI thread.
//! Only the final rename is performed on the UI to serialize it with forgetting.
use super::*;
use catalog_cache::{Cache, Origin, Staged};
use std::collections::HashMap;
#[derive(Default)]
pub struct Storage {
    reports: Option<Receiver<[usize; 4]>>,
    pub counts: Option<[usize; 4]>,
    writes: HashMap<String, Receiver<Option<Staged>>>,
    background: Option<Receiver<Reply>>,
    origin: Option<Origin>,
    saved: i64,
    allowed: i64,
    failed: bool,
}
impl Storage {
    pub fn take_counts(&mut self) -> bool {
        if let Some(counts) = self.reports.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.counts = Some(counts);
            self.reports = None;
            return true;
        }
        false
    }
    pub fn reset(&mut self) {
        self.reports = None;
        self.counts = None;
        self.background = None;
        self.origin = None;
        self.saved = 0;
        self.failed = false;
    }
    pub fn update(&mut self, origin: Origin, saved: i64) {
        self.saved = saved;
        self.origin = Some(origin);
        self.allowed = now() + if origin == Origin::Offline { 900 } else { 1 };
    }
    pub fn caption(&self) -> String {
        let text = match self.origin {
            Some(Origin::Offline) => "Serveur indisponible. Dernière liste conservée.",
            Some(Origin::Kept) => "Liste rouverte depuis cette Apple TV.",
            Some(Origin::Provider) => "Liste reçue du fournisseur.",
            None => {
                "Une copie locale chiffrée permet de rouvrir les sources mémorisées hors connexion."
            }
        };
        if self.failed {
            return format!("{text} Écriture locale impossible.");
        }
        if self.saved <= 0 {
            return text.into();
        }
        let age = now().saturating_sub(self.saved).max(0);
        format!(
            "{text}    ·    Reçue il y a {} h {} min",
            age / 3600,
            age / 60 % 60
        )
    }
    pub fn cancel(&mut self, id: &str) {
        self.writes.remove(id);
    }
    pub fn queue(&mut self, id: String, cache: Cache, catalog: Arc<Catalog>) {
        let saved = self.saved;
        let (tx, rx) = channel();
        self.writes.insert(id, rx);
        std::thread::spawn(move || {
            let _ = tx.send(cache.stage(&catalog, saved));
        });
    }
}
impl Tv {
    pub fn load(&mut self, entry: vault::Saved) {
        let request = self.request_list(entry, false, true);
        self.busy("Chargement de la liste…", request);
    }
    pub fn refresh(&mut self, entry: vault::Saved) {
        let request = self.request_list(entry, true, true);
        self.busy("Actualisation de la liste…", request);
    }
    fn request_list(
        &mut self,
        mut entry: vault::Saved,
        force: bool,
        use_cache: bool,
    ) -> Receiver<Reply> {
        let source_id = entry.source.id();
        if let Some(previous) = self
            .sources
            .entries
            .iter()
            .find(|r| r.source.id() == source_id)
        {
            entry.legacy = previous.legacy.clone();
        }
        let references = entry
            .legacy
            .as_ref()
            .map(|_| self.library.references())
            .unwrap_or_default();

        let frequency = self.library.settings.catalog_frequency;
        let cache = if self.save_source && use_cache {
            entry.cache()
        } else {
            None
        };
        // Each foreground load has a distinct receiver. A cancelled
        // worker cannot update the counter of a later request.
        let reports = use_cache.then(|| {
            let (tx, rx) = channel();
            self.storage.reports = Some(rx);
            self.storage.counts = None;
            tx
        });
        task(move || {
            let result = catalog_cache::load(cache.as_ref(), frequency, force, now(), || {
                dock_core::load(&entry.source)
            })
            .map(|list| {
                let c = &list.catalog;
                let index = Index::from_catalog(c, &source_id);
                if let Some(tx) = reports {
                    let _ = tx.send(index.kind_count);
                }
                let ids = entry
                    .legacy
                    .as_deref()
                    .map(|scope| migrated_ids(scope, &source_id, &c.items, &references))
                    .unwrap_or_default();

                Box::new((list, index, ids))
            });
            Reply::Loaded(entry, source_id, result)
        })
    }
    pub fn cache_tick(&mut self) {
        let store = &mut self.storage;
        store.writes.retain(|id, rx| {
            if !self.sources.entries.iter().any(|e| e.source.id() == *id) {
                return false;
            }
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Ok(Some(stage)) => {
                    if stage.commit().is_err() && *id == self.source_id {
                        store.failed = true;
                    }
                }
                _ if *id == self.source_id => store.failed = true,
                _ => {}
            }
            false
        });
        #[cfg(target_abi = "sim")]
        if arg("--test-cache-session")
            && self.pending.is_none()
            && store.writes.is_empty()
            && !self.recorded
        {
            self.recorded = true;
            if arg("--seed") {
                assert!(!store.failed);
                eprintln!("PASS source éphémère au trousseau et catalogue chiffré sur disque");
            } else if !arg("--forget") {
                assert_eq!(
                    store.origin,
                    Some(if arg("--outage") {
                        Origin::Offline
                    } else {
                        Origin::Kept
                    })
                );
                assert_eq!(self.catalog.items.len(), 31);
                eprintln!("PASS relance à froid, 31 éléments, mode {:?}", store.origin);
                self.switch(16);
            }
            return;
        }
        if self.desk.screen != Panel::Home
            || self.pending.is_some()
            || self.player.is_some()
            || self.cinema.waiting
            || store.saved <= 0
            || self.source.is_none()
        {
            return;
        }
        if let Some(rx) = &store.background {
            match rx.try_recv() {
                Ok(result @ Reply::Loaded(_, _, Ok(_))) => {
                    self.result(result);
                    return;
                }
                Err(TryRecvError::Empty) => return,
                _ => {
                    store.background = None;
                    store.allowed = now() + 900;
                    store.origin = Some(Origin::Offline);
                    return;
                }
            }
        }
        let current = now();
        if current < store.allowed
            || !self
                .library
                .settings
                .catalog_frequency
                .due(store.saved, current, false)
            || !self.save_source
        {
            return;
        }
        if let Some(entry) = self
            .sources
            .active()
            .filter(|x| x.source.id() == self.source_id)
        {
            self.storage.background = Some(self.request_list(entry.clone(), true, false));
        }
    }
    #[cfg(target_abi = "sim")]
    pub fn test_cache_session(&mut self) {
        vault::isolated_bundle();
        self.sources = vault::Directory::load();
        if arg("--seed") {
            let local = std::env::temp_dir().join("unavailable-synthetic-playlist.m3u");
            assert!(!local.exists());
            let saved = vault::Saved::new(
                "Démonstration locale".into(),
                Source::Playlist(local.to_string_lossy().to_string()),
                None,
            );
            assert!(self.sources.upsert(saved, None));
            let row = self.sources.active().unwrap();
            self.storage.update(Origin::Provider, now());
            self.storage
                .queue(row.source.id(), row.cache().unwrap(), self.catalog.clone());
            return;
        }
        let row = self.sources.active().unwrap().clone();
        if arg("--forget") {
            let cache = row.cache().unwrap();
            assert!(self.sources.forget(0));
            assert!(vault::Directory::load().entries.is_empty());
            assert!(
                catalog_cache::load(Some(&cache), Default::default(), false, now(), || Err(
                    "offline".into()
                ))
                .is_err()
            );
            eprintln!("PASS suppression vérifiée sur le disque et dans le trousseau");
        } else if arg("--outage") {
            self.refresh(row);
        } else {
            self.load(row);
        }
    }
    pub fn test_cache(&mut self) {
        let dir = std::env::temp_dir().join("docktv-catalog-smoke");
        let source = Source::Playlist("demo".into());
        let cache = Cache::new(&dir, &source, &catalog_cache::key().unwrap()).unwrap();
        let current = now();
        cache
            .stage(&self.catalog, current)
            .unwrap()
            .commit()
            .unwrap();
        let kept =
            catalog_cache::load(Some(&cache), Default::default(), false, current + 2, || {
                panic!("Provider called on warm start")
            })
            .unwrap();
        assert_eq!(kept.origin, Origin::Kept);
        assert_eq!(kept.catalog.items.len(), self.catalog.items.len());
        let backup =
            catalog_cache::load(Some(&cache), Default::default(), true, current + 3, || {
                Err("offline".into())
            })
            .unwrap();
        assert_eq!(backup.origin, Origin::Offline);
        cache.remove();
        assert!(
            catalog_cache::load(Some(&cache), Default::default(), true, current + 3, || Err(
                "offline".into()
            ))
            .is_err()
        );
        let _ = std::fs::remove_dir(dir);
        self.storage.update(backup.origin, current);
        self.source = Some(source);
        self.switch(16);
        assert!(!self.control(248).is_null());
        self.select(248);
        assert_eq!(
            self.library.settings.catalog_frequency,
            catalog_cache::Frequency::ThreeDays
        );
        self.select(247);
        self.select(245);
        assert_eq!(
            self.library.settings.catalog_frequency,
            catalog_cache::Frequency::ThreeDays
        );
        eprintln!(
            "PASS lecture locale de {} éléments, panne, oubli et fréquence de trois jours",
            kept.catalog.items.len()
        );
    }
}
