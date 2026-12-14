import XCTest
@testable import FluxIPTVCore

/// What the home screen shows above each icon of the bar.
final class HomePlaceTests: XCTestCase {
    private let source = UUID(uuidString: "00000000-0000-0000-0000-00000000000A")!

    private func title(_ id: String, _ kind: IPTVMediaKind = .movie) -> IPTVItem {
        IPTVItem(id: id, sourceID: source, name: "Titre \(id)", group: "Groupe", logoURL: nil, kind: kind,
                 directURL: nil, xtreamStreamID: nil, fileExtension: nil)
    }
    private func tile(_ id: String, _ kind: IPTVMediaKind = .movie, progress: Double? = nil) -> HomeTile {
        HomeTile(.title(title(id, kind)), progress: progress)
    }
    private func ids(_ group: HomeShelf.Group) -> [String] { group.tiles.map(\.id) }

    func testEachIconHasItsPlace() {
        let channel = DockShortcut(item: title("c", .live)), film = DockShortcut(item: title("f"))
        let season = DockShortcut(series: title("s", .series), season: 2)
        XCTAssertEqual(HomePlace(DockEntry.destination(.movie)), .destination(.movie))
        XCTAssertEqual(HomePlace(DockEntry.recent(channel)), .recents(.live))
        XCTAssertEqual(HomePlace(DockEntry.recent(film)), .recents(.movie))
        XCTAssertEqual(HomePlace(DockEntry.recent(season)), .recents(.series))
        XCTAssertEqual(HomePlace(DockEntry.resume(film)), .resume)
        XCTAssertEqual(HomePlace(DockEntry.folder(sectionID: "abc")), .folder("abc"))
        // A pinned title shows the section that keeps it.
        XCTAssertEqual(HomePlace(DockEntry.shortcut(film, section: "shortcuts")), .folder("shortcuts"))
        XCTAssertEqual(HomePlace(DockEntry.stack(listID: "smart:x")), .list("smart:x"))
        XCTAssertEqual(HomePlace(DockEntry.more), .more)
        XCTAssertEqual(HomePlace(DockEntry.destination(.live)).kind, .live)
        XCTAssertEqual(HomePlace.recents(.series).kind, .series)
        XCTAssertNil(HomePlace.recents(.series).destination)
        XCTAssertNil(HomePlace.folder("movie").kind)
    }

    func testAPlaceIsReadAgainFromItsName() {
        let places: [HomePlace] = FluxDockItem.allCases.map(HomePlace.destination) + IPTVMediaKind.allCases.map(HomePlace.recents)
            + [.resume, .more, .folder("shortcuts"), .folder(UUID().uuidString), .folder("movie"), .folder("À voir - 100 % été"),
               .list("smart:a-b-c"), .list("auto:watchedFilms"), .list("favorites-live")]
        for place in places {
            XCTAssertEqual(HomePlace(name: place.name), place, place.name)
            // What follows the first dash is the tile.
            XCTAssertFalse(place.name.contains("-"), place.name)
        }
        XCTAssertEqual(Set(places.map(\.name)).count, places.count)
        // The destinations keep the names they had.
        XCTAssertEqual(HomePlace.destination(.movie).name, "movie")
        for wrong in ["", "recents.", "recents.radio", "folder.", "list.", "elsewhere"] { XCTAssertNil(HomePlace(name: wrong), wrong) }
    }

    // MARK: What was watched last

    func testTheKindPointedAtComesFirst() {
        let seen: [IPTVMediaKind: [HomeTile]] = [
            .live: (0..<5).map { tile("c\($0)", .live) },
            .movie: (0..<20).map { tile("f\($0)") },
            .series: (0..<3).map { tile("s\($0)", .series) }
        ]
        let films = HomeShelf.watched(seen, first: .movie)
        XCTAssertEqual(films.groups.map(\.part), [.watched, .watched, .watched])
        XCTAssertEqual(films.groups.map(\.kind), [.movie, .series, .live])
        XCTAssertEqual(films.groups.map(\.shape), [.cover, .cover, .screen])
        XCTAssertEqual(films.groups[0].tiles.count, HomeShelf.watchedLimit)
        XCTAssertEqual(Set(films.groups.map(\.id)).count, 3)
        XCTAssertEqual(HomeShelf.watched(seen, first: .live).groups.map(\.kind), [.live, .movie, .series])
        // Beside the kind pointed at, only the first ones; two rows of channels without a hole.
        XCTAssertEqual(ids(HomeShelf.watched(seen, first: .live).groups[1]), (0..<HomeShelf.watchedBeside).map { "f\($0)" })
        XCTAssertEqual(ids(HomeShelf.watched(seen, first: .live).groups[0]), ["c0", "c1", "c2", "c3"])
        // Nothing of that kind yet: the others, rather than an empty screen.
        XCTAssertEqual(HomeShelf.watched([.series: [tile("s", .series)]], first: .movie).groups.map(\.kind), [.series])
        XCTAssertTrue(HomeShelf.watched([:], first: .movie).isEmpty)
    }

