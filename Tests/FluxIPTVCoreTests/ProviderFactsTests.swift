import XCTest
@testable import FluxIPTVCore

/// What a provider says beyond the name and the picture of a title, read
/// the way the page reads it (`Tests/Web/fiches.test.mjs`): the number of a
/// channel and the days it can be watched again, the picture and the sound
/// of a stream, its country and its day, the seasons, the subscription.
final class ProviderFactsTests: XCTestCase {
    private let source = UUID(uuidString: "00000000-0000-0000-0000-0000000000A4")!

    func testPictureAndSoundOfAStreamSoberlyNothingGuessed() {
        XCTAssertEqual(TitleFacts.technical(
            video: ["codec_name": "hevc", "width": 3840, "height": 2160, "color_transfer": "smpte2084"],
            audio: ["codec_name": "eac3", "channels": 6, "profile": "Dolby Digital Plus + Dolby Atmos"]),
            ["4K", "HDR10", "HEVC", "Dolby Digital Plus Atmos", "5.1"])
        XCTAssertEqual(TitleFacts.technical(video: ["codec_name": "h264", "width": 1920, "height": 1080],
                                            audio: ["codec_name": "aac", "channels": 2]),
                       ["1080p", "H.264", "AAC", "2.0"])
        XCTAssertEqual(TitleFacts.technical(video: ["height": 576], audio: ["codec_name": "truehd", "channels": 8]),
                       ["SD", "Dolby TrueHD", "7.1"])
        XCTAssertEqual(TitleFacts.technical(video: ["color_transfer": "arib-std-b67", "height": 2160], audio: nil), ["4K", "HLG"])
        // Dolby Vision is said by the side data of the stream, never by its name.
        XCTAssertEqual(TitleFacts.technical(
            video: ["height": "2160", "color_transfer": "SMPTE2084", "side_data_list": [["side_data_type": "DOVI configuration record"]]],
            audio: ["codec_name": "TRUEHD", "channels": "8", "tags": ["title": "TrueHD Atmos 7.1"]]),
            ["4K", "Dolby Vision", "Dolby TrueHD Atmos", "7.1"])
        // Atmos is only ever carried by Dolby Digital Plus or TrueHD.
        XCTAssertEqual(TitleFacts.technical(video: nil, audio: ["codec_name": "aac", "profile": "Atmos"]), ["AAC"])
        XCTAssertEqual(TitleFacts.technical(video: [:], audio: [:]), [])
        XCTAssertEqual(TitleFacts.technical(video: nil, audio: nil), [])
        XCTAssertEqual(TitleFacts.technical(video: "x", audio: [Any]()), [])
        XCTAssertEqual(TitleFacts.technical(video: ["codec_name": "inconnu"], audio: nil), [])
    }

    func testTheDayATitleCameOutInTheWordsOfTheInterface() {
        let french = TitleFacts.printedDay("2011-11-02", language: "fr")
        XCTAssertEqual(french?.contains("2011"), true)
        XCTAssertEqual(french?.lowercased().contains("nov"), true)
        XCTAssertEqual(french?.hasPrefix("2 "), true)
        XCTAssertEqual(TitleFacts.printedDay("2011-11-02T10:00:00Z", language: "en")?.contains("Nov"), true)
        for wrong in ["2011", "2011-13-45", "2011-02-30", "", "02/11/2011"] {
            XCTAssertNil(TitleFacts.printedDay(wrong, language: "fr"), wrong)
        }
        XCTAssertNil(TitleFacts.printedDay(nil, language: "fr"))
    }

