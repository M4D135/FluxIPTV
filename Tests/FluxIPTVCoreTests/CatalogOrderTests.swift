import XCTest
@testable import FluxIPTVCore

/// The order of the titles of a catalogue (lot C, mission 0.9.64): the list
/// of the provider, the names from A to Z, then the latest added first when
/// the provider dates its titles — the three orders the page offers
/// (web/app.mjs), with the same fallbacks and the same keeps.
final class CatalogOrderTests: XCTestCase {
    private let source = UUID()
    private func item(_ i: Int, name: String, group: String = "France", added: Int? = nil) -> IPTVItem {
        IPTVItem(id: "movie-\(i)", sourceID: source, name: name, group: group, logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: String(i), fileExtension: "mp4", addedOn: added)
    }

    func testTheProviderListKeepsItsPlaces() {
        let index = CatalogIndex([item(1, name: "Zulu", added: 5), item(2, name: "Alpha", added: 9), item(3, name: "Mike")])
        XCTAssertEqual(index.unfiltered(.movie).all.items.map(\.name), ["Zulu", "Alpha", "Mike"])
        XCTAssertEqual(index.unfiltered(.movie, order: .provider).all.items.map(\.name), ["Zulu", "Alpha", "Mike"])
    }

    func testTheNamesFromAtoZ() {
        let names = ["Zulu", "été à Paris", "Alpha", "Écrevisse"]
        let index = CatalogIndex(names.enumerated().map { item($0.offset, name: $0.element) })
        let expected = names.sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        // The same rule as the shelves of the app: not the bytes, the names.
        XCTAssertEqual(index.unfiltered(.movie, order: .name).all.items.map(\.name), expected)
    }

    func testTheLatestAddedFirstAndTheUndatedLast() {
        let index = CatalogIndex([item(1, name: "Un", added: 5), item(2, name: "Deux"),
                                  item(3, name: "Trois", added: 9), item(4, name: "Quatre", added: 9),
                                  item(5, name: "Cinq", added: 3)])
        // The latest first; the titles a tie joins keep their place of the
        // list between them; the ones the provider does not date stay last.
        XCTAssertEqual(index.unfiltered(.movie, order: .recent).all.items.map(\.name),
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

    func testTheCategoriesKeepTheirPlaceUnderAnOrder() {
        let index = CatalogIndex([item(1, name: "Zulu", group: "Avant", added: 3),
                                  item(2, name: "Alpha", group: "Après", added: 7),
                                  item(3, name: "Mike", group: "Avant", added: 9)])
        let ordered = index.unfiltered(.movie, order: .recent)
        // The categories keep their name order; their titles take the new one.
        XCTAssertEqual(ordered.groups, ["Après", "Avant"])
        XCTAssertEqual(ordered.slice(group: "Avant").items.map(\.name), ["Mike", "Zulu"])
        XCTAssertEqual(ordered.slice(group: "Après").items.map(\.name), ["Alpha"])
        // The places keep answering: navigation by opaque id works in it.
        XCTAssertEqual(ordered.all.index(of: "movie-3"), 0)
        XCTAssertEqual(ordered.all.adjacent(to: "movie-3", offset: 1)?.name, "Alpha")
        XCTAssertEqual(ordered.all.items.map(\.name), ["Mike", "Alpha", "Zulu"])
    }

    func testTheOrderKeptAndItsWords() {
        XCTAssertEqual(CatalogOrder.allCases, [.provider, .name, .recent])
        XCTAssertEqual(CatalogOrder(rawValue: "recent"), .recent)
        XCTAssertNil(CatalogOrder(rawValue: "az"))
        XCTAssertEqual(CatalogOrder.provider.title, "Liste du fournisseur")
        XCTAssertEqual(CatalogOrder.name.title, "A à Z")
        XCTAssertEqual(CatalogOrder.recent.title, "Les plus récents")
    }
}