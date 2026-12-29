//! D-pad rows are the single source of truth for both native and glass views.
use super::*;
use crate::platform::picker::Request;
use crate::storage::Class;
impl App {
    pub(super) fn library_menu(&self, m: &mut Menu) {
        use Command::*;
        let member = &self.house.current;
        let catalog = !self.root().catalog.items.is_empty();
        let adult = !member.child;
        match m.page {
            Page::Library => {
                m.head("Bibliothèque", "Menu   Sources, profils et raccourcis");
                m.open(&member.name, Page::Profiles);
                if adult {
                    m.open("Ajouter une source", Page::MediaSources)
                } else {
                    m.open("Changer de profil", Page::Profiles)
                }
                for &i in &self.bar.resume {
                    m.row(
                        format!(
                            "Reprendre · {}",
                            member.title(&self.root().catalog.items[i])
                        ),
                        Jump(i),
                    );
                }
                m.row(
                    "Tout voir",
                    if catalog {
                        AllRecent
                    } else {
                        Open(Page::Locations)
                    },
                );
                for &i in &self.bar.additions {
                    m.row(member.title(&self.root().catalog.items[i]), Jump(i));
                }
                let destination = |room| {
                    if catalog {
                        Select(room, Deck::All)
                    } else if adult {
                        Open(if member.locations.is_empty() {
                            Page::MediaSources
                        } else {
                            Page::Locations
                        })
                    } else {
                        Open(Page::Profiles)
                    }
                };
                m.open("Bibliothèque", Page::Home);
                m.row("Films", destination(2));
                m.row("Séries", destination(3));
                m.open("Dossiers", Page::Locations);
                m.row("TV", destination(1));
                m.row(
                    "Recherche",
                    if catalog {
                        Edit(Field::Search)
                    } else {
                        destination(0)
                    },
                );
                m.row("Favoris", destination(4));
                m.open("Réglages", Page::Settings);
                m.selected = if !self.bar.resume.is_empty() {
                    2
                } else if !self.bar.additions.is_empty() {
                    3
                } else if !member.locations.is_empty() {
                    m.rows.len() - 5
                } else {
                    m.rows.len() - 4
                };
            }
            Page::MediaSources if adult => {
                m.head(
                    "Ajouter une source",
                    "Choisissez un emplacement proposé par Android. Menu   Options",
                );
                m.open("Fichier ou dossier", Page::Files(Origin::Local));
                m.open("Disque USB", Page::Files(Origin::Usb));
                m.open("Réseau local", Page::Files(Origin::Network));
                m.row("Lien vidéo ou liste M3U", NewSource(1));
                m.row("Compte Xtream", NewSource(0));
                m.open("Restaurer depuis Google Drive", Page::Backup);
                m.open("Sources, profils et démo", Page::Home);
            }
            Page::Files(origin) if adult => {
                m.head(origin.label(),match origin{
                    Origin::Local=>"Choisissez un dossier ou un fichier dans le sélecteur Android.",
                    Origin::Usb=>"Branchez un disque et sélectionnez-le dans le sélecteur Android.",
                    Origin::Network=>"Choisissez un partage visible dans le sélecteur Android. Sinon, montez le partage ou utilisez un lien vidéo."
                });
                m.row("Choisir un dossier", PickTree(origin));
                m.row("Ouvrir une vidéo", PickVideo);
                m.row("Ouvrir une liste M3U", PickFile);
                m.row("Saisir une adresse vidéo ou M3U", NewSource(1));
            }
            Page::RemoveLocation if adult => {
                m.head(
                    "Retirer un dossier",
                    "Seul le raccourci disparaît. Tous les fichiers sont conservés.",
                );
                m.row("Annuler", Back);
                for (n, root) in member.locations.iter().enumerate() {
                    m.row(
                        format!("Retirer {} · {}", root.title, root.origin.label()),
                        DetachFolder(n),
                    );
                }
            }
            Page::Locations => {
                m.head("Dossiers", "OK   Ouvrir     Retour   Bibliothèque");
                if adult {
                    for (n, root) in member.locations.iter().enumerate() {
                        m.row(
                            format!(
                                "{}    ·    {}    ·    {}",
                                root.title,
                                root.class.label(),
                                root.origin.label()
                            ),
                            ScanFolder(Some(n)),
                        );
                    }
                    m.open("Ajouter une source", Page::MediaSources);
                    if !member.locations.is_empty() {
                        m.open("Retirer un dossier", Page::RemoveLocation);
                    }
                }
                m.open("Mes listes et collections", Page::Folders(None));
                if adult {
                    m.open("Sources et guide TV", Page::Sources);
                }
            }
            Page::Classify if adult => {
                if let Some(scan) = &self.scan {
                    m.head(
                        "Classer ce dossier",
                        "Les fichiers restent à leur emplacement actuel.",
                    );
                    m.row("Changer de dossier", PickTree(scan.root.origin));
                    for (i, class) in Class::ALL.into_iter().enumerate() {
                        if scan.root.class == class {
                            m.selected = i + 1;
                        }
                        m.row(
                            format!(
                                "{} {}",
                                if scan.root.class == class { "✓" } else { "" },
                                class.label()
                            ),
                            ClassifyAs(class),
                        );
                    }
                    m.row(
                        format!(
                            "{} Inclure les sous-dossiers",
                            if scan.root.recursive { "✓" } else { "□" }
                        ),
                        IncludeChildren,
                    );
                    m.row("Annuler", Back);
                    m.row("Ajouter à la bibliothèque", AttachFolder);
                }
            }
            Page::Directory if adult => {
                if let Some(scan) = &self.scan {
                    m.head(&scan.root.title, scan.root.origin.label());
                    m.subtitle = format!(
                        "{} · {} vidéos",
                        scan.root.class.label(),
                        scan.visible().count()
                    );
                    m.row("Modifier le classement", ScanFolder(None));
                    if let Some(i) = member
                        .locations
                        .iter()
                        .position(|v| v.tree == scan.root.tree)
                    {
                        m.row("Retirer de la bibliothèque", DetachFolder(i));
                    }
                    let first = m.rows.len();
                    for (i, v) in scan.visible() {
                        m.row(&v.title, LocalVideo(i));
                    }
                    if m.rows.len() > first {
                        m.selected = first
                    }
                }
            }
            Page::Backup if adult => {
                m.head("Profils et sauvegarde","Choisissez Google Drive s’il est proposé par Android. Sinon choisissez un fichier local.");
                m.open("Gérer les profils", Page::Profiles);
                m.row("Enregistrer dans Drive", Drive(true));
                m.row("Choisir une sauvegarde", Drive(false));
                m.open("Presse-papiers", Page::Clipboard);
                m.selected = if self.source.is_some() { 1 } else { 2 };
            }
            Page::Pair if adult => {
                if let Some(data) = &self.pending_backup {
                    m.head(
                        "Restaurer les profils",
                        "Les profils présents sur cet appareil sont conservés.",
                    );
                    let aliases = backup::aliases(&data.library);
                    let bind = self.source.is_some() && !aliases.is_empty();
                    m.subtitle = if bind {
                        let name = self
                            .house
                            .slot
                            .map(|i| self.source_name(i))
                            .unwrap_or_else(|| "la source active".into());
                        format!("Rattacher les titres à {name}")
                    } else if !aliases.is_empty() {
                        "Aucune source active. Ajoutez-la d’abord pour retrouver les titres.".into()
                    } else {
                        "Aucun titre à rattacher.".into()
                    };
                    m.row("Annuler", Back);
                    if bind {
                        for alias in aliases {
                            m.row(format!("Ajouter les profils · {alias}"), Pair(alias));
                        }
                    }
                    m.row("Ajouter sans rattacher les titres", Pair(String::new()));
                }
            }
            _ => m.row("Retour", Back),
        }
    }

