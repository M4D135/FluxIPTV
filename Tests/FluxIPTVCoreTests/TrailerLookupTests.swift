import XCTest
@testable import FluxIPTVCore

/// The search against answers written here: no test of this file opens a connection.
final class TrailerLookupTests: XCTestCase {
    private actor Asked {
        private(set) var urls: [URL] = []
        func add(_ url: URL) { urls.append(url) }
    }

    private static let found = #"{"search":[{"id":"Q113877606"}]}"#
    private static let none = #"{"search":[]}"#
    private static let film = #"""
    {"entities":{"Q113877606":{"labels":{"fr":{"value":"Vice-versa 2"},"mul":{"value":"Inside Out 2"}},"aliases":{},"claims":{
      "P31":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"id":"Q29168811"}}}}],
      "P57":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"id":"Q1"}}}}],
      "P577":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"time":"+2024-06-14T00:00:00Z"}}}}],
      "P364":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"id":"Q1860"}}}}],
      "P1476":[{"rank":"normal","mainsnak":{"datavalue":{"value":{"text":"Inside Out 2","language":"en"}}}}],
      "P1651":[{"rank":"normal","mainsnak":{"datavalue":{"value":"abcdefghijk"}},"qualifiers":{"P407":[{"datavalue":{"value":{"id":"Q1860"}}}]}},
               {"rank":"normal","mainsnak":{"datavalue":{"value":"AAAAAAAAAAA"}},"qualifiers":{"P407":[{"datavalue":{"value":{"id":"Q188"}}}]}},
               {"rank":"normal","mainsnak":{"datavalue":{"value":"BBBBBBBBBBB"}}}]}}}}
    """#
    private static let archive = #"{"response":{"docs":[{"identifier":"inside-out-2-trailer","title":"Inside Out 2 (2024) - Official Trailer (4K)","year":2024,"language":"eng"}]}}"#
    private static let files = #"{"result":[{"name":"trailer.mp4","format":"h.264","size":"9000000","height":"480"}]}"#

    private func lookup(_ asked: Asked, wikidata: Bool = true, archive: Bool = true, search: String = TrailerLookupTests.found) -> TrailerLookup {
        TrailerLookup { url in
            await asked.add(url)
            let text = url.absoluteString
            func answer(_ body: String) -> (status: Int, data: Data) { (200, Data(body.utf8)) }
            switch url.host {
            case "www.wikidata.org":
                guard wikidata else { return (429, Data()) }
                return answer(text.contains("wbgetentities") ? Self.film : search)
            case "archive.org":
                guard archive else { return nil }
                return answer(text.contains("/metadata/") ? Self.files : Self.archive)
            case "www.youtube.com":
                if text.contains("abcdefghijk") { return answer(#"{"title":"Inside Out 2 | Official Trailer","author_name":"Pixar"}"#) }
                if text.contains("BBBBBBBBBBB") { return answer(#"{"title":"Inside Out 2","author_name":"YouTube Movies"}"#) }
                return (404, Data())
            default: return nil
            }
        }
    }

    func testAFilmNamedInTheLanguageOfItsSubscribersIsFoundUnderItsOwnName() async throws {
        let asked = Asked()
        let result = await lookup(asked).search(TrailerFilm(name: "FR - Vice-versa 2 (2024)", year: 2024), interface: "fr", playsYouTube: true)
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "abcdefghijk"))
        let stream = try XCTUnwrap(URL(string: "https://archive.org/download/inside-out-2-trailer/trailer.mp4"))
        XCTAssertEqual(result, TrailerLookup.Result(originalLanguage: "en", found: [TrailerCandidate(video: video, speech: .spoken("en")),
                                                                                    TrailerCandidate(stream: stream, speech: .spoken("en"))]))
        let urls = await asked.urls
        // The video filed in German is not asked for; nothing but the film leaves the device.
        XCTAssertFalse(urls.contains { $0.absoluteString.contains("AAAAAAAAAAA") })
        XCTAssertTrue(urls.allSatisfy { ["www.wikidata.org", "archive.org", "www.youtube.com"].contains($0.host) })
        XCTAssertTrue(urls.contains { ($0.absoluteString.removingPercentEncoding ?? "").contains("title:(inside out 2)") })
    }

    func testATelevisionAsksNothingOfYouTube() async {
        let asked = Asked()
        let result = await lookup(asked).search(TrailerFilm(name: "Vice-versa 2", year: 2024), interface: "fr", playsYouTube: false)
        XCTAssertEqual(result?.found.count, 1)
        let urls = await asked.urls
        XCTAssertFalse(urls.contains { $0.host == "www.youtube.com" })
    }

    func testTheNumberOfAFilmIsAskedFirst() async {
        let asked = Asked()
        _ = await lookup(asked).search(TrailerFilm(name: "IO2", year: nil, tmdbID: "1022789"), interface: "fr", playsYouTube: false)
        let urls = await asked.urls
        XCTAssertTrue(urls[0].absoluteString.contains("P4947"))
        XCTAssertTrue(urls.contains { ($0.absoluteString.removingPercentEncoding ?? "").contains("title:(inside out 2)") })
    }

    func testASilentNetworkIsNotAnAnswer() async {
        // Nothing answers: the film is asked for again later.
        var result = await lookup(Asked(), wikidata: false, archive: false).search(TrailerFilm(name: "Vice-versa 2", year: 2024), interface: "fr", playsYouTube: true)
        XCTAssertNil(result)
        // The archive does not answer, and YouTube has a trailer.
        result = await lookup(Asked(), archive: false).search(TrailerFilm(name: "Vice-versa 2", year: 2024), interface: "fr", playsYouTube: true)
        XCTAssertEqual(result?.found.count, 1)
        // Wikidata does not know the film, the archive has no trailer of that name: that is an answer.
        result = await lookup(Asked(), search: Self.none).search(TrailerFilm(name: "Un autre film", year: 2024), interface: "fr", playsYouTube: true)
        XCTAssertEqual(result, TrailerLookup.Result())
        // Wikidata is busy: an empty answer is not kept.
        result = await lookup(Asked(), wikidata: false).search(TrailerFilm(name: "Un autre film", year: 2024), interface: "fr", playsYouTube: true)
        XCTAssertNil(result)
    }
}
