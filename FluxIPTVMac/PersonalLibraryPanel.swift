import SwiftUI

func personalText(_ french: String, _ english: String) -> String {
    InterfaceLanguage.current == "fr" ? french : english
}

extension View {
    @ViewBuilder func personalListSurface() -> some View {
        #if os(tvOS)
        self.listStyle(.plain).fluxWindow(radius: Desk.pt(26))
        #else
        self.scrollContentBackground(.hidden).fluxWindow(radius: Desk.pt(26))
        #endif
    }
}

struct PersonalLibraryPanel: View {
    @ObservedObject var library: IPTVLibrary
    @ObservedObject var playback: PlaybackController
    var item: IPTVItem? = nil
    /// What its provider gave under its number when the title was chosen, where that was before this sheet.
    var chosenMark: String?? = nil
    @Environment(\.dismiss) private var dismiss
    @State private var message = ""
    @State private var name = ""
    @State private var pin = ""
    @State private var duration = ""
    @State private var child = false
    @State private var deleting: String?
    @State private var showBackup = false
    @State private var correctionTitle = ""
    @State private var synopsis = ""
    @State private var artwork = ""
    @State private var tmdb = ""
    /// The title as its provider gave it when this fiche opened.
    @State private var titleMark: String?

    private var profile: PersonalProfile { library.personalProfile }
    var body: some View {
        NavigationStack {
            List {
                if !message.isEmpty { Text(message).accessibilityAddTraits(.isStaticText) }
                if let item { titleControls(item) }
                else {
                    profileControls
                    if !profile.isChild {
                        NavigationLink(personalText("Recherche et dossiers intelligents", "Search and smart folders")) {
                            PersonalSearchPanel(library: library, playback: playback)
                        }
                        collectionControls
                        followedControls
                        hiddenControls
                        homeControls
                        if let changes = library.catalogueChanges {
                            Section(personalText("Dernière actualisation", "Latest refresh")) {
                                Text("+\(changes.addedIDs.count) / −\(changes.removedIDs.count)")
                                NavigationLink(personalText("Voir les ajouts", "Show additions")) {
                                    PersonalAddedTitles(library: library, changes: changes)
                                }
                                Button(personalText("Acquitter", "Dismiss report")) { library.acknowledgeChanges() }
                            }
                        }
                        Button(personalText("Sauvegarde et restauration", "Backup and restore")) { showBackup = true }
                    }
                }
                Button(personalText("Fermer", "Close")) { dismiss() }.accessibilityIdentifier("personal-library-close")
            }
            .personalListSurface()
            .navigationTitle(item?.name ?? personalText("Ma bibliothèque", "My library"))
            .fluxSheet(isPresented: $showBackup) { PersonalBackupView(library: library) }
        }
        .id(library.personalSession)
        .onChange(of: library.personalSession) { _, _ in
            // A confirmation and the unfinished fields belong to the previous profile.
            deleting = nil; showBackup = false
            name = ""; pin = ""; duration = ""; child = false; message = ""
        }
        .onDisappear { library.personalPanelClosed() }
        .onAppear {
            library.personalPanelOpened()
            if let item { titleMark = chosenMark ?? library.titleMark(of: item) }
            guard let item, let metadata = profile.overrides.first(where: { $0.id == item.id }) else { return }
            correctionTitle = metadata.title ?? ""; synopsis = metadata.synopsis ?? ""
            artwork = metadata.artworkURL ?? ""; tmdb = metadata.tmdbID ?? ""
        }
    }

    private func attempt(_ change: () throws -> Void) {
        do { try change(); message = "" } catch { message = error.localizedDescription }
    }
    private func update(_ change: (inout PersonalProfile) throws -> Void) { attempt { try library.editProfile(change) } }

