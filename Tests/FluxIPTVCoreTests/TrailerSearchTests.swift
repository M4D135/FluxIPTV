import XCTest
@testable import FluxIPTVCore

final class TrailerSearchTests: XCTestCase {
    func testTheNameOfAFilmLosesWhatAProviderAddsToIt() {
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "FR - Inception (2010) 4K"), ["inception"])
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "Le Fabuleux Destin d’Amélie Poulain [2001] MULTI"),
                       ["fabuleux", "destin", "d", "amelie", "poulain"])
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "The Matrix"), ["matrix"])
        // A year that is not between brackets belongs to the name.
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "Blade Runner 2049 (2017)"), ["blade", "runner", "2049"])
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "1917"), ["1917"])
        XCTAssertEqual(TrailerTitleMatch.nameWords(ofCatalogueName: "Rocky - Balboa"), ["rocky", "balboa"])
        XCTAssertEqual(TrailerTitleMatch.folded("  Amélie — POULAIN!  "), "amelie poulain")
        XCTAssertEqual(TrailerTitleMatch.year(in: "Oppenheimer (2023)"), 2023)
        XCTAssertNil(TrailerTitleMatch.year(in: "Apollo 13"))
    }

    func testTheLanguagesOfATrailerFollowTheInterfaceThenTheDeviceThenEnglish() {
        XCTAssertEqual(TrailerLanguages.preferred(interface: "fr", device: ["fr-FR", "es-ES"]), ["fr", "es", "en"])
        XCTAssertEqual(TrailerLanguages.preferred(interface: "zh-Hans", device: ["en-US"]), ["zh", "en"])
        XCTAssertEqual(TrailerLanguages.code(of: "eng"), "en")
        XCTAssertEqual(TrailerLanguages.code(of: "Français"), "fr")
        XCTAssertNil(TrailerLanguages.code(of: "Klingon"))
        XCTAssertNil(TrailerLanguages.code(of: nil))
    }

    func testAVideoOfYouTubeIsGoneOnlyWhenTheServiceSaysSo() throws {
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "aB0_-123456"))
        let check = YouTubeAvailability.checkURL(for: video)
        XCTAssertEqual(check.host, "www.youtube.com")
        XCTAssertEqual(check.path, "/oembed")
        XCTAssertEqual(check.query, "url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3DaB0_-123456&format=json")
        XCTAssertEqual(URLComponents(url: check, resolvingAgainstBaseURL: false)?.queryItems?.first?.value, video.watchURL.absoluteString)
        XCTAssertEqual(YouTubeAvailability.read(status: 200), .available)
        for status in [400, 401, 403, 404] { XCTAssertEqual(YouTubeAvailability.read(status: status), .unavailable) }
        // A failing network or a busy service says nothing about the video.
        for status in [0, 429, 500, 503] { XCTAssertEqual(YouTubeAvailability.read(status: status), .unknown) }
    }

    func testWhatYouTubeTellsOfAVideo() {
        func video(_ title: String, author: String = "Pathé") -> YouTubeVideo {
            YouTubeVideo(status: 200, data: Data("{\"title\":\"\(title)\",\"author_name\":\"\(author)\"}".utf8))
        }
        XCTAssertEqual(video("Le Film - Bande-annonce VF").speech, .spoken("fr"))
        XCTAssertTrue(video("Le Film | Official Trailer").isATrailer)
        XCTAssertFalse(video("Le Film | Official Trailer").unusable)
        // A song of the film is filed under it too.
        XCTAssertFalse(video("Bye Bye Bye (music video)").isATrailer)
        // The film YouTube sells is not its trailer.
        XCTAssertTrue(video("Le Film", author: "YouTube Movies").unusable)
        XCTAssertFalse(video("Le Film Trailer", author: "YouTube Movies").isATrailer)
        XCTAssertTrue(YouTubeVideo(status: 404, data: Data()).unusable)
        XCTAssertFalse(YouTubeVideo(status: 503, data: Data()).unusable)
        XCTAssertNil(YouTubeVideo(status: 404, data: Data()).speech)
    }

    func testTheArchiveIsAskedForTheFilmUnderEveryNameItIsKnownBy() throws {
        func question(_ titles: [String], everywhere: Bool = false) throws -> String {
            let url = try XCTUnwrap(ArchiveTrailers.searchURL(titles: titles, everywhere: everywhere))
            XCTAssertEqual(url.host, "archive.org")
            let query = try XCTUnwrap(URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems)
            XCTAssertEqual(query.first { $0.name == "output" }?.value, "json")
            return try XCTUnwrap(query.first { $0.name == "q" }?.value)
        }
        XCTAssertEqual(try question(["FR - Top Gun: Maverick (2022)"]), "collection:(movie_trailers) AND title:(top gun maverick)")
        XCTAssertEqual(try question(["Vice-versa 2", "Inside Out 2", "INSIDE OUT 2"]),
                       "collection:(movie_trailers) AND (title:(vice versa 2) OR title:(inside out 2))")
        XCTAssertEqual(try question(["Le Roi lion"], everywhere: true),
                       "mediatype:(movies) AND title:(roi lion) AND title:(trailer OR teaser OR \"bande annonce\")")
        XCTAssertNil(ArchiveTrailers.searchURL(titles: ["  "]))
        XCTAssertNil(ArchiveTrailers.searchURL(titles: []))
    }

    private func first(_ candidates: [ArchiveTrailers.Candidate], _ title: String, year: Int?, interface: String = "fr",
                       original: String? = "en", anyVideo: Bool = false) -> String? {
        ArchiveTrailers.ranked(candidates, titles: [title], year: year, interface: interface, original: original, anyVideo: anyVideo).first?.identifier
    }

    func testOnlyTheTrailerOfThatFilmIsChosen() {
        let answer = """
        {"response":{"numFound":6,"docs":[
        {"identifier":"dune-part-three-trailer-1-4k-prores","title":"Dune: Part Three | Trailer #1 [4K ProRes]","year":2026,"language":"eng"},
        {"identifier":"AVATARPANDORATRAILERHD1080p","title":"AVATAR PANDORA TRAILER HD 1080p","language":"spa"},
        {"identifier":"oppenheimer-official-trailer-2","title":"Oppenheimer | Theatrical Trailer #2 [4K ProRes]","year":"2023","language":"eng"},
        {"identifier":"youtube-TPh11XWTaEM","title":"Barbie (2023) Movie Transvestigation","year":2023},
        {"identifier":"turner_video_2797","title":"The Matrix","year":1999},
        {"identifier":"bad id!","title":"The Matrix","year":1999},
        {"identifier":"top-gun-maverick-official-trailer","title":"Top Gun: Maverick (2022) | Official IMAX Trailer [4K ProRes]","year":2019,"language":"eng"}
        ]}}
        """
        let candidates = ArchiveTrailers.candidates(in: Data(answer.utf8))
        XCTAssertEqual(candidates.count, 6, "An identifier that is not a plain name is not kept.")
        // Another film of the same family, a video about the film: neither is its trailer.
        XCTAssertNil(first(candidates, "Dune", year: 2021))
        XCTAssertNil(first(candidates, "Avatar", year: 2009))
        XCTAssertNil(first(candidates, "Barbie", year: 2023))
        XCTAssertEqual(first(candidates, "Oppenheimer (2023)", year: 2023), "oppenheimer-official-trailer-2")
        XCTAssertEqual(first(candidates, "Matrix", year: 1999), "turner_video_2797")
        // The trailer came out three years before a film that was delayed; its name carries the year of the film.
        XCTAssertEqual(first(candidates, "VF - Top Gun : Maverick [2022] 4K", year: 2022), "top-gun-maverick-official-trailer")
        // The same name, another film.
        XCTAssertNil(first(candidates, "The Matrix", year: 2021))
        XCTAssertNil(first(candidates, "Oppenheimer", year: 1980))
        // Without a year, the name alone decides.
        XCTAssertEqual(first(candidates, "Oppenheimer", year: nil), "oppenheimer-official-trailer-2")
        XCTAssertEqual(ArchiveTrailers.candidates(in: Data("not json".utf8)), [])
    }

    func testOutsideTheCollectionAVideoSaysItIsTheTrailerOfThatYear() {
        let candidates = [
            ArchiveTrailers.Candidate(identifier: "no-year", title: "Joker Trailer #2"),
            ArchiveTrailers.Candidate(identifier: "the-film", title: "Joker (2019)", year: 2019),
            ArchiveTrailers.Candidate(identifier: "other", title: "Joker 2012 trailer"),
            ArchiveTrailers.Candidate(identifier: "good", title: "JOKER 2019 - Official Trailer", language: "en")
        ]
        XCTAssertEqual(first(candidates, "Joker", year: 2019, anyVideo: true), "good")
        XCTAssertNil(first(Array(candidates.prefix(3)), "Joker", year: 2019, anyVideo: true))
        XCTAssertNil(first(candidates, "Joker", year: nil, anyVideo: true))
        // In the collection, every video is a trailer, of one of the films of that name.
        XCTAssertEqual(first(Array(candidates.prefix(2)), "Joker", year: 2019), "the-film")
        XCTAssertNil(first(Array(candidates.prefix(1)), "Joker", year: 2019), "Nothing says which Joker it is.")
        XCTAssertEqual(first(Array(candidates.prefix(1)), "Joker", year: nil), "no-year")
    }

    func testTheLanguageOfTheInterfaceComesFirstThenThatOfTheFilmThenAFullTrailer() {
        let candidates = [
            ArchiveTrailers.Candidate(identifier: "teaser-en", title: "Le Film (2020) Teaser Trailer", year: 2020, language: "en"),
            ArchiveTrailers.Candidate(identifier: "trailer-de", title: "Le Film (2020) Trailer", year: 2020, language: "de"),
            ArchiveTrailers.Candidate(identifier: "trailer-en", title: "Le Film (2020) Official Trailer", year: 2020, language: "en"),
            ArchiveTrailers.Candidate(identifier: "bande-annonce-fr", title: "Le Film (2020) Bande-annonce VF", year: 2020, language: "fr"),
            ArchiveTrailers.Candidate(identifier: "sous-titree", title: "Le Film (2020) Bande-annonce VOSTFR", year: 2020, language: "en")
        ]
        XCTAssertEqual(ArchiveTrailers.ranked(candidates, titles: ["Le Film"], year: 2020, interface: "fr", original: "en").map(\.identifier),
                       ["bande-annonce-fr", "sous-titree", "trailer-en", "teaser-en"], "A third language is not looked up.")
        XCTAssertEqual(first(candidates, "Le Film", year: 2020, interface: "es"), "trailer-en")
        XCTAssertEqual(first(candidates, "Le Film", year: 2020, interface: "es", original: "de"), "trailer-de")
        XCTAssertEqual(first(Array(candidates.prefix(2)), "Le Film", year: 2020, interface: "ja", original: "en"), "teaser-en")
    }

    /// The rule of the language of a fiche, as David wrote it (7/12): « je
    /// veux les bandes annonces dans leur version originale si pas disponible
    /// en version de la langue configurée » — the language of the interface
    /// first, then the version of the film, never a third language.
    func testTheLanguageRuleOfAFiche() throws {
        let stream = try XCTUnwrap(URL(string: "https://archive.org/download/item/a.mp4"))
        let other = try XCTUnwrap(URL(string: "https://archive.org/download/item/b.mp4"))
        let third = try XCTUnwrap(URL(string: "https://archive.org/download/item/c.mp4"))
        func plan(_ original: String?, _ found: [TrailerCandidate]) -> TrailerPlan {
            TrailerPlan(provider: .unavailable, originalLanguage: original, found: found)
        }
        let french = TrailerCandidate(stream: stream, speech: .spoken("fr"))
        let english = TrailerCandidate(stream: other, speech: .spoken("en"))
        let german = TrailerCandidate(stream: third, speech: .spoken("de"))
        let subtitled = TrailerCandidate(stream: third, speech: .subtitled("fr"))
        // A French film, interface fr: its own version is the one of the interface.
        XCTAssertEqual(plan("fr", [english, french]).routes(playsYouTube: true, interface: "fr"),
                       [.native(stream), .native(other)])
        // An American film, interface fr, no French trailer found: the English
        // version of the film answers.
        XCTAssertEqual(plan("en", [german, english]).routes(playsYouTube: true, interface: "fr"), [.native(other)])
        // Never one dubbed in a third language, alone or among others.
        XCTAssertEqual(plan("en", [german]).routes(playsYouTube: true, interface: "fr"), [])
        XCTAssertEqual(plan("fr", [german]).routes(playsYouTube: true, interface: "fr"), [])
        // Subtitled in the language of the interface comes after what speaks it.
        XCTAssertEqual(plan("en", [subtitled, english]).routes(playsYouTube: true, interface: "fr"),
                       [.native(third), .native(other)])
    }

    func testTheFilePlayedIsTheDerivativeEveryDevicePlays() throws {
        let files = """
        {"result":[
        {"name":"Oppenheimer_OfficialTrailer2_4K_51_prores.mov","format":"QuickTime","size":"9034101082","width":"4096","height":"1716","source":"original"},
        {"name":"Oppenheimer OfficialTrailer2.mp4","format":"h.264","size":"13865231","width":"1146","height":"480","source":"derivative"},
        {"name":"small.mp4","format":"512Kb MPEG4","size":"6183102","width":"320","height":"240"},
        {"name":"thumb.jpg","format":"Thumbnail","size":"3094"}
        ]}
        """
        let stream = try XCTUnwrap(ArchiveTrailers.stream(in: Data(files.utf8), identifier: "oppenheimer-official-trailer-2"))
        XCTAssertEqual(stream.absoluteString, "https://archive.org/download/oppenheimer-official-trailer-2/Oppenheimer%20OfficialTrailer2.mp4")
        XCTAssertEqual(TrailerPreviewRoute.resolve(stream), .native(stream))
        // The whole description of an item holds the same list under another name.
        let whole = #"{"files":[{"name":"2797.ia.mp4","format":"h.264 IA","size":"19050405","height":"720"},{"name":"2797.mp4","format":"MPEG4","size":"19050405","height":"720"}]}"#
        XCTAssertEqual(ArchiveTrailers.stream(in: Data(whole.utf8), identifier: "turner_video_2797")?.lastPathComponent, "2797.ia.mp4")
        XCTAssertNil(ArchiveTrailers.stream(in: Data(#"{"result":[{"name":"master.mov","format":"QuickTime","size":"9034101082"}]}"#.utf8), identifier: "x"))
        XCTAssertNil(ArchiveTrailers.stream(in: Data(#"{"result":[{"name":"Film Trailer 4K - x265.mp4","format":"MPEG4","size":"90341010"}]}"#.utf8), identifier: "x"),
                     "An H.265 file does not play everywhere.")
        XCTAssertEqual(ArchiveTrailers.filesURL(for: .init(identifier: "turner_video_2797", title: "The Matrix"))?.absoluteString,
                       "https://archive.org/metadata/turner_video_2797/files")
    }

    func testAFicheTakesTheBestOfWhatIsKnown() throws {
        let stream = try XCTUnwrap(URL(string: "https://cdn.example.test/trailer.mp4"))
        let found = try XCTUnwrap(URL(string: "https://archive.org/download/item/film.mp4"))
        let other = try XCTUnwrap(URL(string: "https://archive.org/download/other/film.mp4"))
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "aB0_-123456"))
        let filed = try XCTUnwrap(YouTubeTrailer(videoID: "abcdefghijk"))
        func plan(_ provider: TrailerPreviewRoute, says title: String? = nil, gone: Bool = false, original: String? = "en",
                  _ candidates: [TrailerCandidate] = []) -> TrailerPlan {
            TrailerPlan(provider: provider,
                        providerVideo: gone ? YouTubeVideo(availability: .unavailable) : title.map { YouTubeVideo(availability: .available, title: $0) },
                        originalLanguage: original, found: candidates)
        }
        func routes(_ plan: TrailerPlan, youtube: Bool = true, interface: String = "fr") -> [TrailerPreviewRoute] {
            plan.routes(playsYouTube: youtube, interface: interface)
        }
        let english = TrailerCandidate(stream: found, speech: .spoken("en"))
        let french = TrailerCandidate(stream: other, speech: .spoken("fr"))
        let subtitled = TrailerCandidate(video: filed, speech: .subtitled("fr"))
        // A provider stream carries no language: it never comes before a
        // trailer that speaks the interface, and stays first when nothing
        // better is known.
        XCTAssertEqual(routes(plan(.native(stream), [french])), [.native(other), .native(stream)])
        XCTAssertEqual(routes(plan(.native(stream), [english])).first, .native(stream))
        XCTAssertEqual(routes(plan(.native(stream))).first, .native(stream))
        // A television does not play YouTube inside the application: what was found, and nothing else.
        XCTAssertEqual(routes(plan(.youtube(video), says: "Le Film VF", [english, subtitled]), youtube: false), [.native(found)])
        XCTAssertEqual(routes(plan(.youtube(video)), youtube: false), [])
        XCTAssertEqual(routes(plan(.unavailable), youtube: true), [], "The film itself is never its trailer.")
        // Where it plays, the video of the provider comes first in its language…
        XCTAssertEqual(routes(plan(.youtube(video), says: "Le Film - Bande-annonce VF", [french, english])), [.youtube(video), .native(other), .native(found)])
        XCTAssertEqual(routes(plan(.youtube(video), says: "The Film | Official Trailer", [english])), [.youtube(video), .native(found)])
        // …and after what speaks the language of the interface, or is subtitled in it.
        XCTAssertEqual(routes(plan(.youtube(video), says: "The Film | Official Trailer", [english, french])), [.native(other), .youtube(video), .native(found)])
        XCTAssertEqual(routes(plan(.youtube(video), says: "The Film | Official Trailer", [english, subtitled])), [.youtube(filed), .youtube(video), .native(found)])
        // Dubbed in a third language, it only plays when there is no other.
        XCTAssertEqual(routes(plan(.youtube(video), says: "Der Film Trailer German Deutsch", [english])), [.native(found), .youtube(video)])
        XCTAssertEqual(routes(plan(.youtube(video), says: "Der Film Trailer German Deutsch")), [.youtube(video)])
        // Never once it is gone.
        XCTAssertEqual(routes(plan(.youtube(video), gone: true, [english])), [.native(found)])
        XCTAssertEqual(routes(plan(.youtube(video), gone: true)), [])
        // A French film: its own version is the one of the interface.
        XCTAssertEqual(routes(plan(.youtube(video), says: "Le Film - Trailer", original: "fr", [subtitled])), [.youtube(video), .youtube(filed)])
        // Nothing named: what was found, YouTube before the other sites.
        XCTAssertEqual(routes(plan(.unavailable, [english, TrailerCandidate(video: filed, speech: .original)])), [.youtube(filed), .native(found)])
        // Found in a third language: none is better.
        XCTAssertEqual(routes(plan(.unavailable, [TrailerCandidate(stream: found, speech: .spoken("de"))])), [])
        // Kept between two launches.
        let kept = try JSONDecoder().decode([TrailerCandidate].self, from: JSONEncoder().encode([english, subtitled]))
        XCTAssertEqual(kept, [english, subtitled])
        XCTAssertEqual(kept.map(\.route), [.native(found), .youtube(filed)])
    }

    func testTheNameOfAFilmAsItIsAskedOfAServiceThatReadsNames() {
        XCTAssertEqual(TrailerTitleMatch.readableName(ofCatalogueName: "FR - Avatar : La Voie de l’eau (2022) 4K"), "Avatar : La Voie de l’eau")
        XCTAssertEqual(TrailerTitleMatch.readableName(ofCatalogueName: "Le Fabuleux Destin d’Amélie Poulain [2001] MULTI"), "Le Fabuleux Destin d’Amélie Poulain")
        XCTAssertEqual(TrailerTitleMatch.readableName(ofCatalogueName: "1917"), "1917")
        // An address carries the account of its user: it is the name of nothing.
        XCTAssertEqual(TrailerTitleMatch.readableName(ofCatalogueName: "http://p.invalid:8080/movie/user/pass/42.mp4"), "")
        XCTAssertEqual(TrailerTitleMatch.bracketedYear(ofCatalogueName: "Blade Runner 2049 (2017)"), 2017)
        XCTAssertNil(TrailerTitleMatch.bracketedYear(ofCatalogueName: "1917"))
        XCTAssertEqual(TrailerTitleMatch.comparable("Astérix & Obélix : Mission Cléopâtre"), TrailerTitleMatch.comparable("Astérix et Obélix : Mission Cléopâtre"))
        XCTAssertEqual(TrailerTitleMatch.comparable("The Godfather"), "godfather")
    }
}
