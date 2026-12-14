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

struct PersonalBackupView: View {
    @ObservedObject var library: IPTVLibrary
    @Environment(\.dismiss) private var dismiss
    @State private var document: Data?
    @State private var preview: PersonalBackupTransfer.Preview?
    @State private var pairing: [String: UUID] = [:]
    @State private var status = ""
    @State private var revision = UUID()
    @State private var matching = false
    @State private var resolvedItems: [String: IPTVItem] = [:]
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
                Button("Sauvegarder sur cet appareil") { attempt {
                    try exported().write(to: localArchive(), options: .atomic)
                    status = InterfaceLanguage.text("Sauvegarde enregistrée.")
                } }
                Button("Examiner la sauvegarde locale") { attempt { try inspect(try readArchive(localArchive())) } }
                TextField("Coller une sauvegarde JSON", text: $importText)
                Button("Examiner le texte") { attempt { try inspect(Data(importText.utf8)) } }
                #else
                Button("Exporter les profils") { attempt {
                    output = LibraryBackupFile(try exported())
                    exporting = true
                } }
                Button("Examiner un fichier") { importing = true }
                #endif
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
                                set: { value in pairing[alias] = value; requestPreview() }
                            )) {
                                Text("Aucune correspondance").tag(nil as UUID?)
                                ForEach(library.sources) { source in Text(verbatim: source.name).tag(Optional(source.id)) }
                            }
                        }
                    }
                    Text("Profils : \(preview.profiles.count) · Reconnus : \(preview.matched) · Absents : \(preview.missing) · Ambigus : \(preview.ambiguous)")
                    if matching { ProgressView() }
                    Button("Ajouter les profils") { attempt { try restore() } }.disabled(matching)
                }
                if !status.isEmpty { Text(verbatim: status).accessibilityLabel(Text(verbatim: status)) }
                Button("Fermer") { dismiss() }
            }
            .padding(Desk.pt(28))
            .frame(maxWidth: Desk.pt(780), alignment: .leading)
            .fluxWindow(radius: Desk.pt(26))
        }
        .task(id: revision) { await refreshPreview() }
        .onChange(of: library.sources.map(\.id)) { _, _ in
            let available = Set(library.sources.map(\.id))
            pairing = pairing.filter { available.contains($0.value) }
            requestPreview()
        }
        .onChange(of: library.personalSession) { _, _ in dismiss() }
        #if !os(tvOS)
        .fileExporter(isPresented: $exporting, document: output, contentType: .json, defaultFilename: "Dock-IPTV-profils") { result in
            if case .failure = result { status = InterfaceLanguage.text("Écriture du fichier impossible.") }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
            attempt {
                let url = try result.get()
                let accessible = url.startAccessingSecurityScopedResource()
                defer { if accessible { url.stopAccessingSecurityScopedResource() } }
                try inspect(try readArchive(url))
            }
        }
        #endif
    }

    private func attempt(_ action: () throws -> Void) {
        do { status = ""; try action() }
        catch let e as PersonalLibraryError { status = InterfaceLanguage.text(e.localizedDescription) }
        catch { status = InterfaceLanguage.text("Le fichier ne peut pas être lu ou enregistré.") }
    }

    private func readArchive(_ url: URL) throws -> Data {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let data = try handle.read(upToCount: PersonalBackup.maximumBytes + 1) ?? Data()
        guard data.count <= PersonalBackup.maximumBytes else { throw PersonalLibraryError.invalid("La sauvegarde dépasse 2 Mio.") }
        return data
    }

    #if os(tvOS)
    private func localArchive() throws -> URL {
        let dir = try FileManager.default.url(for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        return dir.appendingPathComponent("Dock-IPTV-profils.json")
    }
    #endif

    private func inspect(_ data: Data) throws {
        document = nil; preview = nil; pairing = [:]; resolvedItems = [:]
        matching = false; revision = UUID()
        let inspected = try PersonalBackupTransfer.preview(data, pairing: [:], contains: { _ in false })
        document = data; preview = inspected
    }

    private func requestPreview() {
        guard document != nil else { return }
        matching = true
        resolvedItems = [:]
        revision = UUID()
    }

    private func refreshPreview() async {
        guard matching, let document else { return }
        let token = revision, assignments = pairing
        do {
            var needed = Set<String>()
            _ = try PersonalBackupTransfer.preview(document, pairing: assignments) { needed.insert($0); return false }
            let items = await library.itemsForBackup(needed)
            guard !Task.isCancelled, revision == token, !library.personalProfile.isChild else { return }
            preview = try PersonalBackupTransfer.preview(document, pairing: assignments, contains: { items[$0] != nil })
            resolvedItems = items
            matching = false
        } catch {
            guard !Task.isCancelled, revision == token else { return }
            preview = nil; resolvedItems = [:]; matching = false
            status = InterfaceLanguage.text("Le fichier ne peut pas être lu ou enregistré.")
        }
    }

    private func exported() throws -> Data {
        guard !library.personalProfile.isChild else { throw PersonalLibraryError.invalid("Accès protégé.") }
        let profiles = try library.personalDocument.profiles.map { original in
            var profile = original
            let defaults = PersonalProfileStorage.defaults(for: profile.id)
            let decoder = JSONDecoder()
            if let bytes = defaults.data(forKey: "fluxiptv.favoritePresets.v2") {
                let favorites = try decoder.decode(FavoritePresets.self, from: bytes)
                profile.portableState.favoriteLists = favorites.lists.map {
                    PersonalFavoriteList(id: $0.id, name: $0.name, kind: $0.kind, itemIDs: $0.itemIDs.sorted(), isDefault: $0.isDefault)
                }
            } else if profile.id == library.personalDocument.activeProfileID {
                profile.portableState.favoriteLists = library.presets.lists.map {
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
        return try PersonalBackupTransfer.exporting(profiles)
    }

    private func restore() throws {
        guard !matching, let preview, !library.personalProfile.isChild else { throw PersonalLibraryError.invalid("Accès protégé.") }
        var domains: [String] = []
        do {
            try library.modifyProfiles { draft in
                for var p in preview.profiles {
                    p.id = UUID().uuidString
                    draft.profiles.append(p)
                }
                _ = try draft.validated()
                for p in draft.profiles.suffix(preview.profiles.count) {
                    let defaults = PersonalProfileStorage.defaults(for: p.id)
                    domains.append((Bundle.main.bundleIdentifier ?? "DockIPTV") + ".profile." + p.id)
                    let encoder = JSONEncoder()
                    let history = ViewingHistory(portable: p.portableState.history)
                    var playback = PlaybackSettings()
                    playback.languagePolicy = p.portableState.audioPreferences.policy
                    let settings = try encoder.encode(playback)
                    let f = try encoder.encode(FavoritePresets(portable: p.portableState.favoriteLists))
                    let d = try encoder.encode(DockShelf(portable: p.portableState.dockSections, lookup: { resolvedItems[$0] }))
                    let h = try encoder.encode(history)
                    #if os(tvOS)
                    // tvOS stops an application whose preferences pass 1 MiB.
                    guard f.count + d.count + h.count + settings.count <= PersonalLibraryStore.preferencesBudget else {
                        throw PersonalLibraryError.invalid("Écriture du profil impossible.")
                    }
                    #endif
                    defaults.set(f, forKey: "fluxiptv.favoritePresets.v2")
                    defaults.set(d, forKey: DockShelf.storageKey)
                    defaults.set(h, forKey: "fluxiptv.history.v1")
                    defaults.set(settings, forKey: "fluxiptv.playback.settings.v1")
                    guard defaults.synchronize() else { throw PersonalLibraryError.invalid("Écriture du profil impossible.") }
                }
            }
        } catch {
            for domain in domains { UserDefaults.standard.removePersistentDomain(forName: domain) }
            throw error
        }
        status = InterfaceLanguage.text("Profils ajoutés.")
        self.document = nil
        self.preview = nil
        self.resolvedItems = [:]
    }
}
