import XCTest
@testable import FluxIPTVCore

final class PlaybackExperienceTests: XCTestCase {
    func testRecoveryNeverReplaysTheEndOrAPauseAndIsBounded() {
        XCTAssertEqual(OnDemandRecovery.delay(attempt: 0, position: 100, duration: 600, paused: false), 1.5)
        XCTAssertNil(OnDemandRecovery.delay(attempt: 3, position: 100, duration: 600, paused: false))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: 599, duration: 600, paused: false))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: 100, duration: 600, paused: true))
        XCTAssertNil(OnDemandRecovery.delay(attempt: 0, position: .nan, duration: 600, paused: false))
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
        XCTAssertEqual(policy.subtitleIndex(titles: ["Français", "English forced", "Français forcés"]), 2)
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
