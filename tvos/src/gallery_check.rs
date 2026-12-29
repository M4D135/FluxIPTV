//! Run the same offline catalogue through all Dock themes, positions and
//! settings pages. The isolated simulator acknowledges a rendered state
//! before the capture tool requests another one. No production IPC.
use super::*;

impl Tv {
    pub fn gallery_check(&mut self) {
        let temp = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("tmp");
        let request = temp.join("docktv-gallery-request");
        let Ok(value) = std::fs::read_to_string(&request) else {
            return;
        };
        let Ok(page) = value.parse::<usize>() else {
            return;
        };
        vault::isolated_bundle();
        std::fs::remove_file(request).unwrap();
        self.pending = None;
        self.note.clear();
        self.library.current = Personal::default();
        self.demo();
        self.library.settings.preview = 2;
        match page {
            0..=19 => {
                self.library.settings.theme = page;
                self.switch(11);
                self.focus_tag(11);
                assert_eq!(self.theme().0, THEMES[page].0);
                assert_eq!(self.layout.dock.len(), 6);
            }
            20..=39 => {
                self.library.settings.theme = page - 20;
                self.desk.screen = Panel::Connect;
                self.busy("Chargement de la liste…", channel().1);
                assert!(!self.control(40).is_null());
            }
            40..=49 => {
                self.switch(16);
                self.desk.section = page - 40;
                self.draw(800 + self.desk.section as isize);
                assert_eq!(self.desk.screen, Panel::Settings);
                if page == 44 {
                    // Verify direct choices and restore defaults before capture.
                    let saved = self.library.settings.clone();
                    for choice in [
                        1801, 1800, 1802, 1804, 1803, 1805, 1807, 1806, 1809, 1808, 1811, 1810,
                    ] {
                        assert!(!self.control(choice).is_null());
                        self.select(choice);
                        let s = &self.library.current.settings;
                        match choice {
                            1800..=1801 => assert_eq!(s.pointer, choice == 1801),
                            1802..=1804 => assert_eq!(s.pointer_speed, (choice - 1802) as usize),
                            1805..=1807 => assert_eq!(s.pointer_size, (choice - 1805) as usize),
                            1808..=1809 => assert_eq!(s.pointer_circle, choice == 1809),
                            _ => assert_eq!(s.back_direct, choice == 1811),
                        }
                    }
                    self.library.settings = saved;
                    self.draw(804);
                } else if page == 43 {
                    for choice in [874, 870, 879, 877, 882, 881] {
                        assert!(!self.control(choice).is_null());
                        self.select(choice);
                    }
                    let s = &self.library.current.settings;
                    assert_eq!((s.edge, s.loupe, s.focus), (0, 2, 1));
                } else if page == 42 {
                    for choice in [891, 892, 895, 894, 897, 896, 899, 898] {
                        assert!(!self.control(choice).is_null());
                        self.select(choice);
                    }
                    let s = &self.library.current.settings;
                    assert_eq!(
                        (s.preview, s.spacing, s.layout, s.hide_sidebar),
                        (2, 1, 0, false)
                    );
                }
            }
            50..=59 => {
                self.library.settings.edge = page % 5;
                self.switch(if page < 55 { 11 } else { 12 });
                assert_eq!(self.layout.dock.is_empty(), page % 5 == 4);
            }
            60..=67 => {
                let s = &mut self.library.current.settings;
                s.look = match page {
                    60 => CatalogLook::Large,
                    61 | 62 => CatalogLook::List,
                    63 | 64 => CatalogLook::Wide,
                    _ => CatalogLook::Sleeves,
                };
                s.spacing = match page {
                    62 | 64 => 0,
                    65 => 2,
                    _ => 1,
                };
                s.sleeve_names = page == 66;
                s.hide_sidebar = page == 67;
                self.switch(12);
                assert!(!self.control(100).is_null());
            }
            68 => {
                self.library.settings.hide_sidebar = true;
                self.switch(11);
                assert!(!self.control(100).is_null());
            }
            69 => {
                for i in [13, 14, 15, 16, 17] {
                    self.library.data.favorite(&self.index.keys[i]);
                }
                self.switch(14);
                assert_eq!(self.matches.len(), 5);
            }
            70..=71 => {
                self.switch(16);
                self.desk.section = 1;
                self.draw(840);
                self.select(840);
                self.select(2151);
                if page == 71 {
                    self.select(2151);
                }
                self.select(if page == 70 { 2110 } else { 2114 });
                assert!(self.desk.studio.themes);
            }
            72..=76 => {
                let s = &mut self.library.current.settings;
                match page {
                    72 => s.shade = 0,
                    73 => s.shade = 3,
                    74 => s.spacing = 2,
                    75 => {
                        s.hide_sidebar = true;
                        s.edge = 3;
                    }
                    _ => {
                        s.hide_sidebar = true;
                        s.edge = 4;
                    }
                }
                self.switch(if page == 76 { 11 } else { 12 });
                assert!(!self.control(100).is_null());
                assert_eq!(self.layout.dock.is_empty(), page == 76);
            }
            77 => {
                self.switch(16);
                self.desk.section = 1;
                self.draw(841);
                self.select(841);
                assert!(!self.desk.studio.themes);
            }
            78..=79 | 82 => {
                let size = if page == 82 { 6 } else { 5 };
                for i in [13, 1, 0, 14, 15, 2].into_iter().take(size) {
                    self.library.toggle_pin(self.index.keys[i].clone());
                    self.library.data.favorite(&self.index.keys[i]);
                }
                if page == 79 {
                    self.home();
                    self.focus_tag(501);
                } else {
                    self.switch(12);
                }
                assert!(!self.control(499 + size as isize).is_null());
            }
            80 | 83 | 84 | 85 | 87 => {
                self.library.settings.layout = usize::from(page == 84);
                self.switch(if matches!(page, 80 | 87) { 11 } else { 12 });
                let tag = match page {
                    84 | 85 => 464,
                    87 => 19,
                    _ => 30,
                };
                self.focus_tag(tag);
                assert_eq!(self.focused_tag, tag);
            }
            81 | 86 => {
                self.library.settings.theme = if page == 81 { 11 } else { 0 };
                self.switch(16);
                self.desk.section = if page == 81 { 1 } else { 3 };
                self.draw(if page == 81 { 801 } else { 803 });
                assert_eq!(self.desk.screen, Panel::Settings);
            }
            88 => {
                self.library.settings.theme = 3;
                self.switch(11);
                self.setup_guide();
                assert_eq!(self.desk.screen, Panel::Guide);
            }
            _ => panic!("État de galerie inconnu"),
        }
        eprintln!("PASS galerie {page}");
        std::fs::write(temp.join("docktv-gallery-ready"), value).unwrap();
    }
}
