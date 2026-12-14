import XCTest
@testable import FluxIPTVCore

/// How the player of Apple holds on to a stream that falters, with the cases
/// of the page (`Tests/Web/stream-policy.test.mjs`), and what it asks of the
/// screen of an Apple TV.
final class StreamPolicyTests: XCTestCase {
    private let now = Date(timeIntervalSince1970: 100 * StreamPolicy.cutMemory)
    private func ago(_ seconds: TimeInterval) -> Date { now.addingTimeInterval(-seconds) }

    func testTheBufferGrowsAfterRepeatedCutsAndComesBackOnceTheStreamHolds() {
        XCTAssertEqual(StreamPolicy.buffer(cuts: [], now: now, live: true), StreamPolicy.liveSteps[0])
        XCTAssertEqual(StreamPolicy.buffer(cuts: [ago(1)], now: now, live: true), 1500, "une coupure seule ne change rien")
        XCTAssertEqual(StreamPolicy.buffer(cuts: [ago(60), ago(1)], now: now, live: true), 3000)
        XCTAssertEqual(StreamPolicy.buffer(cuts: [1, 2, 3, 4].map { ago($0 * 60) }, now: now, live: true), 5000)
        XCTAssertEqual(StreamPolicy.buffer(cuts: (0..<12).map { ago(Double($0)) }, now: now, live: true), 8000, "plafond")
        XCTAssertEqual(StreamPolicy.buffer(cuts: [ago(StreamPolicy.cutMemory + 1), ago(StreamPolicy.cutMemory + 2)], now: now, live: true), 1500,
                       "dix minutes sans coupure : retour")
        XCTAssertEqual(StreamPolicy.buffer(cuts: [ago(1), ago(2)], now: now, live: false), 5000)
        XCTAssertEqual(StreamPolicy.buffer(cuts: [], now: now, live: false), 3000)
        XCTAssertEqual(StreamPolicy.kept([ago(StreamPolicy.cutMemory + 5)] + (0..<10).map { ago(Double($0)) }, now: now).count, 8)
        // A clock set back leaves cuts ahead of now: they are not counted.
        XCTAssertEqual(StreamPolicy.buffer(cuts: [now.addingTimeInterval(5), now.addingTimeInterval(6)], now: now, live: true), 1500)
    }

