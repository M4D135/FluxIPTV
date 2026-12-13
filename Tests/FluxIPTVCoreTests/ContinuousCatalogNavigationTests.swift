import XCTest
@testable import FluxIPTVCore

final class ContinuousCatalogNavigationTests: XCTestCase {
    private func slice(_ count: Int) -> CatalogSlice {
        let source = UUID()
        return CatalogSlice((0..<count).map { index in
            IPTVItem(id: "title-\(index)", sourceID: source, name: "Title \(index)", group: "Fixture",
                     logoURL: nil, kind: .movie, directURL: nil, xtreamStreamID: String(index), fileExtension: "mp4")
        })
    }

    func testAxisRoundTripAndIndependentPreference() throws {
        XCTAssertEqual(CatalogScrollAxis.storageKey, "fluxiptv.catalog.scrollAxis.v2")
        XCTAssertEqual(CatalogScrollAxis.allCases, [.vertical, .horizontal])
        // The axis of the dock (David, 13/12): on the screens, from left to
        // right; on the home screen alone, from top to bottom; a touch
        // screen keeps going from top to bottom.
        XCTAssertEqual(CatalogScrollAxis.standard(dockShown: true), .horizontal)
        XCTAssertEqual(CatalogScrollAxis.standard(dockShown: false), .vertical)
        XCTAssertEqual(CatalogScrollAxis.standard(dockShown: true, touch: true), .vertical)
        XCTAssertEqual(CatalogScrollAxis.vertical.title, "Vertical")
        XCTAssertEqual(CatalogScrollAxis.horizontal.title, "Horizontal")
        for axis in CatalogScrollAxis.allCases {
            XCTAssertEqual(try JSONDecoder().decode(CatalogScrollAxis.self, from: JSONEncoder().encode(axis)), axis)
            XCTAssertEqual(CatalogScrollAxis(rawValue: axis.id), axis)
        }
        let suite = "flux.continuous-grid.\(UUID().uuidString)"
        let preferences = UserDefaults(suiteName: suite)!
        defer { preferences.removePersistentDomain(forName: suite) }
        preferences.set("title-63", forKey: "fixture.browseItemID")
        preferences.set(CatalogScrollAxis.horizontal.rawValue, forKey: CatalogScrollAxis.storageKey)
        let restored = UserDefaults(suiteName: suite)!
        XCTAssertEqual(restored.string(forKey: CatalogScrollAxis.storageKey).flatMap(CatalogScrollAxis.init(rawValue:)), .horizontal)
        XCTAssertEqual(restored.string(forKey: "fixture.browseItemID"), "title-63")
    }

    func testVerticalGridUsesPhysicalNeighboursAndNeverWrapsARow() {
        func move(_ index: Int, _ action: RemoteAction) -> Int? {
            RemoteNavigation.gridNeighbour(index: index, count: 10, columns: 4, action: action)
        }
        XCTAssertEqual(move(3, .right), 3)
        XCTAssertEqual(move(4, .left), 4)
        XCTAssertEqual(move(2, .up), 2)
        XCTAssertEqual(move(5, .left), 4)
        XCTAssertEqual(move(5, .right), 6)
        XCTAssertEqual(move(5, .up), 1)
        XCTAssertEqual(move(5, .down), 9)
        XCTAssertEqual(move(7, .down), 9, "An incomplete final row remains reachable.")
        XCTAssertEqual(move(9, .up), 5)
        XCTAssertEqual(move(9, .down), 9)
        XCTAssertEqual(move(9, .right), 9)
    }

    func testHorizontalGridReadsDownColumnsAndPreservesRowsAcrossStrips() {
        func move(_ index: Int, _ action: RemoteAction) -> Int? {
            RemoteNavigation.gridNeighbour(index: index, count: 10, columns: 4, horizontalRows: 3, action: action)
        }
        XCTAssertEqual(move(1, .left), 1)
        XCTAssertEqual(move(3, .up), 3)
        XCTAssertEqual(move(5, .down), 5)
        XCTAssertEqual(move(4, .up), 3)
        XCTAssertEqual(move(4, .down), 5)
        XCTAssertEqual(move(4, .left), 1)
        XCTAssertEqual(move(4, .right), 7)
        XCTAssertEqual(move(8, .right), 9, "An incomplete final column remains reachable.")
        XCTAssertEqual(move(9, .left), 6)
        XCTAssertEqual(move(9, .right), 9)
        XCTAssertEqual(move(9, .down), 9)
    }

