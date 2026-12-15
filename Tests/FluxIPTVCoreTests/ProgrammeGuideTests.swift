import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import XCTest
@testable import FluxIPTVCore

final class ProgrammeGuideTests: XCTestCase {
    private let sourceID = UUID()

    private func channel(_ name: String = "Monde", _ guideID: String? = "tv.1") -> IPTVItem {
        IPTVItem(id: "stable", sourceID: sourceID, name: name, group: "G", logoURL: nil,
                 kind: .live, directURL: nil, xtreamStreamID: nil, fileExtension: nil, epgChannelID: guideID)
    }

    private func utc(_ text: String) throws -> Date { try XCTUnwrap(XMLTVGuide.date(text)) }

    func testProviderIDsAndPlaylistDeclarationSurviveOlderItems() throws {
        let input = """
        \u{FEFF}#EXTM3U x-TvG-uRL="../xml/guide.xml.gz,https://example.net/other"
        #EXTINF:-1 tvg-id="station.live" tvg-name="Monde",Monde
        https://example.org/live.m3u8
        """
        let item = try XCTUnwrap(M3UParser().parse(input, sourceID: sourceID).first)
        XCTAssertEqual(item.epgChannelID, "station.live")
        let url = URL(string: "https://example.org/lists/list.m3u")!
        XCTAssertEqual(M3UParser.guideURL(in: input, relativeTo: url)?.absoluteString, "https://example.org/xml/guide.xml.gz")
        XCTAssertNil(M3UParser.guideURL(in: "#EXTM3U\n#EXTINF:-1 url-tvg=\"https://example.org/ad.xml\",Name"))
        let xtream = XtreamClient.decodeItems([["stream_id": 42, "name": "Monde", "epg_channel_id": 88]],
                                              categories: [], sourceID: sourceID, kind: .live)
        XCTAssertEqual(xtream.first?.epgChannelID, "88")
        let json = try JSONEncoder().encode(item)
        XCTAssertEqual(try JSONDecoder().decode(IPTVItem.self, from: json).epgChannelID, "station.live")
        var legacy = try XCTUnwrap(JSONSerialization.jsonObject(with: json) as? [String: Any])
        legacy.removeValue(forKey: "epgChannelID")
        let old = try JSONDecoder().decode(IPTVItem.self, from: JSONSerialization.data(withJSONObject: legacy))
        XCTAssertNil(old.epgChannelID)
        XCTAssertEqual(old.id, item.id)
        let endpoint = try XMLTVGuide.xtreamURL(server: URL(string: "https://example.org/iptv/player_api.php")!,
                                               username: "test+one", password: "p&x")
        XCTAssertEqual(endpoint.path, "/iptv/xmltv.php")
        XCTAssertTrue(endpoint.absoluteString.contains("username=test%2Bone"))
        XCTAssertEqual(URLComponents(url: endpoint, resolvingAgainstBaseURL: false)?.queryItems?.last?.value, "p&x")
    }

    func testOutOfRangeXtreamSecondsFallBackToTheCivilTime() throws {
        for raw: Any in ["1e30", NSNumber(value: 1e30), "1796418000000"] {
            XCTAssertNil(XtreamGuide.moment(timestamp: raw, text: nil))
            XCTAssertEqual(XtreamGuide.moment(timestamp: raw, text: "2026-12-04 21:00:00"),
                           try utc("20261204210000"))
        }
        XCTAssertEqual(XtreamGuide.moment(timestamp: "253402300799", text: nil),
                       try utc("99991231235959"))
    }

    func testOutOfRangeCachedProgrammeIsIgnoredBeforeBuildingItsID() {
        let start = Date(timeIntervalSince1970: 1e30), end = Date(timeIntervalSince1970: 2e30)
        let bad = EPGProgramme(channelID: "1", title: "Test", start: start, end: end)
        XCTAssertTrue(XtreamGuide.normalize([bad]).isEmpty)
    }

