import SwiftUI
import UniformTypeIdentifiers

#if !os(tvOS)
private struct LibraryBackupFile: FileDocument {
    static var readableContentTypes: [UTType] { [.json] }
    let data: Data
    init(_ data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws {
        guard let bytes = configuration.file.regularFileContents, bytes.count <= PersonalBackup.maximumBytes else {
            throw PersonalLibraryError.invalid("Fichier de sauvegarde invalide.")
        }
        data = bytes
    }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
}
#endif

/// Parsing and validating a backup can take longer than a change of pairing.
private actor ProfileArchive {
    static let shared = ProfileArchive()

    enum Input: Sendable {
        case file(URL), text(String), data(Data)
    }

    private func read(_ input: Input) throws -> Data {
        switch input {
        case .data(let data): return data
        case .text(let text):
            guard text.utf8.count <= PersonalBackup.maximumBytes else { throw PersonalLibraryError.invalid("La sauvegarde dépasse 2 Mio.") }
            return Data(text.utf8)
        case .file(let url):
            #if os(macOS)
            let accessible = url.startAccessingSecurityScopedResource()
            defer { if accessible { url.stopAccessingSecurityScopedResource() } }
            #endif
            let handle = try FileHandle(forReadingFrom: url)
            defer { try? handle.close() }
            let data = try handle.read(upToCount: PersonalBackup.maximumBytes + 1) ?? Data()
            guard data.count <= PersonalBackup.maximumBytes else { throw PersonalLibraryError.invalid("La sauvegarde dépasse 2 Mio.") }
            return data
        }
    }

    func inspect(_ input: Input, pairing: [String: UUID], items: [String: IPTVItem]? = nil) throws
        -> (data: Data, preview: PersonalBackupTransfer.Preview, needed: Set<String>) {
        try Task.checkCancellation()
        let data = try read(input)
        try Task.checkCancellation()
        var needed = Set<String>()
        let preview = try PersonalBackupTransfer.preview(data, pairing: pairing) { id in
            if let items { return items[id] != nil }
            needed.insert(id)
            return false
        }
        return (data, preview, needed)
    }
}

struct PersonalBackupView: View {
    @ObservedObject var library: IPTVLibrary
    @Environment(\.dismiss) private var dismiss
    @State private var document: ProfileArchive.Input?
    @State private var preview: PersonalBackupTransfer.Preview?
    @State private var pairing: [String: UUID] = [:]
    @State private var status = ""
    @State private var restoring = false
    @State private var preparingExport = false
    @State private var revision = UUID()
    @State private var matching = false
    @State private var matchedRevision: UUID?
    @State private var resolvedItems: [String: IPTVItem] = [:]
    @State private var resolvedEpisodes: [String: DockShortcut] = [:]
    #if os(tvOS)
    @State private var importText = ""
    #else
    @State private var importing = false
    @State private var exporting = false
    @State private var output: LibraryBackupFile?
    #endif

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Desk.pt(16)) {
                Text("Sauvegarde des profils").font(.title.bold())
                Text("L’import ajoute de nouveaux profils. Choisissez la source de destination avant de confirmer.")
                #if os(tvOS)
                Button("Sauvegarder sur cet appareil") { preparingExport = true }
                    .disabled(restoring || preparingExport || matching)
                Button("Examiner la sauvegarde locale") { inspect { .file(try localArchive()) } }
                    .disabled(restoring || preparingExport)
                TextField("Coller une sauvegarde JSON", text: $importText)
                    .disabled(restoring)
                    .onChange(of: importText) { _, _ in clearPreview() }
                Button("Examiner le texte") { inspect { .text(importText) } }
                    .disabled(restoring || preparingExport)
                #else
                Button("Exporter les profils") { preparingExport = true }
                    .disabled(restoring || preparingExport || matching || exporting)
                Button("Examiner un fichier") { importing = true }.disabled(restoring || preparingExport)
                #endif
                if preparingExport || restoring || (matching && preview == nil) { ProgressView() }
                if let preview {
                    Text(verbatim: [
                        personalText("Favoris", "Favorites") + " · \(preview.summary.favorites)",
                        personalText("Collections", "Collections") + " · \(preview.summary.collections)",
                        personalText("Historique", "History") + " · \(preview.summary.history)",
                        personalText("Corrections", "Overrides") + " · \(preview.summary.corrections)"
                    ].joined(separator: "   "))
                    ForEach(preview.sourceAliases, id: \.self) { alias in
                        VStack(alignment: .leading) {
                            Text(verbatim: String(alias.prefix(12))).font(.caption.monospaced())
                            Picker("Associer à la source", selection: Binding<UUID?>(
                                get: { pairing[alias] },
                                set: { value in
                                    guard pairing[alias] != value else { return }
                                    pairing[alias] = value
                                    requestPreview()
                                }
                            )) {
                                Text("Aucune correspondance").tag(nil as UUID?)
                                ForEach(library.sources) { source in Text(verbatim: source.name).tag(Optional(source.id)) }
                            }.disabled(restoring || preparingExport)
                        }
                    }
                    Text("Profils : \(preview.profiles.count) · Reconnus : \(preview.matched) · Absents : \(preview.missing) · Ambigus : \(preview.ambiguous)")
                    if matching { ProgressView() }
                    Button("Ajouter les profils") { restoring = true }.disabled(restoring || matching || preparingExport)
                }
                if !status.isEmpty { Text(verbatim: status).accessibilityLabel(Text(verbatim: status)) }
                Button("Fermer") { dismiss() }
            }
            .padding(Desk.pt(28))
            .frame(maxWidth: Desk.pt(780), alignment: .leading)
            .fluxWindow(radius: Desk.pt(26))
        }
        .task(id: revision) { await refreshPreview() }
        .task(id: restoring) { if restoring { await restore() } }
        .task(id: preparingExport) { await prepareExport() }
        .onChange(of: library.personalRevision) { _, _ in
            // A provider can give the same number to a different title.
            if !pairing.isEmpty { requestPreview() }
        }
        .onChange(of: library.sources.map(\.id)) { _, _ in
            let available = Set(library.sources.map(\.id))
            guard pairing.values.contains(where: { !available.contains($0) }) else { return }
            pairing = pairing.filter { available.contains($0.value) }
            requestPreview()
        }
        .onChange(of: library.personalSession) { _, _ in dismiss() }
        #if !os(tvOS)
        .fileExporter(isPresented: $exporting, document: output, contentType: .json, defaultFilename: "Dock-IPTV-profils") { result in
            if case .failure = result { status = InterfaceLanguage.text("Écriture du fichier impossible.") }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
            inspect { .file(try result.get()) }
        }
        #endif
    }

    private func attempt(_ action: () throws -> Void) {
        do { status = ""; try action() }
        catch let e as PersonalLibraryError { status = InterfaceLanguage.text(e.localizedDescription) }
        catch { status = InterfaceLanguage.text("Le fichier ne peut pas être lu ou enregistré.") }
    }

    #if os(tvOS)
    private func localArchive() throws -> URL {
        let dir = try FileManager.default.url(for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        return dir.appendingPathComponent("Dock-IPTV-profils.json")
    }
    #endif

    private func clearPreview() {
        document = nil; preview = nil; pairing = [:]; resolvedItems = [:]; resolvedEpisodes = [:]
        matching = false; revision = UUID()
    }

    private func inspect(_ input: () throws -> ProfileArchive.Input) {
        clearPreview()
        attempt {
            document = try input()
            requestPreview()
        }
    }

    private func requestPreview() {
        guard document != nil else { return }
        matching = true
        resolvedItems = [:]; resolvedEpisodes = [:]
        revision = UUID()
    }

    private func refreshPreview() async {
        guard !Task.isCancelled, matching, let document, !library.personalProfile.isChild else { return }
        let token = revision, assignments = pairing, session = library.personalSession
        let catalog = library.personalRevision
        do {
            let inspection = try await ProfileArchive.shared.inspect(document, pairing: assignments)
            guard !Task.isCancelled, revision == token, session == library.personalSession else { return }
            let data = ProfileArchive.Input.data(inspection.data)
            self.document = data
            if inspection.needed.isEmpty {
                preview = inspection.preview
            } else {
                var items = await library.itemsForBackup(inspection.needed)
                guard !Task.isCancelled, revision == token, session == library.personalSession else { return }
                let episodes = episodeShortcuts(in: &items)
                let resolved = try await ProfileArchive.shared.inspect(data, pairing: assignments, items: items)
                guard !Task.isCancelled, revision == token, session == library.personalSession else { return }
                preview = resolved.preview
                resolvedItems = items
                resolvedEpisodes = episodes
            }
            matchedRevision = catalog
            matching = false
        } catch {
            guard !Task.isCancelled, revision == token, session == library.personalSession else { return }
            clearPreview()
            status = InterfaceLanguage.text((error as? PersonalLibraryError)?.localizedDescription ?? "Le fichier ne peut pas être lu ou enregistré.")
        }
    }

    private func prepareExport() async {
        guard preparingExport, !Task.isCancelled else { return }
        let session = library.personalSession
        defer { if !Task.isCancelled { preparingExport = false } }
        status = ""
        do {
            let data = try await ProfileArchive.shared.exported(document: library.personalDocument, presets: library.presets)
            guard !Task.isCancelled, session == library.personalSession, !library.personalProfile.isChild else { return }
            #if os(tvOS)
            try await ProfileArchive.shared.save(data, to: localArchive())
            guard !Task.isCancelled, session == library.personalSession else { return }
            clearPreview()
            status = InterfaceLanguage.text("Sauvegarde enregistrée.")
            #else
            output = LibraryBackupFile(data)
            exporting = true
            #endif
        } catch {
            guard !Task.isCancelled, session == library.personalSession else { return }
            status = InterfaceLanguage.text((error as? PersonalLibraryError)?.localizedDescription ?? "Le fichier ne peut pas être lu ou enregistré.")
        }
    }

    // The season cache can evict a parent between preview and confirmation.
    private func episodeShortcuts(in items: inout [String: IPTVItem]) -> [String: DockShortcut] {
        var episodes: [String: DockShortcut] = [:]
        for (id, episode) in items where episode.kind == .series && !episode.isSeriesCollection && id.contains(":episode:") {
            guard let parent = library.seriesID(ofEpisode: id),
                  let series = library.itemForBackup(parent), series.isSeriesCollection,
                  series.sourceID == episode.sourceID else {
                items[id] = nil
                continue
            }
            episodes[id] = DockShortcut(series: series, episode: episode)
        }
        return episodes
    }

    private func restore() async {
        defer { restoring = false }
        guard !Task.isCancelled, !matching, pairing.isEmpty || matchedRevision == library.personalRevision,
              let preview, !library.personalProfile.isChild,
              library.personalStoreError == nil else { return }
        let token = revision, session = library.personalSession
        let profiles = preview.profiles.map { original in
            var profile = original
            profile.id = UUID().uuidString
            // Apple supplies all default lists even if the backup omits them.
            let reserved = Set(IPTVMediaKind.allCases.map { FavoritePresets.defaultID(for: $0) })
            for index in profile.portableState.favoriteLists.indices {
                let list = profile.portableState.favoriteLists[index]
                if !list.isDefault, reserved.contains(list.id) {
                    profile.portableState.favoriteLists[index].id = UUID().uuidString
                }
            }
            return profile
        }
        status = ""
        do {
            try await ProfileArchive.shared.stage(profiles, addingTo: library.personalDocument,
                                                  items: resolvedItems, episodes: resolvedEpisodes)
            try Task.checkCancellation()
            guard token == revision, session == library.personalSession,
                  pairing.isEmpty || matchedRevision == library.personalRevision else { throw CancellationError() }
            try library.modifyProfiles { $0.profiles.append(contentsOf: profiles) }
            status = InterfaceLanguage.text("Profils ajoutés.")
            clearPreview()
        } catch {
            // These new domains are invisible until the document commits.
            for profile in profiles { PersonalProfileStorage.removeDomain(for: profile.id) }
            guard !Task.isCancelled, !(error is CancellationError), token == revision, session == library.personalSession else { return }
            status = InterfaceLanguage.text((error as? PersonalLibraryError)?.localizedDescription ?? "Le fichier ne peut pas être lu ou enregistré.")
        }
    }
}

