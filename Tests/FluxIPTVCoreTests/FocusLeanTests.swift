import XCTest
@testable import FluxIPTVCore

final class FocusLeanTests: XCTestCase {
    func testRestingFingerIsAbsoluteAndSmallMovementsAreNotADeadZone() {
        var state = RemoteTouchLeanState()
        let source = UUID()
        state.receive(source: source, x: 0.35, y: 0.2, isAnalog: true)
        XCTAssertEqual(state.position, FocusLeanPosition(x: 0.35, y: -0.2))
        state.receive(source: source, x: 0.37, y: 0.21, isAnalog: true)
        XCTAssertEqual(state.position.x, 0.37, accuracy: 0.0001)
        XCTAssertEqual(state.position.y, -0.21, accuracy: 0.0001)
        state.receive(source: source, x: 0.01, y: -0.015, isAnalog: true)
        XCTAssertEqual(state.position.x, 0.01, accuracy: 0.0001)
        XCTAssertEqual(state.position.y, 0.015, accuracy: 0.0001)
    }

    func testLiftDisconnectAndApplicationSuspensionReturnToRest() {
        var state = RemoteTouchLeanState()
        let source = UUID()
        state.receive(source: source, x: 0.4, y: -0.3, isAnalog: true)
        state.receive(source: source, x: 0, y: 0, isAnalog: true)
        XCTAssertEqual(state.position, .zero)
        state.receive(source: source, x: -0.4, y: 0.3, isAnalog: true)
        state.disconnect(source: source)
        XCTAssertEqual(state.position, .zero)
        state.receive(source: source, x: 0.2, y: 0.3, isAnalog: true)
        state.reset()
        XCTAssertEqual(state.position, .zero)
    }

    func testDigitalDPadDoesNotLeanOrEraseAnotherRemotesRestingFinger() {
        var state = RemoteTouchLeanState()
        let analog = UUID(), digital = UUID()
        state.receive(source: digital, x: 1, y: 0, isAnalog: false)
        XCTAssertEqual(state.position, .zero)
        state.receive(source: analog, x: 0.4, y: 0.2, isAnalog: true)
        let resting = state.position
        state.receive(source: digital, x: -1, y: 0, isAnalog: false)
        state.receive(source: digital, x: 0, y: 0, isAnalog: false)
        state.disconnect(source: digital)
        XCTAssertEqual(state.position, resting)
        state.receive(source: analog, x: 1, y: 0, isAnalog: false)
        XCTAssertEqual(state.position, .zero)
    }

    func testOnlyTheLastMovingRemoteOwnsThePose() {
        var state = RemoteTouchLeanState()
        let first = UUID(), second = UUID()
        state.receive(source: first, x: 0.4, y: 0, isAnalog: true)
        state.receive(source: second, x: -0.2, y: 0.1, isAnalog: true)
        state.receive(source: first, x: 0, y: 0, isAnalog: true)
        state.disconnect(source: first)
        XCTAssertEqual(state.position, FocusLeanPosition(x: -0.2, y: -0.1))
        state.disconnect(source: second)
        XCTAssertEqual(state.position, .zero)
    }

    func testOutOfRangeAndNonFiniteInputCannotApplyAnUnboundedTransform() {
        XCTAssertEqual(FocusLeanPosition.remote(x: 8, y: -9, isAnalog: true), FocusLeanPosition(x: 1, y: 1))
        for input in [Double.nan, .infinity, -.infinity] {
            XCTAssertEqual(FocusLeanPosition.remote(x: input, y: 0.4, isAnalog: true), .zero)
            XCTAssertEqual(FocusLeanPosition.remote(x: 0.4, y: input, isAnalog: true), .zero)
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
