#if canImport(CryptoKit)
import XCTest
@testable import FluxIPTVCore

final class PortraitMemoryTests: XCTestCase {
    private final class Clock: @unchecked Sendable { var day = Date(timeIntervalSince1970: 1_800_000_000) }
    private let portrait = URL(string: "https://static.example.invalid/portrait.jpg")!

    private func temporary() throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("flux-portraits-" + UUID().uuidString)
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        return folder.appendingPathComponent("portraits")
    }

    func testAnAnswerIsFoundAgainAtTheNextLaunch() throws {
        let file = try temporary(), clock = Clock()
        let first = PortraitMemory(file: file, today: { clock.day })
        XCTAssertNil(first.address(of: "jeannemoreau"), "Nothing is known yet.")
        first.keep(portrait, of: "jeannemoreau")
        first.keep(nil, of: "inconnu")
        first.settle()

        let later = PortraitMemory(file: file, today: { clock.day })
        XCTAssertEqual(later.address(of: "jeannemoreau"), .some(portrait))
        XCTAssertEqual(later.address(of: "inconnu"), .some(nil), "A name without a portrait is known for one.")
        let written = try String(contentsOf: file, encoding: .utf8)
        XCTAssertFalse(written.contains("jeanne") || written.contains("inconnu"), "No name is written in clear.")
    }

    func testAnAnswerGrowsOld() throws {
        let clock = Clock()
        let memory = PortraitMemory(file: nil, today: { clock.day })
        memory.keep(portrait, of: "a"); memory.keep(nil, of: "b")
        clock.day += 15 * 86_400
        XCTAssertEqual(memory.address(of: "a"), .some(portrait))
        XCTAssertNil(memory.address(of: "b"), "A portrait may have come since.")
        clock.day += 60 * 86_400
        XCTAssertNil(memory.address(of: "a"))
        // The clock of the device was set back.
        clock.day -= 100 * 86_400
        XCTAssertNil(memory.address(of: "a"))
    }

    /// What is believed no more leaves the file with the next answer.
    func testAnOldAnswerLeavesTheFile() throws {
        let file = try temporary(), clock = Clock()
        let memory = PortraitMemory(file: file, today: { clock.day })
        memory.keep(portrait, of: "a"); memory.keep(nil, of: "b"); memory.settle()
        let two = try Data(contentsOf: file).count
        clock.day += 61 * 86_400
        memory.keep(portrait, of: "c"); memory.settle()
        XCTAssertLessThan(try Data(contentsOf: file).count, two)
        clock.day -= 61 * 86_400
        let later = PortraitMemory(file: file, today: { clock.day })
        XCTAssertNil(later.address(of: "a")); XCTAssertNil(later.address(of: "b"))
    }

    func testItKeepsAFewThousandNamesAndForgetsOnRequest() throws {
        let file = try temporary(), clock = Clock()
        let memory = PortraitMemory(file: file, today: { clock.day })
        for number in 0..<(PortraitMemory.limit + 10) { clock.day += 1; memory.keep(portrait, of: "n\(number)") }
        XCTAssertNil(memory.address(of: "n0"), "The oldest left their room.")
        XCTAssertEqual(memory.address(of: "n\(PortraitMemory.limit + 9)"), .some(portrait))
        memory.settle()
        memory.forget()
        XCTAssertNil(memory.address(of: "n\(PortraitMemory.limit + 9)"))
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
        XCTAssertNil(PortraitMemory(file: file, today: { clock.day }).address(of: "n\(PortraitMemory.limit + 9)"))
    }

    func testUpdatingAFullPortraitCacheKeepsOtherNamesEvenAtTheSameTime() {
        let clock = Clock(), memory = PortraitMemory(file: nil, today: { clock.day })
        for n in 0..<PortraitMemory.limit { memory.keep(nil, of: "n\(n)") }
        memory.keep(portrait, of: "n0")
        XCTAssertEqual(memory.address(of: "n0"), .some(portrait))
        XCTAssertEqual(memory.address(of: "n1"), .some(nil))
        memory.keep(nil, of: "new")
        let remaining = (0..<PortraitMemory.limit).filter { memory.address(of: "n\($0)") != nil }
        XCTAssertEqual(remaining.count, PortraitMemory.limit / 2)
        XCTAssertEqual(memory.address(of: "new"), .some(nil))
    }

    func testAFileThatIsNotOursIsIgnored() throws {
        let file = try temporary()
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data("pas du JSON".utf8).write(to: file)
        let memory = PortraitMemory(file: file)
        XCTAssertNil(memory.address(of: "a"))
        memory.keep(portrait, of: "a")
        memory.settle()
        XCTAssertEqual(PortraitMemory(file: file).address(of: "a"), .some(portrait))
    }
}
#endif
