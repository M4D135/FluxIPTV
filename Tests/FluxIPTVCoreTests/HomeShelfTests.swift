import XCTest
@testable import FluxIPTVCore

final class HomeShelfTests: XCTestCase {
    private let source = UUID()

    private func title(_ id: String, kind: IPTVMediaKind = .movie, name: String? = nil, group: String = "FR | Action", number: String? = nil,
                       picture: Bool = true) -> IPTVItem {
        IPTVItem(id: id, sourceID: source, name: name ?? "Titre \(id)", group: group, logoURL: picture ? URL(string: "https://pictures.invalid/\(id).jpg") : nil,
                 kind: kind, directURL: nil, xtreamStreamID: number, fileExtension: nil, addedOn: number.flatMap(Int.init))
    }
    private func ids(_ group: HomeShelf.Group) -> [String] { group.tiles.map(\.id) }

    // MARK: What has just come

    func testTheNewestTitlesComeFirstEachOnce() {
        let films = [
            title("1", name: "FR - Ancien (2001)", number: "10"),
            title("2", name: "FR - Nouveau (2026)", number: "900"),
            title("3", name: "FR - Nouveau (2026) 4K", number: "901"),
            title("4", name: "FR - Récent (2025)", number: "800"),
            title("5", name: "FR - Sans image (2026)", number: "950", picture: false),
            title("6", name: "FR - Sans numéro (2026)")
        ]
        XCTAssertEqual(HomePicks.newest(of: films).map(\.id), ["3", "4", "1"])
        XCTAssertEqual(HomePicks.newest(of: films, limit: 2).map(\.id), ["3", "4"])
        // The order of the catalogue says nothing.
        XCTAssertEqual(HomePicks.newest(of: films.reversed()).map(\.id), ["3", "4", "1"])
        XCTAssertEqual(HomePicks.newest(of: [IPTVItem]()).map(\.id), [])
    }

    func testProviderNumbersAreNotDates() {
        let undated = IPTVItem(id: "z", sourceID: source, name: "Large ID", group: "", logoURL: nil,
                               kind: .movie, directURL: nil, xtreamStreamID: "90000000", fileExtension: nil)
        XCTAssertTrue(HomePicks.newest(of: [undated], pictures: false).isEmpty)
    }

    func testTheNewestTitlesAreThoseOfTheUser() {
        let films = (0..<400).map { title("\($0)", name: "Film \($0)", group: $0.isMultiple(of: 2) ? "FR | Films" : "DE | Filme", number: "\($0)") }
        let french = HomePicks.newest(of: films) { $0.group.hasPrefix("FR") }
        XCTAssertEqual(french.map(\.id), (0..<16).map { "\(398 - 2 * $0)" })
        XCTAssertEqual(HomePicks.newest(of: films) { _ in false }, [])
    }

    func testAFamilyScreenLeavesAdultCategoriesWhereTheyAre() {
        for category in ["XXX", "FR | ADULTES", "Adults Only", "[18+] Films", "VOD +18", "Érotique", "X-Rated"] {
            XCTAssertTrue(AdultCategory.matches(category), category)
        }
        for category in ["FR | Action", "Comédie", "Sport HD", "Saison 18", "Essex", "Adultère", "FR| MAX PPV"] {
            XCTAssertFalse(AdultCategory.matches(category), category)
        }
        let films = [title("a", group: "XXX", number: "3"), title("b", number: "2"), title("c", group: "FR | 18+", number: "1")]
        XCTAssertEqual(HomePicks.newest(of: films).map(\.id), ["b"])
        XCTAssertEqual(HomePicks.ofTheDay(films, day: 3).map(\.id), ["b"])
    }

