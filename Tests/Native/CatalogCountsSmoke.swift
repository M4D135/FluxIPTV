import Foundation

/// Runs against an isolated catalogue and preferences suite, without network or accounts.
enum CatalogCountsSmoke {
    @MainActor static func run() async throws {
        let suite = "flux.catalog-counts.test." + UUID().uuidString
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        let source = IPTVSource(id: UUID(), name: "Bibliothèque", kind: .m3uFile)
        func title(_ id: String, _ group: String, _ kind: IPTVMediaKind = .live) -> IPTVItem {
            IPTVItem(id: id, sourceID: source.id, name: id, group: group, logoURL: nil,
                     kind: kind, directURL: nil, xtreamStreamID: nil, fileExtension: nil)
        }
        let france = title("Paris", "FR | Nouvelles"), spain = title("Madrid", "ES | Nouvelles")
        let germany = title("Berlin", "DE | Nouvelles"), film = title("Film", "Cinéma", .movie)
        let items = [france, spain, germany, film, france]
        let library = IPTVLibrary(catalogFixture: source, items: items, kind: .live, browsingDefaults: defaults)
        let list = library.currentPresets.first(where: \.isDefault)!
        library.toggleCountry("FR")
        library.toggleCountry("ES")
        library.selectedPresetID = list.id
        while library.isFiltering { try await Task.sleep(nanoseconds: 1_000_000) }
        precondition(library.catalogResults.all.items.isEmpty && library.favoriteCount(list) == 0)
        precondition(library.catalogCount(.live) == 3 && library.scopeCount() == 2)
        precondition(library.scopeCount(group: france.group) == 1 && !library.scopeGroups.contains(germany.group))

        library.toggleFavorite(spain, in: list.id)
        let refreshed = library.presets.list(id: list.id)!
        precondition(library.favoriteCount(refreshed) == 1)
        let filmList = library.presets.lists(for: .movie).first(where: \.isDefault)!
        library.toggleFavorite(film, in: filmList.id)
        precondition(library.favoriteCount(library.presets.list(id: filmList.id)!) == 1)
        library.selectedPresetID = nil
        library.flushBrowsingPreferences()
        let reopened = IPTVLibrary(catalogFixture: source, items: items, kind: .live, browsingDefaults: defaults)
        precondition(reopened.countryCodes == ["FR", "ES"] && reopened.scopeCount() == 2)
        precondition(reopened.catalogCount(.series) == 0)
        let unavailable = IPTVLibrary(unavailableCatalogFixture: IPTVSource(id: UUID(), name: "Absent", kind: .xtream), kind: .live)
        precondition(unavailable.scopeCount() == nil && unavailable.catalogCount(.live) == nil)

        var old = try JSONDecoder().decode(IPTVSource.self, from: JSONEncoder().encode(source))
        precondition(old.catalogTotals == nil)
        old.recordCounts(CatalogIndex([france, spain, film]).totals(excluding: [.movie]))
        precondition(old.catalogTotals == ["live": 2, "series": 0])
        old.recordCounts(CatalogIndex([film]).totals(excluding: [.live]))
        let persisted = try JSONDecoder().decode(IPTVSource.self, from: JSONEncoder().encode(old))
        precondition(persisted.catalogTotals == ["live": 2, "movie": 1, "series": 0])
        print("PASS: TV totals, multi-country lists, unvisited movie favorites, source migration, partial response and relaunch")
    }
}
