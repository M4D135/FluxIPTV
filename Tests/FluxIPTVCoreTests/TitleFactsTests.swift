import XCTest
@testable import FluxIPTVCore

final class TitleFactsTests: XCTestCase {
    func testYearOfADate() {
        XCTAssertEqual(TitleFacts.year("2015-03-20"), "2015")
        XCTAssertEqual(TitleFacts.year(" 1994 "), "1994")
        XCTAssertEqual(TitleFacts.year("sortie en 2008"), "2008")
        XCTAssertEqual(TitleFacts.year("inconnue"), "inconnue")
        XCTAssertNil(TitleFacts.year("0"))
        XCTAssertNil(TitleFacts.year("  "))
        XCTAssertNil(TitleFacts.year(nil))
    }

    func testInvalidClockFieldsKeepTheProviderText() {
        for text in ["1:75:03", "-1:82:10", "90:65", "1:15:-1", "\(Int.max):00:00", "1:\(Int.max):00"] {
            XCTAssertEqual(TitleFacts.duration(text), text)
        }
        XCTAssertEqual(TitleFacts.duration("90:55"), "1 h 30")
    }

    func testDurationsReadAsHoursAndMinutes() {
        XCTAssertEqual(TitleFacts.duration("01:48:00"), "1 h 48")
        XCTAssertEqual(TitleFacts.duration("00:42:10"), "42 min")
        XCTAssertEqual(TitleFacts.duration("108"), "1 h 48")
        XCTAssertEqual(TitleFacts.duration("45"), "45 min")
        XCTAssertEqual(TitleFacts.duration("108 min"), "1 h 48")
        XCTAssertEqual(TitleFacts.duration("42 MIN"), "42 min")
        // A provider's own wording stays as written.
        XCTAssertEqual(TitleFacts.duration("1 h 58 min"), "1 h 58 min")
        XCTAssertEqual(TitleFacts.duration("environ 2 heures"), "environ 2 heures")
        XCTAssertNil(TitleFacts.duration("0"))
        XCTAssertNil(TitleFacts.duration(""))
    }

    func testRatingsWithACommaAndNoneForZero() {
        XCTAssertEqual(TitleFacts.rating("7.2"), "7,2")
        XCTAssertEqual(TitleFacts.rating("8"), "8,0")
        XCTAssertEqual(TitleFacts.rating("6,45"), "6,5")
        XCTAssertNil(TitleFacts.rating("0"))
        XCTAssertNil(TitleFacts.rating("0.0"))
        XCTAssertNil(TitleFacts.rating("N/A"))
    }

    func testGenresAndPeopleEachOnceInOrder() {
        XCTAssertEqual(TitleFacts.genres("Aventure · Drame, Aventure / Comédie"), ["Aventure", "Drame", "Comédie"])
        XCTAssertEqual(TitleFacts.genres("Action|Thriller", limit: 1), ["Action"])
        XCTAssertEqual(TitleFacts.people("Camille Morel, Gabriel Martin, Louise Perrin, Hugo Blanc"),
                       ["Camille Morel", "Gabriel Martin", "Louise Perrin"])
        XCTAssertEqual(TitleFacts.people("Anne; Anne; Paul", limit: 5), ["Anne", "Paul"])
        XCTAssertEqual(TitleFacts.people("  "), [])
        XCTAssertEqual(TitleFacts.people(nil), [])
    }

    func testTheAnswerAboutATitleGivesItsWidePicture() throws {
        let source = UUID()
        let film = IPTVItem(id: "f", sourceID: source, name: "Film", group: "Cinéma", logoURL: nil, kind: .movie,
                            directURL: nil, xtreamStreamID: "12", fileExtension: "mkv",
                            details: IPTVDetails(year: "2001", cast: "Liste"))
        // As get_vod_info gives it: an array of addresses.
        let array: [String: Any] = ["info": ["plot": "Résumé", "backdrop_path": ["https://image.example.org/w1280/a.jpg"],
                                             "duration": "01:30:00"],
                                    "movie_data": ["year": "1999"]]
        let info = XtreamClient.titleInfo(array, item: film)
        XCTAssertEqual(info.backdropURL?.absoluteString, "https://image.example.org/w1280/a.jpg")
        XCTAssertEqual(info.details.synopsis, "Résumé")
        XCTAssertEqual(info.details.duration, "01:30:00")
        // The answer first, then what the list said.
        XCTAssertEqual(info.details.year, "1999")
        XCTAssertEqual(info.details.cast, "Liste")
        // Or a single address.
        let single = XtreamClient.titleInfo(["info": ["backdrop": "https://image.example.org/b.jpg"]], item: film)
        XCTAssertEqual(single.backdropURL?.absoluteString, "https://image.example.org/b.jpg")
        // An address that is not a picture of the web is not kept.
        let local = XtreamClient.titleInfo(["info": ["backdrop_path": ["file:///etc/hosts"]]], item: film)
        XCTAssertNil(local.backdropURL)
        // Without one, the picture the list gave stays.
        let listed = IPTVItem(id: "s", sourceID: source, name: "Série", group: "Séries", logoURL: nil, kind: .series,
                              directURL: nil, xtreamStreamID: "4", fileExtension: nil, isSeriesCollection: true,
                              backdropURL: URL(string: "https://image.example.org/s.jpg"))
        XCTAssertEqual(XtreamClient.titleInfo(["info": [:]], item: listed).backdropURL?.absoluteString,
                       "https://image.example.org/s.jpg")
        XCTAssertEqual(IPTVTitleInfo(item: listed).backdropURL, listed.backdropURL)
    }