private extension ProfileArchive {
    private func restoredDock(_ folders: [PersonalDockSection], items: [String: IPTVItem], episodes: [String: DockShortcut]) -> DockShelf {
        var dock = DockShelf(portable: folders, lookup: { items[$0] })
        // A custom icon replaces the portable "folder" marker. A parent
        // must still be a folder for the dock to reach its children.
        for parent in Set(folders.compactMap(\.parentID)) { dock.setFolded(parent, true) }
        return dock.presenting { episodes[$0.id] ?? $0 }
    }

    func stage(_ profiles: [PersonalProfile], addingTo document: PersonalLibraryDocument,
               items: [String: IPTVItem], episodes: [String: DockShortcut]) throws {
        try Task.checkCancellation()
        var draft = document
        draft.profiles.append(contentsOf: profiles)
        _ = try draft.validated()
        for p in profiles {
            try Task.checkCancellation()
            let encoder = JSONEncoder()
            let history = ViewingHistory(portable: p.portableState.history)
            var playback = PlaybackSettings()
            playback.languagePolicy = p.portableState.audioPreferences.policy
            let settings = try encoder.encode(playback)
            let f = try encoder.encode(FavoritePresets(portable: p.portableState.favoriteLists))
            let d = try encoder.encode(restoredDock(p.portableState.dockSections, items: items, episodes: episodes))
            let h = try encoder.encode(history)
            #if os(tvOS)
            // tvOS stops an application whose preferences pass 1 MiB.
            guard f.count + d.count + h.count + settings.count <= PersonalLibraryStore.preferencesBudget else {
                throw PersonalLibraryError.invalid("Écriture du profil impossible.")
            }
            #endif
            try Task.checkCancellation()
            let defaults = PersonalProfileStorage.defaults(for: p.id)
            defaults.set(f, forKey: "fluxiptv.favoritePresets.v2")
            defaults.set(d, forKey: DockShelf.storageKey)
            defaults.set(h, forKey: "fluxiptv.history.v1")
            defaults.set(settings, forKey: "fluxiptv.playback.settings.v1")
            guard defaults.synchronize() else { throw PersonalLibraryError.invalid("Écriture du profil impossible.") }
        }
    }

