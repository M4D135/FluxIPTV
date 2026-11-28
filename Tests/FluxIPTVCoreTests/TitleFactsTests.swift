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
}