    func testACatalogueWithoutNumbersGivesTitlesOfTheDay() {
        let films = (0..<1_000).map { title("\($0)", name: "Film \($0)") }
        XCTAssertEqual(HomePicks.newest(of: films), [])
        let today = HomePicks.ofTheDay(films, day: 20_000), again = HomePicks.ofTheDay(films, day: 20_000)
        XCTAssertEqual(today.count, 16)
        XCTAssertEqual(today, again)
        XCTAssertNotEqual(today, HomePicks.ofTheDay(films, day: 20_001))
        XCTAssertEqual(Set(today.map(\.id)).count, 16)
        XCTAssertEqual(HomePicks.ofTheDay(Array(films.prefix(3)), day: 8).count, 3)
        XCTAssertEqual(HomePicks.ofTheDay([IPTVItem](), day: 8), [])
        XCTAssertEqual(HomePicks.ofTheDay(films, day: -5).count, 16)
    }

    func testAHomeHasSomethingToShowWhateverTheList() {
        // A panel: the last that came, in the language of the user.
        let panel = (0..<60).map { title("\($0)", name: "Film \($0)", group: $0 < 30 ? "FR | Films" : "DE | Filme", number: "\($0)") }
        let french = HomePicks.titles(of: panel, day: 1) { $0.group.hasPrefix("FR") }
        XCTAssertTrue(french.newest)
        XCTAssertEqual(french.items.first?.id, "29")
        // Hardly anything in that language: the others rather than an empty shelf.
        let others = HomePicks.titles(of: panel, day: 1) { $0.group.hasPrefix("ES") }
        XCTAssertEqual(others.items.first?.id, "59")
        // A list that says nothing of when its titles came, then one that gives no picture either.
        let plain = HomePicks.titles(of: (0..<60).map { title("\($0)", name: "Film \($0)") }, day: 1)
        XCTAssertFalse(plain.newest)
        XCTAssertEqual(plain.items.count, 16)
        XCTAssertEqual(HomePicks.titles(of: (0..<60).map { title("\($0)", name: "Film \($0)", picture: false) }, day: 1).items.count, 16)
        // A library of new titles asks for more of the last that came, not for more titles of the day.
        let many = HomePicks.titles(of: panel, day: 1, newest: 30) { $0.group.hasPrefix("FR") }
        XCTAssertEqual(many.items.map(\.id), (0..<30).reversed().map(String.init))
        XCTAssertEqual(Array(many.items.prefix(16)), french.items)
        XCTAssertEqual(HomePicks.titles(of: (0..<60).map { title("\($0)", name: "Film \($0)") }, day: 1, newest: 30).items, plain.items)
        // A few titles only.
        XCTAssertEqual(HomePicks.titles(of: [title("1", name: "Un", number: "1"), title("2", name: "Deux", number: "2")], day: 1).items.map(\.id), ["2", "1"])
        XCTAssertTrue(HomePicks.titles(of: [IPTVItem](), day: 1).items.isEmpty)
    }

    func testTheLinesBetweenTwoGroupsAreNotChannels() {
        let list = ["##### FRANCE #####", "TF1 HD", "=== SPORT ===", "beIN 1", "▬▬ CINÉ ▬▬", "• M6", "|FR| Arte", "--- INFO"].map { title($0, kind: .live, name: $0) }
        XCTAssertEqual(HomePicks.channels(of: list).map(\.name), ["TF1 HD", "beIN 1", "• M6", "|FR| Arte"])
        XCTAssertEqual(HomePicks.channels(of: list, limit: 1).map(\.name), ["TF1 HD"])
    }

    // MARK: The shelves

    func testFilmsShowWhatWasLeftUnfinishedFirst() {
        let unfinished = title("9"), newest = [title("9"), title("8"), title("7")]
        let shelf = HomeShelf.titles(resume: [HomeTile(.title(unfinished), resume: DockShortcut(item: unfinished), progress: 0.4)], newest: newest)
        XCTAssertEqual(shelf.groups.map(\.part), [.resume, .newest])
        XCTAssertEqual(ids(shelf.groups[0]), ["9"])
        // It stands once: not again among the last that came.
        XCTAssertEqual(ids(shelf.groups[1]), ["8", "7"])
        XCTAssertEqual(shelf.first?.progress, 0.4)
        XCTAssertEqual(HomeShelf.titles(resume: [], newest: [], discover: newest).groups.map(\.part), [.discover])
        XCTAssertTrue(HomeShelf.titles(resume: [], newest: []).isEmpty)
        XCTAssertNil(HomeShelf.titles(resume: [], newest: []).first)
    }

