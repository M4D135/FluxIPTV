import XCTest
@testable import FluxIPTVCore

/// The questions and the answers of The Movie Database as written here: no
/// test of this file opens a connection, and the only key in it is a fixture.
final class TMDBTrailersTests: XCTestCase {
    func testTheQuestionCarriesTheNumberOfTheFilmAndTheKeyOnly() throws {
        let url = try XCTUnwrap(TMDBTrailers.searchURL(movieID: "693134", key: "cle fixture"))
        XCTAssertEqual(url.absoluteString, "https://api.themoviedb.org/3/movie/693134/videos?api_key=cle%20fixture")
        // Without a number, or without a key, nothing is asked: the source stays off.
        XCTAssertNil(TMDBTrailers.searchURL(movieID: "", key: "cle"))
        XCTAssertNil(TMDBTrailers.searchURL(movieID: "693134", key: "   "))
        XCTAssertNil(TMDBTrailers.searchURL(movieID: "12ab34", key: "cle"), "A number that is not one is never written into an address.")
    }

    func testEveryVideoTMDBFilesIsRead() throws {
        let data = Data(#"""
        {"results":[
          {"key":"aB0_-123456","site":"YouTube","type":"Trailer","iso_639_1":"FR","name":"Bande-annonce VF","official":true},
          {"key":"abcdefghijk","site":"YouTube","type":"Teaser","iso_639_1":"en","name":"Official Teaser"},
          {"key":"ZZZZZZZZZZZ","site":"Vimeo","type":"Trailer","iso_639_1":"fr","name":"Trailer"},
          {"key":"aB0_-123456","site":"YouTube","type":"Clip","iso_639_1":null,"name":"Extrait"},
          {"type":"Trailer","iso_639_1":"fr","name":"Sans clé"},
          {"key":"bad id!","site":"YouTube","type":"Trailer","iso_639_1":"fr","name":"Bande-annonce"}
        ]}
        """#.utf8)
        let videos = TMDBTrailers.videos(in: data)
        XCTAssertEqual(videos.count, 5, "A video without a key is not read; the rest is, whatever its site.")
        XCTAssertEqual(videos.first?.language, "fr", "The language is read in the two letters TMDB writes, lowercased.")
        XCTAssertEqual(TMDBTrailers.videos(in: Data("{}".utf8)), [])
        XCTAssertEqual(TMDBTrailers.videos(in: Data("pas du JSON".utf8)), [])
    }

    func testTheLanguageOfTheInterfaceComesFirstThenThatOfTheFilm() throws {
        let videos = [
            TMDBTrailers.Video(id: "aB0_-123456", type: "Trailer", language: "fr", name: "Bande-annonce VF"),
            TMDBTrailers.Video(id: "abcdefghijk", type: "Teaser", language: "en", name: "Official Teaser"),
            TMDBTrailers.Video(id: "ZZZZZZZZZZZ", type: "Trailer", language: "de", name: "Deutscher Trailer"),
            TMDBTrailers.Video(id: "AAAAAAAAAAA", type: "Clip", language: "fr", name: "Extrait"),
            TMDBTrailers.Video(id: "BBBBBBBBBBB", type: "Trailer", language: nil, name: "Trailer"),
            TMDBTrailers.Video(id: "aB0_-123456", type: "Trailer", language: "fr", name: "Bande-annonce VF")
        ]
        let found = TMDBTrailers.candidates(videos, interface: "fr", original: "en")
        XCTAssertEqual(found.map { $0.route }, [
            .youtube(try XCTUnwrap(YouTubeTrailer(videoID: "aB0_-123456"))),
            .youtube(try XCTUnwrap(YouTubeTrailer(videoID: "BBBBBBBBBBB"))),
            .youtube(try XCTUnwrap(YouTubeTrailer(videoID: "abcdefghijk")))
        ], "The French trailer first, then what speaks no language, then the teaser of the film; never the German one, never a clip, never a key asked twice.")
        XCTAssertEqual(found.first?.speech, .spoken("fr"))
        // A film of another country: its own version answers when the interface finds none.
        let japanese = TMDBTrailers.candidates([TMDBTrailers.Video(id: "ddddddddddd", type: "Trailer", language: "ja", name: "予告")],
                                               interface: "fr", original: "ja")
        XCTAssertEqual(japanese.count, 1)
        // Without the language of the film known, a third language is never kept.
        let unknown = TMDBTrailers.candidates([TMDBTrailers.Video(id: "ddddddddddd", type: "Trailer", language: "ja", name: "予告")],
                                              interface: "fr", original: nil)
        XCTAssertEqual(unknown, [])
    }

    func testAFicheAsksTMDBOnlyWithTheKeyAndTheNumberOfTheFilm() async throws {
        let asked = Asked()
        let answer = #"{"results":[{"key":"aB0_-123456","site":"YouTube","type":"Trailer","iso_639_1":"fr","name":"Bande-annonce VF"}]}"#
        let lookup = TrailerLookup { url in
            await asked.add(url)
            guard url.host == "api.themoviedb.org" else { return nil }
            return (200, Data(answer.utf8))
        }
        let film = TrailerFilm(name: "Dune : Deuxième partie (2024) 4K", year: 2024, tmdbID: "693134")
        let result = await lookup.search(film, interface: "fr", playsYouTube: true, tmdbKey: "cle")
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "aB0_-123456"))
        XCTAssertEqual(result?.found, [TrailerCandidate(video: video, speech: .spoken("fr"))])
        let urls = await asked.urls
        XCTAssertTrue(urls.contains { $0.absoluteString == "https://api.themoviedb.org/3/movie/693134/videos?api_key=cle" })
        XCTAssertFalse(urls.contains { $0.host != "api.themoviedb.org" && $0.absoluteString.contains("api_key") },
                       "The key never goes to another source.")
        // Without a key, or on a television that plays no YouTube, nothing is asked of TMDB.
        await asked.forget()
        _ = await lookup.search(film, interface: "fr", playsYouTube: true)
        _ = await lookup.search(film, interface: "fr", playsYouTube: false, tmdbKey: "cle")
        let silent = await asked.urls
        XCTAssertFalse(silent.contains { $0.host == "api.themoviedb.org" },
                       "Without both the key and a device that plays YouTube, TMDB is not asked.")
    }

    /// A series bears one trailer for the whole series: Wikidata knows it as a
    /// series, TMDB with the key of the user files it under its own number
    /// (`tv/`); the store and the archive keep films, a film of the same name
    /// is not its trailer (10/12).
    func testASeriesIsAskedOfWikidataAndOfTMDBWithTheKeyOnly() async throws {
        let asked = Asked()
        let answer = #"{"original_language":"en","videos":{"results":[{"key":"HhesaQXLuRY","site":"YouTube","type":"Trailer","iso_639_1":"en","name":"Breaking Bad Trailer"},{"key":"zzzzzzzzzzz","site":"YouTube","type":"Trailer","iso_639_1":"de","name":"Deutsch"}]}}"#
        let lookup = TrailerLookup { url in
            await asked.add(url)
            guard url.host == "api.themoviedb.org" else { return (200, Data("{}".utf8)) }
            return (200, Data(answer.utf8))
        }
        let series = TrailerFilm(name: "Breaking Bad", year: 2008, tmdbID: "1396", series: true)
        XCTAssertNotEqual(series.key(interface: "fr"), TrailerFilm(name: "Breaking Bad", year: 2008, tmdbID: "1396").key(interface: "fr"))
        let result = await lookup.search(series, interface: "fr", playsYouTube: true, tmdbKey: "cle")
        XCTAssertEqual(result?.found.count, 1)
        let urls = await asked.urls
        // The number of the series goes to Wikidata as a series number (P4983),
        // and to TMDB under its own number; no other source is asked.
        XCTAssertTrue(urls.contains { $0.absoluteString == "https://api.themoviedb.org/3/tv/1396?api_key=cle&append_to_response=videos" })
        XCTAssertTrue(urls.contains { $0.host == "www.wikidata.org" && ($0.absoluteString.removingPercentEncoding ?? "").contains("P4983=1396") })
        XCTAssertTrue(urls.allSatisfy { ["api.themoviedb.org", "www.wikidata.org"].contains($0.host) }, "the store and the archive keep films")
        XCTAssertEqual(result?.originalLanguage, "en", "the original version, never a third language")
        XCTAssertEqual(TMDBTrailers.searchURL(id: "1396", key: "cle", series: true)?.path, "/3/tv/1396/videos")
        XCTAssertEqual(TMDBTrailers.searchURL(id: "1396", key: "cle", series: false)?.path, "/3/movie/1396/videos")
        // Without a key, a series is asked of Wikidata only: TMDB stays off.
        await asked.forget()
        let silent = await lookup.search(series, interface: "fr", playsYouTube: true)
        XCTAssertEqual(silent?.found, [])
        let none = await asked.urls
        XCTAssertFalse(none.isEmpty)
        XCTAssertTrue(none.allSatisfy { $0.host == "www.wikidata.org" }, "without a key, TMDB is not asked")
        // A television that plays no YouTube is not asked at all.
        await asked.forget()
        let tv = await lookup.search(series, interface: "fr", playsYouTube: false, tmdbKey: "cle")
        XCTAssertEqual(tv?.found, [])
        let dark = await asked.urls
        XCTAssertTrue(dark.isEmpty)
    }

    private actor Asked {
        private(set) var urls: [URL] = []
        func add(_ url: URL) { urls.append(url) }
        func forget() { urls.removeAll() }
    }
}