    #if os(tvOS)
    func save(_ data: Data, to url: URL) throws {
        try Task.checkCancellation()
        try data.write(to: url, options: .atomic)
    }
    #endif

    func exported(document: PersonalLibraryDocument, presets: FavoritePresets) throws -> Data {
        guard document.activeProfile?.isChild == false else { throw PersonalLibraryError.invalid("Accès protégé.") }
        let profiles = try document.profiles.map { original in
            try Task.checkCancellation()
            var profile = original
            let defaults = PersonalProfileStorage.defaults(for: profile.id)
            let decoder = JSONDecoder()
            if let bytes = defaults.data(forKey: "fluxiptv.favoritePresets.v2") {
                let favorites = try decoder.decode(FavoritePresets.self, from: bytes)
                profile.portableState.favoriteLists = favorites.lists.map {
                    PersonalFavoriteList(id: $0.id, name: $0.name, kind: $0.kind, itemIDs: $0.itemIDs.sorted(), isDefault: $0.isDefault)
                }
            } else if profile.id == document.activeProfileID {
                profile.portableState.favoriteLists = presets.lists.map {
                    PersonalFavoriteList(id: $0.id, name: $0.name, kind: $0.kind, itemIDs: $0.itemIDs.sorted(), isDefault: $0.isDefault)
                }
            }
            if let bytes = defaults.data(forKey: DockShelf.storageKey) {
                let dock = try decoder.decode(DockShelf.self, from: bytes)
                let old = Dictionary(uniqueKeysWithValues: profile.portableState.dockSections.map { ($0.id, $0) })
                profile.portableState.dockSections = dock.sections.map { section in
                    let absent = old[section.id]?.itemIDs.filter { $0.hasPrefix("unresolved:") } ?? []
                    return PersonalDockSection(id: section.id, name: section.name, itemIDs: section.shortcuts.map(\.id) + absent,
                                               parentID: section.parentID, symbol: section.symbol ?? (section.folded ? "folder" : nil))
                }
            }
            if let bytes = defaults.data(forKey: "fluxiptv.history.v1") {
                let history = try decoder.decode(ViewingHistory.self, from: bytes)
                let previous = Dictionary(uniqueKeysWithValues: profile.portableState.history.map { ($0.id, $0) })
                profile.portableState.history = history.entries.values.sorted { $0.id < $1.id }.map {
                    PersonalProgress(id: $0.id, seconds: $0.seconds, duration: $0.duration, completed: $0.completed, updated: $0.updated,
                                     resumeAt: $0.resumeAt, seriesID: previous[$0.id]?.seriesID, season: previous[$0.id]?.season, episode: previous[$0.id]?.episode)
                }
            }
            if let bytes = defaults.data(forKey: "fluxiptv.playback.settings.v1") {
                let policy = try decoder.decode(PlaybackSettings.self, from: bytes).languagePolicy
                profile.portableState.audioPreferences = PersonalAudioPreferences(policy)
            }
            return profile
        }
        try Task.checkCancellation()
        return try PersonalBackupTransfer.exporting(profiles)
    }
}