    func testChannelsAreTheUsersOwnThenThoseOfTheirCategory() {
        let all = (0..<30).map { title("c\($0)", kind: .live) }
        let shelf = HomeShelf.channels(recent: [all[3], all[4]], favorites: [all[4], all[9]], category: all, name: "FR | TNT")
        XCTAssertEqual(shelf.groups.count, 1)
        XCTAssertNil(shelf.groups[0].name)
        XCTAssertEqual(ids(shelf.groups[0]), ["c3", "c4", "c9", "c0", "c1", "c2", "c5", "c6", "c7", "c8", "c10", "c11"])
        // Ten recent ones leave room for the favourites.
        let busy = HomeShelf.channels(recent: Array(all.prefix(10)), favorites: [all[20], all[21]], category: all, name: nil)
        XCTAssertEqual(ids(busy.groups[0]), ["c0", "c1", "c2", "c3", "c4", "c5", "c20", "c21", "c6", "c7", "c8", "c9"])
        // Nothing of one's own: the category says its name.
        let category = HomeShelf.channels(recent: [], favorites: [], category: all, name: "FR | TNT").groups[0]
        XCTAssertEqual(category.name, "FR | TNT")
        XCTAssertEqual([shelf.groups[0].part, category.part], [.channels, .live])
        // Never a hole in the second row, unless a channel is alone.
        XCTAssertEqual(HomeShelf.channels(recent: Array(all.prefix(3)), favorites: [], category: [], name: nil).groups[0].tiles.count, 2)
        XCTAssertEqual(HomeShelf.channels(recent: [all[0]], favorites: [], category: [], name: nil).groups[0].tiles.count, 1)
        XCTAssertTrue(HomeShelf.channels(recent: [], favorites: [], category: [], name: nil).isEmpty)
    }

    func testListsSearchesAndPages() {
        let films = (0..<12).map { title("f\($0)") }, channels = (0..<5).map { title("c\($0)", kind: .live) }
        let lists = HomeShelf.lists([("live", "Favoris", .live, channels), ("empty", "Vide", .movie, []), ("later", "À voir", .movie, films)])
        XCTAssertEqual(lists.groups.map(\.name), ["Favoris", "À voir"])
        XCTAssertEqual(lists.groups.map(\.shape), [.screen, .cover])
        // Every favourite is there, an odd number of them too.
        XCTAssertEqual(lists.groups.map(\.tiles.count), [5, 8])
        // Lists of the same name are told apart.
        let same = HomeShelf.lists([("a", "Favoris", .live, channels), ("b", "Favoris", .movie, films)])
        XCTAssertEqual(Set(same.groups.map(\.id)).count, 2)
        let searches = HomeShelf.searches(["dune", "canal"], films: Array(films.prefix(2)), newest: true)
        XCTAssertEqual(searches.groups.map(\.part), [.queries, .newest])
        XCTAssertEqual(searches.first?.content, .query("dune"))
        XCTAssertEqual(HomeShelf.searches([], films: films, newest: false).groups.map(\.part), [.discover])
        XCTAssertEqual(HomeShelf.pages(["sources", "dock"]).groups[0].tiles.map(\.content), [.page("sources"), .page("dock")])
        // A query and a title of the same name do not answer to one another.
        XCTAssertNotEqual(HomeTile(.query("x")).id, HomeTile(.title(title("x"))).id)
    }

    // MARK: The remote

