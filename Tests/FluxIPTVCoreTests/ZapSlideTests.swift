import XCTest
@testable import FluxIPTVCore

/// "zapper en glissant c danger aussi je trouve, faut un glissage plus long
/// un mouvement plus engagé" (David, 14/12/2026).
final class ZapSlideTests: XCTestCase {
    /// A thumb that goes from its touch to each point in turn, sixty times a second.
    private func slide(_ meter: inout ZapSlideMeter, to points: [(x: Double, y: Double)], lasting seconds: Double, from start: Double = 100) -> [ZapSlideMeter.Verdict] {
        var told: [ZapSlideMeter.Verdict] = [], here = (x: 0.0, y: 0.0), time = start
        let steps = max(1, Int(seconds * 60 / Double(points.count)))
        for point in points {
            for step in 1...steps {
                let part = Double(step) / Double(steps)
                time += 1.0 / 60
                if let verdict = meter.moved(x: here.x + (point.x - here.x) * part, y: here.y + (point.y - here.y) * part, at: time) { told.append(verdict) }
            }
            here = point
        }
        return told
    }

    func testALongStraightSlideChangesOneChannel() {
        for (y, wanted) in [(-600.0, ZapSlideMeter.Verdict.up), (600, .down)] {
            var meter = ZapSlideMeter()
            XCTAssertEqual(slide(&meter, to: [(40, y)], lasting: 0.3), [wanted])
            XCTAssertNil(meter.released())
        }
        // From one end of the surface to the other, and back: one channel.
        var meter = ZapSlideMeter()
        XCTAssertEqual(slide(&meter, to: [(0, -1080), (0, 0), (0, -1080)], lasting: 1.2), [.up])
        XCTAssertNil(meter.released())
        // The next slide counts again.
        XCTAssertEqual(slide(&meter, to: [(0, 700)], lasting: 0.3, from: 110), [.down])
    }

    func testAShortSlideChangesNothing() {
        var meter = ZapSlideMeter()
        XCTAssertEqual(slide(&meter, to: [(0, -400)], lasting: 0.15), [])
        XCTAssertEqual(meter.released(), .short)
        // A thumb that only trembles is not a slide released too soon.
        XCTAssertEqual(slide(&meter, to: [(0, -120), (30, 60), (0, 0)], lasting: 0.4, from: 110), [])
        XCTAssertNil(meter.released())
    }

    func testARestingThumbThatDriftsChangesNothing() {
        // Across the whole surface, in six seconds.
        var meter = ZapSlideMeter()
        XCTAssertEqual(slide(&meter, to: [(0, 1080)], lasting: 6), [])
        XCTAssertNil(meter.released())
        // A thumb at rest for a while may still change channel without leaving the surface.
        XCTAssertEqual(slide(&meter, to: [(0, 60)], lasting: 5, from: 200), [])
        XCTAssertEqual(slide(&meter, to: [(0, 700)], lasting: 0.3, from: 205), [.down])
    }

    func testASlideAcrossOrAslantChangesNothing() {
        for end in [(900.0, 100.0), (-900, -300), (560, 560), (-420, 800)] {
            var meter = ZapSlideMeter()
            XCTAssertEqual(slide(&meter, to: [(end.0, end.1)], lasting: 0.3), [], "\(end)")
            XCTAssertNil(meter.released(), "\(end)")
        }
    }

    func testAThumbThatComesBackIsMeasuredFromItsTurn() {
        // Up a little, then down for good: the way down is long enough from where it turned.
        var meter = ZapSlideMeter()
        XCTAssertEqual(slide(&meter, to: [(0, -200), (0, 360)], lasting: 0.5), [.down])
    }

    func testWhatCannotBeMeasuredIsLeftOut() {
        var meter = ZapSlideMeter()
        XCTAssertNil(meter.moved(x: .nan, y: -900, at: 1))
        XCTAssertNil(meter.moved(x: 0, y: .infinity, at: 1))
        XCTAssertNil(meter.moved(x: 0, y: 0, at: 2))
        // A clock that goes back forgets what it had.
        XCTAssertNil(meter.moved(x: 0, y: -900, at: 1.9))
        XCTAssertNil(meter.released())
    }

    func testTheLongSlideIsTheRule() {
        XCTAssertEqual(ZapSlide.defaultValue, .long)
        XCTAssertEqual(Set(ZapSlide.allCases.map(\.title)).count, 3)
    }
}
