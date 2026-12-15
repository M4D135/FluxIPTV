import SwiftUI

struct PersonalSearchPanel: View {
    @ObservedObject var library: IPTVLibrary
    @ObservedObject var playback: PlaybackController
    @State private var kind = IPTVMediaKind.movie
    @State private var query = CatalogQuery()
    @State private var name = ""
    @State private var years = ["", ""]
    @State private var minutes = ["", ""]
    @State private var languages = Set<String>()
    @State private var order = CatalogOrder.provider
    @State private var editing: String?
    @State private var results = CatalogSlice()
    @State private var selected = Set<String>()
    @State private var page = 0
    @State private var message = ""
    @State private var undo: (() throws -> Void)?
    @State private var pending = true

    private struct Input: Equatable {
        let kind: IPTVMediaKind, query: CatalogQuery, years: [String], minutes: [String], languages: Set<String>, source: UUID?, profile: UUID, revision: UUID, order: CatalogOrder
    }
    private var input: Input { Input(kind: kind, query: query, years: years, minutes: minutes, languages: languages, source: library.selectedSourceID, profile: library.personalSession, revision: library.personalRevision, order: order) }
    private var compiled: CatalogQuery? {
        let values = years + minutes
        guard values.allSatisfy({ $0.isEmpty || Int($0) != nil }) else { return nil }
        var result = query
        result.minYear = Int(years[0]); result.maxYear = Int(years[1]); result.minMinutes = Int(minutes[0]); result.maxMinutes = Int(minutes[1])
        return result.isValid ? result : nil
    }
    var body: some View {
        List {
            Section(personalText("Critères", "Filters")) {
                if let source = library.selectedSource {
                    Text(personalText("Source · ", "Source · ") + source.name)
                }
                Picker(personalText("Type", "Type"), selection: $kind) {
                    ForEach(IPTVMediaKind.allCases, id: \.self) { Text(InterfaceLanguage.text($0.frenchTitle)).tag($0) }
                }
                TextField(personalText("Titre ou catégorie", "Title or category"), text: $query.text)
                TextField(personalText("Genre", "Genre"), text: $query.genre)
                TextField(personalText("Acteur ou réalisateur", "Cast or director"), text: $query.person)
                TextField(personalText("Année minimum", "From year"), text: $years[0])
                TextField(personalText("Année maximum", "To year"), text: $years[1])
                TextField(personalText("Durée minimum (min)", "Minimum duration (min)"), text: $minutes[0])
                TextField(personalText("Durée maximum (min)", "Maximum duration (min)"), text: $minutes[1])
                Picker(personalText("Tri", "Sort order"), selection: $order) {
                    ForEach(CatalogOrder.shelfOrders) { choice in Text(InterfaceLanguage.text(choice.title)).tag(choice) }
                }
                Picker(personalText("Historique", "Viewing history"), selection: $query.watched) {
                    Text(personalText("Tous", "All")).tag(CatalogWatchFilter.any)
                    Text(personalText("Vus", "Watched")).tag(CatalogWatchFilter.seen)
                    Text(personalText("Non vus", "Unwatched")).tag(CatalogWatchFilter.unseen)
                    Text(personalText("En cours", "In progress")).tag(CatalogWatchFilter.progress)
                }
                NavigationLink(personalText("Pays et langues", "Countries and languages") + " (\(languages.count))") {
                    List(library.queryLanguages(for: kind), id: \.self) { code in
                        Button((languages.contains(code) ? "✓ " : "") + code) {
                            if !languages.insert(code).inserted { languages.remove(code) }
                        }
                    }.personalListSurface()
                }
                Button(personalText("Effacer les critères", "Clear filters")) {
                    editing = nil; name = ""; query = CatalogQuery(); years = ["", ""]; minutes = ["", ""]; languages = []
                }
                if compiled == nil { Text(personalText("Plage ou valeur invalide.", "Invalid range or value.")).foregroundStyle(.red) }
            }
            if let compiled {
                Button(personalText("Voir dans le catalogue", "View in catalog")) {
                    library.presentSearch(kind: kind, query: compiled, languages: languages, order: order)
                }
            }
            if !library.personalProfile.isChild { rules }
            Section(personalText("Résultats", "Results") + " · \(results.items.count)") {
                if pending { ProgressView() }
                else if results.items.isEmpty { Text(personalText("Aucun titre correspondant.", "No matching titles.")) }
                else {
                    if !library.personalProfile.isChild { actions }
                    ForEach(Array(results.window(page: page, size: 32))) { item in
                        HStack {
                            if !library.personalProfile.isChild {
                                Button(selected.contains(item.id) ? "☑" : "☐") { if !selected.insert(item.id).inserted { selected.remove(item.id) } }
                                    .accessibilityLabel(personalText("Sélectionner ", "Select ") + item.name)
                                    .accessibilityAddTraits(selected.contains(item.id) ? .isSelected : [])
                            }
                            NavigationLink(item.name) { PersonalLibraryPanel(library: library, playback: playback, item: item) }
                        }.buttonStyle(.borderless)
                    }
                    if page > 0 { Button(personalText("Page précédente", "Previous page")) { page -= 1 } }
                    if page + 1 < results.pageCount(size: 32) { Button(personalText("Page suivante", "Next page")) { page += 1 } }
                }
            }
            if let undo {
                Button(personalText("Annuler la dernière action", "Undo last action")) {
                    do { try undo(); self.undo = nil } catch { message = error.localizedDescription }
                }
            }
            if !message.isEmpty { Text(message) }
        }
        .personalListSurface()
        .navigationTitle(personalText("Recherche et dossiers", "Search and folders"))
        .task(id: input) {
            pending = true; page = 0; selected = []; results = CatalogSlice()
            guard let compiled else { pending = false; return }
            do { try await Task.sleep(for: .milliseconds(150)) } catch { return }
            let found = await library.searchPersonal(kind: kind, query: compiled, languages: languages, order: order)
            guard !Task.isCancelled else { return }
            results = found; pending = false
        }
    }