    func testWhatWasLeftUnfinishedComesBeforeWhatWasWatchedLast() {
        let seen: [IPTVMediaKind: [HomeTile]] = [.movie: [tile("f1", progress: 0.4), tile("f2"), tile("f3")]]
        let shelf = HomeShelf.watched(seen, first: nil, unfinished: [tile("f1", progress: 0.4), tile("f9", progress: 0.2)])
        XCTAssertEqual(shelf.groups.map(\.part), [.resume, .watched])
        XCTAssertEqual(shelf.groups.map(ids), [["f1", "f9"], ["f2", "f3"]])
        XCTAssertEqual(shelf.first?.progress, 0.4)
    }

    // MARK: What a folder holds

    func testAFolderShowsItsTitlesByKindThenItsFolders() {
        let own = [tile("f1"), tile("c1", .live), tile("f2"), tile("s1", .series)]
        let shelf = HomeShelf.folder(own, inside: [("k", "Enfants", [tile("e1"), tile("e2")]), ("e", "Vide", []),
                                                  ("m", "Mixte", [tile("c2", .live), tile("f3")])])
        XCTAssertEqual(shelf.groups.map(\.part), [.kept, .kept, .kept, .list, .list, .list])
        // Each kind where its first title stands.
        XCTAssertEqual(shelf.groups.map(ids), [["f1", "f2"], ["c1"], ["s1"], ["e1", "e2"], ["c2"], ["f3"]])
        XCTAssertEqual(shelf.groups.map(\.shape), [.cover, .screen, .cover, .cover, .screen, .cover])
        XCTAssertEqual(shelf.groups.map(\.name), [nil, nil, nil, "Enfants", "Mixte", "Mixte"])
        // A folder of one kind needs only its name.
        XCTAssertEqual(shelf.groups.map(\.kind), [.movie, .live, .series, nil, .live, .movie])
        XCTAssertEqual(Set(shelf.groups.map(\.id)).count, shelf.groups.count)
        XCTAssertTrue(HomeShelf.folder([]).isEmpty)
    }

    func testTheSeasonsOfOneSeriesStandBesideIt() {
        let series = title("s", .series)
        let seasons = (1...3).map { DockShortcut(series: series, season: $0) }
        let shelf = HomeShelf.folder([HomeTile(.title(series), resume: DockShortcut(item: series), key: series.id)]
                                     + seasons.map { HomeTile(.title(series), resume: $0, key: $0.id) })
        XCTAssertEqual(ids(shelf.groups[0]), ["s", "s#s1", "s#s2", "s#s3"])
        XCTAssertEqual(shelf.tile(id: "s#s2")?.resume?.season, 2)
        XCTAssertEqual(shelf.step(from: "s#s1", .right, screens: 1), .tile("s#s2"))
    }

    func testAListKeepsItsOrder() {
        let shelf = HomeShelf.list(id: "auto:watchedFilms", name: "Derniers films vus", kind: .movie, tiles: ["c", "a", "b"].map { tile($0) })
        XCTAssertEqual(shelf.groups.map(\.name), ["Derniers films vus"])
        XCTAssertEqual(ids(shelf.groups[0]), ["c", "a", "b"])
        let long = HomeShelf.list(id: "l", name: "Longue", kind: .movie, tiles: (0..<60).map { tile("\($0)") })
        XCTAssertEqual(long.groups[0].tiles.count, HomeShelf.folderLimit)
        XCTAssertTrue(HomeShelf.list(id: "l", name: "Vide", kind: .live, tiles: []).isEmpty)
    }
}
