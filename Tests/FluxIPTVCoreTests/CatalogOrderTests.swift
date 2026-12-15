import XCTest
@testable import FluxIPTVCore

/// The order of the titles of a catalogue (lot C, mission 0.9.64): the list
/// of the provider, the names from A to Z, then the latest added first when
/// the provider dates its titles — the three orders the page offers
/// (web/app.mjs), with the same fallbacks and the same keeps. «A à Z» sorts
/// the folded bytes the search keeps, as bytes (lot C2): the order of the
/// page at the case and the accents near.
final class CatalogOrderTests: XCTestCase {
    private let source = UUID()
    private func item(_ i: Int, name: String, group: String = "France", added: Int? = nil) -> IPTVItem {
        IPTVItem(id: "movie-\(i)", sourceID: source, name: name, group: group, logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: String(i), fileExtension: "mp4", addedOn: added)
    }

    func testTheProviderListKeepsItsPlaces() throws {
        let index = CatalogIndex([item(1, name: "Zulu", added: 5), item(2, name: "Alpha", added: 9), item(3, name: "Mike")])
        XCTAssertEqual(index.unfiltered(.movie).all.items.map(\.name), ["Zulu", "Alpha", "Mike"])
        XCTAssertEqual(try index.unfiltered(.movie, order: .provider).all.items.map(\.name), ["Zulu", "Alpha", "Mike"])
    }

    func testTheNamesFromAtoZ() throws {
        let names = ["Zulu", "été à Paris", "Alpha", "Écrevisse"]
        let index = CatalogIndex(names.enumerated().map { item($0.offset, name: $0.element) })
        // The folded bytes of the search, compared as bytes (lot C2): the
        // same order as the page at the case and the accents near —
        // « été à Paris » folds to « ete a paris », after « ecrevisse ».
        XCTAssertEqual(try index.unfiltered(.movie, order: .name).all.items.map(\.name),
                       ["Alpha", "Écrevisse", "été à Paris", "Zulu"])
    }

    func testTheNumbersAndTheLigaturesOfTheFoldedSort() throws {
        let index = CatalogIndex([item(1, name: "Film 2"), item(2, name: "Film 10"), item(3, name: "Œuvre de nuit"),
                                  item(4, name: "Oeuvre de jour"), item(5, name: "Zulu")])
        XCTAssertEqual(try index.unfiltered(.movie, order: .name).all.items.map(\.name),
                       ["Film 2", "Film 10", "Oeuvre de jour", "Zulu", "Œuvre de nuit"])
    }

    func testNaturalRunsKeepProviderTiesAndNeverOverflow() throws {
        let names = ["Été 02 partie 10", "été 2 partie 3", "ETE 002 partie 3",
                     "été 200000000000000000000000000000000", "été 11111111111111111111111111111111"]
        let index = CatalogIndex(names.enumerated().map { item($0.offset, name: $0.element) })
        XCTAssertEqual(try index.unfiltered(.movie, order: .name).all.items.map(\.name),
                       [names[1], names[2], names[0], names[4], names[3]])
    }

    func testTheLatestAddedFirstAndTheUndatedLast() throws {
        let index = CatalogIndex([item(1, name: "Un", added: 5), item(2, name: "Deux"),
                                  item(3, name: "Trois", added: 9), item(4, name: "Quatre", added: 9),
                                  item(5, name: "Cinq", added: 3)])
        // The latest first; the titles a tie joins keep their place of the
        // list between them; the ones the provider does not date stay last.
        XCTAssertEqual(try index.unfiltered(.movie, order: .recent).all.items.map(\.name),
                       ["Trois", "Quatre", "Un", "Cinq", "Deux"])
    }

    func testTheDatedKindsAndTheOrderOfASearch() throws {
        let index = CatalogIndex([item(1, name: "Film un", added: 5), item(2, name: "Film deux", added: 9),
                                  item(3, name: "Film trois")])
        XCTAssertTrue(index.isDated(.movie))
        XCTAssertFalse(index.isDated(.live))
        XCTAssertFalse(index.isDated(.series))
        // The search keeps what it finds, in the order chosen.
        XCTAssertEqual(try index.matching(kind: .movie, search: "film", order: .recent).all.items.map(\.name),
                       ["Film deux", "Film un", "Film trois"])
        // Without a query, the order sorts the whole kind, as the page does.
        XCTAssertEqual(try index.matching(kind: .movie, search: "", order: .recent).all.items.map(\.name),
                       ["Film deux", "Film un", "Film trois"])
        // Without an order, the search keeps the list of the provider.
        XCTAssertEqual(try index.matching(kind: .movie, search: "film").all.items.map(\.name),
                       ["Film un", "Film deux", "Film trois"])
    }