    @ViewBuilder private var rules: some View {
        Section(personalText("Dossiers intelligents du Dock", "Dock smart folders")) {
            TextField(personalText("Nom du dossier", "Folder name"), text: $name)
            Button(editing == nil ? personalText("Créer le dossier", "Create folder") : personalText("Enregistrer la règle", "Save rule")) {
                guard let compiled else { return }
                var rule = SmartShelfRule(id: editing ?? UUID().uuidString, name: name, kind: kind, query: compiled, order: order, sourceID: library.selectedSourceID)
                rule.languageCodes = languages.isEmpty ? nil : languages.sorted()
                do { try library.editProfile { p in
                    if let n = p.smartShelves.firstIndex(where: { $0.id == rule.id }) {
                        rule.enabled = p.smartShelves[n].enabled
                        p.smartShelves[n] = rule
                    } else { p.smartShelves.append(rule) }
                }; editing = nil; name = "" } catch { message = error.localizedDescription }
            }.disabled(compiled == nil || name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            ForEach(library.personalProfile.smartShelves) { rule in
                VStack(alignment: .leading) {
                    Button(rule.name) {
                        editing = rule.id; name = rule.name; kind = rule.kind; query = rule.query; order = rule.order
                        years = [rule.query.minYear, rule.query.maxYear].map { $0.map(String.init) ?? "" }
                        minutes = [rule.query.minMinutes, rule.query.maxMinutes].map { $0.map(String.init) ?? "" }
                        languages = Set(rule.languageCodes ?? [])
                    }
                    Toggle(personalText("Afficher dans le Dock", "Show in Dock"), isOn: Binding(get: { library.ruleEnabled(rule) },
                                                                                             set: { library.setRuleEnabled(rule, $0) }))
                    Button(personalText("Supprimer", "Delete"), role: .destructive) {
                        do { try library.editProfile { $0.smartShelves.removeAll { $0.id == rule.id } } } catch { message = error.localizedDescription }
                    }
                }.buttonStyle(.borderless)
            }
        }
    }

    @ViewBuilder private var actions: some View {
        Text(personalText("Sélection dans ces résultats", "Selected within these results") + " · \(selected.count)")
        Button(personalText("Sélectionner cette page", "Select this page")) { selected.formUnion(results.window(page: page, size: 32).map(\.id)) }
        if !selected.isEmpty {
            Button(personalText("Ajouter aux favoris", "Add to favorites")) {
                let items = selected.compactMap { results.item(id: $0) }
                let old = Dictionary(uniqueKeysWithValues: items.map { ($0.id, library.isFavorite($0, in: FavoritePresets.defaultID(for: $0.kind))) })
                library.setFavorite(items, enabled: true); undo = { library.setFavorite(items, enabled: false, restore: old) }; selected = []
            }
            ForEach(library.personalProfile.collections) { collection in
                Button("+ " + collection.name) {
                    do {
                        let added = selected.subtracting(collection.itemIDs)
                        try library.editProfile { p in if let n = p.collections.firstIndex(where: { $0.id == collection.id }) { p.collections[n].itemIDs += added.sorted() } }
                        undo = { try library.editProfile { p in if let n = p.collections.firstIndex(where: { $0.id == collection.id }) { p.collections[n].itemIDs.removeAll { added.contains($0) } } } }
                        selected = []
                    } catch { message = error.localizedDescription }
                }
            }
            ForEach([true, false], id: \.self) { viewed in
                Button(viewed ? personalText("Marquer vus", "Mark watched") : personalText("Marquer non vus", "Mark unwatched")) {
                    let ids = Set(selected.compactMap { results.item(id: $0) }.map { library.historyID(for: $0) })
                    let saved = playback.history
                    for id in ids { playback.setWatched(id, viewed) }
                    undo = { playback.restoreHistoryEntries(ids, from: saved) }; selected = []
                }
            }
            Button(personalText("Masquer la sélection", "Hide selection")) {
                let ids = selected.subtracting(library.personalProfile.hiddenIDs)
                do { try library.editProfile { $0.hiddenIDs.formUnion(ids) }; undo = { try library.editProfile { $0.hiddenIDs.subtract(ids) } }; selected = [] }
                catch { message = error.localizedDescription }
            }
        }
    }
}

struct PersonalAddedTitles: View {
    @ObservedObject var library: IPTVLibrary
    let changes: PersonalCatalogueChanges
    @State private var titles: [IPTVItem] = []
    var body: some View {
        List(titles) { item in Button(item.name) { library.presentPersonalItem(item) } }.navigationTitle(personalText("Ajouts", "Additions"))
            .personalListSurface()
            .task(id: changes.observedAt) { titles = await library.changedItems(changes) }
    }
}
