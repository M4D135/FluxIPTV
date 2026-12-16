import XCTest
@testable import FluxIPTVCore

/// The libraries that fill themselves, and where they are shown.
final class AutoShelfTests: XCTestCase {
    func testRetiredArrivalShortcutsDoNotReturnFromOlderSettings() {
        let saved = AutoShelves(rawValue: "20;newFilms=dock;watchedFilms=dock;newSeries=off;resumeSeries=off")
        XCTAssertEqual(saved?.rawValue, "20;watchedFilms=dock;resumeSeries=off")
        XCTAssertNil(AutoShelf(listID: "auto:newFilms"))
        XCTAssertNil(AutoShelf(listID: "auto:newSeries"))
        let personal = FavoritePreset(id: "personal", kind: .movie, name: "Derniers films ajoutés", itemIDs: [], isDefault: false)
        XCTAssertFalse(personal.isAutomatic)
    }

    func testEachLibraryIsFoundByTheNameOfItsList() {
        for shelf in AutoShelf.allCases {
            XCTAssertEqual(AutoShelf(listID: shelf.listID), shelf)
            XCTAssertFalse(shelf.title.isEmpty); XCTAssertFalse(shelf.symbol.isEmpty)
        }
        XCTAssertEqual(Set(AutoShelf.allCases.map(\.title)).count, AutoShelf.allCases.count)
        for wrong in ["watchedFilms", "auto:", "auto:films", "smart:watchedFilms"] { XCTAssertNil(AutoShelf(listID: wrong), wrong) }
        for kind in IPTVMediaKind.allCases {
            XCTAssertEqual(AutoShelf(watched: kind).kind, kind)
            XCTAssertEqual(AutoShelf(watched: kind).content, .watched)
        }
        // A channel is neither unfinished nor new.
        XCTAssertEqual(AutoShelf.allCases.filter { $0.kind == .live }, [.watchedChannels])
    }

    func testTheyStandInTheListsUntilTheUserSaysOtherwise() {
        var chosen = AutoShelves()
        XCTAssertTrue(AutoShelf.allCases.allSatisfy { chosen.place(of: $0) == .lists })
        XCTAssertEqual(chosen.count, AutoShelves.countDefault)
        XCTAssertTrue(AutoShelves.counts.contains(AutoShelves.countDefault))
        XCTAssertEqual(AutoShelves.counts.max(), AutoShelves.largest)
        // What is remembered is enough for the largest of them.
        XCTAssertGreaterThanOrEqual(DockShelf.recentLimit, AutoShelves.largest)
        XCTAssertEqual(AutoShelves(rawValue: ""), chosen)
        chosen.put(.watchedFilms, .dock); chosen.put(.resumeSeries, .off); chosen.count = 30
        let read = AutoShelves(rawValue: chosen.rawValue)
        XCTAssertEqual(read, chosen)
        XCTAssertEqual(read?.place(of: .watchedFilms), .dock)
        XCTAssertEqual(read?.place(of: .resumeSeries), .off)
        XCTAssertEqual(read?.place(of: .resumeFilms), .lists)
        // The choice by default leaves nothing behind it.
        chosen.put(.watchedFilms, .lists); chosen.put(.resumeSeries, .lists); chosen.count = AutoShelves.countDefault
        XCTAssertEqual(chosen, AutoShelves())
        XCTAssertEqual(chosen.rawValue, AutoShelves().rawValue)
    }

    func testWhatItCannotReadKeepsItsDefault() {
        let read = AutoShelves(rawValue: "7;watchedFilms=dock;nothing=dock;newFilms=elsewhere;;=;resumeFilms")
        XCTAssertEqual(read?.count, AutoShelves.countDefault)
        XCTAssertEqual(AutoShelf.allCases.filter { read?.place(of: $0) != .lists }, [.watchedFilms])
    }

    func testOnlyTheListsOfTheUserCanBeChanged() {
        func list(_ id: String) -> FavoritePreset { FavoritePreset(id: id, kind: .movie, name: "Liste", itemIDs: [], isDefault: false) }
        for id in ["auto:newFilms", "smart:1", "collection:2"] { XCTAssertTrue(list(id).isAutomatic, id) }
        for id in [UUID().uuidString, FavoritePresets.defaultID(for: .movie), "automne"] { XCTAssertFalse(list(id).isAutomatic, id) }
    }
}
