import XCTest
@testable import FluxIPTVCore

final class ArtworkMissesTests: XCTestCase {
    private final class Clock: @unchecked Sendable { var time: TimeInterval = 100 }
    private let logo = URL(string: "https://logos.example/a.png")!
    private let other = URL(string: "https://logos.example/b.png")!

    func testAPictureThatDoesNotExistIsNotAskedForAtEachPassage() {
        let clock = Clock(), misses = ArtworkMisses(now: { clock.time })
        XCTAssertFalse(misses.holds(logo))
        misses.record(.refused, for: logo)
        XCTAssertTrue(misses.holds(logo))
        XCTAssertFalse(misses.holds(other))
        clock.time += ArtworkMisses.failedFor + 1
        XCTAssertTrue(misses.holds(logo))
        clock.time += ArtworkMisses.refusedFor
        XCTAssertFalse(misses.holds(logo))
        misses.record(.failed, for: logo)
        clock.time += ArtworkMisses.failedFor + 1
        XCTAssertFalse(misses.holds(logo))
    }

    func testAServerThatNoLongerAnswersIsLeftAloneForAWhile() {
        let clock = Clock(), misses = ArtworkMisses(now: { clock.time })
        for n in 1...ArtworkMisses.silences {
            XCTAssertFalse(misses.holds(other), "after \(n - 1) silences")
            misses.record(.unreachable, for: URL(string: "https://logos.example/\(n).png")!)
        }
        XCTAssertTrue(misses.holds(other))
        XCTAssertFalse(misses.holds(URL(string: "https://elsewhere.example/b.png")!))
        clock.time += ArtworkMisses.failedFor + 1
        XCTAssertFalse(misses.holds(other))
        // It is asked once more; one silence is enough to leave it again.
        misses.record(.unreachable, for: other)
        XCTAssertTrue(misses.holds(logo))
        clock.time += ArtworkMisses.failedFor + 1
        misses.answered(other)
        misses.record(.unreachable, for: other)
        XCTAssertFalse(misses.holds(logo))
        misses.forget()
        XCTAssertFalse(misses.holds(other))
    }

    func testWhatIsRememberedStaysBounded() {
        let clock = Clock(), misses = ArtworkMisses(now: { clock.time })
        for n in 0..<(ArtworkMisses.limit * 2 + 10) { misses.record(.refused, for: URL(string: "https://logos.example/\(n).png")!) }
        XCTAssertTrue(misses.holds(URL(string: "https://logos.example/\(ArtworkMisses.limit * 2 + 9).png")!))
        XCTAssertFalse(misses.holds(URL(string: "https://logos.example/1.png")!))
    }
}
