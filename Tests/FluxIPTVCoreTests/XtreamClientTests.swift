#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import XCTest
@testable import FluxIPTVCore

final class XtreamClientTests: XCTestCase {
    private let id = UUID(uuidString: "D436229E-3C1A-49E9-B50B-84A67859DF35")!

    func testCategoryAndMovieDecoding() throws {
        let live = [["name": "France Info", "stream_id": 98, "category_id": "7", "stream_icon": "https://example.org/logo.png"]] as [[String: Any]]
        let cats = [["category_id": 7, "category_name": "Informations"]] as [[String: Any]]
        let result = XtreamClient.decodeItems(live, categories: cats, sourceID: id, kind: .live)
        XCTAssertEqual(result.count, 1)
        XCTAssertEqual(result[0].group, "Informations")
        XCTAssertEqual(result[0].xtreamStreamID, "98")
        XCTAssertEqual(result[0].kind, .live)

        let movies = XtreamClient.decodeItems(
            [["name": "Film test", "stream_id": "55", "container_extension": "mkv"]],
            categories: [], sourceID: id, kind: .movie)
        XCTAssertEqual(movies[0].fileExtension, "mkv")
    }

    func testIndexedSectionsOrderNumericAliasesDeterministically() throws {
        let keys = (0..<20).map { String(repeating: "0", count: $0) + "2" }
        var entries: [String: Any] = ["1": NSNull(), "10": ["name": "last"]]
        for key in keys { entries[key] = ["name": key] }
        let rows = try XCTUnwrap(XtreamClient.catalogRows(entries))
        XCTAssertEqual(rows.compactMap { $0["name"] as? String }, keys.sorted() + ["last"])
        XCTAssertNil(XtreamClient.catalogRows(["1": NSNull()]))
        entries["error"] = "denied"
        XCTAssertNil(XtreamClient.catalogRows(entries))
    }

    func testCatalogueResponseDistinguishesEmptyUnavailableAndWrappedSections() {
        XCTAssertEqual(XtreamClient.catalogRows([])?.count, 0)
        XCTAssertNil(XtreamClient.catalogRows(["error": "indisponible"]))
        XCTAssertNil(XtreamClient.catalogRows(["message": "échec", "data": []]))
        XCTAssertEqual(XtreamClient.catalogRows(["streams": [["name": "film"]]])?.count, 1)
        let indexed = ["10": ["name": "second"], "2": ["name": "premier"]]
        XCTAssertEqual(XtreamClient.catalogRows(indexed)?.compactMap { $0["name"] as? String }, ["premier", "second"])
    }

