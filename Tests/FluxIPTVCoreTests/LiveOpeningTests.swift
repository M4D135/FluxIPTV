import XCTest
@testable import FluxIPTVCore

final class LiveOpeningTests: XCTestCase {
    private func url(_ path: String) -> URL { URL(string: "https://example.invalid/\(path)")! }
    private let source = UUID()
    private func channel(_ id: String, group: String = "FR| SPORT") -> IPTVItem {
        IPTVItem(id: id, sourceID: source, name: id, group: group, logoURL: nil, kind: .live,
                 directURL: nil, xtreamStreamID: id, fileExtension: nil)
    }
    private func names(_ attempts: [PlaybackAttempt]) -> [String] {
        attempts.map { $0.url.lastPathComponent + " " + $0.engine.rawValue }
    }

    func testEachFormIsTriedOnceBeforeASecondEngine() {
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")])),
                       ["7.m3u8 native", "7.ts vlc", "7.m3u8 vlc", "7.ts native"])
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.ts"), url("7.m3u8")])),
                       ["7.ts vlc", "7.m3u8 native", "7.ts native", "7.m3u8 vlc"])
        XCTAssertEqual(PlaybackPlan.liveAttempts(urls: []), [])
    }

    func testTheProvidersOwnAddressComesAfterTheOtherForm() {
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("custom"), url("7.ts")])),
                       ["7.m3u8 native", "7.ts vlc", "custom native", "7.m3u8 vlc", "7.ts native", "custom vlc"])
    }

    func testAnEngineChosenByHandIsTheOnlyOne() {
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")], preferred: .vlc)),
                       ["7.m3u8 vlc", "7.ts vlc"])
    }

    func testWhatWasSeenBeforeComesFirst() {
        let remembered = LiveStreamChoice(form: .ts, engine: .vlc)
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")], remembered: remembered)).first, "7.ts vlc")
        // A choice this channel cannot have changes nothing.
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8")], remembered: remembered)),
                       ["7.m3u8 native", "7.m3u8 vlc"])
    }

    func testWhatThePreviewCouldNotShowComesLast() {
        let hls = url("7.m3u8"), ts = url("7.ts")
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [hls, ts], blind: [hls])),
                       ["7.ts vlc", "7.m3u8 vlc", "7.ts native", "7.m3u8 native"])
        // The preview has just seen what the memory has not: the preview is right.
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [hls, ts], remembered: .init(form: .hls, engine: .native), blind: [hls])).first, "7.ts vlc")
    }

    func testAChannelAndThenItsCategoryAreRemembered() {
        var memory = LiveStreamMemory()
        XCTAssertNil(memory.choice(for: channel("a")))
        let transport = LiveStreamChoice(form: .ts, engine: .vlc), playlist = LiveStreamChoice(form: .hls, engine: .native)
        XCTAssertTrue(memory.remember(transport, for: channel("a")))
        XCTAssertFalse(memory.remember(transport, for: channel("a")), "nothing new to write")
        XCTAssertEqual(memory.choice(for: channel("b")), transport, "a channel of the same category")
        XCTAssertNil(memory.choice(for: channel("b", group: "FR| CINEMA")))
        memory.remember(playlist, for: channel("b"))
        XCTAssertEqual(memory.choice(for: channel("a")), transport, "its own memory first")
        XCTAssertEqual(memory.choice(for: channel("c")), playlist)
    }

    func testTheMemoryHoldsNoAddressAndStaysSmall() throws {
        var memory = LiveStreamMemory()
        let secret = "https://example.invalid/private-user/private-word/1.ts"
        memory.remember(.init(form: .ts, engine: .vlc), for: channel(secret, group: "private-group"))
        let written = String(decoding: try JSONEncoder().encode(memory), as: UTF8.self)
        XCTAssertFalse(written.contains("private"))
        for index in 0..<(LiveStreamMemory.limit + 40) {
            memory.remember(.init(form: .hls, engine: .native), for: channel("c\(index)", group: "g\(index)"))
        }
        let decoded = try JSONDecoder().decode(LiveStreamMemory.self, from: JSONEncoder().encode(memory))
        XCTAssertEqual(decoded, memory)
        XCTAssertNil(memory.choice(for: channel("c0", group: "g0")), "the oldest are dropped")
        XCTAssertNotNil(memory.choice(for: channel("c\(LiveStreamMemory.limit + 39)", group: "other")))
    }

    func testPatience() {
        // A silent HLS is left after 7 seconds of 20, its TS after 10.
        XCTAssertEqual(LivePatience.silence(timeout: 20, form: .hls, last: false), 7)
        XCTAssertEqual(LivePatience.silence(timeout: 20, form: .ts, last: false), 10)
        XCTAssertEqual(LivePatience.silence(timeout: 20, form: .hls, last: true), 20)
        // The settings of an unstable connection stretch them all.
        XCTAssertEqual(LivePatience.silence(timeout: 40, form: .hls, last: false), 14)
        XCTAssertEqual(LivePatience.silence(timeout: 5, form: .ts, last: false), 4)
        XCTAssertEqual(LivePatience.start(timeout: 20, anotherAttempt: true), 10)
        XCTAssertEqual(LivePatience.start(timeout: 20, anotherAttempt: false), 20)
        XCTAssertEqual(LivePatience.start(timeout: 5, anotherAttempt: true), 5)
        XCTAssertEqual(LivePatience.picture(hasVideo: false, anotherAttempt: true), 4)
        XCTAssertEqual(LivePatience.picture(hasVideo: true, anotherAttempt: true), 8)
        XCTAssertEqual(LivePatience.picture(hasVideo: true, anotherAttempt: false), 12)
    }
}
