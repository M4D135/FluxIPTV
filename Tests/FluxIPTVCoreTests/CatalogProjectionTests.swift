import XCTest
@testable import FluxIPTVCore

final class CatalogProjectionTests: XCTestCase {
    let source = UUID()
    func movie(_ id: String, _ name: String, year: String = "2024", tmdb: String? = "41", director: String? = nil,
               source: UUID? = nil) -> IPTVItem {
        IPTVItem(id: id, sourceID: source ?? self.source, name: name, group: "Films", logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: id, fileExtension: "mp4",
                 details: IPTVDetails(year: year, duration: "1h28", genre: "Comédie", director: director, tmdbID: tmdb))
    }

    func testVisibleWorksKeepAllRawVersionsSearchable() throws {
        let hd = movie("a", "Film HD"), uhd = movie("b", "Film 4K"), unrelated = movie("c", "Film 2", tmdb: "42")
        let index = CatalogIndex([hd, uhd, unrelated])
        XCTAssertEqual(index.items.count, 3)
        XCTAssertEqual(index.unfiltered(.movie).all.items.map(\.id), ["a", "c"])
        XCTAssertEqual(try index.matching(kind: .movie, search: "4k").all.items.map(\.id), ["b"])
        XCTAssertEqual(try index.count(kind: .movie, search: "film"), 2)
        XCTAssertEqual(try index.matching(kind: .movie, search: "", membership: ["b"]).all.items.count, 1)
        var pref = CatalogVersionPreferences()
        XCTAssertTrue(pref.choose("b", for: hd, in: index.versions))
        let restored = CatalogVersionPreferences.decoded(try JSONEncoder().encode(pref))
        XCTAssertEqual(index.versions.choice(for: hd, preferences: restored).id, uhd.id)
        XCTAssertEqual(CatalogIndex([hd]).versions.choice(for: hd, preferences: restored).id, hd.id)
        XCTAssertEqual(CatalogIndex([uhd, hd]).versions.choice(for: hd, preferences: restored).id, uhd.id)
    }

    func testProgressFilterUsesTheSavedAnchorWhenTheOriginalVersionIsAbsent() throws {
        let hd = movie("a", "Film HD"), uhd = movie("b", "Film 4K"), unrelated = movie("c", "Film 2", tmdb: "42")
        let working = CatalogIndex([hd, uhd, unrelated]), refreshed = CatalogIndex([hd, unrelated])
        let work = try XCTUnwrap(working.versions.key(for: uhd.id))
        var history = ViewingHistory()
        history.record(id: uhd.id, seconds: 100, duration: 3600)
        for index in [working, refreshed] {
            let progress = try index.matching(kind: .movie, search: "", countryCodes: [],
                query: CatalogQuery(watched: .progress), history: history, historyAnchors: [work: uhd.id])
            XCTAssertEqual(progress.all.items.map(\.id), [hd.id])
        }
    }

    func testEditionsYearsSourcesAndAmbiguousRecordsRemainSeparate() throws {
        let titles = [movie("a","Film HD"), movie("b","Film Extended HD"), movie("c","Film HD",year: "1980"),
                      movie("d","Film HD",year: ""), movie("e","Film HD",source: UUID())]
        XCTAssertEqual(CatalogIndex(titles).unfiltered(.movie).all.items.count, titles.count)
    }

    func testReplayOfCompletedWorkKeepsPositionAndManualMarkCanBeUndone() {
        let hd = movie("a","Film HD"), uhd = movie("b","Film 4K"), versions = CatalogVersions([hd,uhd])
        let first = Date(timeIntervalSince1970: 1), last = Date(timeIntervalSince1970: 2)
        var history = ViewingHistory()
        history.record(id: hd.id, seconds: 1000, duration: 1000, now: first)
        history.record(id: uhd.id, seconds: 240, duration: 1000, now: last)
        var merged = versions.reconciledHistory(history)
        XCTAssertEqual(merged.resumeSeconds(for: hd.id),240); XCTAssertEqual(merged.entries[hd.id]?.completed,true)
        history = ViewingHistory(); history.record(id: uhd.id, seconds: 150, duration: 1000, now: last)
        history.markWatched(id: uhd.id)
        merged = versions.reconciledHistory(history); merged.markUnwatched(id: hd.id)
        XCTAssertEqual(merged.resumeSeconds(for: hd.id),150); XCTAssertEqual(merged.entries[hd.id]?.completed,false)
    }

