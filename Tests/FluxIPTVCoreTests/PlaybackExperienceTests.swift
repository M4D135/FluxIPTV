import XCTest
@testable import FluxIPTVCore

final class PlaybackExperienceTests: XCTestCase {
    func testOnlyAppleTVHDWatchesMoviesAndEpisodesForLatePictures() {
        for device in FluxDeviceClass.allCases {
            for kind in IPTVMediaKind.allCases {
                XCTAssertEqual(OnDemandPictureWatch.applies(to: device, kind: kind),
                               device == .appleTVHD && (kind == .movie || kind == .series))
            }
        }
    }

    func testSoundContinuesButVideoStopsOrKeepsShowingLatePictures() {
        for (shown, late, lost) in [(0, 0, 0), (3, 2, 0), (12, 9, 2)] {
            var watch = OnDemandPictureWatch()
            var seeks = [Int]()
            for i in 0...400 {
                let time = Double(i) / 2
                if watch.needsSeek(position: 600 + time, audio: 100 + i * 20, shown: 100 + shown * i,
                                   late: late * i, lost: lost * i, at: time) { seeks.append(i) }
            }
            XCTAssertEqual(seeks, [4, 128], "no repeated seeking if the decoder cannot keep up")
        }
    }

    func testNativePictureFromAnotherSceneInEitherDirection() {
        for offset in [-600.0, 600.0] {
            var watch = OnDemandPictureWatch()
            for i in 0...8 {
                let position = Double(i) + 1000
                if i == 2 { watch.interrupt() }
                let gap = i == 4 ? 0.04 : offset
                XCTAssertEqual(watch.needsSeek(position: position, displayed: position + gap, at: Double(i)), i == 7)
            }
        }
    }

    func testBatchedAudioStatisticsAndCounterReset() {
        var watch = OnDemandPictureWatch()
        for i in 0...12 {
            let time = Double(i) / 2
            let shown = i < 3 ? 100 : 10
            XCTAssertEqual(watch.needsSeek(position: 100 + time, audio: 100 + (i / 2) * 40,
                                           shown: shown, late: 0, lost: 0, at: time), i == 7)
        }
    }

    func testShortGlitchesNetworkStallsAndSeeksDoNotResynchronise() {
        var watch = OnDemandPictureWatch()
        for i in 0...100 {
            // A second of stillness, followed by normal playback with occasional dropped frames.
            XCTAssertFalse(watch.needsSeek(position: 100 + Double(i) / 2, audio: 100 + i * 20,
                                           shown: 100 + max(0, i - 2) * 12, late: i, lost: i / 3, at: Double(i) / 2))
        }
        for i in 0...20 {
            let time = 60 + Double(i) / 2
            XCTAssertFalse(watch.needsSeek(position: time, audio: 500, shown: 300, late: 0, lost: 0, at: time))
        }
        for i in 0...12 {
            if i == 3 { watch.interrupt() }
            let position = i < 6 ? 100 : i < 9 ? 300 : 40
            XCTAssertFalse(watch.needsSeek(position: Double(position) + Double(i) / 2, audio: 600 + i * 20,
                                           shown: 300, late: 0, lost: 0, at: 71 + Double(i) / 2))
        }
    }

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
        // What is told of the whole stream: one stop, of 1.9 s.
        XCTAssertEqual(watch.count, 1)
        XCTAssertEqual(watch.total, 1.9, accuracy: 0.01)
        for step in 1...6 { _ = watch.read([92, 381], expected: true, at: 3_614.4 + Double(step) * 0.5) }
        XCTAssertEqual(watch.count, 2)
        XCTAssertEqual(watch.total, 4.9, accuracy: 0.01)
        // The stops too short to be told on screen are counted all the same.
        var stops = Standstill(least: 0.8)
        for (picture, time) in [(1, 0), (2, 0.4), (2, 0.8), (3, 1.2), (3, 1.6), (3, 2.0), (4, 2.4)] { _ = stops.read([picture], expected: true, at: time) }
        XCTAssertEqual(stops.count, 1)
        XCTAssertEqual(stops.total, 0.8, accuracy: 0.01)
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
    /// « il sort que le son » (David, 14/12): said once VLC has taken over,
    /// for information, and never of a stream that has nothing but its sound.
    func testReportTellsThatThePlayerOfAppleHadOnlyTheSound() {
        var report = PlaybackReport()
        report.engine = .vlc; report.appleSoundOnly = true
        XCTAssertEqual(report.findings, [.soundOnly])
        XCTAssertTrue(report.findings.allSatisfy(\.settled))
        report.joins = 2
        XCTAssertEqual(report.findings, [.cutUnseen, .soundOnly])
        report.freezes = 1
        XCTAssertFalse(report.findings.allSatisfy(\.settled))
        report = PlaybackReport()
        report.engine = .apple; report.appleSoundOnly = true
        XCTAssertEqual(report.findings, [])
    }
    func testFrameLossHandlesOutOfRangeMeasurements() {
        var report = PlaybackReport()
        report.droppedFrames = 20
        report.openSeconds = 600
        for rate in [Double.nan, .infinity, Double.greatestFiniteMagnitude] {
            report.frameRate = rate
            XCTAssertEqual(report.findings, [])
        }
        report.displayedFrames = Int.max
        report.droppedFrames = Int.max
        XCTAssertEqual(report.findings, [.behind])
        report.displayedFrames = 490
        report.droppedFrames = 10
        XCTAssertEqual(report.findings, [.behind])
        report.droppedFrames = 9
        XCTAssertEqual(report.findings, [])
    }

