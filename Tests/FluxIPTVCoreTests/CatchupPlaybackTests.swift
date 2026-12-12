import XCTest
@testable import FluxIPTVCore

final class CatchupPlaybackTests: XCTestCase {
    let source = UUID()
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    func channel(_ catchup: IPTVCatchup? = nil, id: String? = nil) -> IPTVItem {
        IPTVItem(id: "channel", sourceID: source, name: "Chaîne", group: "TV", logoURL: nil, kind: .live,
                 directURL: nil, xtreamStreamID: id, fileExtension: nil, catchupDays: 7, catchup: catchup)
    }
    func programme(_ age: Double = 3600) -> EPGProgramme {
        EPGProgramme(channelID: "1", title: "Émission", start: now.addingTimeInterval(-age), end: now.addingTimeInterval(-age + 1800))
    }
    func testBadgeDoesNotInventAPlaybackAddressAndFutureExpiredRefused() {
        XCTAssertFalse(CatchupPlayback.isAvailable(channel: channel(), programme: programme(), now: now))
        let item = channel(IPTVCatchup(kind: .xtream, days: 7), id: "42")
        XCTAssertFalse(CatchupPlayback.isAvailable(channel: item, programme: programme(-3600), now: now))
        XCTAssertFalse(CatchupPlayback.isAvailable(channel: item, programme: programme(8 * 86400), now: now))
    }
    func testXtreamUsesConfiguredPathAndRefusesUnrelatedLiveURL() throws {
        let item = channel(IPTVCatchup(kind: .xtream, days: 7), id: "42")
        let live = URL(string: "https://example.test/base/live/a%40b/p%2Fq/42.m3u8")!
        let url = try XCTUnwrap(CatchupPlayback.url(channel: item, programme: programme(), liveURL: live, now: now))
        XCTAssertTrue(url.absoluteString.contains("/base/timeshift/a%40b/p%2Fq/30/"))
        XCTAssertTrue(url.absoluteString.hasSuffix("/42.ts"))
        XCTAssertNil(CatchupPlayback.url(channel: item, programme: programme(), liveURL: URL(string: "https://example.test/live/u/p/43.ts")!, now: now))
        let replay = try XCTUnwrap(CatchupPlayback.item(channel: item, programme: programme(), liveURL: live, now: now))
        XCTAssertNotEqual(replay.id, item.id)
        XCTAssertEqual(replay.kind, .movie)
        XCTAssertNil(replay.xtreamStreamID)
    }
    func testProviderZoneAndAmbiguousAutumnClock() throws {
        let item = channel(IPTVCatchup(kind: .xtream, days: 7, timeZoneID: "Europe/Paris"), id: "42")
        let live = URL(string: "https://example.test/live/u/p/42.ts")!
        let formatter = ISO8601DateFormatter()
        func replay(start: String) throws -> URL? {
            let at = try XCTUnwrap(formatter.date(from: start))
            let show = EPGProgramme(channelID: "1", title: "Test", start: at, end: at.addingTimeInterval(1800))
            return CatchupPlayback.url(channel: item, programme: show, liveURL: live, now: at.addingTimeInterval(3600))
        }
        XCTAssertTrue(try XCTUnwrap(replay(start: "2026-03-29T01:15:00Z")).path.contains("2026-03-29:03-15"))
        XCTAssertNil(try replay(start: "2026-10-25T00:15:00Z"))
        XCTAssertNil(try replay(start: "2026-10-25T01:15:00Z"))
        XCTAssertTrue(try XCTUnwrap(replay(start: "2026-10-25T02:15:00Z")).path.contains("2026-10-25:03-15"))
    }

    func testTemplateUsesUTCAndRefusesUnknownTokensOrUnsafeScheme() throws {
        let live = URL(string: "https://example.test/live.ts")!
        let item = channel(IPTVCatchup(kind: .template, days: 7, mode: "default", template: "https://example.test/replay?start={utc}&end={utcend}&minutes={duration:60}"))
        let url = try XCTUnwrap(CatchupPlayback.url(channel: item, programme: programme(), liveURL: live, now: now))
        XCTAssertEqual(url.query, "start=1799996400&end=1799998200&minutes=30")
        for template in ["https://example.test/{catchup-id}", "file:///tmp/{utc}", "https://u:p@example.test/{utc}"] {
            let invalid = channel(IPTVCatchup(kind: .template, days: 7, template: template))
            XCTAssertNil(CatchupPlayback.url(channel: invalid, programme: programme(), liveURL: live, now: now))
        }
    }
    func testM3UArchiveCapabilitySurvivesPersistenceButPlainBadgeDoesNotBecomeOne() throws {
        let playlist = "#EXTM3U\n#EXTINF:-1 catchup=\"default\" catchup-days=\"7\" catchup-source=\"https://example.test/replay?utc={utc}&duration={duration}\",Chaîne\nhttps://example.test/live.ts\n"
        let items = M3UParser().parse(playlist, sourceID: source)
        let first = try XCTUnwrap(items.first)
        XCTAssertEqual(first.catchup?.kind, .template)
        let restored = try JSONDecoder().decode(IPTVItem.self, from: JSONEncoder().encode(first))
        XCTAssertEqual(first.catchup, restored.catchup)
    }
}