    /// One entry that is null took a whole section with it, and a season.
    func testABrokenEntryIsLeftOutAlone() throws {
        let rows = try JSONSerialization.jsonObject(with: Data(#"[{"name":"Un"}, null, {"name":"Deux"}, "x"]"#.utf8))
        XCTAssertEqual(XtreamClient.catalogRows(rows)?.compactMap { $0["name"] as? String }, ["Un", "Deux"])
        XCTAssertEqual(XtreamClient.catalogRows(["data": rows])?.count, 2)
        XCTAssertNil(XtreamClient.catalogRows([NSNull(), "x"]))
        let series = try XCTUnwrap(XtreamClient.decodeItems([["name": "Série", "series_id": 9]], categories: [], sourceID: id, kind: .series).first)
        func episodes(_ json: String) throws -> [IPTVSeason] {
            XtreamClient.decodeSeasons(try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]), series: series)
        }
        let keyed = try episodes(#"{"episodes":{"2":[{"id":1,"episode_num":1}, null, {"id":2,"episode_num":2}]}}"#)
        XCTAssertEqual(keyed.map(\.number), [2])
        XCTAssertEqual(keyed[0].episodes.map(\.xtreamStreamID), ["1", "2"])
        XCTAssertEqual(try episodes(#"{"episodes":[{"id":1,"season":3,"episode_num":1}, null]}"#).map(\.number), [3])
        XCTAssertEqual(try episodes(#"{"episodes":[[{"id":1,"episode_num":1}], [{"id":2,"episode_num":1}, null]]}"#).map(\.number), [1, 2])
        // Without a number, in the order of the provider.
        let plain = try episodes(#"{"episodes":{"1":[{"id":"8"},{"id":"9"},{"id":"10"},{"id":"3"}]}}"#)
        XCTAssertEqual(plain[0].episodes.map(\.xtreamStreamID), ["8", "9", "10", "3"])
        let film = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": 5, "container_extension": "null"]], categories: [], sourceID: id, kind: .movie).first)
        XCTAssertNil(film.fileExtension)
    }

    private func answers(_ body: @escaping (String?) -> (Int, String)?) -> XtreamClient {
        AccountFixture.answer = body
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [AccountFixture.self]
        return XtreamClient(session: URLSession(configuration: configuration))
    }

    func testOnlyAGenuinelyEmptySectionMayReplaceThePreviousOne() async throws {
        let client = answers { action in
            switch action {
            case nil: return (200, #"{"user_info":{"auth":1}}"#)
            case "get_live_streams": return (200, #"[null,{"stream_id":true,"name":"Fausse"},{"stream_id":1,"name":"Un"}]"#)
            case "get_vod_streams": return (200, #"[{},{"stream_id":" ","name":"Film"},{"stream_id":2}]"#)
            default: return (200, "[]")
            }
        }
        let result = try await client.fetchCatalogSections(server: XCTUnwrap(URL(string: "https://account.invalid")),
                                                            username: "u", password: "p", sourceID: id)
        XCTAssertEqual(result.items.map(\.name), ["Un"])
        XCTAssertEqual(result.unavailable, [.movie])
    }

    func testInvalidEpisodeIDDoesNotDisplaceAnotherEpisode() throws {
        let series = try XCTUnwrap(XtreamClient.decodeItems([["series_id": 5, "name": "Test"]], categories: [],
                                                             sourceID: id, kind: .series).first)
        let reply = #"{"episodes":[{"id":true,"episode_id":" 2 "},{"id":1},{"id":"null"},{"id":"1\u0000x"}]}"#
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(reply.utf8)) as? [String: Any])
        XCTAssertEqual(XtreamClient.decodeSeasons(json, series: series).first?.episodes.map(\.xtreamStreamID), ["2", "1"])
    }

    func testWhyNothingCameIsTheReasonOfTheProvider() async throws {
        let server = try XCTUnwrap(URL(string: "http://account.invalid"))
        func failure(_ client: XtreamClient) async -> Error? {
            do { _ = try await client.fetchCatalogSections(server: server, username: "u", password: "p", sourceID: id); return nil } catch { return error }
        }
        let expired = await failure(answers { $0 == nil ? (200, #"{"user_info":{"auth":1,"status":"Expired"}}"#) : (200, "[]") })
        guard case .subscriptionExpired? = expired as? IPTVError else { return XCTFail("\(String(describing: expired))") }
        let closed = await failure(answers { _ in (200, #"{"user_info":{"auth":0,"status":"Banned"}}"#) })
        guard case .subscriptionDisabled? = closed as? IPTVError else { return XCTFail("\(String(describing: closed))") }
        // The connection is lost once the account answered.
        let cut = await failure(answers { $0 == nil ? (200, #"{"user_info":{"auth":1,"status":"Active"}}"#) : nil })
        XCTAssertTrue(cut is URLError, "\(String(describing: cut))")
        let empty = await failure(answers { $0 == nil ? (200, #"{"user_info":{"auth":1}}"#) : (200, "[]") })
        guard case .emptyCatalog? = empty as? IPTVError else { return XCTFail("\(String(describing: empty))") }
    }

    func testProviderStatusAloneCannotReplaceAKeptFiche() async throws {
        let server = try XCTUnwrap(URL(string: "https://account.invalid"))
        let film = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": 5]], categories: [],
                                                         sourceID: id, kind: .movie).first)
        for reply in [#"{"message":"busy"}"#, #"{"code":429}"#, #"{"info":null}"#, #"{"status":"error","info":[]}"#] {
            do {
                _ = try await answers { _ in (200, reply) }.fetchTitleInfo(server: server, username: "u", password: "p", item: film)
                XCTFail(reply)
            } catch IPTVError.invalidResponse {}
        }
        let partial = try await answers { _ in (200, #"{"message":null,"info":[],"movie_data":{"plot":"Un film."}}"#) }
            .fetchTitleInfo(server: server, username: "u", password: "p", item: film)
        XCTAssertEqual(partial.details.synopsis, "Un film.")
    }

    func testAnErrorIsNoFicheAndACutIsNoEmptyGuide() async throws {
        let server = try XCTUnwrap(URL(string: "http://account.invalid"))
        let film = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": 5]], categories: [], sourceID: id, kind: .movie).first)
        for body in [#"{"error":"busy"}"#, "{}", #"{"user_info":{"auth":1}}"#] {
            let client = answers { _ in (200, body) }
            do { _ = try await client.fetchTitleInfo(server: server, username: "u", password: "p", item: film); XCTFail(body) } catch {}
        }
        let info = try await answers { _ in (200, #"{"info":{"plot":"Un film."}}"#) }.fetchTitleInfo(server: server, username: "u", password: "p", item: film)
        XCTAssertEqual(info.details.synopsis, "Un film.")

        func programmes(_ client: XtreamClient) async throws -> Int {
            try await client.fetchChannelProgrammes(server: server, username: "u", password: "p", streamID: "1", channelID: "1").count
        }
        let empty = #"{"epg_listings":[]}"#
        let none = try await programmes(answers { _ in (200, empty) })
        XCTAssertEqual(none, 0)
        let refused = try await programmes(answers { $0 == "get_simple_data_table" ? (200, empty) : (404, "") })
        XCTAssertEqual(refused, 0)
        do { _ = try await programmes(answers { $0 == "get_simple_data_table" ? (200, empty) : nil }); XCTFail("a cut is no answer") } catch {}
        var asked = 0
        do { _ = try await programmes(answers { _ in asked += 1; return (429, "") }); XCTFail("busy") }
        catch { XCTAssertTrue((error as? IPTVError)?.asksToWait == true) }
        XCTAssertEqual(asked, 1, "no second question to a server asked too often")
    }

    func testMovieDetailRefreshesPlaybackCandidates() throws {
        let item = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": "55", "container_extension": "mkv"]],
                                                          categories: [], sourceID: id, kind: .movie).first)
        let server = try XCTUnwrap(URL(string: "https://example.org"))
        let info = XtreamClient.titleInfo(["movie_data": ["container_extension": "MP4", "direct_source": "https://example.org/film.m3u8"]], item: item)
        let urls = PlaybackPlan.urls(server: server, username: "test", password: "test", item: item, liveExtension: "ts", titleInfo: info)
        XCTAssertEqual(urls.map(\.pathExtension), ["mp4", "m3u8", "mkv"])
    }

    func testBuildsEncodedPlaybackURL() throws {
        let item = IPTVItem(id: "1", sourceID: id, name: "Canal", group: "Test", logoURL: nil,
                            kind: .live, directURL: nil, xtreamStreamID: "45", fileExtension: nil)
        let server = try XCTUnwrap(URL(string: "https://example.org:8080/sub/"))
        let url = try XCTUnwrap(XtreamClient.streamURL(
            server: server, username: "user name", password: "p/ss", item: item))
        XCTAssertEqual(url.absoluteString, "https://example.org:8080/sub/live/user%20name/p%2Fss/45.m3u8")
    }
    func testSeriesCatalogSeasonsAndPlayback() throws {
        let series = try XCTUnwrap(XtreamClient.decodeItems(
            [["name": "Exemple", "series_id": 99, "category_id": 12]],
            categories: [["category_id": 12, "category_name": "Séries"]], sourceID: id, kind: .series).first)
        XCTAssertTrue(series.isSeriesCollection)
        let server = try XCTUnwrap(URL(string: "https://example.org/sub"))
        XCTAssertNil(XtreamClient.streamURL(server: server, username: "u", password: "p", item: series))
        let episodes: [String: Any] = ["episodes": [
            "2": [["id": "8", "episode_num": 2, "title": "Suite", "container_extension": "mp4"]],
            "1": [["id": "5", "episode_num": 3], ["id": 4, "episode_num": "1", "container_extension": "mkv"]]
        ]]
        let seasons = XtreamClient.decodeSeasons(episodes, series: series)
        XCTAssertEqual(seasons.map(\.number), [1, 2])
        XCTAssertEqual(seasons[0].episodes.map(\.xtreamStreamID), ["4", "5"])
        let episode = seasons[0].episodes[0]
        XCTAssertFalse(episode.isSeriesCollection)
        XCTAssertEqual(XtreamClient.streamURL(server: server, username: "u", password: "p", item: episode)?.absoluteString,
                       "https://example.org/sub/series/u/p/4.mkv")
    }

    func testEpisodeUsesValidNestedExtensionWhenTopLevelValueIsUnusable() throws {
        let series = IPTVItem(id: "s", sourceID: id, name: "Série", group: "Test",
                              logoURL: nil, kind: .series, directURL: nil,
                              xtreamStreamID: "1", fileExtension: nil, isSeriesCollection: true)
        let server = try XCTUnwrap(URL(string: "https://example.invalid/sub/"))
        let invalidValues: [Any] = ["", " \n", NSNull(), 17, ["format": "mkv"], "bad/path"]
        for invalid in invalidValues {
            let entry: [String: Any] = ["id": 7, "container_extension": invalid,
                                       "info": ["container_extension": " MOV \n"]]
            let episode = try XCTUnwrap(XtreamClient.decodeSeasons(
                ["episodes": ["1": [entry]]], series: series).first?.episodes.first)
            XCTAssertEqual(episode.fileExtension, "mov")
            let urls = PlaybackPlan.urls(server: server, username: "u", password: "p",
                                         item: episode, liveExtension: "m3u8")
            XCTAssertEqual(urls.map(\.path), ["/sub/series/u/p/7.mov"])
        }
    }

    func testDeclaredEpisodeExtensionKeepsPriorityAfterWhitespaceNormalization() throws {
        let series = IPTVItem(id: "s", sourceID: id, name: "Série", group: "Test",
                              logoURL: nil, kind: .series, directURL: nil,
                              xtreamStreamID: "1", fileExtension: nil, isSeriesCollection: true)
        let entry: [String: Any] = ["id": 7, "container_extension": " MKV \n",
                                   "info": ["container_extension": "mp4"]]
        let episode = try XCTUnwrap(XtreamClient.decodeSeasons(
            ["episodes": ["1": [entry]]], series: series).first?.episodes.first)
        XCTAssertEqual(episode.fileExtension, "mkv")
        let urls = PlaybackPlan.urls(server: URL(string: "https://example.invalid")!,
                                     username: "u", password: "p", item: episode, liveExtension: "m3u8")
        XCTAssertEqual(urls.map(\.pathExtension), ["mkv"])
    }

    func testTrailerMetadataNormalizesYouTubeAndTriesTheNextUsableField() {
        let expected = "https://www.youtube.com/watch?v=M7lc1UVf-VE"
        for firstField in ["", "  ", "0", "null", "not a link", "https://youtube.com/watch?v=123", "https://youtube.com/results?search_query=film"] {
            let details = XtreamClient.details(["trailer_url": firstField, "youtube_trailer": "  M7lc1UVf-VE\n"])
            XCTAssertEqual(details.trailerURL?.absoluteString, expected, firstField)
        }
        XCTAssertEqual(XtreamClient.details(["trailer_url": 0, "youtube_trailer": "M7lc1UVf-VE"]).trailerURL?.absoluteString, expected)
        XCTAssertEqual(XtreamClient.details(["trailer_url": NSNull(), "youtube_trailer": "M7lc1UVf-VE"]).trailerURL?.absoluteString, expected)
        XCTAssertEqual(XtreamClient.details(["youtube_trailer": "https://youtu.be/M7lc1UVf-VE?si=shared"]).trailerURL?.absoluteString, expected)
        XCTAssertEqual(XtreamClient.details(["youtube_trailer": "bad identifier", "trailer": "M7lc1UVf-VE"]).trailerURL?.absoluteString, expected)
    }

    /// A rating out of ten, as the page reads it: a provider that rates out
    /// of five only is doubled, which its films need to be gathered by rating.
    func testARatingOutOfFiveOnlyIsDoubled() {
        XCTAssertEqual(XtreamClient.details(["rating": "7.35", "rating_5based": 3.7]).rating, "7.35")
        XCTAssertEqual(XtreamClient.details(["rating": "", "rating_5based": 4.5]).rating, "9.0")
        XCTAssertEqual(XtreamClient.details(["rating": 0, "rating_5based": "4,1"]).rating, "8.2")
        XCTAssertEqual(XtreamClient.details(["rating_5based": 4.1]).rating, "8.2")
        XCTAssertEqual(XtreamClient.details(["rating": 0, "rating_5based": 0]).rating, "0")
        XCTAssertNil(XtreamClient.details(["rating_5based": 9]).rating)
        XCTAssertNil(XtreamClient.details([:]).rating)
    }

    func testTheNumberOfAFilmIsReadFromWhatTheProviderWrites() {
        // « get_vod_info renvoie souvent tmdb_id et youtube_trailer — les lire
        // et les passer à TrailerFilm » (David, 7/12) : the number is what TMDB
        // is asked with, the video what the provider names itself.
        XCTAssertEqual(XtreamClient.details(["tmdb_id": "693134"]).tmdbID, "693134")
        XCTAssertEqual(XtreamClient.details(["tmdb": " 1022789 \n"]).tmdbID, "1022789")
        XCTAssertEqual(XtreamClient.details(["tmdb_id": "0"]).tmdbID, nil, "A provider that writes zero has no number.")
        XCTAssertEqual(XtreamClient.details(["tmdb_id": NSNull()]).tmdbID, nil)
        XCTAssertEqual(XtreamClient.details(["tmdb_id": "abc"]).tmdbID, nil)
        XCTAssertEqual(XtreamClient.details(["tmdb_id": "6931340000"]).tmdbID, nil, "More than nine digits is not a film number.")
        XCTAssertEqual(XtreamClient.details(["tmdb_id": "693134", "tmdb": "1022789"]).tmdbID, "693134", "The first field the provider fills wins.")
    }

    func testPlayableTrailerHasPriorityOverExternalFallbackWithoutLosingDirectStream() {
        let native = "https://cdn.example.test/trailer.mp4?token=example"
        let external = "https://example.test/film/trailer"
        XCTAssertEqual(XtreamClient.details(["trailer_url": native, "youtube_trailer": "M7lc1UVf-VE"]).trailerURL?.absoluteString, native)
        XCTAssertEqual(XtreamClient.details(["trailer_url": external, "youtube_trailer": "M7lc1UVf-VE"]).trailerURL?.absoluteString, "https://www.youtube.com/watch?v=M7lc1UVf-VE")
        XCTAssertEqual(XtreamClient.details(["trailer_url": external, "trailer": native]).trailerURL?.absoluteString, native)
        // A page that is not a video is never kept: nothing is opened outside
        // the application, and the fiche looks the trailer up elsewhere.
        XCTAssertNil(XtreamClient.details(["trailer_url": external]).trailerURL)
    }

    func testNativeTrailerInAnyMetadataFieldWinsOverAnEarlierYouTubeVideo() {
        let native = "https://cdn.example.test/trailer.mp4?signature=fixture"
        let youtube = "M7lc1UVf-VE"
        for key in ["trailer_url", "youtube_trailer", "trailer"] {
            var fields = ["trailer_url": youtube, "youtube_trailer": youtube, "trailer": youtube]
            fields[key] = native
            XCTAssertEqual(XtreamClient.details(fields).trailerURL?.absoluteString, native, key)
        }
    }

    func testNativeTrailerSurvivesTheDetailsMergeAndTitleInfoFallbacks() throws {
        let native = try XCTUnwrap(URL(string: "https://cdn.example.test/trailer.mp4?signature=fixture"))
        let youtube = XtreamClient.details(["youtube_trailer": "M7lc1UVf-VE"])
        let direct = IPTVDetails(trailerURL: native)
        XCTAssertEqual(youtube.fillingMissing(from: direct).trailerURL, native)
        XCTAssertEqual(direct.fillingMissing(from: youtube).trailerURL, native)
        let item = IPTVItem(id: "fixture", sourceID: id, name: "Fixture", group: "Test", logoURL: nil,
                            kind: .movie, directURL: nil, xtreamStreamID: "1", fileExtension: "mp4", details: direct)
        let fromData = XtreamClient.titleInfo(["info": ["youtube_trailer": "M7lc1UVf-VE"],
                                             "movie_data": ["trailer": native.absoluteString]], item: item)
        let fromCatalogue = XtreamClient.titleInfo(["info": ["youtube_trailer": "M7lc1UVf-VE"]], item: item)
        XCTAssertEqual(fromData.details.trailerURL, native)
        XCTAssertEqual(fromCatalogue.details.trailerURL, native)
    }

    func testNativeEpisodeTrailerIsNotHiddenByNestedYouTubeMetadata() throws {
        let series = IPTVItem(id: "s", sourceID: id, name: "Série", group: "Test", logoURL: nil,
                              kind: .series, directURL: nil, xtreamStreamID: "1", fileExtension: nil, isSeriesCollection: true)
        let native = "https://cdn.example.test/episode.m3u8?signature=fixture"
        let episode = try XCTUnwrap(XtreamClient.decodeSeasons(["episodes": ["1": [[
            "id": 7, "trailer_url": native, "info": ["youtube_trailer": "M7lc1UVf-VE"]
        ]]]], series: series).first?.episodes.first)
        XCTAssertEqual(episode.details.trailerURL?.absoluteString, native)
    }

    func testSignedTrailerURLIsNotCutByTheSynopsisTextLimit() {
        let address = "https://cdn.example.test/trailer.MP4?signature=" + String(repeating: "a%2Bb", count: 1400) + "&expires=fixture"
        let details = XtreamClient.details(["trailer_url": "  " + address + "\n", "plot": String(repeating: "x", count: 4100)])
        XCTAssertEqual(details.trailerURL?.absoluteString, address)
        XCTAssertEqual(TrailerPreviewRoute.resolve(details.trailerURL), .native(URL(string: address)!))
        XCTAssertEqual(details.synopsis?.count, 4000)
    }

    func testMissingMalformedOrUnsafeTrailerMetadataDoesNotInventAVideo() {
        XCTAssertNil(XtreamClient.details([:]).trailerURL)
        for value in ["", "0", "null", "123", "not a link", "file:///tmp/trailer.mp4", "javascript:alert(1)", "https://youtube.com/watch?v=123", "https://youtube.com/watch?v=M7lc1UVf-VE&v=abcdefghijk", "https://user:password@youtube.com/watch?v=M7lc1UVf-VE"] {
            XCTAssertNil(XtreamClient.details(["youtube_trailer": value]).trailerURL, value)
        }
    }
    func testWhatTheTrailerOfAFilmIsLookedUpWith() {
        let details = XtreamClient.details(["name": "FR - Dune : Deuxième partie", "o_name": "Dune: Part Two", "tmdb_id": 693134])
        XCTAssertEqual(details.originalTitle, "Dune: Part Two")
        XCTAssertEqual(details.tmdbID, "693134")
        // Some providers write that they know nothing.
        for value in ["0", "", "null", "12a", "tt15239678", "1234567890"] { XCTAssertNil(XtreamClient.details(["tmdb_id": value]).tmdbID, value) }
        let filled = IPTVDetails(year: "2024").fillingMissing(from: details)
        XCTAssertEqual(filled.originalTitle, "Dune: Part Two")
        XCTAssertEqual(filled.tmdbID, "693134")
    }
}

/// An account that answers from here; nil cuts the connection.
private final class AccountFixture: URLProtocol {
    nonisolated(unsafe) static var answer: (String?) -> (Int, String)? = { _ in nil }
    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "account.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let action = URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems?.first { $0.name == "action" }?.value
        guard let (status, body) = Self.answer(action) else {
            client?.urlProtocol(self, didFailWithError: URLError(.networkConnectionLost)); return
        }
        client?.urlProtocol(self, didReceive: HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: "HTTP/1.1", headerFields: nil)!, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}
