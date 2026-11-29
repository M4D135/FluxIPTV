import XCTest
@testable import FluxIPTVCore

final class DeskStoryNavigationTests: XCTestCase {
    func testAnExpandedStoryCanBeCollapsedFromEveryCoverColumnAndItsPagesAreReachable() {
        let source = UUID()
        let items = CatalogSlice((0..<12).map { index in
            IPTVItem(id: "film-\(index)", sourceID: source, name: "Film \(index)", group: "Films",
                     logoURL: nil, kind: .movie, directURL: nil, xtreamStreamID: String(index), fileExtension: "mp4")
        })
        let top = ["search-field", "story", "story-previous", "story-next", "reload"]
        for columns in [2, 4, 6] {
            func move(_ from: String, _ action: RemoteAction, expanded: Bool = true) -> String? {
                DeskNavigation.move(from: from, action: action, items: items, columns: columns,
                                    sidebarIDs: ["group-all"], preferredSidebarID: "group-all", preferredItemID: "film-0",
                                    toolbar: [top], preferredToolbarID: expanded ? "story" : nil)
            }
            for column in 0..<columns { XCTAssertEqual(move("film-\(column)", .up), "story") }
            XCTAssertEqual(move("story", .right), "story-previous")
            XCTAssertEqual(move("story-previous", .right), "story-next")
            XCTAssertEqual(move("story-next", .left), "story-previous")
            XCTAssertEqual(move("story-previous", .left), "story")
            XCTAssertTrue(move("story", .down)?.hasPrefix("film-") == true)
            XCTAssertEqual(move("film-\(columns)", .up), "film-0", "Up within the grid must still move one row.")
            XCTAssertEqual(move("film-0", .up, expanded: false), "search-field")
        }
        // An old or hidden preferred control must never trap navigation.
        XCTAssertEqual(DeskNavigation.move(from: "film-0", action: .up, items: items, columns: 4,
                                           sidebarIDs: [], preferredSidebarID: nil, preferredItemID: nil,
                                           toolbar: [["search-field"]], preferredToolbarID: "story"), "search-field")
    }
}