    func testOffsetDSTMidnightAndInvalidDates() throws {
        XCTAssertEqual(try utc("202503300130 +0100"), try utc("20250330003000"))
        XCTAssertEqual(try utc("202510260230 +0200"), try utc("202510260030 Z"))
        XCTAssertEqual(try utc("202510260230 +0100").timeIntervalSince(utc("202510260230 +0200")), 3600)
        XCTAssertEqual(try utc("202403010020 +01:30"), try utc("202402292250 UTC"))
        XCTAssertEqual(try utc("200007281733 BST"), try utc("200007281633 GMT"))
        XCTAssertNil(XMLTVGuide.date("202502300900 +0000"))
        XCTAssertNil(XMLTVGuide.date("202503040990"))
        XCTAssertNil(XMLTVGuide.date("202503040900 +2661"))
    }

    func testCurrentUpcomingMissingStopOverlapAndExactNames() throws {
        let raw = """
        <?xml version="1.0"?>
        <!DOCTYPE tv SYSTEM "xmltv.dtd">
        <tv>
        <channel id="tv.1"><display-name>Monde</display-name><display-name>Le Réseau</display-name></channel>
        <channel id="tv.2"><display-name>Monde</display-name></channel>
        <programme channel="tv.1" start="202612021130 +0100" stop="202612021200 +0100"><title>Deuxième</title></programme>
        <programme channel="tv.1" start="202612021000 +0100"><title lang="en">News</title><title lang="fr">Journal</title><sub-title>Édition</sub-title><desc><![CDATA[Texte & détails.]]></desc><category>Information</category></programme>
        <programme channel="tv.1" start="202612021000 +0100"><title>Doublon</title></programme>
        <programme channel="tv.1" start="202612021140 +0100" stop="202612021145 +0100"><title>Flash</title></programme>
        <programme channel="tv.1" start="202612021300 +0100" stop="202612021400 +0100"><title>Après-midi</title></programme>
        <programme channel="tv.1" start="202612021500 +0100"><title>Fin inconnue</title></programme>
        <programme channel="tv.1" start="202612021800 +0100" stop="invalide"><title>Horaire invalide</title></programme>
        </tv>
        """
        let guide = try XMLTVGuide.parse(Data(raw.utf8), preferredLanguages: ["fr-FR", "en"])
        let item = channel()
        let current = try XCTUnwrap(guide.currentProgramme(for: item, at: utc("202612021129 +0100")))
        XCTAssertEqual(current.title, "Journal")
        XCTAssertEqual(current.subtitle, "Édition")
        XCTAssertEqual(current.summary, "Texte & détails.")
        XCTAssertEqual(current.category, "Information")
        XCTAssertEqual(current.end, try utc("202612021130 +0100"))
        XCTAssertEqual(guide.currentProgramme(for: item, at: try utc("202612021140 +0100"))?.title, "Flash")
        XCTAssertEqual(guide.currentProgramme(for: item, at: try utc("202612021145 +0100"))?.title, "Deuxième")
        XCTAssertNil(guide.currentProgramme(for: item, at: try utc("202612021200 +0100")))
        XCTAssertEqual(guide.programmes(for: item, from: try utc("202612020000"), limit: 3).map(\.title),
                       ["Journal", "Deuxième", "Flash"])
        XCTAssertEqual(guide.programmes(for: item, from: try utc("202612021200 +0100")).map(\.title), ["Après-midi"])
        let from = try utc("202612021139 +0100")
        let until = try utc("202612021140 +0100")
        XCTAssertEqual(guide.programmes(for: item, from: from, before: until).map(\.title), ["Deuxième"])
        XCTAssertTrue(guide.programmes(for: item, from: until, before: from).isEmpty)
        XCTAssertTrue(guide.programmes(for: channel("Monde", nil), from: .distantPast).isEmpty)
        XCTAssertTrue(guide.programmes(for: channel("Le Réseau", "other.id"), from: .distantPast).isEmpty)
        XCTAssertEqual(guide.programmes(for: channel("le   reseau", nil), from: .distantPast, limit: 1).first?.id, current.id)
        let restored = try JSONDecoder().decode(EPGIndex.self, from: JSONEncoder().encode(guide))
        XCTAssertEqual(restored.programmes(for: item, from: .distantPast), guide.programmes(for: item, from: .distantPast))
    }