    pub(super) fn release_unshared(&self, env: &mut JNIEnv, tree: &str) {
        if !std::iter::once(&self.house.current)
            .chain(&self.house.others)
            .any(|p| p.locations.iter().any(|r| r.tree == tree))
        {
            self.folder_permission(env, tree, false);
        }
    }

    pub(super) fn media_action(&mut self, env: &mut JNIEnv, command: Command) -> Result<()> {
        use Command::*;
        if self.house.current.child || self.blocked {
            return Ok(());
        }
        match command {
            PickTree(origin) => self.choose(env, Request::Tree(origin))?,
            ScanFolder(i) => {
                let edit = i.is_none();
                let location = match i {
                    None => self.scan.as_ref().map(|s| &s.root),
                    Some(i) => self.house.current.locations.get(i),
                };
                if let Some(root) = location.cloned() {
                    self.scan_tree(env, root, edit)?;
                }
            }
            ClassifyAs(_) | IncludeChildren => {
                if let Some(scan) = self.scan.as_mut() {
                    match command {
                        ClassifyAs(c) => scan.root.class = c,
                        _ => scan.root.recursive = !scan.root.recursive,
                    }
                    self.rebuild();
                }
            }
            DetachFolder(i) => {
                if i >= self.house.current.locations.len() {
                    return Ok(());
                }
                let root = self.house.current.locations.remove(i);
                if self.house.save(&self.dir).is_err() {
                    self.house.current.locations.insert(i, root);
                    self.note = "Impossible de retirer le dossier.".into();
                    return Ok(());
                }
                self.release_unshared(env, &root.tree);
                self.home();
                self.push(Page::Locations);
                self.note = "Dossier retiré. Les fichiers sont conservés.".into();
            }
            AttachFolder => {
                let Some(scan) = self.scan.as_ref() else {
                    return Ok(());
                };
                if scan.visible().next().is_none() {
                    self.note = "Aucune vidéo dans ce dossier. Vérifiez les sous-dossiers.".into();
                    return Ok(());
                }
                let root = scan.root.clone();
                let previous = self.house.current.locations.clone();
                if let Err(e) = root.attach(&mut self.house.current.locations) {
                    self.note = e;
                    return Ok(());
                }
                if !self.folder_permission(env, &root.tree, true) {
                    self.house.current.locations = previous;
                    self.menu.pop();
                    self.push(Page::Directory);
                    self.note =
                        "L’accès permanent est refusé. Ce dossier est ouvert pour cette session."
                            .into();
                    return Ok(());
                }
                if self.house.save(&self.dir).is_err() {
                    self.house.current.locations = previous;
                    self.release_unshared(env, &root.tree);
                    self.note = "Impossible d’enregistrer le dossier.".into();
                    return Ok(());
                }
                let scan = self.scan.take();
                self.home();
                self.scan = scan;
                self.push(Page::Locations);
                self.push(Page::Directory);
            }
            LocalVideo(index) => {
                let Some((_, v)) = self
                    .scan
                    .as_ref()
                    .and_then(|scan| scan.visible().find(|(i, _)| *i == index))
                else {
                    return Ok(());
                };
                let item = dock_core::media::video_item(v.uri.clone(), &v.title);
                self.document_uri = Some(v.uri.clone());
                let resume = self
                    .house
                    .current
                    .locations
                    .iter()
                    .any(|r| self.scan.as_ref().is_some_and(|s| s.root.tree == r.tree));
                if let Err(error) = self.start(env, item, resume) {
                    self.document_uri = None;
                    return Err(error);
                }
            }
            Drive(false) => self.choose(env, Request::Restore)?,
            Drive(true) => {
                let blank = dock_core::Source::Playlist(String::new());
                let src = self.source.as_deref().unwrap_or(&blank);
                match backup::drive_file(&self.house, src, &self.root().catalog, epoch()) {
                    Ok(data) => self.choose(env, Request::Write(Zeroizing::new(data)))?,
                    Err(e) => self.note = e,
                }
            }
            Pair(alias) => {
                let Some(data) = &self.pending_backup else {
                    return Ok(());
                };
                if !alias.is_empty() && self.source.is_none() {
                    self.note = "Ajoutez d’abord une source.".into();
                    return Ok(());
                }
                let blank = dock_core::Source::Playlist(String::new());
                let src = self.source.as_deref().unwrap_or(&blank);
                let c = &self.parent.as_ref().unwrap_or(&self.browser).catalog;
                let start = self.house.others.len();
                match data.add(&mut self.house, src, c, &alias) {
                    Ok(n) if self.house.save(&self.dir).is_ok() => {
                        self.home();
                        self.push(Page::Profiles);
                        self.note = format!("{n} profils ajoutés.");
                    }
                    Ok(_) => {
                        self.house.others.truncate(start);
                        self.note = "Impossible de sauvegarder les profils. Aucun ajout.".into();
                    }
                    Err(e) => self.note = e,
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Page {
    pub(in crate::platform) fn library(self) -> Option<crate::scene::library::Layout> {
        use crate::scene::library::Layout;
        Some(match self {
            Page::Library => Layout::Library,
            Page::MediaSources => Layout::Sources,
            Page::Files(_) => Layout::Files,
            Page::Locations | Page::RemoveLocation => Layout::Locations,
            Page::Classify => Layout::Classify,
            Page::Directory => Layout::Directory,
            Page::Backup => Layout::Backup,
            Page::Pair => Layout::Restore,
            _ => return None,
        })
    }
}