    func testTheArrowsWalkTheCoversAndLeaveByTheTopAndTheFoot() {
        let shelf = HomeShelf.titles(resume: [HomeTile(.title(title("r")))], newest: [title("n1"), title("n2")])
        // The covers stand in one row, whatever the rows of the channels.
        for screens in [1, 2] {
            XCTAssertEqual(shelf.step(from: "r", .right, screens: screens), .tile("n1"))
            XCTAssertEqual(shelf.step(from: "n1", .left, screens: screens), .tile("r"))
            XCTAssertEqual(shelf.step(from: "n1", .up, screens: screens), .above)
            XCTAssertEqual(shelf.step(from: "n1", .down, screens: screens), .below)
            XCTAssertEqual(shelf.step(from: "r", .left, screens: screens), .stay)
            XCTAssertEqual(shelf.step(from: "r", .left, screens: screens, fresh: true), .tile("n2"))
            XCTAssertEqual(shelf.step(from: "n2", .right, screens: screens, fresh: true), .tile("r"))
            XCTAssertEqual(shelf.step(from: "n2", .right, screens: screens), .stay)
            XCTAssertEqual(shelf.step(from: "elsewhere", .right, screens: screens), .stay)
        }
        let alone = HomeShelf.titles(resume: [], newest: [title("n")])
        XCTAssertEqual(alone.step(from: "n", .right, screens: 2, fresh: true), .stay)
    }

    func testTheArrowsWalkOneRowOfChannels() {
        let channels = (0..<4).map { title("c\($0)", kind: .live) }
        let shelf = HomeShelf.channels(recent: channels, favorites: [], category: [], name: nil)
        XCTAssertEqual(shelf.groups[0].columns(screens: 1).map { $0.map(\.id) }, [["c0"], ["c1"], ["c2"], ["c3"]])
        XCTAssertEqual(shelf.groups[0].columns(screens: 0).count, 4)
        XCTAssertEqual(shelf.step(from: "c0", .down, screens: 1), .below)
        XCTAssertEqual(shelf.step(from: "c0", .up, screens: 1), .above)
        XCTAssertEqual(shelf.step(from: "c0", .right, screens: 1), .tile("c1"))
        XCTAssertEqual(shelf.step(from: "c3", .right, screens: 1, fresh: true), .tile("c0"))
        // The plates of the searches keep their two rows.
        let searches = HomeShelf.searches(["a", "b", "c"], films: [], newest: true)
        XCTAssertEqual(searches.groups[0].columns(screens: 1).map { $0.map(\.id) }, [["query-a", "query-c"], ["query-b"]])
        XCTAssertEqual(searches.step(from: "query-a", .down, screens: 1), .tile("query-c"))
    }

    func testTheArrowsWalkTwoRowsOfChannels() {
        let channels = (0..<6).map { title("c\($0)", kind: .live) }
        let shelf = HomeShelf.channels(recent: channels, favorites: [], category: [], name: nil)
        // c0 c1 c2
        // c3 c4 c5
        XCTAssertEqual(shelf.groups[0].columns(screens: 2).map { $0.map(\.id) }, [["c0", "c3"], ["c1", "c4"], ["c2", "c5"]])
        XCTAssertEqual(shelf.step(from: "c0", .down, screens: 2), .tile("c3"))
        XCTAssertEqual(shelf.step(from: "c3", .up, screens: 2), .tile("c0"))
        XCTAssertEqual(shelf.step(from: "c3", .right, screens: 2), .tile("c4"))
        XCTAssertEqual(shelf.step(from: "c3", .down, screens: 2), .below)
        XCTAssertEqual(shelf.step(from: "c2", .up, screens: 2), .above)
        XCTAssertEqual(shelf.step(from: "c5", .right, screens: 2, fresh: true), .tile("c3"))
        // From the second row of the searches to the covers, and back to the first row.
        let searches = HomeShelf.searches(["a", "b", "c"], films: [title("f")], newest: true)
        XCTAssertEqual(searches.groups[0].columns(screens: 2).map { $0.map(\.id) }, [["query-a", "query-c"], ["query-b"]])
        XCTAssertEqual(searches.step(from: "query-c", .right, screens: 2), .tile("query-b"))
        XCTAssertEqual(searches.step(from: "query-b", .down, screens: 2), .below)
        XCTAssertEqual(searches.step(from: "query-b", .right, screens: 2), .tile("f"))
        XCTAssertEqual(searches.step(from: "f", .left, screens: 2), .tile("query-b"))
    }