    func testXMLFieldLimitsNeverSplitAnAccentedLetterOrEmoji() throws {
        let title = String(repeating: "a", count: 1023), summary = String(repeating: "b", count: 8190)
        let xml = """
        <tv><programme channel="tv.1" start="202612021000" stop="202612021100">
        <title>\(title)é<![CDATA[x]]></title><desc><![CDATA[\(summary)🎬]]>x</desc>
        <category>Après</category></programme></tv>
        """
        let index = try XMLTVGuide.parse(Data(xml.utf8))
        let entry = try XCTUnwrap(index.programmes(for: channel(), from: .distantPast).first)
        XCTAssertEqual(entry.title.utf8.count, title.utf8.count)
        XCTAssertEqual(entry.summary?.utf8.count, summary.utf8.count)
        XCTAssertTrue(entry.title == title && entry.summary == summary)
        XCTAssertEqual(entry.category, "Après")
    }

    func testMalformedAndExcessiveDepthFailWithoutPartialResults() {
        for xml in ["<not-tv/>", "<tv><channel></tv>",
                    "<tv>" + String(repeating: "<a>", count: 70) + String(repeating: "</a>", count: 70) + "</tv>"] {
            XCTAssertThrowsError(try XMLTVGuide.parse(Data(xml.utf8)), xml)
        }
    }

    func testManyXMLChannelsShareHoursButKeepTheirListings() throws {
        var xml = "<tv>"
        for number in 0..<120 {
            for hour in (0..<23).reversed() {
                let start = String(format: "20261202%02d0000 +0100", hour)
                let end = String(format: "20261202%02d0000 +0100", hour + 1)
                xml += "<programme channel=\"tv.\(number)\" start=\"\(start)\" stop=\"\(end)\"><title>Journal \(number) à \(hour) h</title></programme>"
            }
        }
        xml += "</tv>"
        let bytes = Data(xml.utf8), start = ContinuousClock.now
        let guide = try XMLTVGuide.parse(bytes)
        print("PERF|xmltv-shared-hours|\(ContinuousClock.now - start)")
        XCTAssertEqual(guide.programmeCount, 120 * 23)
        XCTAssertEqual(guide.currentProgramme(for: channel(), at: try utc("202612021230"))?.title, "Journal 1 à 13 h")
    }

    func testCancelledParsing() async {
        let task = Task.detached {
            while !Task.isCancelled { await Task.yield() }
            return try XMLTVGuide.parse(Data("<tv/>".utf8))
        }
        task.cancel()
        do { _ = try await task.value; XCTFail("Cancelled work returned an index") }
        catch { XCTAssertTrue(error is CancellationError) }
    }

    #if canImport(zlib)
    func testGzipWithoutHTTPCodingAndTruncatedMember() throws {
        let payload = try XCTUnwrap(Data(base64Encoded: "H4sIAAAAAAAC/7MpKbOzKSjKTy9KzM1NVUjOSMzLS82xVSop0zNUUiguSSwqsVUyMjAyMzAEQgsDAwVtAyAASeUXIMlYwmXsbEoyS3JS7bzyS4vyEnNs9CFcG324LUA20FYAWKYMZXoAAAA="))
        XCTAssertEqual(try XMLTVGuide.parse(payload).programmes(for: channel(), from: .distantPast).first?.title, "Journal")
        XCTAssertThrowsError(try XMLTVGuide.parse(Data(payload.dropLast(4))))
    }
    #endif

