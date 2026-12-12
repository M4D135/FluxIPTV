#if os(iOS) && FLUX_CATALOG_UI_TESTING
import SwiftUI

@main @MainActor private struct TouchLibrarySmokeApp: App {
    @StateObject private var library: IPTVLibrary
    @StateObject private var playback = PlaybackController()
    private let movie: IPTVItem

    init() {
        let source = IPTVSource(id: UUID(), name: "Bibliothèque locale", kind: .m3uFile)
        func film(_ id: String, _ name: String) -> IPTVItem {
            IPTVItem(id: id, sourceID: source.id, name: name, group: "Films", logoURL: nil,
                     kind: .movie, directURL: nil, xtreamStreamID: nil, fileExtension: nil,
                     details: IPTVDetails(year: "2020", duration: "90", tmdbID: "123"))
        }
        let title = film("ios-1", "La côte HD")
        movie = title
        _library = StateObject(wrappedValue: IPTVLibrary(catalogFixture: source,
            items: [title, film("ios-2", "La côte 4K")], kind: .movie))
    }
    var body: some Scene {
        WindowGroup {
            ContentView(fixtureSelection: movie)
                .environmentObject(library).environmentObject(playback)
                .preferredColorScheme(.dark)
        }
    }
}
#endif
