#if canImport(CryptoKit)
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

    func testDistinctUnreachableServersCannotGrowWithoutBound() {
        let clock = Clock(), misses = ArtworkMisses(now: { clock.time })
        for n in 0..<1200 {
            let item = URL(string: "https://host-\(n).invalid/image")!
            for _ in 1...ArtworkMisses.silences { misses.record(.unreachable, for: item) }
        }
        let held = (0..<1200).filter { misses.holds(URL(string: "https://host-\($0).invalid/other")!) }
        XCTAssertLessThanOrEqual(held.count, 500)
        XCTAssertTrue(held.contains(1199))
    }

    func testWhatIsRememberedStaysBounded() {
        let clock = Clock(), misses = ArtworkMisses(now: { clock.time })
        for n in 0..<(ArtworkMisses.limit * 2 + 10) { misses.record(.refused, for: URL(string: "https://logos.example/\(n).png")!) }
        XCTAssertTrue(misses.holds(URL(string: "https://logos.example/\(ArtworkMisses.limit * 2 + 9).png")!))
        XCTAssertFalse(misses.holds(URL(string: "https://logos.example/1.png")!))
    }

    // MARK: Those that their server does not have

    private final class Days: @unchecked Sendable { var day = Date(timeIntervalSince1970: 1_790_000_000) }
    private func place() -> URL { FileManager.default.temporaryDirectory.appendingPathComponent("flux-absentes-" + UUID().uuidString) }

    func testAnAbsentPictureIsLeftAloneFromOneLaunchToTheNext() throws {
        let file = place(), days = Days()
        defer { try? FileManager.default.removeItem(at: file) }
        func launch() -> ArtworkMisses { ArtworkMisses(file: file, today: { days.day }) }
        let first = launch()
        first.record(.gone, for: logo); first.record(.refused, for: other)
        XCTAssertTrue(first.holds(logo)); XCTAssertTrue(first.isGone(logo)); XCTAssertTrue(first.holds(other)); XCTAssertFalse(first.isGone(other))
        first.settle()
        // Nothing of an address is written.
        let data = try Data(contentsOf: file)
        XCTAssertEqual(data.count, 17); XCTAssertNil(data.range(of: Data("logos".utf8)))
        let second = launch()
        XCTAssertTrue(second.holds(logo)); XCTAssertFalse(second.holds(other))
        // Asked again a day after, then a week after, then a month after.
        for rest in [1, 7, 30, 30] {
            days.day += Double(rest) * 86_400 - 60
            XCTAssertTrue(launch().holds(logo), "\(rest)")
            days.day += 120
            let later = launch()
            XCTAssertFalse(later.holds(logo), "\(rest)")
            later.record(.gone, for: logo); later.settle()
        }
        // It came at last.
        days.day += 31 * 86_400
        let last = launch()
        last.answered(logo); last.settle()
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
    }

    /// Two frames ask for the same picture: its server said it once, and it is
    /// asked for again a day later, not a week later.
    func testTwoAnswersAtOnceCountForOne() {
        let days = Days(), misses = ArtworkMisses(today: { days.day })
        misses.record(.gone, for: logo); misses.record(.gone, for: logo); misses.record(.gone, for: logo)
        days.day += 86_400 + 60
        XCTAssertFalse(misses.holds(logo))
        misses.record(.gone, for: logo)
        days.day += 2 * 86_400
        XCTAssertTrue(misses.holds(logo))
    }

    func testForgettingAbsentPicturesSurvivesImmediateRelaunch() {
        let file = place(), days = Days()
        defer { try? FileManager.default.removeItem(at: file) }
        let first = ArtworkMisses(file: file, today: { days.day })
        first.record(.gone, for: logo)
        first.settle()
        let next = ArtworkMisses(file: file, today: { days.day })
        next.forget()
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
        XCTAssertFalse(ArtworkMisses(file: file, today: { days.day }).holds(logo))
    }

    func testMissingPicturesWithTheSameDeadlineKeepHalfTheirMarks() throws {
        let file = place(), days = Days()
        defer { try? FileManager.default.removeItem(at: file) }
        let misses = ArtworkMisses(file: file, today: { days.day })
        for n in 0..<ArtworkMisses.limit {
            misses.record(.gone, for: URL(string: "https://logos.invalid/\(n).png")!)
        }
        misses.record(.gone, for: logo)
        misses.settle()
        XCTAssertEqual(try Data(contentsOf: file).count, 4 + 13 * (ArtworkMisses.limit / 2 + 1))
        XCTAssertTrue(misses.holds(logo))
    }

    func testAClockSetBackHidesNothing() {
        let file = place(), days = Days()
        defer { try? FileManager.default.removeItem(at: file) }
        let misses = ArtworkMisses(file: file, today: { days.day })
        misses.record(.gone, for: logo)
        days.day -= 40 * 86_400
        XCTAssertFalse(misses.holds(logo))
        days.day += 40 * 86_400
        XCTAssertTrue(misses.holds(logo))
        misses.forget()
        XCTAssertFalse(misses.holds(logo))
    }

    func testThoseThatAreAbsentStayBoundedAndAFileThatIsNotTheirsIsLeft() throws {
        let file = place(), days = Days()
        defer { try? FileManager.default.removeItem(at: file) }
        try Data("n'importe quoi".utf8).write(to: file)
        let misses = ArtworkMisses(file: file, today: { days.day })
        XCTAssertFalse(misses.holds(logo))
        for n in 0..<(ArtworkMisses.limit * 2 + 10) {
            days.day += 1
            misses.record(.gone, for: URL(string: "https://logos.example/\(n).png")!)
        }
        XCTAssertTrue(misses.holds(URL(string: "https://logos.example/\(ArtworkMisses.limit * 2 + 9).png")!))
        XCTAssertFalse(misses.holds(URL(string: "https://logos.example/1.png")!))
        misses.settle()
        XCTAssertLessThanOrEqual(try Data(contentsOf: file).count, 4 + 13 * ArtworkMisses.limit)
        XCTAssertTrue(ArtworkMisses(file: file, today: { days.day }).holds(URL(string: "https://logos.example/\(ArtworkMisses.limit * 2 + 9).png")!))
    }
}
#endif