    @ViewBuilder private var profileControls: some View {
        Section(personalText("Profils sur cet appareil", "Profiles on this device")) {
            if profile.isChild || !library.hasParentLock {
                SecureField(personalText("Code parental", "Parent PIN"), text: $pin)
            }
            ForEach(library.personalDocument.profiles) { candidate in
                Button((candidate.id == profile.id ? "✓ " : "") + candidate.name) {
                    attempt {
                        // An imported child has no lock on a new device.
                        if candidate.isChild, !profile.isChild, !library.hasParentLock {
                            try library.configureParentLock(pin)
                        }
                        try library.selectProfile(candidate.id, pin: pin) { playback.stop() }
                        playback.reloadPersonalProfile(); pin = ""
                    }
                }.disabled(candidate.id == profile.id)
            }
            if !profile.isChild {
                TextField(personalText("Nom du profil", "Profile name"), text: $name)
                Toggle(personalText("Nouveau profil enfant", "New child profile"), isOn: $child)
                Button(personalText("Créer le profil", "Create profile")) {
                    attempt {
                        try library.modifyProfiles { draft in
                            draft.profiles.append(PersonalProfile(name: name, isChild: child))
                            if child && !library.hasParentLock {
                                // The lock is stored separately and survives a rejected draft.
                                _ = try draft.validated()
                                try library.configureParentLock(pin)
                                pin = ""
                            }
                        }
                        name = ""; child = false
                    }
                }
                Button(personalText("Renommer le profil actif", "Rename current profile")) {
                    attempt { try library.editProfile { $0.name = name }; name = "" }
                }
                ForEach(library.personalDocument.profiles.filter { $0.id != profile.id && $0.id != "principal" }) { candidate in
                    Button(personalText("Supprimer ", "Delete ") + candidate.name, role: .destructive) { deleting = candidate.id }
                }
                if let deleting {
                    Button(personalText("Confirmer la suppression du profil", "Confirm profile deletion"), role: .destructive) {
                        attempt { try library.modifyProfiles { $0.profiles.removeAll { $0.id == deleting } }; self.deleting = nil }
                    }
                    Button(personalText("Annuler", "Cancel")) { self.deleting = nil }
                }
            }
        }
    }
    @ViewBuilder private func titleControls(_ item: IPTVItem) -> some View {
        let options = library.variants(for: item)
        Button(personalText("Ouvrir dans le catalogue", "Open in catalog")) { library.presentPersonalItem(item); dismiss() }
        if options.count > 1 {
            Section(personalText("Version à lire", "Playback version")) {
                Button((library.selectedVersionID(for: item) == nil ? "✓ " : "") + personalText("Automatique", "Automatic")) { library.chooseVersion(nil, for: item) }
                ForEach(options) { version in
                    Button((library.selectedVersionID(for: item) == version.id ? "✓ " : "") + version.name) { library.chooseVersion(version.id, for: item) }
                        .accessibilityIdentifier("personal-version-" + version.id)
                        .accessibilityValue(library.selectedVersionID(for: item) == version.id ? "selected" : "available")
                }
            }
        }
        if item.isSeriesCollection, profile.preferences.hideSpoilers {
            Button(personalText("Révéler les détails des épisodes", "Reveal episode details")) {
                library.revealEpisodeDetails(for: item.id); dismiss()
            }
        }
        if !profile.isChild {
            Section(personalText("Organisation", "Organization")) {
                if item.isSeriesCollection {
                    let followed = library.follows(item)
                    Button(followed ? personalText("Ne plus suivre", "Unfollow series") : personalText("Suivre cette série", "Follow series")) {
                        attempt { try library.follow(item, !followed) }
                    }
                }
                ForEach(profile.collections) { collection in
                    let contains = collection.itemIDs.contains(item.id)
                    Button((contains ? "✓ " : "+ ") + collection.name) {
                        update { p in
                            guard let n = p.collections.firstIndex(where: { $0.id == collection.id }) else { return }
                            if contains { p.collections[n].itemIDs.removeAll { $0 == item.id } } else { p.collections[n].itemIDs.append(item.id) }
                        }
                    }
                }
                TextField(personalText("Nouvelle collection", "New collection"), text: $name)
                Button(personalText("Créer et ajouter le titre", "Create and add title")) {
                    attempt {
                        try library.editProfile { $0.collections.append(PersonalCollection(name: name, itemIDs: [item.id])) }
                        name = ""
                    }
                }
                Button(personalText("Masquer ce titre", "Hide this title")) { update { $0.hiddenIDs.insert(item.id) }; if message.isEmpty { dismiss() } }
                Button(personalText("Masquer cette catégorie", "Hide this category")) {
                    update { $0.hiddenGroups.append(PersonalHiddenGroup(sourceID: item.sourceID.uuidString, name: item.group)) }
                    if message.isEmpty { dismiss() }
                }
            }
            Section(personalText("Correction locale", "Local metadata")) {
                TextField(personalText("Titre", "Title"), text: $correctionTitle)
                TextField(personalText("Résumé", "Synopsis"), text: $synopsis)
                TextField(personalText("Image publique HTTPS", "Public HTTPS artwork"), text: $artwork)
                TextField("TMDB", text: $tmdb)
                Button(personalText("Enregistrer", "Save")) {
                    let correction = PersonalMetadataOverride(id: item.id, title: correctionTitle.isEmpty ? nil : correctionTitle,
                        synopsis: synopsis.isEmpty ? nil : synopsis, artworkURL: artwork.isEmpty ? nil : artwork, tmdbID: tmdb.isEmpty ? nil : tmdb)
                    update { $0.overrides.removeAll { $0.id == item.id }; $0.overrides.append(correction) }
                }
                Button(personalText("Réinitialiser la correction", "Reset correction")) {
                    attempt {
                        try library.editProfile { $0.overrides.removeAll { $0.id == item.id } }
                        correctionTitle = ""; synopsis = ""; artwork = ""; tmdb = ""
                    }
                }
            }
            Section(personalText("Autoriser pour un profil enfant", "Allow for a child profile")) {
                // The name that this profile gave it may be that of a title gone since: the child
                // is allowed the one that its provider gives under this number.
                if let given = library.providerTitle(id: item.id), given != item.name {
                    Text(personalText("Chez le fournisseur : ", "At the provider: ") + given).font(.caption)
                }
                ForEach(library.personalDocument.profiles.filter(\.isChild)) { child in
                    let allowed = child.allowedIDs.contains(item.id)
                    Button((allowed ? "✓ " : "+ ") + child.name) {
                        // The list came again since this fiche opened: its number may be another title's now.
                        guard allowed || titleMark != nil && library.titleMark(of: item) == titleMark else {
                            message = personalText("La liste a changé depuis l’ouverture de cette fiche : fermez-la et rouvrez-la avant d’autoriser ce titre.",
                                                   "The list changed since this sheet opened: close it and open it again before allowing this title.")
                            return
                        }
                        attempt { try library.modifyProfiles { doc in
                            guard let n = doc.profiles.firstIndex(where: { $0.id == child.id }) else { return }
                            if allowed { doc.profiles[n].allowedIDs.remove(item.id) } else { doc.profiles[n].allowedIDs.insert(item.id) }
                        } }
                    }
                }
            }
        }
    }
    @ViewBuilder private var collectionControls: some View {
        Section(personalText("Collections", "Collections")) {
            ForEach(profile.collections) { collection in
                NavigationLink(collection.name) { PersonalCollectionEditor(library: library, playback: playback, id: collection.id) }
            }
        }
    }
    @ViewBuilder private var followedControls: some View {
        Section(personalText("Séries suivies", "Followed series")) {
            ForEach(profile.followedSeries) { follow in
                if let available = library.catalogItem(id: follow.id) {
                    Button(follow.name + " · +" + String(follow.newEpisodeIDs.count)) { library.presentPersonalItem(available) }
                } else {
                    Text(follow.name + personalText(" · Indisponible", " · Unavailable"))
                }
                if !follow.newEpisodeIDs.isEmpty {
                    Button(personalText("Acquitter les épisodes", "Acknowledge episodes")) {
                        update { p in if let n = p.followedSeries.firstIndex(where: { $0.id == follow.id }) { p.followedSeries[n].newEpisodeIDs = [] } }
                    }
                }
                Button(personalText("Ne plus suivre ", "Unfollow ") + follow.name) { update { $0.followedSeries.removeAll { $0.id == follow.id } } }
            }
        }
    }
    @ViewBuilder private var hiddenControls: some View {
        Section(personalText("Éléments masqués", "Hidden content")) {
            ForEach(profile.hiddenIDs.sorted(), id: \.self) { id in
                Button(personalText("Afficher ", "Unhide ") + (library.providerTitle(id: id) ?? id)) { update { $0.hiddenIDs.remove(id) } }
            }
            ForEach(profile.hiddenGroups, id: \.self) { group in
                Button(personalText("Afficher ", "Unhide ") + group.name) { update { $0.hiddenGroups.removeAll { $0 == group } } }
            }
        }
    }
    @ViewBuilder private var homeControls: some View {
        Section(personalText("Accueil et confort", "Home and accessibility")) {
            Toggle(personalText("Masquer les spoilers", "Hide spoilers"), isOn: preference(\.hideSpoilers))
            Toggle(personalText("Contraste renforcé", "Higher contrast"), isOn: preference(\.highContrast))
            Toggle(personalText("Réduire les mouvements", "Reduce motion"), isOn: preference(\.reduceMotion))
            Toggle(personalText("Grand texte", "Large text"), isOn: Binding(get: { profile.preferences.textScale > 1 }, set: { v in update { $0.preferences.textScale = v ? 1.5 : 1 } }))
            Picker(personalText("Temps disponible", "Available time"), selection: Binding(get: { profile.preferences.availableMinutes },
                set: { v in update { $0.preferences.availableMinutes = v } })) {
                ForEach(Set([0, 20, 45, 90, 120, profile.preferences.availableMinutes]).sorted(), id: \.self) { Text($0 == 0 ? personalText("Sans limite", "Any duration") : "\($0) min").tag($0) }
            }
            TextField(personalText("Durée personnalisée en minutes", "Custom duration in minutes"), text: $duration)
            Button(personalText("Appliquer la durée", "Apply duration")) {
                guard let value = Int(duration), (1...1440).contains(value) else { message = personalText("Durée de 1 à 1440 minutes.", "Enter 1 to 1440 minutes."); return }
                update { $0.preferences.availableMinutes = value }
            }
            ForEach(profile.preferences.homeSections, id: \.self) { key in
                HStack {
                    Text(homeSectionName(key)); Spacer()
                    Button("↑") { update { p in if let i = p.preferences.homeSections.firstIndex(of: key), i > 0 { p.preferences.homeSections.swapAt(i, i-1) } } }
                        .accessibilityLabel(personalText("Monter ", "Move up ") + homeSectionName(key))
                    Button("−") { update { $0.preferences.homeSections.removeAll { $0 == key } } }
                        .accessibilityLabel(personalText("Masquer ", "Hide ") + homeSectionName(key))
                }.buttonStyle(.borderless)
            }
            ForEach(PersonalPreferences.sections.filter { !profile.preferences.homeSections.contains($0) }, id: \.self) { key in
                Button("+ " + homeSectionName(key)) { update { $0.preferences.homeSections.append(key) } }
            }
        }
    }
    private func preference(_ path: WritableKeyPath<PersonalPreferences, Bool>) -> Binding<Bool> {
        Binding(get: { profile.preferences[keyPath: path] }, set: { value in update { $0.preferences[keyPath: path] = value } })
    }
}