    func testATileIsFoundByItsName() {
        let shelf = HomeShelf.titles(resume: [], newest: [title("n1"), title("n2")])
        XCTAssertEqual(shelf.tile(id: "n2")?.item?.id, "n2")
        XCTAssertNil(shelf.tile(id: "n3"))
        XCTAssertNil(shelf.tile(id: nil))
    }

    /// A whole catalogue is looked at from its last title, a list from its
    /// first: both must find the same ones.
    func testAWholeCatalogueTellsTheSameLastTitles() {
        var state: UInt64 = 914
        func dice(_ sides: Int) -> Int { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return Int(state % UInt64(sides)) }
        for size in [0, 1, 5, 40, 900, 4_000] {
            for days in [1, 12, 700] {
                let list = (0..<size).map { n in
                    IPTVItem(id: "\(n)", sourceID: HomeShelfTests.anySource, name: "Titre \(dice(size * 2 + 1))", group: ["FR Films", "EN Films", "XXX", "ES"][dice(4)],
                             logoURL: dice(5) == 0 ? nil : URL(string: "https://example.org/\(n).jpg"), kind: dice(3) == 0 ? .series : .movie, directURL: nil,
                             xtreamStreamID: "\(n)", fileExtension: "mkv", addedOn: dice(9) == 0 ? nil : 20_000 - dice(days))
                }
                let index = CatalogIndex(list)
                for kind in [IPTVMediaKind.movie, .series] {
                    let titles = index.unfiltered(kind).all.items, plain = Array(titles)
                    for pictures in [true, false] {
                        for wanted in [{ _ in true }, { $0.group.hasPrefix("FR") }] as [(IPTVItem) -> Bool] {
                            XCTAssertEqual(HomePicks.newest(ofCatalogue: titles, limit: 30, pictures: pictures, accepts: wanted).map(\.id),
                                           HomePicks.newest(of: plain, limit: 30, pictures: pictures, accepts: wanted).map(\.id))
                        }
                    }
                    XCTAssertEqual(HomePicks.titles(of: titles, day: 4, newest: 30).items, HomePicks.titles(of: plain, day: 4, newest: 30).items)
                    let order = titles.indices.sorted { (titles[$0].addedOn ?? 0, $1) > (titles[$1].addedOn ?? 0, $0) }
                    XCTAssertEqual(titles.latestFirst(undated: true).map(Int.init), order)
                    XCTAssertEqual(titles.latestFirst().map(Int.init), order.filter { titles[$0].addedOn != nil })
                }
                // What is worth keeping ahead, as it was told before.
                for newest in [3, 150] {
                    for everything in [false, true] {
                        func sorted(_ kinds: [IPTVMediaKind]) -> [IPTVItem] {
                            let titles = kinds.flatMap { Array(index.unfiltered($0).all.items) }.filter { $0.group != "XXX" }
                            return titles.enumerated().sorted { ($0.element.addedOn ?? 0, $1.offset) > ($1.element.addedOn ?? 0, $0.offset) }.map(\.element)
                        }
                        var wanted = Array(list.prefix(2).map(\.id))
                        for kind in [IPTVMediaKind.movie, .series] where index.isDated(kind) { wanted += sorted([kind]).prefix(newest).map(\.id) }
                        if everything { wanted += sorted([.series, .movie]).map(\.id) }
                        var seen = Set<String>()
                        XCTAssertEqual(index.preparation(first: list.prefix(2).map(\.id), codes: [:], newest: newest, everything: everything).map { index.items[Int($0)].id },
                                       wanted.filter { seen.insert($0).inserted })
                    }
                }
            }
        }
    }
    private static let anySource = UUID()
}
