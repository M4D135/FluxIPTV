import XCTest
@testable import FluxIPTVCore

final class RemotePointerAxisTests: XCTestCase {
    func testHorizontalDragScrollsAlongXAndVerticalDragOnlyMovesAcross() {
        let horizontal = FluxPointerRailAxis(horizontal: true)
        XCTAssertEqual(horizontal.split(dx: 80, dy: 3).along, 80)
        XCTAssertEqual(horizontal.split(dx: 80, dy: 3).across, 0)
        XCTAssertEqual(horizontal.split(dx: 3, dy: 80).along, 0)
        XCTAssertEqual(horizontal.split(dx: 3, dy: 80).across, 80)
        XCTAssertEqual(horizontal.split(dx: 20, dy: 20).along, 20)
        XCTAssertEqual(horizontal.split(dx: 20, dy: 20).across, 20)
        XCTAssertEqual(horizontal.split(dx: .nan, dy: 80).along, 0)
    }
    func testHorizontalBandApproachAndPointerMovementTransposeExistingRail() {
        let horizontal = FluxPointerRailAxis(horizontal: true)
        let list = CGRect(x: 100, y: 50, width: 800, height: 400)
        XCTAssertEqual(horizontal.approach(from: CGPoint(x: 110, y: 250), along: 200, list: list), 150)
        var rail = FluxPointerRail()
        let moved = horizontal.move(&rail, from: CGPoint(x: 500, y: 250), across: 40, along: 0, scrolled: true, list: list)
        XCTAssertEqual(moved.point, CGPoint(x: 500, y: 290))
        XCTAssertFalse(moved.leaves)
        let exit = horizontal.move(&rail, from: CGPoint(x: 500, y: 440), across: 80, along: 0, scrolled: false, list: list)
        XCTAssertTrue(exit.leaves)
        XCTAssertGreaterThan(exit.point.y, list.maxY)
        XCTAssertEqual(exit.point.x, 500)
    }
    func testHorizontalScrollBoundsInsetsAndExhaustedPull() {
        let start = FluxPointerRailAxis.scroll(offset: -20, content: 2000, viewport: 500, leading: 20, trailing: 10, by: 100)
        XCTAssertEqual(start.offset, 80); XCTAssertEqual(start.moved, 100); XCTAssertEqual(start.rest, 0)
        let end = FluxPointerRailAxis.scroll(offset: 1480, content: 2000, viewport: 500, leading: 20, trailing: 10, by: 100)
        XCTAssertEqual(end.offset, 1510); XCTAssertEqual(end.moved, 30); XCTAssertEqual(end.rest, 0)
        let beyond = FluxPointerRailAxis.scroll(offset: 1510, content: 2000, viewport: 500, leading: 20, trailing: 10, by: 80)
        XCTAssertEqual(beyond.offset, 1510); XCTAssertEqual(beyond.moved, 0); XCTAssertEqual(beyond.rest, 80)
        let before = FluxPointerRailAxis.scroll(offset: -20, content: 2000, viewport: 500, leading: 20, trailing: 10, by: -80)
        XCTAssertEqual(before.offset, -20); XCTAssertEqual(before.rest, -80)
    }
    func testInertiaUsesOnlyDominantAxisAndNeverBothOffsets() {
        let horizontal = FluxPointerRailAxis(horizontal: true), vertical = FluxPointerRailAxis()
        let flick = CGPoint(x: 1200, y: 200)
        XCTAssertTrue(horizontal.isDominant(flick)); XCTAssertFalse(vertical.isDominant(flick))
        XCTAssertEqual(horizontal.component(flick), 1200); XCTAssertEqual(vertical.component(flick), 200)
        XCTAssertTrue(vertical.isDominant(CGPoint(x: 100, y: -900)))
    }
    func testVerticalOrientationPreservesExistingCoordinateSemantics() {
        let vertical = FluxPointerRailAxis()
        let frame = CGRect(x: 10, y: 50, width: 400, height: 800)
        XCTAssertEqual(vertical.normalized(frame), frame)
        let point = CGPoint(x: 80, y: 250)
        XCTAssertEqual(vertical.normalized(point), point)
        XCTAssertEqual(vertical.split(dx: 3, dy: 40).along, FluxPointerRail.split(dx: 3, dy: 40).along)
        var wrapped = FluxPointerRail(), original = FluxPointerRail()
        XCTAssertEqual(vertical.move(&wrapped, from: point, across: 12, along: 36, scrolled: false, list: frame).point,
                       original.move(from: point, dx: 12, dy: 36, scrolled: false, list: frame).point)
        XCTAssertEqual(wrapped, original)
    }
}