    func testPreviousSourceCannotAliasAnAbsentIDAndEpisodesStaySeparate() {
        let previous = CatalogVersions([movie("old","Film HD")])
        let changedSource = CatalogVersions([movie("new","Film HD",source: UUID())], previous: previous)
        XCTAssertNil(changedSource.representative(for: "old"))
        let episode = { (id: String, number: Int) in
            IPTVItem(id: id, sourceID: self.source, name: "Épisode", group: "", logoURL: nil,
                     kind: .series, directURL: nil, xtreamStreamID: id, fileExtension: nil,
                     details: IPTVDetails(year: "2020",tmdbID: "42"), seasonNumber: 1, episodeNumber: number)
        }
        let catalog = CatalogIndex([episode("e1",1),episode("e2",2)])
        XCTAssertEqual(catalog.unfiltered(.series).all.items.count,2)
    }

    func testComposedRuleAndUnknownDuration() throws {
        var history = ViewingHistory(); history.markWatched(id: "a")
        let a = movie("a","Café 2",director: "Agnès"), b = movie("b","Film 10",tmdb: "45")
        let query = CatalogQuery(text: "cafe", genre: "comédie", person: "agnes", minYear: 2020, maxMinutes: 90, watched: .seen)
        let index = CatalogIndex([a,b])
        XCTAssertEqual(try index.matching(kind: .movie, search: query.text, countryCodes: [], query: query, history: history).all.items.map(\.id), ["a"])
        XCTAssertNil(CatalogQuery.minutes("unknown"))
        XCTAssertFalse(CatalogQuery(minMinutes: 91, maxMinutes: 90).isValid)
    }

    func testLocalStoreMigratesOnceAndRejectsBrokenDocumentWithoutReplacingIt() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let suite = UUID().uuidString
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        defaults.set(["old"], forKey: "favorites")
        try store.captureLegacy(defaults, keys: ["favorites"])
        defaults.set(["new"], forKey: "favorites"); try store.captureLegacy(defaults, keys: ["favorites"])
        let original = try Data(contentsOf: root.appendingPathComponent("principal-before-migration.plist"))
        XCTAssertEqual((try PropertyListSerialization.propertyList(from: original, format: nil) as? [String:[String]])?["favorites"], ["old"])
        let initial = try store.load()
        var invalid = initial; invalid.profiles = []
        XCTAssertThrowsError(try store.save(invalid))
        XCTAssertEqual(try store.load(), initial)
        let invalidFile = Data("invalid".utf8)
        let file = root.appendingPathComponent("profiles.json"); try invalidFile.write(to: file)
        XCTAssertThrowsError(try store.load()); XCTAssertEqual(try Data(contentsOf: file),invalidFile)
        let prefs = try JSONDecoder().decode(PersonalPreferences.self, from: Data(#"{"hideSpoilers":true}"#.utf8))
        XCTAssertTrue(prefs.hideSpoilers); XCTAssertEqual(prefs.homeSections, PersonalPreferences.sections)
    }

    func testWorkReferencesAreDurableAtomicAndScopedToExactProfileID() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let id = String(repeating: "A", count: 256)
        try store.saveWorkReferences(.init(keys: ["old": "work"], anchors: ["work": "old"]), for: id)
        let restored = try XCTUnwrap(PersonalLibraryStore(directory: root).workReferences(for: id))
        XCTAssertEqual(restored.keys["old"], "work")
        XCTAssertEqual(restored.anchors["work"], "old")
        XCTAssertNil(try store.workReferences(for: id.lowercased()))
        XCTAssertThrowsError(try store.saveWorkReferences(.init(), for: "../bad"))
        try store.removeWorkReferences(for: id)
        XCTAssertNil(try store.workReferences(for: id))
    }

    #if canImport(CommonCrypto)
    func testParentLockPersistsCooldownBetweenInstances() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let now = Date()
        try store.createParentLock(pin: "1742")
        for _ in 0..<3 { XCTAssertThrowsError(try store.verify(pin: "0000",now: now)) }
        let reopened = PersonalLibraryStore(directory: root)
        XCTAssertThrowsError(try reopened.verify(pin: "1742",now: now.addingTimeInterval(2)))
        XCTAssertNoThrow(try reopened.verify(pin: "1742",now: now.addingTimeInterval(31)))
    }
    #endif

    func testObservationsKeepBaselineAcrossReopenAndIgnoreAnEmptyRefresh() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = CatalogObservationStore(directory: root)
        let a = movie("a","Film HD"), b = movie("b","Film 4K"), other = movie("c","Suite",tmdb: "52")
        let first = try await store.record(index: CatalogIndex([a]), source: source)
        XCTAssertNil(first)
        let versionsOnly = try await store.record(index: CatalogIndex([a,b]), source: source)
        XCTAssertNil(versionsOnly)
        _ = try await store.record(index: CatalogIndex([]), source: source)
        let reopened = CatalogObservationStore(directory: root)
        let report = try await reopened.record(index: CatalogIndex([b,other]), source: source)
        XCTAssertEqual(report?.addedIDs.count,1)
        XCTAssertEqual(report?.removedIDs.count,0)
    }
}
