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

    func testTheArchiveIsAskedForTheWholeNameInItsCollectionOfTrailers() throws {
        let url = try XCTUnwrap(ArchiveTrailers.searchURL(title: "FR - Top Gun: Maverick (2022)"))
        XCTAssertEqual(url.host, "archive.org")
        let query = try XCTUnwrap(URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems)
        XCTAssertEqual(query.first { $0.name == "q" }?.value, "collection:(movie_trailers) AND title:(top gun maverick)")
        XCTAssertEqual(query.first { $0.name == "output" }?.value, "json")
        XCTAssertNil(ArchiveTrailers.searchURL(title: "  "))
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
        let languages = ["fr", "en"]
        // Another film of the same family, a video about the film: neither is its trailer.
        XCTAssertNil(ArchiveTrailers.choose(candidates, title: "Dune", year: 2021, languages: languages))
        XCTAssertNil(ArchiveTrailers.choose(candidates, title: "Avatar", year: 2009, languages: languages))
        XCTAssertNil(ArchiveTrailers.choose(candidates, title: "Barbie", year: 2023, languages: languages))
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "Oppenheimer (2023)", year: 2023, languages: languages)?.identifier,
                       "oppenheimer-official-trailer-2")
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "Matrix", year: 1999, languages: languages)?.identifier, "turner_video_2797")
        // The trailer came out three years before a film that was delayed; its name carries the year of the film.
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "VF - Top Gun : Maverick [2022] 4K", year: 2022, languages: languages)?.identifier,
                       "top-gun-maverick-official-trailer")
        // The same name, another film.
        XCTAssertNil(ArchiveTrailers.choose(candidates, title: "The Matrix", year: 2021, languages: languages))
        XCTAssertNil(ArchiveTrailers.choose(candidates, title: "Oppenheimer", year: 1980, languages: languages))
        // Without a year, the name alone decides.
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "Oppenheimer", year: nil, languages: languages)?.identifier,
                       "oppenheimer-official-trailer-2")
        XCTAssertEqual(ArchiveTrailers.candidates(in: Data("not json".utf8)), [])
    }

    func testTheLanguageOfTheInterfaceComesFirstThenAFullTrailerBeforeATeaser() {
        let candidates = [
            ArchiveTrailers.Candidate(identifier: "teaser-en", title: "Le Film (2020) Teaser Trailer", year: 2020, language: "en"),
            ArchiveTrailers.Candidate(identifier: "trailer-de", title: "Le Film (2020) Trailer", year: 2020, language: "de"),
            ArchiveTrailers.Candidate(identifier: "trailer-en", title: "Le Film (2020) Official Trailer", year: 2020, language: "en"),
            ArchiveTrailers.Candidate(identifier: "bande-annonce-fr", title: "Le Film (2020) Bande-annonce VF", year: 2020, language: "fr"),
            ArchiveTrailers.Candidate(identifier: "unknown", title: "Le Film", year: 2020)
        ]
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "Le Film", year: 2020, languages: ["fr", "en"])?.identifier, "bande-annonce-fr")
        XCTAssertEqual(ArchiveTrailers.choose(candidates, title: "Le Film", year: 2020, languages: ["es", "en"])?.identifier, "trailer-en")
        XCTAssertEqual(ArchiveTrailers.choose(Array(candidates.prefix(2)), title: "Le Film", year: 2020, languages: ["es", "en"])?.identifier, "teaser-en")
        // A language the archive does not name comes before one that is not asked for.
        XCTAssertEqual(ArchiveTrailers.choose([candidates[1], candidates[4]], title: "Le Film", year: 2020, languages: ["ja", "en"])?.identifier, "unknown")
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
        XCTAssertEqual(ArchiveTrailers.filesURL(for: .init(identifier: "turner_video_2797", title: "The Matrix"))?.absoluteString,
                       "https://archive.org/metadata/turner_video_2797/files")
    }

    func testAFicheTakesTheBestOfWhatIsKnown() throws {
        let stream = try XCTUnwrap(URL(string: "https://cdn.example.test/trailer.mp4"))
        let found = try XCTUnwrap(URL(string: "https://archive.org/download/item/film.mp4"))
        let film = try XCTUnwrap(URL(string: "https://provider.example.test/movie/1.mp4"))
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "aB0_-123456"))
        // A stream of the provider is never replaced.
        XCTAssertEqual(TrailerPlan(provider: .native(stream), found: found, foundInInterfaceLanguage: true, excerpt: film).route(playsYouTube: true), .native(stream))
        // A television does not play YouTube inside the application: what was found, then the excerpt.
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), found: found, excerpt: film).route(playsYouTube: false), .native(found))
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), excerpt: film).route(playsYouTube: false), .excerpt(film))
        // Where it plays, the video of the provider while it is on line…
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), found: found, excerpt: film).route(playsYouTube: true), .youtube(video))
        // …unless what was found speaks the language of the interface,
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), found: found, foundInInterfaceLanguage: true, excerpt: film).route(playsYouTube: true), .native(found))
        // and never once it is gone: what was found, then the excerpt, then nothing.
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), providerGone: true, found: found, excerpt: film).route(playsYouTube: true), .native(found))
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), providerGone: true, excerpt: film).route(playsYouTube: true), .excerpt(film))
        XCTAssertEqual(TrailerPlan(provider: .youtube(video), providerGone: true).route(playsYouTube: true), .unavailable)
        // Nothing named, nothing found: the excerpt, or what the provider said.
        XCTAssertEqual(TrailerPlan(provider: .unavailable, excerpt: film).route(playsYouTube: false), .excerpt(film))
        XCTAssertEqual(TrailerPlan(provider: .unavailable, found: found).route(playsYouTube: false), .native(found))
        XCTAssertEqual(TrailerPlan(provider: .youtube(video)).route(playsYouTube: false), .youtube(video))
    }
}
