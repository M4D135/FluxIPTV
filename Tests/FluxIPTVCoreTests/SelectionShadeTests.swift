import XCTest
@testable import FluxIPTVCore

final class SelectionShadeTests: XCTestCase {
    func testStrongDarkensAsTheFirstVersionDid() {
        let strong = SelectionShade.strong
        XCTAssertEqual(strong.tint, 0.34, accuracy: 1e-9)
        XCTAssertEqual(strong.side(brightness: 0.1), 0.16, accuracy: 1e-9)
        XCTAssertEqual(strong.side(brightness: 0.5), 0.34, accuracy: 1e-9)
        XCTAssertEqual(strong.side(brightness: 1), 0.62, accuracy: 1e-9)
        XCTAssertEqual(strong.head(brightness: 0.1), 0.08, accuracy: 1e-9)
        XCTAssertEqual(strong.head(brightness: 0.5), 0.24, accuracy: 1e-9)
        XCTAssertEqual(strong.head(brightness: 1), 0.5, accuracy: 1e-9)
        XCTAssertEqual(strong.foot, 0.58, accuracy: 1e-9)
        XCTAssertEqual(strong.spread, 0.5, accuracy: 1e-9)
        XCTAssertEqual(strong.sideHold, 0.58, accuracy: 1e-9)
        XCTAssertNil(strong.bannerCeiling)
        XCTAssertNil(strong.headCeiling)
    }

    /// "le résumé … difficile à lire" on a sky at Léger (the Spark, on the
    /// captures of the 0.9.16): the lighter levels keep at most so much of
    /// a bright picture under the text, and hold their black across it.
    func testTheLighterLevelsKeepTheTextReadableOnABrightPicture() throws {
        for shade in [SelectionShade.light, .medium] {
            let banner = try XCTUnwrap(shade.bannerCeiling)
            let head = try XCTUnwrap(shade.headCeiling)
            for brightness in stride(from: 0.0, through: 1.0, by: 0.05) {
                XCTAssertLessThanOrEqual(brightness * (1 - shade.side(brightness: brightness)), banner + 1e-9)
                XCTAssertLessThanOrEqual(brightness * (1 - shade.head(brightness: brightness)), head + 1e-9)
            }
            XCTAssertGreaterThan(shade.sideHold, SelectionShade.strong.sideHold)
        }
        // A dark picture is left as the level asks, under its floor.
        XCTAssertEqual(SelectionShade.light.side(brightness: 0.3), 0.4 * 0.16, accuracy: 1e-9)
        XCTAssertEqual(SelectionShade.medium.head(brightness: 0.3), 0.7 * 0.08, accuracy: 1e-9)
    }

    func testNoneLaysNoBlack() {
        let none = SelectionShade.none
        for brightness in [0.0, 0.5, 1] {
            XCTAssertEqual(none.side(brightness: brightness), 0)
            XCTAssertEqual(none.head(brightness: brightness), 0)
        }
        XCTAssertEqual(none.foot, 0)
        XCTAssertEqual(none.spread, 0)
        XCTAssertEqual(none.tint, 0.7, accuracy: 1e-9)
    }

    func testEachLevelDarkerThanTheOneBefore() {
        let levels = SelectionShade.allCases
        XCTAssertEqual(levels, [.none, .light, .medium, .strong])
        for (lighter, darker) in zip(levels, levels.dropFirst()) {
            for brightness in [0.0, 0.3, 0.6, 0.8, 0.9, 1] {
                XCTAssertLessThan(lighter.side(brightness: brightness), darker.side(brightness: brightness))
                XCTAssertLessThan(lighter.head(brightness: brightness), darker.head(brightness: brightness))
            }
            XCTAssertLessThan(lighter.foot, darker.foot)
            XCTAssertLessThan(lighter.spread, darker.spread)
            XCTAssertGreaterThan(lighter.tint, darker.tint)
        }
    }

    func testABrightPictureIsDarkenedMoreThanADarkOne() {
        for shade in SelectionShade.allCases where shade != .none {
            XCTAssertGreaterThan(shade.side(brightness: 0.9), shade.side(brightness: 0.4))
            XCTAssertGreaterThan(shade.head(brightness: 0.9), shade.head(brightness: 0.4))
        }
    }

    func testTheDefaultIsLighterThanTheFirstVersionAndKeptByTheSettings() {
        XCTAssertEqual(SelectionShade.defaultValue, .light)
        XCTAssertLessThan(SelectionShade.defaultValue.strength, SelectionShade.strong.strength)
        XCTAssertEqual(SelectionShade.allCases.map(\.title), ["Aucun", "Léger", "Moyen", "Fort"])

        let suite = "SelectionShadeTests.\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: suite)!
        defer { defaults.removePersistentDomain(forName: suite) }
        XCTAssertEqual(SelectionShade.stored(defaults), .light)
        defaults.set("medium", forKey: SelectionShade.storageKey)
        XCTAssertEqual(SelectionShade.stored(defaults), .medium)
        defaults.set("plus-sombre", forKey: SelectionShade.storageKey)
        XCTAssertEqual(SelectionShade.stored(defaults), .light)
    }
}