    func testXtreamGuideParsesBase64PlainTextTimestampsDateFallbackMalformedAndDedupe() throws {
        func b64(_ text: String) -> String { Data(text.utf8).base64EncodedString() }
        let response: [String: Any] = [
            "epg_listings": [
                // Out of order, base64 UTF-8 with accents, numeric string timestamps
                [
                    "title": b64("Édition spéciale"),
                    "description": b64("Les dernières nouvelles d’été."),
                    "start_timestamp": "1796418000", // 2026-12-04 21:00:00 UTC
                    "stop_timestamp": "1796421600",  // 2026-12-04 22:00:00 UTC
                    "start": "2099-01-01 00:00:00",  // ignored because timestamp wins
                    "end": "2099-01-01 01:00:00"
                ],
                // Plain text title (including 4-letter ASCII word "Film" that must NOT be garbled as base64)
                [
                    "title": "Film",
                    "description": "Un classique restauré.",
                    "start_timestamp": 1796414400, // 2026-12-04 20:00:00 UTC
                    "stop_timestamp": 1796418000
                ],
                // Duplicate start second without summary: must be deduplicated, keeping the richer "Film" entry
                [
                    "title": "Doublon sans résumé",
                    "start_timestamp": 1796414400,
                    "stop_timestamp": 1796416200
                ],
                // Missing timestamps -> fallback to start/stop strings (UTC default), crossing midnight
                [
                    "title": b64("Nuit étoilée"),
                    "description": b64("   "), // whitespace-only base64 -> nil summary
                    "start": "2026-12-04 23:15:00",
                    "stop": "2026-12-05 01:05:00"
                ],
                // Explicit offset in fallback string
                [
                    "title": "News",
                    "start": "2026-12-05T03:00:00+01:00",
                    "end": "2026-12-05T03:30:00+01:00"
                ],
                // Malformed entries that must be dropped:
                ["title": "", "start_timestamp": "1796414400", "stop_timestamp": "1796418000"],
                ["title": b64("Fin avant début"), "start_timestamp": "1796418000", "stop_timestamp": "1796414400"],
                ["title": b64("Durée nulle"), "start_timestamp": "1796418000", "stop_timestamp": "1796418000"],
                ["title": "Booléen", "start_timestamp": true, "stop_timestamp": 1796418000],
                ["title": "Date invalide", "start": "2025-02-30 10:00:00", "end": "2025-02-30 11:00:00"],
                ["title": "Sans fin", "start_timestamp": "1796425200"]
            ]
        ]
        let programmes = XtreamGuide.parse(response, channelID: "ch.1")
        XCTAssertEqual(programmes.map(\.title), ["Film", "Édition spéciale", "Nuit étoilée", "News"])
        XCTAssertEqual(programmes[0].summary, "Un classique restauré.")
        XCTAssertEqual(programmes[0].start, Date(timeIntervalSince1970: 1796414400))
        XCTAssertEqual(programmes[1].summary, "Les dernières nouvelles d’été.")
        XCTAssertEqual(programmes[1].start, Date(timeIntervalSince1970: 1796418000))
        XCTAssertNil(programmes[2].summary)
        XCTAssertEqual(programmes[2].start, try utc("20261204231500 +0000"))
        XCTAssertEqual(programmes[2].end, try utc("20261205010500 +0000"))
        XCTAssertEqual(programmes[3].start, try utc("20261205020000 +0000"))
        XCTAssertEqual(programmes[3].end, try utc("20261205023000 +0000"))

        // Empty and invalid responses
        XCTAssertTrue(XtreamGuide.parse(["epg_listings": []], channelID: "ch.1").isEmpty)
        XCTAssertTrue(XtreamGuide.parse(["epg_listings": NSNull()], channelID: "ch.1").isEmpty)
        XCTAssertTrue(XtreamGuide.isValidResponse(["epg_listings": []]))
        XCTAssertFalse(XtreamGuide.isValidResponse(["error": "forbidden"]))
        XCTAssertFalse(XtreamGuide.isValidResponse(false))
    }

