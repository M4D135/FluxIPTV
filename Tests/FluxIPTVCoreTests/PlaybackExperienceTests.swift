import XCTest
@testable import FluxIPTVCore

final class PlaybackExperienceTests: XCTestCase {
    func testRecoveryNeverReplaysTheEndOrAPauseAndIsBounded() {
        XCTAssertEqual(OnDemandRecovery.delay(attempt: 0, position: 100, duration: 600, paused: false), 1.5)
        XCTAssertNil(OnDemandRecovery.delay(attempt: 3, position: 100, duration: 600, paused: false))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: 599, duration: 600, paused: false))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: 100, duration: 600, paused: true))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: .nan, duration: 600, paused: false))
        // A film of two hours whose last picture comes before the length it says.
        XCTAssertTrue(OnDemandRecovery.ends(at: 7_175, of: 7_200))
        XCTAssertFalse(OnDemandRecovery.ends(at: 7_100, of: 7_200))
        XCTAssertTrue(OnDemandRecovery.ends(at: 50, of: 52))
        XCTAssertFalse(OnDemandRecovery.ends(at: 48, of: 52))
        XCTAssertFalse(OnDemandRecovery.ends(at: 0, of: 52))
        XCTAssertFalse(OnDemandRecovery.ends(at: 10, of: 0))
    }
    func testTheBarGoesOnWhenVLCForgetsItsTimeAfterAnAdvanceMadeInPause() {
        var clock = DecoderClock()
        // It plays: VLC tells its time once a second.
        XCTAssertEqual(clock.read(12, pictures: 300, playing: true, at: 0), 12)
        XCTAssertEqual(clock.read(12, pictures: 310, playing: true, at: 0.4), 12)
        XCTAssertEqual(clock.read(13, pictures: 320, playing: true, at: 0.8), 13)
        // Paused, then sent elsewhere: the picture shown there is no time gone by.
        for step in 0..<21 { XCTAssertEqual(clock.read(300, pictures: 321, playing: false, at: 1.2 + Double(step) * 0.4), 300) }
        // It plays again, and VLC still tells the same time.
        var told = 0.0
        for step in 1...25 { told = clock.read(300, pictures: 321 + step * 10, playing: true, at: 9.2 + Double(step) * 0.4) }
        XCTAssertEqual(told, 310, accuracy: 0.5)
        // A hole of the network: no picture, no time.
        XCTAssertEqual(clock.read(300, pictures: 571, playing: true, at: 19.6), told)
        XCTAssertEqual(clock.read(300, pictures: 571, playing: true, at: 25), told)
        // VLC finds its time again: it is the right one.
        XCTAssertEqual(clock.read(311.2, pictures: 580, playing: true, at: 25.4), 311.2)
        XCTAssertTrue(clock.read(.nan, pictures: 580, playing: true, at: 25.8).isNaN)
    }
    func testAPictureThatStandsStillIsToldAndOnlyThen() {
        var watch = Standstill()
        func tells(_ signs: [Int], expected: Bool = true, at time: TimeInterval) -> Bool {
            watch.read(signs, expected: expected, at: time) >= Standstill.told
        }
        for step in 0..<10 { XCTAssertFalse(tells([step * 10, step * 20], at: Double(step) * 0.4)) }
        // Its sound alone goes on: the next whole picture is on its way.
        for step in 10..<20 { XCTAssertFalse(tells([90, step * 20], at: Double(step) * 0.4)) }
        XCTAssertFalse(tells([90, 380], at: 8.6))
        XCTAssertTrue(tells([90, 380], at: 9.4))
        XCTAssertEqual(watch.read([90, 380], expected: true, at: 9.8), 1.9, accuracy: 0.01)
        XCTAssertFalse(tells([91, 380], at: 10.2))
        // Paused, or back from an application left for an hour.
        for step in 0..<10 { XCTAssertFalse(tells([91, 380], expected: false, at: 10.6 + Double(step) * 0.4)) }
        XCTAssertFalse(tells([91, 380], at: 14.6))
        XCTAssertFalse(tells([91, 380], at: 3_614))
        XCTAssertFalse(tells([92, 381], at: 3_614.4))
    }
    func testRecoveryOnlyRetriesKnownTemporaryTransportFailures() {
        let lost = NSError(domain: NSURLErrorDomain, code: NSURLErrorNetworkConnectionLost)
        let wrapped = NSError(domain: "AVFoundationErrorDomain", code: -11800, userInfo: [NSUnderlyingErrorKey: lost])
        XCTAssertTrue(OnDemandRecovery.isTransient(wrapped))
        XCTAssertTrue(OnDemandRecovery.isTransient(nil, httpStatus: 503))
        XCTAssertFalse(OnDemandRecovery.isTransient(wrapped, httpStatus: 401))
        XCTAssertFalse(OnDemandRecovery.isTransient(wrapped, httpStatus: 403))
        XCTAssertFalse(OnDemandRecovery.isTransient(NSError(domain: "AVFoundationErrorDomain", code: -11821)))
        XCTAssertFalse(OnDemandRecovery.isTransient(NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled)))
        // What the server refuses is not a cut, and a cut is no refusal.
        let absent = NSError(domain: NSURLErrorDomain, code: NSURLErrorFileDoesNotExist)
        let refused = NSError(domain: "AVFoundationErrorDomain", code: -11850, userInfo: [NSUnderlyingErrorKey: absent])
        XCTAssertTrue(OnDemandRecovery.isRefusal(refused))
        XCTAssertFalse(OnDemandRecovery.isTransient(refused))
        XCTAssertFalse(OnDemandRecovery.isRefusal(wrapped))
        XCTAssertFalse(OnDemandRecovery.isRefusal(NSError(domain: "AVFoundationErrorDomain", code: -11821)))
        XCTAssertFalse(OnDemandRecovery.isRefusal(nil))
    }

    func testAbsentOrAuxiliaryAudioKeepsTheMediaDefault() {
        var policy = PlaybackLanguagePolicy()
        policy.audioLanguages = ["fr"]
        XCTAssertNil(policy.audioIndex(titles: ["English Stereo", "Deutsch 5.1"]))
        XCTAssertNil(policy.audioIndex(titles: ["Français commentaire", "Français audiodescription", "Français [AD]"]))
    }

    func testFallbackDoesNotReuseASeparateEditionTimeline() {
        XCTAssertTrue(OnDemandRecovery.compatibleDuration(7_202, 7_200))
        XCTAssertFalse(OnDemandRecovery.compatibleDuration(7_200, 8_100))
        XCTAssertFalse(OnDemandRecovery.compatibleDuration(.nan, 7_200))
    }

    func testTimerConsumesEachEpisodeOnlyOnceAndCanBeCancelled() {
        var timer = PlaybackSleepTimer()
        timer.setEpisodes(2)
        XCTAssertFalse(timer.didFinish("episode-1"))
        XCTAssertFalse(timer.didFinish("episode-1"))
        XCTAssertTrue(timer.didFinish("episode-2"))
        XCTAssertTrue(timer.stopped)
        timer.cancel()
        let now = Date(timeIntervalSince1970: 100)
        timer.setMinutes(30, now: now)
        XCTAssertFalse(timer.tick(now: now.addingTimeInterval(1799)))
        XCTAssertTrue(timer.tick(now: now.addingTimeInterval(1800)))
        XCTAssertFalse(timer.tick(now: now.addingTimeInterval(1801)))
    }
    func testOlderSettingsKeepCustomChoicesAndAcquireSafeDefaults() throws {
        let data = Data(#"{"engine":"vlc","cacheMS":5000,"timeout":40,"stallTimeout":30,"retries":3,"hardware":false,"nativeWait":true,"skipSeconds":30,"bitrateMbps":8,"reconnectLive":false}"#.utf8)
        let settings = try JSONDecoder().decode(PlaybackSettings.self, from: data)
        XCTAssertEqual(settings.engine, .vlc)
        XCTAssertEqual(settings.cacheMS, 5000)
        XCTAssertFalse(settings.hardware)
        XCTAssertTrue(settings.reconnectOnDemand)
        XCTAssertEqual(settings.languagePolicy, PlaybackLanguagePolicy())
    }
    func testLanguageThenNormalSoundBeforeCommentaryThenRichness() {
        var policy = PlaybackLanguagePolicy()
        policy.audioLanguages = ["fr", "en"]
        XCTAssertEqual(policy.audioIndex(titles: ["English Atmos", "Français stéréo", "Français 5.1", "Français commentaire 7.1"]), 2)
        policy.subtitles = .forced; policy.subtitleLanguage = "fr"
        XCTAssertEqual(policy.subtitleIndex(titles: ["Français unforced", "English forced", "Français forcés"]), 2)
    }
    func testReportContainsOnlyMeasuredAndTypedFields() throws {
        var report = PlaybackReport(); report.engine = .apple; report.reconnects = 2
        let value = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(report.json().utf8)) as? [String: Any])
        XCTAssertEqual(value["engine"] as? String, "apple")
        XCTAssertNil(value["width"])
        XCTAssertNil(value["url"])
        XCTAssertNil(value["title"])
    }
}