    func testReportTellsAServerThatCutsFromADeviceOrAScreenThatDoesNotFollow() {
        var report = PlaybackReport()
        report.openSeconds = 600; report.firstPictureMS = 900; report.displayedFrames = 14_900
        report.droppedFrames = 40; report.freezes = 0; report.joins = 0
        XCTAssertTrue(report.tells)
        XCTAssertEqual(report.findings, [])
        report.joins = 3
        XCTAssertEqual(report.findings, [.cutUnseen])
        report.freezes = 1
        XCTAssertEqual(report.findings, [.waited])
        report.freezes = 0; report.joins = 0; report.droppedFrames = 400
        XCTAssertEqual(report.findings, [.behind])
        // The player of Apple does not count the pictures it shows.
        report.displayedFrames = nil; report.frameRate = 50; report.screenRate = 50
        XCTAssertEqual(report.findings, [])
        report.droppedFrames = 900
        XCTAssertEqual(report.findings, [.behind])
        report.droppedFrames = nil; report.screenRate = 60
        XCTAssertEqual(report.findings, [.uneven])
        report.frameRate = 25
        XCTAssertEqual(report.findings, [.uneven])
        report.openSeconds = 6
        XCTAssertEqual(report.findings, [])
        XCTAssertFalse(report.tells)
        report.openSeconds = 600
        report.frameRate = 29.97
        XCTAssertEqual(report.findings, [])
        // A film of 24 on a screen left at 60 Hz, then on one that followed.
        report.frameRate = 23.976
        XCTAssertEqual(report.findings, [.uneven])
        report.screenRate = 24
        XCTAssertEqual(report.findings, [])
        report.frameRate = nil
        XCTAssertEqual(report.findings, [])
    }
    func testJournalKeepsTheLastStreamsWatchedWithoutSayingWhichTheyWere() throws {
        func stream(_ minute: Int, seconds: Int = 600, picture: Int? = 800) -> PlaybackReport {
            var report = PlaybackReport()
            report.openedAt = Date(timeIntervalSince1970: Double(minute) * 60); report.openSeconds = seconds; report.firstPictureMS = picture
            return report
        }
        var journal = PlaybackJournal()
        XCTAssertFalse(journal.add(stream(1, seconds: 4)))
        XCTAssertFalse(journal.add(stream(1, picture: nil)))
        XCTAssertFalse(journal.add(PlaybackReport()))
        XCTAssertEqual(journal.reports, [])
        for minute in 1...12 { XCTAssertTrue(journal.add(stream(minute))) }
        XCTAssertEqual(journal.reports.count, PlaybackJournal.limit)
        XCTAssertEqual(journal.reports.first, stream(12))
        // The same stream, later on: told again, kept once.
        XCTAssertTrue(journal.add(stream(12, seconds: 900)))
        XCTAssertEqual(journal.reports.count, PlaybackJournal.limit)
        XCTAssertEqual(journal.reports.first?.openSeconds, 900)
        XCTAssertEqual(journal.reports.dropFirst().first, stream(11))
        XCTAssertEqual(try JSONDecoder().decode(PlaybackJournal.self, from: JSONEncoder().encode(journal)), journal)
    }
}
