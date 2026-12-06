import XCTest
@testable import FluxIPTVCore

/// The parity test of the mission: on the same fixtures (Tests/fixtures/pays.json) the web page
/// must render the same countries as LiveCountry.detectCode(in:). The codes in that file are the
/// answer of the detector itself; the web side reads them too (Tests/Web/pays-locaux.test.mjs),
/// and the static table of the page (web/locale-names.mjs) is written from the same CLDR data
/// that Foundation reads here, so the two can only agree.
final class LiveCountryParityTests: XCTestCase {
    func testTheFixturesHoldTheAnswerOfTheDetector() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()
            .deletingLastPathComponent()
            .appendingPathComponent("fixtures/pays.json")
        let rows = try JSONDecoder().decode([Row].self, from: Data(contentsOf: url))
        XCTAssertGreaterThan(rows.count, 100, "a hundred category names, at least")
        for row in rows {
            XCTAssertEqual(LiveCountry.detectCode(in: row.category), row.code, row.category)
        }
    }

    private struct Row: Decodable {
        let category: String
        let code: String?
    }
}