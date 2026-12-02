import XCTest
@testable import FluxIPTVCore

final class ScreenMarginsTests: XCTestCase {
    func testTheStandardMarginsAreThoseOfTheDesk() {
        let margins = ScreenMargins.standard
        XCTAssertEqual([margins.top, margins.leading, margins.bottom, margins.trailing], [48, 36, 28, 36])
        XCTAssertTrue(margins.isStandard)
    }

    func testACornerTakesItsTwoSidesWithIt() {
        var margins = ScreenMargins.standard
        // The top left corner goes right and down: its two sides come in.
        margins.move(.topLeading, dx: 12, dy: 8)
        XCTAssertEqual(margins.leading, 48)
        XCTAssertEqual(margins.top, 56)
        XCTAssertEqual(margins.trailing, 36)
        XCTAssertEqual(margins.bottom, 28)
        // The bottom right corner goes left and up: its two sides come in.
        margins.move(.bottomTrailing, dx: -8, dy: -4)
        XCTAssertEqual(margins.trailing, 44)
        XCTAssertEqual(margins.bottom, 32)
        XCTAssertFalse(margins.isStandard)
        // And back out, to the edge of the picture and no further.
        margins.move(.bottomTrailing, dx: 500, dy: 500)
        XCTAssertEqual(margins.trailing, 0)
        XCTAssertEqual(margins.bottom, 0)
        margins.move(.topLeading, dx: -500, dy: -500)
        XCTAssertEqual(margins.leading, 0)
        XCTAssertEqual(margins.top, 0)
    }

    func testASideStopsBeforeItTakesThePicture() {
        var margins = ScreenMargins.standard
        margins.move(.topLeading, dx: 5_000, dy: 5_000)
        margins.move(.bottomTrailing, dx: -5_000, dy: -5_000)
        XCTAssertEqual(margins.leading, ScreenMargins.widest.horizontal)
        XCTAssertEqual(margins.trailing, ScreenMargins.widest.horizontal)
        XCTAssertEqual(margins.top, ScreenMargins.widest.vertical)
        XCTAssertEqual(margins.bottom, ScreenMargins.widest.vertical)
        // More than three quarters of the picture stay, across and down.
        XCTAssertGreaterThan(1920 - margins.leading - margins.trailing, 1920 * 0.75)
        XCTAssertGreaterThan(1080 - margins.top - margins.bottom, 1080 * 0.75)
    }

    func testTheMarginsAreStoredAndReadBackWithinTheirLimits() throws {
        var margins = ScreenMargins.standard
        margins.move(.topLeading, dx: 20, dy: 16)
        XCTAssertEqual(ScreenMargins.stored(margins.storedData), margins)
        // Nothing stored, or nothing readable: the standard margins.
        XCTAssertEqual(ScreenMargins.stored(nil), .standard)
        XCTAssertEqual(ScreenMargins.stored(Data("oops".utf8)), .standard)
        // What was written by hand is brought back within the limits.
        let wild = Data(#"{"top":-40,"leading":9000,"bottom":12.4,"trailing":36}"#.utf8)
        let read = ScreenMargins.stored(wild)
        XCTAssertEqual(read.top, 0)
        XCTAssertEqual(read.leading, ScreenMargins.widest.horizontal)
        XCTAssertEqual(read.bottom, 12)
        XCTAssertEqual(read.trailing, 36)
    }
}