    func testEmptyInvalidAndExtremeDimensionsAreSafe() {
        XCTAssertNil(RemoteNavigation.gridNeighbour(index: 0, count: 0, columns: 4, action: .right))
        XCTAssertNil(RemoteNavigation.gridNeighbour(index: -1, count: 10, columns: 4, action: .right))
        XCTAssertNil(RemoteNavigation.gridNeighbour(index: 10, count: 10, columns: 4, action: .right))
        XCTAssertNil(RemoteNavigation.gridNeighbour(index: 0, count: -1, columns: 4, action: .right))
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 1, count: 10, columns: 0, action: .down), 2)
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 1, count: 10, columns: 4, horizontalRows: 0, action: .right), 2)
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 2, count: 10, columns: Int.max, action: .up), 2)
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 2, count: 10, columns: 4, horizontalRows: Int.max, action: .left), 2)
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: Int.max - 2, count: Int.max, columns: Int.max - 1, action: .down), Int.max - 1)
        XCTAssertEqual(RemoteNavigation.gridNeighbour(index: Int.max - 2, count: Int.max, columns: 4, horizontalRows: Int.max - 1, action: .right), Int.max - 1)
        for action in RemoteAction.allCases {
            XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 0, count: 1, columns: 4, action: action), 0)
            XCTAssertEqual(RemoteNavigation.gridNeighbour(index: 0, count: 1, columns: 4, horizontalRows: 3, action: action), 0)
        }
    }

    func testOldPageBoundariesDoNotInterruptEitherAxis() {
        // No item arrays or page objects are needed even for a very large grid.
        for index in [63, 127, 191, 1_023, 59_991] {
            let down = RemoteNavigation.gridNeighbour(index: index, count: 60_000, columns: 8, action: .down)
            XCTAssertEqual(down, index + 8)
            XCTAssertEqual(RemoteNavigation.gridNeighbour(index: down!, count: 60_000, columns: 8, action: .up), index)
        }
        for index in [63, 127, 191, 1_023, 59_995] {
            let right = RemoteNavigation.gridNeighbour(index: index, count: 60_000, columns: 8, horizontalRows: 4, action: .right)
            XCTAssertEqual(right, index + 4)
            XCTAssertEqual(RemoteNavigation.gridNeighbour(index: right!, count: 60_000, columns: 8, horizontalRows: 4, action: .left), index)
        }
    }

    func testHorizontalSlicePrefixAndMissingSelectionRemainUsable() {
        let items = slice(14)
        let prefix = [["header"], ["reload", "catalog-axis", "search"]]
        func move(_ id: String?, _ action: RemoteAction) -> String? {
            items.move(from: id, action: action, prefix: prefix, columns: 8, horizontalRows: 4)
        }
        XCTAssertEqual(move("title-7", .right), "title-11")
        XCTAssertEqual(move("title-11", .left), "title-7")
        XCTAssertEqual(move("title-11", .right), "title-13")
        XCTAssertEqual(move("title-8", .up), "search")
        XCTAssertEqual(move("search", .down), "title-8")
        XCTAssertEqual(move("reload", .down), "title-0")
        XCTAssertEqual(move("header", .down), "reload")
        XCTAssertEqual(move("missing", .right), "header")
        XCTAssertEqual(move("title-4", .select), "title-4")
        XCTAssertEqual(CatalogSlice().move(from: "reload", action: .right, prefix: prefix, columns: 4, horizontalRows: 3), "catalog-axis")
    }

    func testDeskAxisControlReturnsToSelectedItemInsteadOfFirstStrip() {
        let items = slice(145)
        let toolbar = [["search", "catalog-axis", "reload"]]
        func move(_ id: String, _ action: RemoteAction, horizontalRows: Int? = nil, preferred: String? = "title-63") -> String? {
            DeskNavigation.move(from: id, action: action, items: items, columns: 8,
                                sidebarIDs: ["all", "category"], preferredSidebarID: "category", preferredItemID: preferred,
                                toolbar: toolbar, preferredToolbarID: "catalog-axis", horizontalRows: horizontalRows)
        }
        XCTAssertEqual(move("catalog-axis", .down), "title-63")
        XCTAssertEqual(move("catalog-axis", .down, horizontalRows: 4), "title-63")
        XCTAssertEqual(move("catalog-axis", .down, horizontalRows: 4, preferred: "missing"), "title-0")
        XCTAssertEqual(move("catalog-axis", .right), "reload")
        XCTAssertEqual(move("catalog-axis", .select), "catalog-axis")
        XCTAssertEqual(move("title-7", .up), "catalog-axis")
        XCTAssertEqual(move("title-64", .up, horizontalRows: 4), "catalog-axis")
        XCTAssertEqual(move("title-63", .down), "title-71")
        XCTAssertEqual(move("title-71", .up), "title-63")
        XCTAssertEqual(move("title-63", .right, horizontalRows: 4), "title-67")
        XCTAssertEqual(move("title-67", .left, horizontalRows: 4), "title-63")
        XCTAssertEqual(move("title-3", .left, horizontalRows: 4), "category")
        XCTAssertEqual(move("category", .right, horizontalRows: 4), "title-63")
        XCTAssertEqual(move("title-144", .right, horizontalRows: 4), "title-144")
        XCTAssertEqual(move("title-143", .down, horizontalRows: 4), "title-143")
    }

    func testHorizontalDeskToolbarAndTrailingActionsStayReachable() {
        let items = slice(10)
        func move(_ id: String, _ action: RemoteAction) -> String? {
            DeskNavigation.move(from: id, action: action, items: items, columns: 8,
                                sidebarIDs: ["all"], preferredSidebarID: nil, preferredItemID: "title-4",
                                toolbar: [["reload", "search"]], trailingIDs: ["watch"], horizontalRows: 3)
        }
        XCTAssertEqual(move("search", .down), "title-3")
        XCTAssertEqual(move("title-3", .up), "search")
        XCTAssertEqual(move("title-9", .right), "watch")
        XCTAssertEqual(move("watch", .left), "title-4")
        XCTAssertEqual(move("title-8", .right), "title-9")
        XCTAssertEqual(move("title-0", .left), "all")
    }

    func testFilteredIDsRemainTheIdentityWhenAxisChanges() {
        let full = slice(200)
        let selected = "title-127"
        let filtered = full.retaining(ids: ["title-3", selected, "title-199"])
        XCTAssertEqual(filtered.index(of: selected), 1)
        XCTAssertEqual(filtered.move(from: selected, action: .right, prefix: [], columns: 3), "title-199")
        XCTAssertEqual(filtered.move(from: selected, action: .down, prefix: [], columns: 3, horizontalRows: 3), "title-199")
        XCTAssertEqual(filtered.item(id: selected)?.id, selected)
        XCTAssertEqual(full.index(of: selected), 127)
    }
}
