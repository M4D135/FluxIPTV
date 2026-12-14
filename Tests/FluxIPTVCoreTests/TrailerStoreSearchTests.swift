import XCTest
@testable import FluxIPTVCore

/// The recorded answers of the iTunes Store search, `Fixtures/`, and the strict
/// matching built on them (« oui plusieurs fallback si besoin » (David, 4/12)).
final class TrailerStoreSearchTests: XCTestCase {
    private func fixture(_ name: String) throws -> Data {
        try Data(contentsOf: URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("Fixtures").appendingPathComponent(name))
    }

    func testTheCountryOfTheStoreFollowsTheLanguageOfTheInterface() {
        XCTAssertEqual(TrailerStoreSearch.country(interface: "fr"), "FR")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "de-DE"), "DE")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "pt-BR"), "BR")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "pt"), "PT")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "zh-Hant"), "TW")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "zh-Hans"), "US")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "ru"), "US")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "nb"), "NO")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "th"), "TH")
        XCTAssertEqual(TrailerStoreSearch.country(interface: "en"), "US")
    }

    func testOnlyAStoreOfItsOwnLanguageKeepsTheTrailerOfThatLanguage() {
        // The store of the country of the interface keeps its trailer; a
        // language without its own store asks the US store, the version of
        // the film, and claims no language of the interface.
        XCTAssertTrue(TrailerStoreSearch.speaksTheInterface(interface: "fr"))
        XCTAssertTrue(TrailerStoreSearch.speaksTheInterface(interface: "de-DE"))
        XCTAssertTrue(TrailerStoreSearch.speaksTheInterface(interface: "en"))
        XCTAssertTrue(TrailerStoreSearch.speaksTheInterface(interface: "en-US"))
        XCTAssertFalse(TrailerStoreSearch.speaksTheInterface(interface: "ru"))
        XCTAssertFalse(TrailerStoreSearch.speaksTheInterface(interface: "zh-Hans"))
    }

    func testTheQuestionCarriesOnlyTheTitleAndTheCountry() throws {
        let url = try XCTUnwrap(TrailerStoreSearch.searchURL(term: "Dune", country: "FR"))
        let components = try XCTUnwrap(URLComponents(url: url, resolvingAgainstBaseURL: false))
        XCTAssertEqual(components.queryItems?.map(\.name), ["country", "limit", "term"])
        XCTAssertEqual(components.queryItems?.first?.value, "FR")
        XCTAssertNil(TrailerStoreSearch.searchURL(term: "D", country: "FR"))
    }

    func testTheRecordedAnswersAreReadAsFilmsOnly() throws {
        let american = TrailerStoreSearch.items(in: try fixture("itunes-store-us.json"))
        XCTAssertEqual(american.map(\.title), ["Dune", "Dune: Part Two", "Dune", "The Dunes"])
        XCTAssertEqual(american.first?.year, 2021)
        let french = TrailerStoreSearch.items(in: try fixture("itunes-store-fr.json"))
        XCTAssertEqual(french.map(\.title), ["Dune", "Dune : Deuxième Partie", "La dune"])
    }

    func testTheFilmOfTheRightYearIsKeptAndAnotherIsRefused() throws {
        let items = TrailerStoreSearch.items(in: try fixture("itunes-store-us.json"))
        XCTAssertEqual(TrailerStoreSearch.excerpt(in: items, titles: ["Dune"], year: 2021)?.year, 2021)
        XCTAssertNil(TrailerStoreSearch.excerpt(in: items, titles: ["Dune"], year: 1999),
                     "A trailer of another year is not the trailer of this film.")
    }

    func testASuiteIsNeverTheFirstFilm() throws {
        let items = TrailerStoreSearch.items(in: try fixture("itunes-store-us.json"))
        XCTAssertNil(TrailerStoreSearch.excerpt(in: items, titles: ["Dune"], year: 2024),
                     "The suite of 2024 is not the film of the name alone.")
        XCTAssertEqual(TrailerStoreSearch.excerpt(in: items, titles: ["Dune: Part Two"], year: 2024)?.year, 2024)
        XCTAssertNil(TrailerStoreSearch.excerpt(in: items, titles: ["Dune: Part Two"], year: 1985))
    }

    func testWithNoYearASharedTitleIsRefused() throws {
        let items = TrailerStoreSearch.items(in: try fixture("itunes-store-us.json"))
        XCTAssertNil(TrailerStoreSearch.excerpt(in: items, titles: ["Dune"], year: nil),
                     "Two films of the same name are in the answer: none can be chosen.")
        let french = TrailerStoreSearch.items(in: try fixture("itunes-store-fr.json"))
        XCTAssertNil(TrailerStoreSearch.excerpt(in: french, titles: ["Dune"], year: nil))
        // "La dune" is Dune without its article, and its year decides.
        XCTAssertEqual(TrailerStoreSearch.excerpt(in: french, titles: ["Dune"], year: 2014)?.year, 2014)
    }

    func testTheOriginalTitleAnswersWhenTheCatalogueNameDoesNot() throws {
        let film = TrailerFilm(name: "Dune", originalTitle: "Dune: Part Two", year: 2024)
        let queries = TrailerStoreSearch.queries(for: film)
        XCTAssertEqual(queries, ["Dune", "Dune: Part Two"])
        let french = TrailerStoreSearch.items(in: try fixture("itunes-store-fr.json"))
        XCTAssertNil(TrailerStoreSearch.excerpt(in: french, titles: queries, year: 2024),
                     "The French store holds no excerpt of 2024.")
        let american = TrailerStoreSearch.items(in: try fixture("itunes-store-us.json"))
        XCTAssertEqual(TrailerStoreSearch.excerpt(in: american, titles: queries, year: 2024)?.year, 2024,
                       "The US store answers the original title of the film.")
    }

    func testTheTitleWithoutItsSubtitleIsTheLastAttempt() {
        XCTAssertEqual(TrailerStoreSearch.queries(for: TrailerFilm(name: "Dune : Deuxième Partie", originalTitle: "Dune: Part Two", year: 2024)),
                       ["Dune : Deuxième Partie", "Dune: Part Two", "Dune"])
        XCTAssertEqual(TrailerStoreSearch.queries(for: TrailerFilm(name: "FR - Dune (2021) 4K MULTI")), ["Dune"])
    }

    func testTheNameWithoutItsSubtitleNeedsTheYear() {
        let queries = ["Dune : Deuxième Partie", "Dune: Part Two", "Dune"]
        let first = TrailerStoreSearch.Item(title: "Dune", year: 2021, previewURL: URL(string: "https://a.example/d.m4v")!)
        XCTAssertNil(TrailerStoreSearch.excerpt(in: [first], titles: TrailerStoreSearch.accepted(queries, year: nil), year: nil))
        XCTAssertNil(TrailerStoreSearch.excerpt(in: [first], titles: TrailerStoreSearch.accepted(queries, year: 2024), year: 2024))
        XCTAssertEqual(TrailerStoreSearch.excerpt(in: [first], titles: TrailerStoreSearch.accepted(["Dune"], year: nil), year: nil), first)
        XCTAssertEqual(TrailerStoreSearch.accepted(["Le Film", "The Film"], year: nil), ["Le Film", "The Film"])
    }

    func testNoRouteIsEverOfferedOutsideTheApplication() throws {
        let video = try XCTUnwrap(YouTubeTrailer(videoID: "M7lc1UVf-VE"))
        let stream = try XCTUnwrap(URL(string: "https://archive.org/download/a/a.mp4"))
        let plan = TrailerPlan(provider: .youtube(video), providerVideo: YouTubeVideo(availability: .available))
        // A television never opens the YouTube app: with nothing it can play
        // inside, the fiche offers none (« jamais d'ouverture externe », David 6/12).
        XCTAssertEqual(plan.routes(playsYouTube: false, interface: "fr"), [])
        let withStream = TrailerPlan(provider: .youtube(video), providerVideo: YouTubeVideo(availability: .available),
                                     found: [TrailerCandidate(stream: stream, speech: .original)])
        // A direct video stays first; nothing is opened outside.
        XCTAssertEqual(withStream.routes(playsYouTube: false, interface: "fr"), [.native(stream)])
        XCTAssertEqual(TrailerPreviewRoute.resolve(URL(string: "youtube://watch/M7lc1UVf-VE")!), .unavailable)
    }
}