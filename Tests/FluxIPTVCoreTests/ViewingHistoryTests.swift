import XCTest
@testable import FluxIPTVCore
final class ViewingHistoryTests: XCTestCase {
    func testResumeAndCompletion() {
        var h = ViewingHistory()
        h.record(id: "a", seconds: 120, duration: 600)
        XCTAssertEqual(h.resumeSeconds(for: "a"), 120)
        h.record(id: "a", seconds: 590, duration: 600)
        XCTAssertNil(h.resumeSeconds(for: "a"))
        XCTAssertEqual(h.entries["a"]?.completed, true)
        h.record(id: "a", seconds: 70, duration: 600)
        XCTAssertEqual(h.entries["a"]?.completed, true)
        XCTAssertEqual(h.resumeSeconds(for: "a"), 70)
        h.record(id: "b", seconds: 7, duration: 600)
        XCTAssertEqual(h.entries["b"]?.completed, false)
    }
    func testInvalidAndPersistence() throws {
        var h = ViewingHistory()
        h.record(id: "a", seconds: .nan, duration: 600)
        XCTAssertTrue(h.entries.isEmpty)
        h.record(id: "a", seconds: 50, duration: 200)
        let copy = try JSONDecoder().decode(ViewingHistory.self, from: JSONEncoder().encode(h))
        XCTAssertEqual(copy.resumeSeconds(for: "a"), 50)
        h.clear(); XCTAssertTrue(h.entries.isEmpty)
    }
}