    func testTheCacheOfTheSettingsIsRaisedOnlyWhileTheStreamFaltersAndNeverLowered() {
        // A stream that holds keeps the cache of Réglages › Lecture, whatever the ladder of the page starts with.
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 1500, cuts: [], now: now, live: false), 1500)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 700, cuts: [ago(1)], now: now, live: true), 700)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 700, cuts: [ago(1), ago(2)], now: now, live: true), 3000)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 6000, cuts: [ago(1), ago(2)], now: now, live: true), 6000, "jamais abaissé")
        let television = StreamPolicy.televisionLiveCache(settings: 1500)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: television, cuts: [ago(1)], now: now, live: true), television)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: television, cuts: [ago(1), ago(2)], now: now, live: true), 5000, "un cran au-dessus de celui de la télévision")
        XCTAssertEqual(StreamPolicy.cacheMS(settings: television, cuts: (0..<8).map { ago(Double($0)) }, now: now, live: true), 8000)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 1500, cuts: (0..<6).map { ago(Double($0)) }, now: now, live: false), 12000)
        XCTAssertEqual(StreamPolicy.cacheMS(settings: 1500, cuts: [ago(601), ago(602)], now: now, live: true), 1500)
        // The largest step stays within what the settings accept and reaches both engines.
        var settings = PlaybackSettings()
        settings.cacheMS = StreamPolicy.cacheMS(settings: 1500, cuts: (0..<8).map { ago(Double($0)) }, now: now, live: false)
        XCTAssertEqual(settings.normalized.cacheMS, 12000)
        XCTAssertTrue(settings.vlcOptions.contains(":network-caching=12000"))
        XCTAssertEqual(settings.nativeBufferSeconds, 12)
    }

    func testAnAppleTVFollowsWhatItsOwnerAskedOfTvOSUntilTheSettingIsTurnedOff() throws {
        XCTAssertTrue(PlaybackSettings().displayMatching)
        // Read on AVPlayer, 14/12: 25 to 26.6 for 25, 30 to 31.8 for 29.97, 49.5 to 51.6 for 50, 59.2 to 61.9 for 59.94.
        for fps in [25.0, 24.9, 26.55, 50, 49.5, 51.63] { XCTAssertEqual(StreamPolicy.refreshRate(fps: fps, declared: false), 50, "\(fps)") }
        for fps in [29.97, 31.78, 59.94, 60, 59.2, 61.86] { XCTAssertEqual(StreamPolicy.refreshRate(fps: fps, declared: false), 59.94, "\(fps)") }
        for fps in [0.0, 12, 24, 40] { XCTAssertNil(StreamPolicy.refreshRate(fps: fps, declared: false)) }
        // A film says its own; a channel of 25 measured at 24 only falters.
        XCTAssertEqual(StreamPolicy.refreshRate(fps: 24000.0 / 1001, declared: true), 23.976)
        XCTAssertEqual(StreamPolicy.refreshRate(fps: 24, declared: true), 24)
        XCTAssertEqual(StreamPolicy.refreshRate(fps: 25, declared: true), 50)
        for fps in [0.0, 12, 40] { XCTAssertNil(StreamPolicy.refreshRate(fps: fps, declared: true)) }
        for (fps, screen) in [(23.976, 24), (24, 120), (25, 25), (25, 50), (29.97, 60), (50, 50), (59.94, 60), (59.94, 120)] {
            XCTAssertEqual(StreamPolicy.isEven(fps: fps, screen: screen), true, "\(fps) on \(screen) Hz")
        }
        for (fps, screen) in [(23.976, 60), (23.976, 50), (25, 60), (25, 24), (50, 60), (50, 25), (59.94, 50)] {
            XCTAssertEqual(StreamPolicy.isEven(fps: fps, screen: screen), false, "\(fps) on \(screen) Hz")
        }
        XCTAssertNil(StreamPolicy.isEven(fps: 12, screen: 60))
        // VLC writes the four letters of a codec from the low byte up.
        func code(_ letters: String) -> UInt32 { letters.utf8.enumerated().reduce(0) { $0 | UInt32($1.element) << (8 * UInt32($1.offset)) } }
        XCTAssertTrue(StreamPolicy.isStandardRange(codec: code("h264"), profile: 100))
        XCTAssertTrue(StreamPolicy.isStandardRange(codec: code("hevc"), profile: 1))
        for profile in [2, -1] { XCTAssertFalse(StreamPolicy.isStandardRange(codec: code("hevc"), profile: profile)) }
        XCTAssertFalse(StreamPolicy.isStandardRange(codec: code("av01"), profile: 0))
        XCTAssertEqual(StreamPolicy.televisionLiveCache(settings: 1500), 3000)
        XCTAssertEqual(StreamPolicy.televisionLiveCache(settings: 700), 700)
        XCTAssertEqual(StreamPolicy.televisionLiveCache(settings: 5000), 5000)
        // Settings saved before the choice existed read as they did, with the choice on.
        let written = try JSONEncoder().encode(PlaybackSettings())
        XCTAssertFalse(String(decoding: written, as: UTF8.self).contains("DisplayMatching"))
        XCTAssertTrue(try JSONDecoder().decode(PlaybackSettings.self, from: written).displayMatching)
        var off = PlaybackSettings()
        off.displayMatching = false
        let reread = try JSONDecoder().decode(PlaybackSettings.self, from: JSONEncoder().encode(off))
        XCTAssertFalse(reread.displayMatching)
        XCTAssertFalse(reread.normalized.displayMatching)
        off.displayMatching = true
        XCTAssertEqual(off, PlaybackSettings())
    }

    /// « exploiter tout le flux niveau qualité image et son, dolby atmos etc »
    /// (David, 10/12): Dolby Vision, HDR and Atmos are rendered by the player
    /// of Apple, which opens first whatever it can read; a container it
    /// cannot read keeps VLC first and the player of Apple as its second try.
    func testWhatThePlayerOfAppleReadsOpensWithItFirst() throws {
        for format in ["mp4", "m4v", "mov", "m3u8"] {
            let address = try XCTUnwrap(URL(string: "https://media.example.org/movie/u/p/1." + format))
            XCTAssertEqual(PlaybackPlan.attempts(urls: [address]).map(\.engine), [.native, .vlc], format)
        }
        for format in ["mkv", "avi", "ts"] {
            let address = try XCTUnwrap(URL(string: "https://media.example.org/movie/u/p/1." + format))
            XCTAssertEqual(PlaybackPlan.attempts(urls: [address]).map(\.engine), [.vlc, .native], format)
            XCTAssertEqual(PlaybackPlan.attempts(urls: [address], preferred: .native).map(\.engine), [.native], format)
        }
    }

    func testTheFormatOfAVideoFromTheLettersOfVLC() {
        func letters(_ text: String) -> UInt32 { Array(text.utf8).enumerated().reduce(0) { $0 | UInt32($1.element) << (8 * UInt32($1.offset)) } }
        XCTAssertEqual(StreamPolicy.codec(letters("h264")), .h264)
        XCTAssertEqual(StreamPolicy.codec(letters("hevc")), .hevc)
        XCTAssertEqual(StreamPolicy.codec(letters("mpgv")), .mpeg2)
        XCTAssertEqual(StreamPolicy.codec(letters("av01")), .other)
        XCTAssertEqual(StreamPolicy.codec(0), .other)
    }
}
