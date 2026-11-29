import XCTest
@testable import FluxIPTVCore

final class FocusLeanTests: XCTestCase {
    func testSmallMacPointerMovementsAreNotLostToADeadZone() {
        let centre = FocusLeanPosition.pointer(x: 100, y: 60, width: 200, height: 120)
        let moved = FocusLeanPosition.pointer(x: 101, y: 60.6, width: 200, height: 120)
        XCTAssertEqual(centre, .zero)
        XCTAssertEqual(moved.x, 0.01, accuracy: 0.0001)
        XCTAssertEqual(moved.y, 0.01, accuracy: 0.0001)
    }

    func testOutOfRangeAndNonFiniteInputCannotApplyAnUnboundedTransform() {
        XCTAssertEqual(FocusLeanPosition(x: 8, y: -9), FocusLeanPosition(x: 1, y: -1))
        for input in [Double.nan, .infinity, -.infinity] {
            XCTAssertEqual(FocusLeanPosition(x: input, y: 0.4), .zero)
            XCTAssertEqual(FocusLeanPosition(x: 0.4, y: input), .zero)
        }
    }

    func testMacPointerUsesTheControlBoundsWithoutMovingThePointer() {
        XCTAssertEqual(FocusLeanPosition.pointer(x: 100, y: 60, width: 200, height: 120), .zero)
        XCTAssertEqual(FocusLeanPosition.pointer(x: 0, y: 0, width: 200, height: 120), FocusLeanPosition(x: -1, y: -1))
        XCTAssertEqual(FocusLeanPosition.pointer(x: 150, y: 90, width: 200, height: 120), FocusLeanPosition(x: 0.5, y: 0.5))
        XCTAssertEqual(FocusLeanPosition.pointer(x: 500, y: -50, width: 200, height: 120), FocusLeanPosition(x: 1, y: -1))
        XCTAssertEqual(FocusLeanPosition.pointer(x: 10, y: 10, width: 0, height: 120), .zero)
    }
}
