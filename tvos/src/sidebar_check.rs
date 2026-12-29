//! Offline simulator scenes. Re-read serialized profiles with no navigation
//! history so a remembered screen cannot mask a missing preference.
use super::*;
impl Tv {
    fn reload_sidebar(&mut self, tag: isize) {
        self.home();
        self.desk.nav.positions.clear();
        self.library = Library::from_json(&serde_json::to_string(&self.library).unwrap()).unwrap();
        self.switch(tag);
    }

    pub fn check_sidebar(&mut self) {
        self.library.settings.preview = 2;
        if arg("--test-list-order") {
            for name in ["À voir", "En famille", "Concerts", "Documentaires"] {
                let i = self.library.add_list(name, None).unwrap();
                self.library.lists[i].ids.push(self.index.keys[i].clone());
            }
            self.switch(14);
            self.select(402);
            assert_eq!(self.matches, [2]);
            self.select(476);
            self.select(422);
            assert_eq!(self.focused_tag, 421);
            self.select(421);
            assert_eq!(self.desk.list, Some(0));
            assert!(self.control(420).is_null());
            self.select(400);
            assert!(!self.control(69).is_null());
            self.back();
            self.switch(12);
            self.switch(14);
            assert_eq!(self.matches, [2]);
            self.reload_sidebar(14);
            assert_eq!(self.children(), [0]);
            assert_eq!(self.library.lists[0].name, "Concerts");
            self.home();
            assert!(crate::settings::version_label().ends_with(char::is_numeric));
            assert_eq!(
                rust_string(o!(self.control(510), "accessibilityLabel")),
                "Concerts"
            );
            assert!(!self.control(69).is_null());
            self.focus_tag(510);
            assert_eq!(self.focused_tag, 510);
            self.select(510);
            assert_eq!(
                self.layout.fan.as_ref().unwrap().rows,
                [dock_fan::Entry::Title(2), dock_fan::Entry::All]
            );
            self.select(dock_fan::FIRST + 1);
            assert_eq!(self.desk.list, Some(0));
            assert_eq!(self.matches, [2]);
            self.select(400);
            self.select(476);
            self.focus_tag(440);
            assert_eq!(self.focused_tag, 440);
            eprintln!("PASS listes, déplacements, sélection, épingle au Dock et restauration");
        } else if arg("--test-organize") {
            self.switch(11);
            let initial = self.desk.groups.clone();
            let channels = self.matches.clone();
            self.select(476);
            self.select(402);
            assert_eq!(self.focused_tag, 400);
            assert_eq!(self.desk.groups[0], initial[2]);
            assert!(self.control(440).is_null() && self.control(421).is_null());
            self.select(422);
            assert_eq!(self.desk.groups[1], initial[1]);
            self.select(477);
            assert_eq!(self.desk.groups, initial);
            self.select(403);
            self.select(441);
            let sorted = self.desk.groups.clone();
            self.select(476);
            assert!(!self.desk.organizing);
            self.reload_sidebar(11);
            assert_eq!(self.desk.groups, sorted);
            assert_eq!(self.matches, channels);
            self.select(476);
            self.focus_tag(441);
            assert_eq!(self.focused_tag, 441);
            eprintln!(
                "PASS catégories, étoile, limites, déplacement, réinitialisation et restauration"
            );
        } else {
            let live = arg("--test-countries");
            let tag = if live { 11 } else { 12 };
            let expected = if live { 12 } else { 8 };
            self.switch(tag);
            let original = self.desk.facets.clone();
            // Check the second page and a search which leaves one non-leading row.
            self.desk
                .facets
                .extend(["jp", "pt", "nl", "ko", "sv", "pl", "fi", "hr", "cz"].map(|v| (v, 3)));
            let grid = self.canvas;
            self.select(33);
            assert_eq!(self.layout.picker_background, grid);
            assert!(!send!(grid,"isUserInteractionEnabled";bool));
            self.select(42);
            assert_eq!(self.desk.extra_page, 1);
            assert!(self.control(42).is_null());
            assert!(!self.control(41).is_null());
            self.select(101);
            assert!(self.desk.selected_facets.contains("cz"));
            v!(self.fields[0],"setText:",Obj=>string("zzzz"));
            self.select(360);
            assert!(self.control(100).is_null());
            assert_eq!(self.desk.extra_page, 0);
            let target = original[2].0;
            v!(self.fields[0],"setText:",Obj=>string(facet_name(target,live)));
            self.select(360);
            assert_eq!(self.desk.facet_rows, [2]);
            self.select(100);
            assert!(self.desk.selected_facets.contains(target));
            assert!(self.desk.selected_facets.contains("cz"));
            assert_eq!(self.layout.picker_background, grid);
            self.select(8);
            assert!(self.layout.picker_background.is_null());
            assert!(self.desk.facet.is_none());
            self.desk.facets = original;
            self.select(33);
            assert_eq!(self.desk.facets.len(), 3);
            self.select(100);
            self.select(101);
            self.select(364);
            assert_eq!(self.matches.len(), expected);
            self.switch(if live { 12 } else { 11 });
            self.switch(tag);
            assert_eq!(self.matches.len(), expected);
            self.reload_sidebar(tag);
            assert_eq!(self.matches.len(), expected);
            self.select(33);
            assert_eq!(self.desk.selected_facets.len(), 2);
            self.focus_tag(101);
            if live {
                eprintln!("PASS deux pays, douze chaînes sur dix-huit, conservation après changement de rubrique");
            } else {
                eprintln!("PASS deux langues, huit films sur douze, conservation après relecture du profil");
            }
        }
    }
}