    func testBrokenRowsAndNullFieldsDoNotHideValidXtreamProgrammes() throws {
        let json = #"""
        [null, {"title":"Journal TV", "start_timestamp":1000, "stop_timestamp":null, "end_timestamp":1600,
                "description":null, "desc":"Le soir", "subtitle":"", "sub_title":"Monde"},
         {"title":"Suite TV", "start_timestamp":1600, "end":null, "stop":"1970-01-01 01:00:00"}, false]
        """#
        for body in [json, "{\"epg_listings\":\(json)}"] {
            let entries = try XtreamGuide.parse(data: Data(body.utf8), channelID: "tv.1")
            XCTAssertEqual(entries.map(\.title), ["Journal TV", "Suite TV"])
            XCTAssertEqual(entries.first?.summary, "Le soir")
            XCTAssertEqual(entries.first?.subtitle, "Monde")
            XCTAssertEqual(entries.map { $0.end.timeIntervalSince1970 }, [1600, 3600])
        }
        XCTAssertThrowsError(try XtreamGuide.parse(data: Data("[null,false]".utf8), channelID: "tv.1"))
    }

    func testXtreamClientFetchesSimpleTableAndFallsBackToShortEPG() async throws {
        let server = URL(string: "http://epg-xtream.invalid")!
        let client = XtreamClient(session: XtreamEPGProtocol.session())

        // 1. Simple data table succeeds -> does NOT call get_short_epg
        XtreamEPGProtocol.reset()
        let full = try await client.fetchChannelProgrammes(
            server: server, username: "secret-user", password: "secret-pass",
            streamID: "101", channelID: "101"
        )
        XCTAssertEqual(full.map(\.title), ["Table complète"])
        XCTAssertEqual(XtreamEPGProtocol.recordedActions(), ["get_simple_data_table"])

        // 2. Simple data table refused (HTTP 404) -> falls back to get_short_epg
        XtreamEPGProtocol.reset()
        let fallbackOnRefusal = try await client.fetchChannelProgrammes(
            server: server, username: "secret-user", password: "secret-pass",
            streamID: "102", channelID: "102", shortLimit: 8
        )
        XCTAssertEqual(fallbackOnRefusal.map(\.title), ["Court EPG"])
        XCTAssertEqual(XtreamEPGProtocol.recordedActions(), ["get_simple_data_table", "get_short_epg"])

        // 3. Simple data table empty -> falls back to get_short_epg
        XtreamEPGProtocol.reset()
        let fallbackOnEmpty = try await client.fetchChannelProgrammes(
            server: server, username: "secret-user", password: "secret-pass",
            streamID: "103", channelID: "103"
        )
        XCTAssertEqual(fallbackOnEmpty.map(\.title), ["Court après vide"])
        XCTAssertEqual(XtreamEPGProtocol.recordedActions(), ["get_simple_data_table", "get_short_epg"])

        // 4. Both refused -> throws error without leaking credentials
        XtreamEPGProtocol.reset()
        do {
            _ = try await client.fetchChannelProgrammes(
                server: server, username: "secret-user", password: "secret-pass",
                streamID: "104", channelID: "104"
            )
            XCTFail("Expected error when both EPG endpoints fail")
        } catch {
            let text = String(describing: error) + " " + error.localizedDescription
            XCTAssertFalse(text.contains("secret-user"))
            XCTAssertFalse(text.contains("secret-pass"))
        }
    }
}

private final class XtreamEPGProtocol: URLProtocol {
    private static let lock = NSLock()
    private static var actions: [String] = []

    static func reset() { lock.withLock { actions.removeAll() } }
    static func recordedActions() -> [String] { lock.withLock { actions } }

    static func session() -> URLSession {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [XtreamEPGProtocol.self]
        return URLSession(configuration: config)
    }

    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "epg-xtream.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let items = URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems ?? []
        let action = items.first(where: { $0.name == "action" })?.value ?? ""
        let stream = items.first(where: { $0.name == "stream_id" })?.value ?? ""
        Self.lock.withLock { Self.actions.append(action) }
        func b64(_ s: String) -> String { Data(s.utf8).base64EncodedString() }
        let code: Int
        let body: String
        switch (stream, action) {
        case ("101", "get_simple_data_table"):
            code = 200
            body = #"{"epg_listings":[{"title":"\#(b64("Table complète"))","start_timestamp":"1796414400","stop_timestamp":"1796418000"}]}"#
        case ("102", "get_simple_data_table"):
            code = 404; body = ""
        case ("102", "get_short_epg"):
            code = 200
            body = #"{"epg_listings":[{"title":"\#(b64("Court EPG"))","start_timestamp":"1796414400","stop_timestamp":"1796418000"}]}"#
        case ("103", "get_simple_data_table"):
            code = 200; body = #"{"epg_listings":[]}"#
        case ("103", "get_short_epg"):
            code = 200
            body = #"{"epg_listings":[{"title":"\#(b64("Court après vide"))","start_timestamp":"1796414400","stop_timestamp":"1796418000"}]}"#
        default:
            code = 500; body = ""
        }
        let response = HTTPURLResponse(url: request.url!, statusCode: code, httpVersion: "HTTP/1.1", headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}