    /// A library that fills itself names its titles in an order of its own:
    /// what was watched last comes first, whatever the catalogue is sorted by.
    func testAListThatNamesItsTitlesInAnOrderKeepsIt() throws {
        let index = CatalogIndex([item(1, name: "Alpha", added: 1), item(2, name: "Bravo", group: "Belgique", added: 9),
                                  item(3, name: "Charlie", added: 5), item(4, name: "Delta", added: 7)])
        func names(_ ids: [String], search: String = "", order: CatalogOrder = .provider) throws -> [String] {
            try index.matching(kind: .movie, search: search, membership: Set(ids), countryCodes: [], order: order, sequence: ids).all.items.map(\.name)
        }
        XCTAssertEqual(try names(["movie-3", "movie-1", "movie-2"]), ["Charlie", "Alpha", "Bravo"])
        for order in [CatalogOrder.provider, .name, .recent] {
            XCTAssertEqual(try names(["movie-2", "movie-4", "movie-1"], order: order), ["Bravo", "Delta", "Alpha"])
        }
        // A title that left the list of the provider, or is named twice, moves none of the others.
        XCTAssertEqual(try names(["gone", "movie-4", "movie-1", "movie-4"]), ["Delta", "Alpha"])
        // What is searched in it keeps that order; a category too.
        let found = try index.matching(kind: .movie, search: "a", membership: ["movie-3", "movie-1", "movie-2"], countryCodes: [],
                                       sequence: ["movie-3", "movie-1", "movie-2"])
        XCTAssertEqual(found.all.items.map(\.name), ["Charlie", "Alpha", "Bravo"])
        XCTAssertEqual(found.slice(group: "France").items.map(\.name), ["Charlie", "Alpha"])
        // Without an order of its own the list is that of the catalogue.
        XCTAssertEqual(try index.matching(kind: .movie, search: "", membership: ["movie-3", "movie-1"], countryCodes: []).all.items.map(\.name), ["Alpha", "Charlie"])
    }

    func testTheCategoriesKeepTheirPlaceUnderAnOrder() throws {
        let index = CatalogIndex([item(1, name: "Zulu", group: "Avant", added: 3),
                                  item(2, name: "Alpha", group: "Après", added: 7),
                                  item(3, name: "Mike", group: "Avant", added: 9)])
        let ordered = try index.unfiltered(.movie, order: .recent)
        // The categories keep their name order; their titles take the new one.
        XCTAssertEqual(ordered.groups, ["Après", "Avant"])
        XCTAssertEqual(ordered.slice(group: "Avant").items.map(\.name), ["Mike", "Zulu"])
        XCTAssertEqual(ordered.slice(group: "Après").items.map(\.name), ["Alpha"])
        // The places keep answering: navigation by opaque id works in it,
        // on the places the sorted list keeps (lot C2), not on copies.
        XCTAssertEqual(ordered.all.index(of: "movie-3"), 0)
        XCTAssertEqual(ordered.all.adjacent(to: "movie-3", offset: 1)?.name, "Alpha")
        XCTAssertEqual(ordered.all.items.map(\.name), ["Mike", "Alpha", "Zulu"])
    }

    func testTheOrderKeptAndItsWords() {
        // The page offers the first three; the applications add the years
        // and the ratings (15/12/2026), which the lists that fill
        // themselves do not keep (`CatalogOrder.shelfOrders`).
        XCTAssertEqual(CatalogOrder.allCases, [.provider, .name, .recent, .year, .rating])
        XCTAssertEqual(CatalogOrder(rawValue: "recent"), .recent)
        XCTAssertNil(CatalogOrder(rawValue: "az"))
        XCTAssertEqual(CatalogOrder.provider.title, "Liste du fournisseur")
        XCTAssertEqual(CatalogOrder.name.title, "A à Z")
        XCTAssertEqual(CatalogOrder.recent.title, "Les plus récents")
    }
}