use super::*;
use crate::house::choices::Direction;
#[derive(Clone, Copy)]
pub(in crate::platform) enum Preference {
    Decoder,
    Cache,
    Relay,
    Autoplay,
    OfferResume,
    StartPlaying,
    LiveBuffer,
    Muted,
    PreviewDelay,
    PreviewToggle,
    PreviewInterval,
    Sync,
    Boost,
    Skip,
    Diagnose,
    Sleep,
    Volume(i32),
    Speed,
    AudioDelay(i32),
    SubtitleDelay(i32),
    Language,
    Timeout,
    Quality,
    Glass,
    Horizontal,
    RemoteProfile,
    Bind(usize),
    ResetKeys,
    Red,
    Visuals,
    DockVisible,
    DockTop,
    DockLook,
    DockResume,
    DockRecent,
    DockReset,
    Theme,
    Color,
    Wall,
    Trailers,
    FilmFacts,
    Magnify,
    Size,
    Contrast,
    Motion,
    Private,
    Spoilers,
    Time,
    Audio,
    Subtitle,
    SubtitleMode,
    Spdif,
    Zoom,
    Reset,
}
fn on(b: bool) -> &'static str {
    if b {
        "Activé"
    } else {
        "Désactivé"
    }
}
impl Preference {
    pub(super) fn horizontal(self) -> bool {
        use Preference::*;
        matches!(
            self,
            Decoder
                | Cache
                | StartPlaying
                | LiveBuffer
                | Muted
                | Horizontal
                | PreviewInterval
                | Skip
                | Sleep
                | Speed
                | Language
                | Timeout
                | Quality
                | RemoteProfile
                | Red
                | DockTop
                | DockLook
                | DockRecent
                | Color
                | Magnify
                | Size
                | Time
                | Audio
                | Subtitle
                | SubtitleMode
                | Zoom
        )
    }
}
fn language(s: &str) -> &str {
    match s {
        "auto" => "Automatique",
        "off" => "Désactivé",
        "original" => "Version originale",
        v => dock_core::language_name(v),
    }
}
impl App {
    pub(super) fn settings_menu(&self, m: &mut Menu) {
        use Preference::*;
        let p = &self.house.current;
        let s = &p.settings;
        let row = |m: &mut Menu, k, label: &str, v: String| {
            m.row(format!("{label}    •    {v}"), Command::Pref(k))
        };
        match m.page {
            Page::Settings => {
                m.head("Réglages", "OK   Ouvrir     Retour   Fermer");
                if p.child {
                    m.open("Profils", Page::Profiles);
                    return;
                }
                m.open("Sources", Page::Sources);
                m.open("Apparence", Page::Appearance);
                m.open("Graphismes", Page::Graphics);
                m.open("Dock", Page::DockPreferences);
                m.open("Télécommande", Page::Remote);
                m.open("Vidéo", Page::Image);
                m.open("Réseau", Page::Network);
                m.open("Audio et sous-titres", Page::Sound);
                m.open("Bibliothèque", Page::Privacy);
                m.open("Profils", Page::Profiles);
                m.open("Diagnostic", Page::Diagnostic);
            }
            Page::Graphics => {
                m.head(
                    "Graphismes",
                    "Le mode fluide allège le rendu pour les anciens boîtiers.",
                );
                row(
                    m,
                    Quality,
                    "Qualité",
                    if s.custom_graphics() {
                        "Personnalisé".into()
                    } else {
                        ["Qualité", "Équilibré", "Fluide", "Automatique"][s.quality.min(3) as usize]
                            .into()
                    },
                );
                row(m, Glass, "Verre", on(s.glass).into());
                row(
                    m,
                    Motion,
                    "Mouvements de la sélection",
                    on(!s.no_motion).into(),
                );
                row(
                    m,
                    PreviewToggle,
                    "Aperçu TV automatique",
                    on(s.preview_delay != 0).into(),
                );
                row(
                    m,
                    PreviewInterval,
                    "Délai avant l’aperçu TV",
                    format!("{} s", s.interval()),
                );
                row(
                    m,
                    Visuals,
                    "Affiches et logos du fournisseur",
                    on(s.visuals).into(),
                );
            }
            Page::DockPreferences => {
                m.head(
                    "Dock",
                    "Maintenir OK sur une icône du dock pour la déplacer.",
                );

                row(
                    m,
                    DockVisible,
                    "Toujours afficher le dock",
                    on(s.dock_visible).into(),
                );
                row(
                    m,
                    DockTop,
                    "Position",
                    match s.dock_side {
                        1 => "À gauche",
                        2 => "À droite",
                        _ if s.dock_top => "En haut",
                        _ => "En bas",
                    }
                    .into(),
                );
                row(
                    m,
                    Magnify,
                    "Loupe",
                    ["Désactivée", "Légère", "Normale", "Forte", "Maximale"]
                        [s.magnify.min(4) as usize]
                        .into(),
                );
                row(
                    m,
                    DockLook,
                    "Icône sélectionnée",
                    ["Halo", "Contour", "Soulevé"][s.dock_look.min(2) as usize].into(),
                );
                m.open("Icônes et raccourcis", Page::Order);
                row(
                    m,
                    DockResume,
                    "Afficher la vidéo en cours",
                    on(s.dock_resume).into(),
                );
                row(
                    m,
                    DockRecent,
                    "Derniers titres regardés",
                    if s.dock_recent == 0 {
                        "Aucun".into()
                    } else {
                        s.dock_recent.to_string()
                    },
                );
                m.open("Dossiers du Dock", Page::Folders(None));
                m.row("Dock par défaut", Command::Pref(DockReset));
            }
            Page::Remote => {
                m.head(
                    "Télécommande",
                    "OK puis une touche pour l’associer ou la retirer. Retour annule.",
                );
                row(m, RemoteProfile, "Profil", s.remote.name().into());
                row(
                    m,
                    Red,
                    "Touche rouge",
                    ["Favoris", "Recherche", "Guide TV", "Accueil"][s.red.min(3) as usize].into(),
                );
                row(
                    m,
                    Horizontal,
                    "Défilement du catalogue",
                    if s.horizontal {
                        "Horizontal".into()
                    } else {
                        "Vertical".into()
                    },
                );
                row(m, Skip, "Saut de lecture", format!("{} s", s.skip));
                m.open("Toutes les touches", Page::About);
                for (i, (name, _)) in remote::ACTIONS.iter().enumerate() {
                    let labels = s.remote.labels(i);
                    row(
                        m,
                        Bind(i),
                        name,
                        if labels.is_empty() {
                            "Associer".into()
                        } else {
                            labels
                        },
                    );
                }
                m.row("Rétablir les touches du profil", Command::Pref(ResetKeys));
            }
            Page::Network => {
                m.head(
                    "Réseau",
                    "La liste précédente reste accessible lorsque le fournisseur ne répond pas.",
                );
                row(m, Timeout, "Délai d’ouverture", format!("{} s", s.timeout));
                row(m, Cache, "Mémoire tampon VLC", format!("{} ms", s.cache));
                row(
                    m,
                    Relay,
                    "Relais VOD par plages • VLC ARM",
                    on(s.relay).into(),
                );
                row(
                    m,
                    Visuals,
                    "Affiches et logos du fournisseur",
                    on(s.visuals).into(),
                );
                if !p.child {
                    if let Some(slot) = self.house.slot {
                        m.row("Actualiser la source", Command::Source(slot, true));
                    }
                }
            }
            Page::Diagnostic => {
                m.head(
                    "Diagnostic",
                    "Aucun identifiant ni aucune adresse n’est inscrit dans les diagnostics.",
                );
                row(
                    m,
                    Diagnose,
                    "Afficher les compteurs en lecture",
                    on(s.diagnose).into(),
                );
                m.row("Réactiver VLC après un échec", Command::Pref(Reset));
                m.open("Aide et crédits", Page::About);
            }
            Page::Image => {
                m.head("Vidéo","Les réglages VLC nécessitent un appareil ARM. Le filtre utilise le décodage logiciel.");
                row(m, Skip, "Saut avant / arrière", format!("{} s", s.skip));
                row(
                    m,
                    LiveBuffer,
                    "Tampon du direct",
                    if s.unlimited_live {
                        "Illimité"
                    } else {
                        "15 min"
                    }
                    .into(),
                );
                row(
                    m,
                    OfferResume,
                    "Proposer de reprendre les films et les épisodes",
                    on(s.offer_resume).into(),
                );
                row(m, Autoplay, "Enchaîner les épisodes", on(s.autoplay).into());
                row(
                    m,
                    StartPlaying,
                    "Lecture automatique",
                    if s.start_playing {
                        "Activée"
                    } else {
                        "Attendre Lecture"
                    }
                    .into(),
                );
                row(m, Decoder, "Lecteur", s.engine.name().into());
                row(m, Cache, "Mémoire tampon VLC", format!("{} ms", s.cache));
                row(m, Sync, "Recalage automatique", on(s.auto_sync).into());
                row(m, Boost, "Netteté VLC", on(p.library.enhance).into());
                row(
                    m,
                    Zoom,
                    "Cadrage VLC",
                    ["Automatique", "Zoom", "16:9", "4:3"][s.zoom.min(3) as usize].into(),
                );
                row(
                    m,
                    Sleep,
                    "Minuterie de lecture",
                    if s.sleep == 0 {
                        "Désactivée".into()
                    } else {
                        format!("{} min", s.sleep)
                    },
                );
                row(m, Speed, "Vitesse VLC", format!("{} %", s.speed));
                row(
                    m,
                    PreviewDelay,
                    "Aperçu muet des chaînes (VLC)",
                    if s.preview_delay == 0 {
                        "Désactivé".into()
                    } else {
                        format!("{} s", s.preview_delay)
                    },
                );
                row(m, Diagnose, "Statistiques", on(s.diagnose).into());
                m.row("Réactiver VLC après un échec", Command::Pref(Reset));
            }
            Page::Sound => {
                m.head("Audio et sous-titres","Les réglages s’appliquent à VLC. La sortie numérique requiert un équipement HDMI compatible.");
                row(
                    m,
                    Muted,
                    "Son à l’ouverture (VLC)",
                    if s.muted { "Muet" } else { "Activé" }.into(),
                );
                row(m, Audio, "Langue audio", language(&s.audio).into());
                row(
                    m,
                    Subtitle,
                    "Langue des sous-titres",
                    language(&s.sub).into(),
                );
                row(
                    m,
                    SubtitleMode,
                    "Sous-titres",
                    match s.sub_mode.as_str() {
                        "off" => "Masqués",
                        "always" => "Toujours",
                        "forced" => "Forcés",
                        _ => "Automatiques",
                    }
                    .into(),
                );
                row(m, Spdif, "Dolby et DTS via HDMI", on(s.spdif).into());
                for d in [1, -1] {
                    let sign = if d > 0 { "+" } else { "−" };
                    row(
                        m,
                        Volume(d),
                        &format!("Volume {sign} 5 %"),
                        format!("{} %", p.library.volume),
                    );
                    row(
                        m,
                        AudioDelay(d),
                        &format!("Son {sign} 50 ms"),
                        format!("{} ms", p.library.delay_ms),
                    );
                    row(
                        m,
                        SubtitleDelay(d),
                        &format!("Sous-titres {sign} 100 ms"),
                        format!("{} ms", s.subtitle_delay),
                    );
                }
            }
            Page::Appearance => {
                m.head("Apparence", "");
                row(
                    m,
                    Language,
                    "Langue de l’interface",
                    ["Langue de l’appareil", "English", "Français"][s.language.min(2) as usize]
                        .into(),
                );
                row(
                    m,
                    Wall,
                    "Fond",
                    match s.art {
                        1..=26 => crate::scene::WALLS[s.art as usize].to_string(),
                        27 => "Aucun".into(),
                        28 => "Diaporama".into(),
                        _ => "Par défaut".into(),
                    },
                );
                row(
                    m,
                    Theme,
                    "Thème",
                    crate::scene::THEMES[s.theme.min(19) as usize].1.into(),
                );
                row(
                    m,
                    Color,
                    "Sélection",
                    [
                        "Rouge", "Orange", "Jaune", "Vert", "Bleu", "Violet", "Rose", "Blanc",
                    ][s.selection.min(7) as usize]
                        .into(),
                );
                row(
                    m,
                    Trailers,
                    "Chercher les bandes-annonces en ligne",
                    on(s.trailers).into(),
                );
                row(
                    m,
                    FilmFacts,
                    "Compléter les fiches avec des sources extérieures",
                    on(s.film_facts).into(),
                );
                if !p.child {
                    m.edit("Clé TMDB", Field::Tmdb);
                    if self.dir.join(crate::keystore::TMDB_FILE).is_file() {
                        m.open("Retirer la clé", Page::Confirm(Confirm::ClearTmdb));
                    }
                }
                row(
                    m,
                    Magnify,
                    "Loupe",
                    ["Désactivée", "Légère", "Normale", "Forte", "Maximale"]
                        [s.magnify.min(4) as usize]
                        .into(),
                );
                row(m, Size, "Taille du texte", format!("{} %", s.size));
                row(m, Contrast, "Contraste renforcé", on(s.contrast).into());
                row(m, Motion, "Réduire les animations", on(s.no_motion).into());
                row(
                    m,
                    Spoilers,
                    "Masquer les révélations",
                    on(s.spoilers).into(),
                );
            }
            Page::Privacy => {
                m.head(
                    "Bibliothèque",
                    "La lecture privée désactive la reprise et l’enregistrement de la progression.",
                );
                m.open("Mes dossiers", Page::Folders(None));
                if !p.child {
                    m.open("Profils et sauvegarde · Google Drive", Page::Backup);
                }
                row(
                    m,
                    Time,
                    "Durée disponible",
                    if s.minutes == 0 {
                        "Illimitée".into()
                    } else {
                        format!("{} min", s.minutes)
                    },
                );
                row(m, Private, "Lecture privée", on(s.private).into());
                if !p.child {
                    m.row(
                        "Titres et catégories masqués",
                        Command::Select(0, Deck::Hidden),
                    );
                }
                m.open("Effacer mon historique", Page::Confirm(Confirm::Purge));
            }
            Page::Player => {
                m.head("Lecture","Un changement de décodeur, de filtre, de langue ou de tampon nécessite une réouverture.");
                m.row("Recaler l’image et le son", Command::Resync);
                if self
                    .play
                    .as_ref()
                    .is_some_and(|p| p.item.kind == Kind::Live)
                {
                    m.open("Changer de chaîne", Page::Channels);
                    m.row("Guide TV et replay", Command::Guide);
                }
                if self.player.is_some() {
                    m.open("Piste audio", Page::Tracks(false));
                    m.open("Sous-titres", Page::Tracks(true));
                }
                m.open("Son et décalage", Page::Sound);
                m.open("Lecture et image", Page::Image);
                m.row("Rouvrir avec ces réglages", Command::Restart);
                row(
                    m,
                    Sleep,
                    "Minuterie",
                    if s.sleep == 0 {
                        "Désactivée".into()
                    } else {
                        format!("{} min", s.sleep)
                    },
                );
            }
            _ => {}
        }
    }
    pub(in crate::platform) fn preference(
        &mut self,
        env: &mut JNIEnv,
        k: Preference,
    ) -> Result<()> {
        self.adjust_preference(env, k, Direction::Next)
    }
    pub(super) fn adjust_preference(
        &mut self,
        env: &mut JNIEnv,
        k: Preference,
        direction: Direction,
    ) -> Result<()> {
        use Preference::*;
        let p = &mut self.house.current;
        let s = &mut p.settings;
        use crate::house::choices::{CACHE, LANGUAGES};
        match k {
            Decoder => {
                s.engine = if direction == Direction::Next {
                    s.engine.next()
                } else {
                    direction.pick(
                        s.engine,
                        &[
                            Engine::Auto,
                            Engine::Hardware,
                            Engine::Software,
                            Engine::Android,
                        ],
                    )
                }
            }
            Relay => {
                s.relay = !s.relay;
                self.note = if s.relay {
                    "Films et épisodes MP4, MKV et formats similaires. Serveur HTTP par plages requis. HLS reste en lecture directe.".into()
                } else {
                    "Lecture directe.".into()
                };
            }
            Cache => s.cache = direction.pick(s.cache, &CACHE),
            Autoplay => s.autoplay = !s.autoplay,
            OfferResume => s.offer_resume = !s.offer_resume,
            StartPlaying => s.start_playing = !s.start_playing,
            LiveBuffer => s.unlimited_live = !s.unlimited_live,
            Muted => s.muted = !s.muted,
            Sync => s.auto_sync = !s.auto_sync,
            Boost => p.library.enhance = !p.library.enhance,
            Skip => s.skip = direction.pick(s.skip, &[5, 10, 15, 30, 60, 120]),
            Diagnose => s.diagnose = !s.diagnose,
            Sleep => {
                s.sleep = direction.pick(s.sleep, &[0, 15, 30, 45, 60, 90, 120]);
                self.update_sleep();
            }
            Volume(d) => {
                s.muted = false;
                p.library.volume = p.library.volume.saturating_add_signed(d * 5).min(200);
            }
            Speed => s.speed = direction.pick(s.speed, &[50, 75, 90, 100, 110, 125, 150, 175, 200]),
            AudioDelay(d) => {
                p.library.delay_ms = (p.library.delay_ms + d * 50).clamp(-10000, 10000)
            }
            SubtitleDelay(d) => {
                s.subtitle_delay = (s.subtitle_delay + d * 100).clamp(-60000, 60000)
            }
            Language => {
                s.language = direction.pick(s.language, &[0, 1, 2]);
                self.clear_guide();
            }
            Timeout => s.timeout = direction.pick(s.timeout, &crate::quality::TIMEOUTS),
            Quality => s.preset(direction.pick(s.quality, &[3, 2, 1, 0])),
            Glass => s.toggle_glass(),
            Horizontal => s.horizontal = !s.horizontal,
            RemoteProfile => {
                if direction == Direction::Next {
                    s.remote.cycle();
                } else {
                    s.remote.profile = direction.pick(s.remote.profile, &[0, 1, 2, 3, 4]);
                }
            }
            Bind(i) => {
                self.bind_key = Some(i);
                self.note = format!(
                    "{} · Appuyez sur la touche à associer ou sur Retour",
                    remote::ACTIONS[i].0
                );
                return Ok(());
            }
            ResetKeys => s.remote.reset(),
            Red => s.red = direction.pick(s.red, &[0, 1, 2, 3]),
            Visuals => s.visuals = !s.visuals,
            DockVisible => s.dock_visible = !s.dock_visible,
            DockTop => s.move_position(direction),
            DockLook => s.dock_look = direction.pick(s.dock_look, &[1, 0, 2]),
            DockResume => s.dock_resume = !s.dock_resume,
            DockRecent => s.dock_recent = direction.pick(s.dock_recent, &[0, 3, 5, 8, 12]),
            DockReset => {
                s.dock_visible = false;
                s.dock_top = false;
                s.dock_side = 0;
                s.magnify = 2;
                s.dock_look = 0;
                p.dock.order.clear();
                p.dock.focus = None;
            }
            Theme | Wall => {
                let studio = crate::scene::studio::Studio::new(s, matches!(k, Theme));
                self.push(Page::Studio(studio));
                return Ok(());
            }
            Trailers => s.trailers = !s.trailers,
            FilmFacts => s.film_facts = !s.film_facts,
            Color => s.selection = direction.pick(s.selection, &[0, 1, 2, 3, 4, 5, 6, 7]),

            Magnify => s.magnify = direction.pick(s.magnify, &[0, 1, 2, 3, 4]),
            Size => s.size = direction.pick(s.size, &[100, 110, 120, 130, 140, 150, 160]),
            Contrast => s.contrast = !s.contrast,
            Motion => s.toggle_motion(),
            Private => s.private = !s.private,
            Spoilers => s.spoilers = !s.spoilers,
            Time => s.minutes = direction.pick(s.minutes, &[0, 15, 30, 45, 60, 90, 120, 180]),
            Audio => s.audio = direction.pick(s.audio.as_str(), &LANGUAGES).into(),
            Subtitle => s.sub = direction.pick(s.sub.as_str(), &LANGUAGES).into(),
            SubtitleMode => {
                s.sub_mode = direction
                    .pick(s.sub_mode.as_str(), &["auto", "off", "forced", "always"])
                    .into()
            }
            PreviewToggle => s.enable_preview(s.preview_delay == 0),
            PreviewInterval => s.move_interval(direction),
            PreviewDelay => match s.preview_delay {
                0 => {
                    s.preview_interval = 1;
                    s.enable_preview(true);
                }
                10 => s.enable_preview(false),
                _ => s.cycle_interval(),
            },
            Spdif => s.spdif = !s.spdif,
            Zoom => s.zoom = direction.pick(s.zoom, &[0, 1, 2, 3]),
            Reset => {
                vlc::safe(&self.dir);
                s.engine = Engine::Auto;
            }
        }
        if let Some(v) = self.player.as_mut() {
            v.settings(env, &self.house.current)?;
        } else if let Some(v) = self.vibe.as_ref() {
            v.settings(&self.house.current);
        }
        self.save();
        self.rebuild();
        Ok(())
    }
}
