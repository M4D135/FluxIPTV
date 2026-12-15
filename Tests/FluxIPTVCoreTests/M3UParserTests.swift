import XCTest
@testable import FluxIPTVCore

final class M3UParserTests: XCTestCase {
    private let id = UUID(uuidString: "D436229E-3C1A-49E9-B50B-84A67859DF35")!

    func testParsesCategoriesNamesAndLogos() throws {
        let text = """
        #EXTM3U
        #EXTINF:-1 tvg-id="demo.one" tvg-name="Info, Monde" tvg-logo="https://cdn.example.org/logo.png" group-title="Actualités",Info HD
        https://video.example.org/live/one.m3u8
        #EXTINF:-1 group-title="Sport",Sport TV
        https://video.example.org/live/two.ts
        """
        let items = M3UParser().parse(text, sourceID: id)
        XCTAssertEqual(items.count, 2)
        XCTAssertEqual(items[0].name, "Info, Monde")
        XCTAssertEqual(items[0].group, "Actualités")
        XCTAssertEqual(items[0].logoURL?.host, "cdn.example.org")
        XCTAssertEqual(items[1].name, "Sport TV")
        XCTAssertEqual(items[1].directURL?.pathExtension, "ts")
    }

    func testHandlesBOMEXTGRPAndDuplicates() {
        let text = "\u{FEFF}#EXTM3U\r\n#EXTGRP:Documentaires\r\n#EXTINF:-1,Docu\r\nhttps://media.example.org/a.m3u8\r\nhttps://media.example.org/a.m3u8"
        let items = M3UParser().parse(text, sourceID: id)
        XCTAssertEqual(items.count, 1)
        XCTAssertEqual(items[0].group, "Documentaires")
    }

    func testACategoryOnALineOfItsOwnIsReadAboveOrUnderTheEntry() {
        let text = """
        #EXTM3U
        #EXTINF:-1,Une
        #EXTGRP:Généralistes
        https://media.example.org/1.m3u8
        #EXTINF:-1 group-title="Sport",Deux
        #EXTGRP:Autre
        https://media.example.org/2.m3u8
        #EXTGRP: Musique
        #EXTINF:-1 group-title="",Trois
        https://media.example.org/3.m3u8
        #EXTINF:-1 group-title=" ",Quatre
        https://media.example.org/4.m3u8
        """
        XCTAssertEqual(M3UParser().parse(text, sourceID: id).map(\.group), ["Généralistes", "Sport", "Musique", "Sans catégorie"])
    }

    func testReplayHeaderUsesTheSameSeparatorsAsTheGuide() throws {
        for gap in ["\t", "\u{A0}", " \t", " "] {
            let text = """
            \u{FEFF}#extm3u\(gap)timeshift="3" url-tvg="https://guide.invalid/tv.xml"\u{2003}
            #EXTINF:-1,Journal
            https://media.invalid/1.ts
            """
            XCTAssertEqual(M3UParser.guideURL(in: text)?.host, "guide.invalid")
            let channel = try XCTUnwrap(M3UParser().parse(text, sourceID: id).first)
            XCTAssertEqual(channel.catchupDays, 3)
            XCTAssertEqual(channel.catchup?.mode, "shift")
        }
    }

    func testTheReplayOfTheHeaderIsForTheChannelsThatSayNothingOfIt() {
        let text = """
        #EXTM3U catchup="append" catchup-days="5" catchup-source="?start={utc}" catchup-correction="-1"
        #EXTINF:-1,Une
        https://media.example.org/live/1.m3u8
        #EXTINF:-1 catchup="shift" catchup-days="2" catchup-correction="2",Deux
        https://media.example.org/live/2.m3u8
        #EXTINF:-1 timeshift="3",Trois
        https://media.example.org/live/3.m3u8
        """
        let items = M3UParser().parse(text, sourceID: id)
        XCTAssertEqual(items.map(\.catchupDays), [5, 2, 3])
        XCTAssertEqual(items.map { $0.catchup?.mode }, ["append", "shift", "shift"])
        XCTAssertEqual(items.map { $0.catchup?.template }, ["?start={utc}", "?utc={utc}&lutc={lutc}", "?utc={utc}&lutc={lutc}"])
        XCTAssertEqual(items.map { $0.catchup?.correctionSeconds }, [-3600, 7200, -3600])
    }

    func testRejectsNonHTTPAndInvalidSources() {
        let input = "#EXTINF:-1,Test\nfile:///tmp/secret\nrtsp://localhost/stream\nhttps://example.org/ok.m3u8"
        let items = M3UParser().parse(input, sourceID: id)
        XCTAssertEqual(items.count, 1)
        XCTAssertEqual(items[0].name, "ok.m3u8")
    }

    func testURLValidationAndStableIdentifier() throws {
        XCTAssertThrowsError(try IPTVURL.validated("javascript:alert(1)"))
        XCTAssertThrowsError(try IPTVURL.validated("https://user:password@host.example/test"))
        XCTAssertEqual(StableID.hash("abc"), StableID.hash("abc"))
        XCTAssertNotEqual(StableID.hash("abc"), StableID.hash("abd"))
    }
    func testConservativeMediaClassificationAndStableIDs() {
        let playlist = """
        #EXTM3U
        #EXTINF:-1 group-title="Cinéma",TV Cinema
        https://example.org/live/u/p/1.m3u8
        #EXTINF:-1,Movie
        https://example.org/movie/u/p/2.mp4
        #EXTINF:-1 type="series",Episode
        https://example.org/content/ep.mp4
        """
        let result = M3UParser().parse(playlist, sourceID: id)
        XCTAssertEqual(result.map(\.kind), [.live, .movie, .series])
        XCTAssertEqual(result[1].id, "\(id.uuidString):m3u:\(StableID.hash("https://example.org/movie/u/p/2.mp4"))")
        XCTAssertFalse(result[2].isSeriesCollection)
    }

    func testHLSManifestIsNotAChannelList() {
        XCTAssertTrue(M3UParser().parse("#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXTINF:6,\nhttps://example.org/seg.ts", sourceID: id).isEmpty)
    }
}