    func testCountryDayAndStreamOfATitleAskedAbout() throws {
        let film = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": "55"]], categories: [],
                                                          sourceID: source, kind: .movie).first)
        let info = XtreamClient.titleInfo(["info": [
            "country": " France ", "releasedate": "2011-11-02", "rating": "8.5",
            "video": ["height": 1080], "audio": ["codec_name": "ac3", "channels": 6],
        ]], item: film)
        XCTAssertEqual(info.country, "France")
        XCTAssertEqual(info.released, "2011-11-02")
        XCTAssertEqual(info.technical, ["1080p", "Dolby Digital", "5.1"])
        XCTAssertEqual(XtreamClient.titleInfo(["info": ["releaseDate": "2008-01-20T00:00:00"]], item: film).released, "2008-01-20")
        // An empty field, or one of another type, gives nothing and breaks nothing.
        let empty = XtreamClient.titleInfo(["info": ["video": NSNull(), "audio": 3, "country": 4, "releasedate": [String: Any](),
                                                     "release_date": "2011"]], item: film)
        XCTAssertNil(empty.technical)
        XCTAssertNil(empty.country)
        XCTAssertNil(empty.released)
        XCTAssertNil(XtreamClient.titleInfo(["info": ["country": "null"]], item: film).country)
        XCTAssertNil(XtreamClient.titleInfo(["info": ["country": "0"]], item: film).country)
        // A title kept by an earlier version reads without the new facts.
        let kept = try JSONDecoder().decode(IPTVTitleInfo.self, from: Data(#"{"details":{},"credits":{"cast":[],"directors":[],"producers":[]}}"#.utf8))
        XCTAssertNil(kept.technical)
        XCTAssertEqual(try JSONDecoder().decode(IPTVTitleInfo.self, from: JSONEncoder().encode(info)), info)
    }

    func testNumberOfAChannelAndDaysToWatchAgainFromAnXtreamList() throws {
        let rows: [[String: Any]] = [
            ["name": "Une", "stream_id": 1, "num": 1, "tv_archive": 1, "tv_archive_duration": "7"],
            ["name": "Deux", "stream_id": 2, "num": "12", "tv_archive": "1", "tv_archive_duration": 400],
            ["name": "Trois", "stream_id": 3, "num": 0, "tv_archive": 0, "tv_archive_duration": 3],
            ["name": "Quatre", "stream_id": 4, "num": 100_000, "tv_archive": 1, "tv_archive_duration": 0],
            ["name": "Cinq", "stream_id": 5, "num": "abc", "tv_archive": true, "tv_archive_duration": 2],
            ["name": "Six", "stream_id": 6],
        ]
        let live = XtreamClient.decodeItems(rows, categories: [], sourceID: source, kind: .live)
        XCTAssertEqual(live.map(\.channelNumber), [1, 12, nil, nil, nil, nil])
        XCTAssertEqual(live.map(\.catchupDays), [7, 90, nil, nil, 2, nil])
        // A film has neither, whatever its row says.
        let film = try XCTUnwrap(XtreamClient.decodeItems([["name": "Film", "stream_id": 9, "num": 4, "tv_archive": 1, "tv_archive_duration": 7]],
                                                          categories: [], sourceID: source, kind: .movie).first)
        XCTAssertNil(film.channelNumber)
        XCTAssertNil(film.catchupDays)
        // A list kept by an earlier version reads without them, and a new one reads back whole.
        let old = try JSONSerialization.jsonObject(with: JSONEncoder().encode(live[0])) as! [String: Any]
        let stripped = try JSONSerialization.data(withJSONObject: old.filter { $0.key != "channelNumber" && $0.key != "catchupDays" })
        let reread = try JSONDecoder().decode(IPTVItem.self, from: stripped)
        XCTAssertNil(reread.channelNumber)
        XCTAssertEqual(reread.name, "Une")
        XCTAssertEqual(try JSONDecoder().decode([IPTVItem].self, from: JSONEncoder().encode(live)), live)
    }

    func testTheDayATitleWasAddedToTheListOfItsProvider() throws {
        let rows: [[String: Any]] = [
            ["name": "Une", "stream_id": 1, "added": 1_623_456_789],
            ["name": "Deux", "stream_id": 2, "added": "1600000000"],
            ["name": "Trois", "stream_id": 3, "last_modified": 1_700_000_000],
            ["name": "Quatre", "stream_id": 4, "added": 946_684_800],
            ["name": "Cinq", "stream_id": 5, "added": "abc"],
            ["name": "Six", "stream_id": 6, "added": 6_608_908_800],
            ["name": "Sept", "stream_id": 7, "added": 6_608_995_200],
            ["name": "Huit", "stream_id": 8, "added": 1_623_456_789, "last_modified": 1_700_000_000],
            ["name": "Neuf", "stream_id": 9],
        ]
        let movies = XtreamClient.decodeItems(rows, categories: [], sourceID: source, kind: .movie)
        let days = movies.map(\.addedOn)
        XCTAssertEqual(days[0], UInt16((1_623_456_789 - 946_684_800) / 86_400))
        // A number written as a text is read as the page reads it.
        XCTAssertEqual(days[1], UInt16((1_600_000_000 - 946_684_800) / 86_400))
        // «last_modified» dates a title when «added» is not there.
        XCTAssertEqual(days[2], UInt16((1_700_000_000 - 946_684_800) / 86_400))
        // The threshold of the page (the first of January 2000), a text that
        // is not a number, the last day a small integer keeps and the one
        // beyond it.
        XCTAssertNil(days[3])
        XCTAssertNil(days[4])
        XCTAssertEqual(days[5], 65_535)
        XCTAssertNil(days[6])
        // «added» wins over «last_modified», as on the page.
        XCTAssertEqual(days[7], UInt16((1_623_456_789 - 946_684_800) / 86_400))
        XCTAssertNil(days[8])
        // A list kept by an earlier version reads without it, and a new one
        // reads back whole.
        let old = try JSONSerialization.jsonObject(with: JSONEncoder().encode(movies[0])) as! [String: Any]
        let stripped = try JSONSerialization.data(withJSONObject: old.filter { $0.key != "addedOn" })
        XCTAssertNil(try JSONDecoder().decode(IPTVItem.self, from: stripped).addedOn)
        XCTAssertEqual(try JSONDecoder().decode([IPTVItem].self, from: JSONEncoder().encode(movies)), movies)
    }

    func testNumberOfAChannelAndDaysToWatchAgainFromAnM3UList() {
        let list = """
        #EXTM3U
        #EXTINF:-1 tvg-id="une.fr" tvg-chno="1" catchup="default" catchup-days="7" group-title="Généralistes",Une
        http://tv.example.org/live/une.m3u8
        #EXTINF:-1 channel-number="12" timeshift="3" group-title="Généralistes",Deux
        http://tv.example.org/live/deux.m3u8
        #EXTINF:-1 tvg-chno="" channel-number="5" catchup-days="7" group-title="Généralistes",Trois
        http://tv.example.org/live/trois.m3u8
        #EXTINF:-1 TVG-CHNO="8" catchup-source="http://tv.example.org/rattrapage" catchup-days="0" group-title="Généralistes",Quatre
        http://tv.example.org/live/quatre.m3u8
        #EXTINF:-1 tvg-chno="2" catchup="default" catchup-days="5" group-title="Films",Film
        http://tv.example.org/movie/u/p/1.mkv
        """
        let items = M3UParser().parse(list, sourceID: source)
        XCTAssertEqual(items.map(\.name), ["Une", "Deux", "Trois", "Quatre", "Film"])
        XCTAssertEqual(items.map(\.channelNumber), [1, 12, nil, 8, nil])
        XCTAssertEqual(items.map(\.catchupDays), [7, 3, nil, nil, nil])
        // A list in M3U never dates its titles: the order «les plus récents»
        // keeps them all in their place of the list.
        XCTAssertEqual(items.map(\.addedOn), [UInt16?](repeating: nil, count: 5))
        XCTAssertEqual(items.last?.kind, .movie)
    }

    func testSeasonsAsTheirProviderDescribesThem() throws {
        let series = try XCTUnwrap(XtreamClient.decodeItems([["name": "Série", "series_id": "7"]], categories: [],
                                                            sourceID: source, kind: .series).first)
        let response: [String: Any] = [
            "seasons": [
                ["season_number": 1, "name": "Livre Un", "overview": "Le début.", "cover_big": "https://x.example.org/s1.jpg", "air_date": "2008-01-20"],
                ["season_number": "2", "name": "null", "cover": ""],
                ["season_number": 2, "name": "Jamais lue : la première description gagne"],
                ["season_number": -1, "name": "faux"], "rien", NSNull(),
            ],
            "episodes": [
                "1": [["id": "10", "episode_num": 1, "title": "A",
                       "info": ["video": ["height": 2160, "codec_name": "hevc"], "audio": ["codec_name": "eac3", "channels": 6]]],
                      ["id": "11", "episode_num": 2, "title": "B"]],
                "2": [["id": "20", "episode_num": 1, "title": "C"]],
            ],
        ]
        let seasons = XtreamClient.decodeSeasons(response, series: series)
        XCTAssertEqual(seasons.map(\.number), [1, 2])
        XCTAssertEqual(seasons[0].name, "Livre Un")
        XCTAssertEqual(seasons[0].ownName, "Livre Un")
        XCTAssertEqual(seasons[0].overview, "Le début.")
        XCTAssertEqual(seasons[0].coverURL?.absoluteString, "https://x.example.org/s1.jpg")
        XCTAssertEqual(seasons[0].technical, [seasons[0].episodes[0].id: ["4K", "HEVC", "Dolby Digital Plus", "5.1"]])
        XCTAssertNil(seasons[1].name)
        XCTAssertNil(seasons[1].overview)
        XCTAssertNil(seasons[1].coverURL)
        XCTAssertTrue(seasons[1].technical.isEmpty)
        // A provider that describes no season changes nothing.
        let plain = XtreamClient.decodeSeasons(["episodes": response["episodes"] as Any], series: series)
        XCTAssertEqual(plain.map(\.episodes), seasons.map(\.episodes))
        XCTAssertNil(plain[0].name)
        // A name that only says the number again is not worth a line.
        for (name, number) in [("Saison 1", 1), ("Season 01", 1), ("S3", 3), ("saison  2", 2), ("3", 3), ("Staffel 4", 4)] {
            var season = IPTVSeason(number: number, episodes: [])
            season.name = name
            XCTAssertNil(season.ownName, name)
        }
        for (name, number) in [("Saison 1", 2), ("Épisodes spéciaux", 0), ("Livre Deux : Terre", 2), ("Season 10", 1)] {
            var season = IPTVSeason(number: number, episodes: [])
            season.name = name
            XCTAssertEqual(season.ownName, name)
        }
    }

    func testSubscriptionItsEndItsScreensATrialNeverANameNorAPassword() throws {
        let told = try XCTUnwrap(XtreamClient.subscription([
            "username": "x", "password": "y", "auth": 1, "exp_date": "1893456000", "max_connections": "2", "is_trial": "1",
        ]))
        XCTAssertEqual(told.expires, Date(timeIntervalSince1970: 1_893_456_000))
        XCTAssertEqual(told.connections, 2)
        XCTAssertEqual(told.isTrial, true)
        let written = try XCTUnwrap(String(data: JSONEncoder().encode(told), encoding: .utf8))
        XCTAssertFalse(written.contains("username") || written.contains("password") || written.contains("\"x\"") || written.contains("\"y\""))
        XCTAssertEqual(try JSONDecoder().decode(IPTVSubscription.self, from: Data(written.utf8)), told)
        let numbers = try XCTUnwrap(XtreamClient.subscription(["exp_date": 1_893_456_000, "max_connections": 1, "is_trial": 0]))
        XCTAssertEqual(numbers.connections, 1)
        XCTAssertNil(numbers.isTrial)
        // No end (a subscription without limit), a word, an absurd count: nothing is kept of them.
        XCTAssertNil(XtreamClient.subscription(["exp_date": NSNull(), "max_connections": "deux"]))
        XCTAssertNil(XtreamClient.subscription(["exp_date": "abc", "max_connections": 0, "is_trial": "0"]))
        XCTAssertNil(XtreamClient.subscription(["exp_date": 12, "max_connections": 5000]))
        XCTAssertNil(XtreamClient.subscription([:]))
        XCTAssertEqual(XtreamClient.subscription(["max_connections": 3])?.connections, 3)
    }
}
