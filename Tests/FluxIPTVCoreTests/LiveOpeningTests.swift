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

    func testAnEngineOrderedIsTheOnlyOne() {
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")], preferred: .vlc)),
                       ["7.m3u8 vlc", "7.ts vlc"])
    }

    /// « le apple integré … il sort que le son » (David, 14/12): with « Apple
    /// AVPlayer » chosen in Réglages › Vidéo, a channel in HEVC was never
    /// handed to VLC, and kept its sound alone.
    func testAnEngineChosenForChannelsLeavesTheOtherOneItsTurn() {
        for addresses in [[url("7.m3u8"), url("7.ts")], [url("7.ts"), url("7.m3u8")]] {
            let apple = names(PlaybackPlan.liveAttempts(urls: addresses, chosen: .native))
            XCTAssertEqual(Array(apple.prefix(2)), ["7.m3u8 native", "7.ts vlc"])
            XCTAssertEqual(Set(apple), ["7.m3u8 native", "7.ts vlc", "7.m3u8 vlc", "7.ts native"])
            let vlc = names(PlaybackPlan.liveAttempts(urls: addresses, chosen: .vlc))
            XCTAssertEqual(Array(vlc.prefix(2)), ["7.ts vlc", "7.m3u8 vlc"])
            XCTAssertEqual(vlc.count, 4)
        }
        // The player of Apple never reads a raw transport stream.
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("7.ts")], chosen: .native)), ["7.ts vlc", "7.ts native"])
        // What this very channel has taught goes before the choice.
        var memory = LiveStreamMemory()
        memory.remember(transport, for: channel("a"), after: .unreadable)
        memory.remember(transport, for: channel("b"), after: .lasting)
        memory.remember(transport, for: channel("c"), after: .lasting)
        func first(_ id: String, _ chosen: PlaybackEngine) -> String? {
            names(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")], chosen: chosen,
                                            remembered: memory.choice(for: channel(id), offersHLS: true, chosen: chosen))).first
        }
        XCTAssertEqual(first("a", .native), "7.ts vlc")
        XCTAssertEqual(first("d", .native), "7.m3u8 native", "the category says nothing against a choice")
        memory.remember(hls, for: channel("e"))
        XCTAssertEqual(first("e", .vlc), "7.ts vlc")
    }

    /// HEVC is a matter of one channel: two of them in a category left all the
    /// others to VLC, whose pictures an Apple TV HD cannot follow.
    func testAFormatThePlayerOfAppleDoesNotReadSaysNothingOfTheCategory() {
        var memory = LiveStreamMemory()
        for id in ["a", "b", "c"] { memory.remember(transport, for: channel(id), after: .unreadable) }
        for id in ["a", "b", "c"] { XCTAssertEqual(memory.choice(for: channel(id), offersHLS: true), transport) }
        XCTAssertNil(memory.choice(for: channel("d"), offersHLS: true))
        memory.remember(hls, for: channel("d"))
        memory.remember(transport, for: channel("f"), after: .unreadable)
        XCTAssertEqual(memory.choice(for: channel("g"), offersHLS: true), hls)
    }

    func testAChannelThatSaysItIsInHEVCOpensWithVLC() {
        func named(_ name: String, group: String = "FR| GENERAL") -> IPTVItem {
            IPTVItem(id: name, sourceID: source, name: name, group: group, logoURL: nil, kind: .live,
                     directURL: nil, xtreamStreamID: "1", fileExtension: nil)
        }
        for name in ["FR| TF1 HEVC", "TF1 FHD/HEVC", "CANAL+ UHD", "FR: BEIN 1 4K", "France 2 H.265", "france 2 h265", "ARTE (x265)"] {
            XCTAssertTrue(LiveStreamMemory.namesHEVC(named(name)), name)
        }
        for name in ["FR| TF1 HD", "TF1 FHD", "TF1", "FRANCE 24", "Canal 265", "RTL 4", "24KITCHEN", "M6 H264"] {
            XCTAssertFalse(LiveStreamMemory.namesHEVC(named(name)), name)
        }
        XCTAssertTrue(LiveStreamMemory.namesHEVC(named("TF1", group: "FR| HEVC")))
        XCTAssertFalse(LiveStreamMemory.namesHEVC(named("TF1", group: "FR| HD & 4K")), "a mixed category says nothing of each channel")
        var memory = LiveStreamMemory()
        XCTAssertEqual(memory.choice(for: named("TF1 HEVC"), offersHLS: true), transport)
        XCTAssertNil(memory.choice(for: named("TF1 HEVC"), offersHLS: true, chosen: .native), "a choice of Réglages is tried")
        XCTAssertNil(memory.choice(for: named("TF1"), offersHLS: true))
        // Shown by the player of Apple all the same, it goes on with it.
        memory.remember(hls, for: named("TF1 4K"))
        XCTAssertEqual(memory.choice(for: named("TF1 4K"), offersHLS: true), hls)
    }

    /// Measured on 14/12: on every stream it can show, the player of Apple has
    /// the first picture before its clock starts.
    func testASoundAloneIsCountedByTheClockOfThePlayer() {
        var alone = SoundAlone()
        XCTAssertEqual(alone.read(0), 0)
        XCTAssertEqual(alone.read(0.4), 0.4, accuracy: 0.001)
        XCTAssertEqual(alone.read(0.4), 0.4, accuracy: 0.001, "it waits for its server")
        XCTAssertEqual(alone.read(1800), 0.4, accuracy: 0.001, "sought elsewhere")
        XCTAssertEqual(alone.read(1800.4), 0.8, accuracy: 0.001)
        XCTAssertEqual(alone.read(.nan), 0.8, accuracy: 0.001)
        XCTAssertEqual(alone.read(1800.8), 1.2, accuracy: 0.001)
        XCTAssertEqual(alone.read(1802.6), 1.7, accuracy: 0.001, "too busy to look, it has not seen a missing picture either")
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

    private let hls = LiveStreamChoice(form: .hls, engine: .native), transport = LiveStreamChoice(form: .ts, engine: .vlc)

    /// « le flux est saccadé sur toutes les chaines » (David, 13/12): one
    /// opening that VLC saved left the category to VLC, whose pictures an
    /// Apple TV HD cannot follow.
    func testACategoryIsLeftToVLCByTwoChannelsOnly() {
        var memory = LiveStreamMemory()
        XCTAssertTrue(memory.remember(transport, for: channel("a"), after: .lasting))
        XCTAssertEqual(memory.choice(for: channel("a"), offersHLS: true), transport, "this channel showed nothing in HLS")
        XCTAssertNil(memory.choice(for: channel("b"), offersHLS: true), "the next one is still asked")
        memory.remember(transport, for: channel("b"), after: .lasting)
        XCTAssertEqual(memory.choice(for: channel("c"), offersHLS: true), transport)
        // VLC opens it at once, with another form: the doubts stay.
        memory.remember(.init(form: .hls, engine: .vlc), for: channel("c"))
        XCTAssertEqual(memory.choice(for: channel("d"), offersHLS: true)?.engine, .vlc)
        // One channel that plays in HLS gives the category back.
        memory.remember(hls, for: channel("d"))
        XCTAssertEqual(memory.choice(for: channel("e"), offersHLS: true), hls)
        XCTAssertEqual(memory.choice(for: channel("a"), offersHLS: true), transport, "its own memory first")
    }

    func testABadMomentCountsForHalf() {
        var memory = LiveStreamMemory()
        memory.remember(hls, for: channel("z"))
        memory.remember(transport, for: channel("a"), after: .passing)
        XCTAssertNotEqual(memory.choice(for: channel("a"), offersHLS: true), transport)
        memory.remember(transport, for: channel("a"), after: .passing)
        XCTAssertEqual(memory.choice(for: channel("a"), offersHLS: true), transport)
        XCTAssertEqual(memory.choice(for: channel("b"), offersHLS: true), hls, "two refusals do not condemn a category")
        memory.remember(transport, for: channel("b"), after: .passing)
        memory.remember(transport, for: channel("c"), after: .passing)
        XCTAssertEqual(memory.choice(for: channel("d"), offersHLS: true), transport)
        // A picture in between wipes them.
        memory.remember(hls, for: channel("a"))
        memory.remember(transport, for: channel("a"), after: .passing)
        XCTAssertEqual(memory.choice(for: channel("a"), offersHLS: true), hls)
    }

    func testTheQuestionIsPutAgainAfterAWeek() {
        var memory = LiveStreamMemory()
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        memory.remember(transport, for: channel("a"), after: .lasting, now: now)
        memory.remember(transport, for: channel("b"), after: .lasting, now: now)
        let sixDays = now.addingTimeInterval(6 * 24 * 3600), eightDays = now.addingTimeInterval(8 * 24 * 3600)
        XCTAssertEqual(memory.choice(for: channel("a"), offersHLS: true, now: sixDays), transport)
        XCTAssertEqual(memory.choice(for: channel("c"), offersHLS: true, now: sixDays), transport)
        XCTAssertNil(memory.choice(for: channel("a"), offersHLS: true, now: eightDays))
        XCTAssertNil(memory.choice(for: channel("c"), offersHLS: true, now: eightDays))
        // The same answer holds for another week.
        XCTAssertTrue(memory.remember(transport, for: channel("a"), after: .passing, now: eightDays))
        XCTAssertEqual(memory.choice(for: channel("c"), offersHLS: true, now: eightDays.addingTimeInterval(3600)), transport)
    }

    /// What the versions before the 0.9.69 wrote: their VLC was never in doubt.
    func testAnOlderMemoryAsksTheQuestionAgain() throws {
        var memory = LiveStreamMemory()
        memory.remember(transport, for: channel("a"))
        let written = String(decoding: try JSONEncoder().encode(memory), as: UTF8.self)
        XCTAssertFalse(written.contains("doubt"))
        let old = try JSONDecoder().decode(LiveStreamMemory.self, from: Data(written.utf8))
        XCTAssertNil(old.choice(for: channel("a"), offersHLS: true))
        XCTAssertNil(old.choice(for: channel("b"), offersHLS: true))
        // A channel without any HLS opens as it did.
        XCTAssertEqual(old.choice(for: channel("a")), transport)
        XCTAssertEqual(old.choice(for: channel("b")), transport)
    }

    func testOutOfRangeStoredCountersCannotBlockOpeningAChannel() throws {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        var memory = LiveStreamMemory()
        memory.remember(transport, for: channel("a"), after: .lasting, now: now)
        let written = String(decoding: try JSONEncoder().encode(memory), as: UTF8.self)
        let corrupted = written.replacingOccurrences(of: "\"counter\":1", with: "\"counter\":\(Int.max)")
            .replacingOccurrences(of: "\"doubts\":2", with: "\"doubts\":\(Int.max)")
            .replacingOccurrences(of: "\"doubted\":1800000000", with: "\"doubted\":\(Int.min)")
        XCTAssertTrue(corrupted.contains("\"counter\":\(Int.max)"))
        XCTAssertTrue(corrupted.contains("\"doubts\":\(Int.max)"))
        XCTAssertTrue(corrupted.contains("\"doubted\":\(Int.min)"))
        var loaded = try JSONDecoder().decode(LiveStreamMemory.self, from: Data(corrupted.utf8))
        XCTAssertNil(loaded.choice(for: channel("a"), offersHLS: true, now: now))
        XCTAssertTrue(loaded.remember(transport, for: channel("a"), after: .lasting, now: now))
        XCTAssertEqual(loaded.choice(for: channel("a"), offersHLS: true, now: now), transport)
        XCTAssertEqual(loaded, try JSONDecoder().decode(LiveStreamMemory.self, from: JSONEncoder().encode(loaded)))
    }

    func testWhatASetbackSaysOfAChannel() {
        typealias Setback = LiveStreamMemory.Setback
        XCTAssertEqual(Setback(silent: true, status: nil, transient: true), .lasting)
        XCTAssertEqual(Setback(silent: false, status: 404, transient: false), .lasting, "the server does not make this form")
        for status in [401, 403, 429, 458, 502] { XCTAssertEqual(Setback(silent: false, status: status, transient: false), .passing, "\(status)") }
        XCTAssertEqual(Setback(silent: false, status: nil, transient: true), .passing)
        XCTAssertEqual(Setback(silent: false, status: nil, transient: false), .lasting, "a format it does not read")
    }

    func testTheHLSOfARawAddress() {
        XCTAssertEqual(PlaybackPlan.hlsTwin(of: url("user/word/123"))?.path, "/live/user/word/123.m3u8")
        XCTAssertEqual(PlaybackPlan.hlsTwin(of: url("live/user/word/123.ts"))?.path, "/live/user/word/123.m3u8")
        XCTAssertEqual(PlaybackPlan.hlsTwin(of: URL(string: "http://example.invalid:8080/us%2Fer/w%40rd/9.ts")!)?.absoluteString,
                       "http://example.invalid:8080/live/us%2Fer/w%40rd/9.m3u8")
        for other in ["user/word/news", "123", "a/b/c/123", "movie/user/word/123.mkv", "user/word/123.ts?token=1", "user/word/.ts"] {
            XCTAssertNil(PlaybackPlan.hlsTwin(of: url(other)), other)
        }
    }

    func testARawChannelSeenThroughItsHLSOpensThere() {
        let raw = url("user/word/123")
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [raw])), ["123 native", "123 vlc"])
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [raw], remembered: hls)), ["123.m3u8 native", "123 vlc", "123 native"])
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [raw], preferred: .vlc, remembered: hls)), ["123 vlc"])
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [raw], remembered: hls, blind: [url("live/user/word/123.m3u8")])),
                       ["123 native", "123 vlc"], "its tile has just read it without a picture")
        XCTAssertEqual(names(PlaybackPlan.liveAttempts(urls: [url("radio.mp3")], remembered: hls)), ["radio.mp3 native", "radio.mp3 vlc"])
    }

    func testAChannelWhosePicturesAreLost() {
        func watch(lost: (Int) -> Int, seconds: Int = 40) -> Int? {
            var watch = PictureWatch(), gone = 0
            for second in 0..<seconds {
                gone += lost(second)
                if watch.falters(shown: 1 + second * 25, lost: gone, at: 1000 + Double(second)) { return second }
            }
            return nil
        }
        XCTAssertNil(watch(lost: { _ in 0 }))
        XCTAssertNil(watch(lost: { $0 < 5 ? 20 : 0 }), "a decoder that starts")
        XCTAssertNil(watch(lost: { _ in 1 }), "one in twenty-five is not seen")
        XCTAssertNil(watch(lost: { $0 == 15 ? 18 : 0 }), "one hole of the network")
        XCTAssertEqual(watch(lost: { _ in 6 }), 16, "ten seconds after the first six")
        var restarted = PictureWatch()
        for second in 0..<16 { XCTAssertFalse(restarted.falters(shown: 1 + second * 25, lost: second * 6, at: Double(second))) }
        XCTAssertFalse(restarted.falters(shown: 3, lost: 0, at: 16), "another decoder counts from zero")
        XCTAssertFalse(restarted.falters(shown: 0, lost: 90, at: 40), "nothing shown yet")
    }

    func testTheTileLeavesTimeToAStreamThatArrives() {
        XCTAssertEqual(LivePatience.tile(hears: false, anotherEngine: true, modest: false), 3)
        XCTAssertEqual(LivePatience.tile(hears: true, anotherEngine: true, modest: false), 8)
        XCTAssertEqual(LivePatience.tile(hears: false, anotherEngine: true, modest: true), 8)
        XCTAssertEqual(LivePatience.tile(hears: false, anotherEngine: false, modest: false), 8)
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
        XCTAssertEqual(LivePatience.picture(announced: false, by: .vlc, anotherAttempt: true), 4)
        XCTAssertEqual(LivePatience.picture(announced: true, by: .vlc, anotherAttempt: true), 8)
        // The player of Apple is left sooner: its picture comes before its clock starts.
        XCTAssertEqual(LivePatience.picture(announced: false, by: .native, anotherAttempt: true), 1.2)
        XCTAssertEqual(LivePatience.picture(announced: true, by: .native, anotherAttempt: true), 5)
        for engine in [PlaybackEngine.native, .vlc] { XCTAssertEqual(LivePatience.picture(announced: true, by: engine, anotherAttempt: false), 12) }
    }
}