    /// The sleeve printed for a title that came without a picture.
    func testATitleWithoutAPictureIsPrintedFromItsName() {
        var label = TitleFacts.printed(name: "FR - Le grand départ (1998)", year: nil)
        XCTAssertEqual(label.title, "Le grand départ")
        XCTAssertEqual(label.year, "1998")
        // The year of the source is the one printed; the brackets leave all the same.
        label = TitleFacts.printed(name: "Le grand départ (1998)", year: "2001-03-04")
        XCTAssertEqual(label.title, "Le grand départ")
        XCTAssertEqual(label.year, "2001")
        // Brackets that hold no year, or a number that is not one, are part of the title.
        XCTAssertEqual(TitleFacts.printed(name: "Blade Runner (Final Cut)", year: nil).title, "Blade Runner (Final Cut)")
        XCTAssertEqual(TitleFacts.printed(name: "Apollo (13)", year: "0").title, "Apollo (13)")
        XCTAssertNil(TitleFacts.printed(name: "Apollo (13)", year: "0").year)
        // A title that is only a year in brackets keeps it.
        XCTAssertEqual(TitleFacts.printed(name: "(1917)", year: nil).title, "(1917)")
        XCTAssertEqual(TitleFacts.printed(name: "1917", year: "2019").title, "1917")
        // The same name, the same ink, whatever its capitals; and an ink of the palette.
        XCTAssertEqual(TitleFacts.ink(for: "Le grand départ", among: 8), TitleFacts.ink(for: "LE GRAND DÉPART", among: 8))
        XCTAssertEqual(TitleFacts.ink(for: "Le grand départ", among: 8), TitleFacts.ink(for: "Le grand départ", among: 8))
        XCTAssertTrue((0..<8).contains(TitleFacts.ink(for: "Dune", among: 8)))
        XCTAssertEqual(TitleFacts.ink(for: "Dune", among: 1), 0)
        // Several inks are in use among a handful of titles.
        let used = Set(["Dune", "Alien", "Heat", "Ran", "Solaris", "Brazil", "Amélie", "Tenet", "Drive", "Fargo"].map { TitleFacts.ink(for: $0, among: 8) })
        XCTAssertGreaterThanOrEqual(used.count, 4)
    }

    /// The list of David, 2/12: "E1 · FR - WandaVision (2021) (US) - S01E01 -
    /// Filmé devant public" under every picture, cut before its own name.
    func testAnEpisodeKeepsItsOwnNameOnly() {
        let series = "FR - WandaVision (2021) (US)"
        XCTAssertEqual(TitleFacts.episodeTitle("FR - WandaVision (2021) (US) - S01E01 - Filmé devant public", series: series), "Filmé devant public")
        XCTAssertEqual(TitleFacts.episodeTitle("WandaVision - S01E02 - Ne zappez pas", series: series), "Ne zappez pas")
        XCTAssertEqual(TitleFacts.episodeTitle("WandaVision S01 E05 Dans cet épisode très spécial…", series: series), "Dans cet épisode très spécial…")
        XCTAssertEqual(TitleFacts.episodeTitle("S01E03 - WandaVision - Désormais en couleur", series: series), "Désormais en couleur")
        XCTAssertEqual(TitleFacts.episodeTitle("1x04 : Nous interrompons ce programme", series: series), "Nous interrompons ce programme")
        XCTAssertEqual(TitleFacts.episodeTitle("Saison 1 Épisode 6 - Spécial Halloween", series: series), "Spécial Halloween")
        XCTAssertEqual(TitleFacts.episodeTitle("Le Final de la série (S01E09)", series: series), "Le Final de la série")
        XCTAssertEqual(TitleFacts.episodeTitle("Filmé devant public", series: series), "Filmé devant public")
        // Nothing of its own: the screen writes "Épisode 2" itself.
        for bare in ["FR - WandaVision (2021) (US) - S01E02", "WandaVision", "S01E02", "Épisode 2", "Episode 2", "Ep. 2", "2", "  ", "wandavision - 1x02 -"] {
            XCTAssertNil(TitleFacts.episodeTitle(bare, series: series), bare)
        }
    }

    func testAnEpisodeNameThatBeginsLikeItsSeriesIsKept() {
        XCTAssertEqual(TitleFacts.episodeTitle("Lost and Found", series: "Lost"), "Lost and Found")
        XCTAssertEqual(TitleFacts.episodeTitle("Lost: Pilot", series: "Lost"), "Pilot")
        XCTAssertEqual(TitleFacts.episodeTitle("24 heures plus tard", series: "Dark"), "24 heures plus tard")
        XCTAssertEqual(TitleFacts.episodeTitle("Chapter One: The Vanishing of Will Byers", series: "Stranger Things"), "Chapter One: The Vanishing of Will Byers")
        XCTAssertEqual(TitleFacts.episodeTitle("Evil Dead", series: "E"), "Evil Dead")
    }
}
