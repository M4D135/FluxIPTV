import Foundation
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

    func testMalformedAndExcessiveDepthFailWithoutPartialResults() {
        for xml in ["<not-tv/>", "<tv><channel></tv>",
                    "<tv>" + String(repeating: "<a>", count: 70) + String(repeating: "</a>", count: 70) + "</tv>"] {
            XCTAssertThrowsError(try XMLTVGuide.parse(Data(xml.utf8)), xml)
        }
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
}
