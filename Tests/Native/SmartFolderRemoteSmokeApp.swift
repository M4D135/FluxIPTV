#if os(tvOS) && FLUX_CATALOG_UI_TESTING
import SwiftUI

/// Run the production filter panel against one local movie and a fresh profile domain.
@main @MainActor private struct TVCatalogUISmoke: App {
    @StateObject private var library: IPTVLibrary
    @StateObject private var playback = PlaybackController()
    init() {
        let suite = "dock.smart." + UUID(uuidString: ProcessInfo.processInfo.environment["FLUX_SMART_FIXTURE"]!)!.uuidString
        let source = IPTVSource(id: UUID(uuidString: "62D35A88-F112-4D9C-8E1B-1BA2F75C422C")!, name: "Locale", kind: .m3uFile)
        let movie = IPTVItem(id: suite + "-movie", sourceID: source.id, name: "Le film", group: "Films", logoURL: nil,
                             kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil)
        let library = IPTVLibrary(catalogFixture: source, items: [movie], kind: .movie)
        let root = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent(suite)
        try! library.usePersonalFixture(PersonalLibraryStore(directory: root), defaults: { UserDefaults(suiteName: suite + "." + $0)! })
        UserDefaults.standard.set("fr", forKey: InterfaceLanguage.preferenceKey)
        _library = StateObject(wrappedValue: library)
    }
    var body: some Scene {
        WindowGroup {
            NavigationStack {
                PersonalSearchPanel(library: library, playback: playback)
                    .onReceive(playback.$history) { library.updatePersonalHistory($0) }
                    .overlay(alignment: .topTrailing) {
                        Text(library.ruleLists.first.map { "Dossier · " + $0.name + " · " + String($0.itemIDs.count) } ?? "Aucun dossier")
                            .accessibilityIdentifier("fixture-smart-result")
                            .allowsHitTesting(false)
                    }
            }
        }
    }
}
#endif