private func homeSectionName(_ key: String) -> String {
    let labels = ["continue": ("À reprendre","Continue watching"), "followed": ("Séries suivies","Followed series"),
                  "favorites": ("Favoris","Favorites"), "recent": ("Films et découvertes","Movies and discovery"),
                  "live": ("Direct","Live"), "collections": ("Collections","Collections"), "smart": ("Dossiers intelligents","Smart folders")]
    let label = labels[key] ?? (key,key)
    return personalText(label.0, label.1)
}

private struct PersonalCollectionEditor: View {
    @ObservedObject var library: IPTVLibrary
    @ObservedObject var playback: PlaybackController
    let id: String
    @Environment(\.dismiss) private var dismiss
    @State private var message = ""
    var body: some View {
        List {
            if let collection = library.personalProfile.collections.first(where: { $0.id == id }) {
                Text(collection.name).font(.headline)
                let available = collection.itemIDs.compactMap { library.catalogItem(id: $0) }
                let watched = available.filter { playback.history.entries[library.historyID(for: $0)]?.completed == true }
                Text(personalText("Titres vus", "Watched titles") + " · \(watched.count) / \(collection.itemIDs.count)")
                if let next = available.first(where: { playback.history.entries[library.historyID(for: $0)]?.completed != true }) {
                    Button(personalText("Prochain titre · ", "Next title · ") + next.name) { library.presentPersonalItem(next) }
                }
                ForEach(collection.itemIDs, id: \.self) { itemID in
                    VStack(alignment: .leading) {
                        Text(library.catalogItem(id: itemID)?.name ?? (personalText("Absent · ", "Missing · ") + itemID))
                        HStack {
                            Button("↑") { edit { $0.move(itemID: itemID, by: -1) } }.accessibilityLabel(personalText("Monter", "Move up"))
                            Button("↓") { edit { $0.move(itemID: itemID, by: 1) } }.accessibilityLabel(personalText("Descendre", "Move down"))
                            Button(personalText("Retirer", "Remove")) { edit { $0.itemIDs.removeAll { $0 == itemID } } }
                        }
                    }.buttonStyle(.borderless)
                }
                Button(personalText("Supprimer la collection", "Delete collection"), role: .destructive) {
                    do { try library.editProfile { $0.collections.removeAll { $0.id == id } }; dismiss() } catch { message = error.localizedDescription }
                }
            }
            if !message.isEmpty { Text(message) }
        }.personalListSurface()
    }
    private func edit(_ change: (inout PersonalCollection) -> Void) {
        do { try library.editProfile { p in if let n = p.collections.firstIndex(where: { $0.id == id }) { change(&p.collections[n]) } } }
        catch { message = error.localizedDescription }
    }
}
