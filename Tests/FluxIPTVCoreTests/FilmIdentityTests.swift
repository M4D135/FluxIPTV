import XCTest
@testable import FluxIPTVCore

final class FilmIdentityTests: XCTestCase {
    func testWhatIsAskedOfWikidata() throws {
        func items(_ url: URL?) throws -> [String: String] {
            let url = try XCTUnwrap(url)
            XCTAssertEqual(url.host, "www.wikidata.org")
            XCTAssertEqual(url.path, "/w/api.php")
            let query = try XCTUnwrap(URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems)
            return Dictionary(query.map { ($0.name, $0.value ?? "") }, uniquingKeysWith: { first, _ in first })
        }
        let number = try items(WikidataFilms.identifierSearchURL(tmdb: "693134"))
        XCTAssertEqual(number["srsearch"], "haswbstatement:P4947=693134")
        XCTAssertNil(WikidataFilms.identifierSearchURL(tmdb: "12 OR 13"))
        XCTAssertNil(WikidataFilms.identifierSearchURL(tmdb: ""))
        let name = try items(WikidataFilms.nameSearchURL(name: "Dune : Deuxième partie", language: "fr"))
        XCTAssertEqual(name["search"], "Dune : Deuxième partie")
        XCTAssertEqual(name["uselang"], "fr")
        let text = try items(WikidataFilms.textSearchURL(name: "Deadpool & Wolverine"))
        XCTAssertEqual(text["srsearch"], "Deadpool & Wolverine haswbstatement:P57")
        // A series is asked by its own number: P4983, never the movie number.
        let serie = try items(WikidataFilms.identifierSearchURL(tmdb: "1396", series: true))
        XCTAssertEqual(serie["srsearch"], "haswbstatement:P4983=1396")
        let serieText = try items(WikidataFilms.textSearchURL(name: "Breaking Bad", series: true))
        XCTAssertEqual(serieText["srsearch"], "Breaking Bad haswbstatement:P4983")
        let entities = try items(WikidataFilms.entitiesURL(identifiers: ["Q1", "Q2"], language: "en"))
        XCTAssertEqual(entities["ids"], "Q1|Q2")
        XCTAssertEqual(entities["languages"], "en|mul")
        XCTAssertNil(WikidataFilms.entitiesURL(identifiers: [], language: "fr"))
        // A plus stays one.
        XCTAssertTrue(try XCTUnwrap(WikidataFilms.nameSearchURL(name: "Romeo + Juliet", language: "fr")).absoluteString.contains("%2B"))
    }

    func testWhatEitherSearchAnswers() {
        XCTAssertEqual(WikidataFilms.identifiers(in: Data(#"{"search":[{"id":"Q25188"},{"id":"P12"},{"id":"Q12 x"}]}"#.utf8)), ["Q25188"])
        XCTAssertEqual(WikidataFilms.identifiers(in: Data(#"{"query":{"search":[{"title":"Q83495"},{"title":"Talk:Q1"}]}}"#.utf8)), ["Q83495"])
        XCTAssertEqual(WikidataFilms.identifiers(in: Data("<html>".utf8)), [])
    }

    private func item(_ name: String, english: String? = nil, year: Int? = 2024, kind: String = "Q11424", title: (String, String)? = nil,
                      language: String? = "Q1860", director: Bool = true, aliases: [String] = [], videos: [(String, String?)] = [],
                      started: Int? = nil) -> [String: Any] {
        func statement(_ value: Any, qualifiers: [String: Any]? = nil) -> [String: Any] {
            var made: [String: Any] = ["rank": "normal", "mainsnak": ["datavalue": ["value": value]]]
            if let qualifiers { made["qualifiers"] = qualifiers }
            return made
        }
        var claims: [String: Any] = ["P31": [statement(["id": kind])]]
        if director { claims["P57"] = [statement(["id": "Q42"])] }
        if let year { claims["P577"] = [statement(["time": "+\(year)-02-28T00:00:00Z"])] }
        // The start of a series (P580), beside its first broadcast (P577).
        if let started { claims["P580"] = [statement(["time": "+\(started)-02-28T00:00:00Z"])] }
        if let language { claims["P364"] = [statement(["id": language])] }
        if let title { claims["P1476"] = [statement(["text": "Название", "language": "ru"]), statement(["text": title.0, "language": title.1])] }
        claims["P1651"] = videos.map { video in
            statement(video.0, qualifiers: video.1.map { ["P407": [["datavalue": ["value": ["id": $0]]]]] })
        }
        var labels: [String: Any] = ["fr": ["value": name]]
        if let english { labels["mul"] = ["value": english] }
        return ["labels": labels, "aliases": ["fr": aliases.map { ["value": $0] }], "claims": claims]
    }

    private func choose(_ entities: [(String, [String: Any])], names: [String], year: Int?, trusted: Bool = false,
                        series: Bool = false) throws -> (film: FilmIdentity, sure: Bool)? {
        let data = try JSONSerialization.data(withJSONObject: ["entities": Dictionary(uniqueKeysWithValues: entities)])
        return WikidataFilms.choose(in: data, identifiers: entities.map(\.0), names: names, year: year, trusted: trusted, series: series)
    }

    func testTheFilmIsTheOneOfThatNameAndOfThatYear() throws {
        let part = item("Dune : Deuxième partie", english: "Dune: Part Two", title: ("Dune: Part Two", "en"),
                        videos: [("Way9Dexny3w", "Q1860"), ("bad", nil), ("abcdefghijk", "Q150")])
        let older = item("Dune", english: "Dune", year: 1984)
        let chosen = try XCTUnwrap(choose([("Q1", older), ("Q2", part)], names: ["Dune : Deuxième partie"], year: 2024))
        XCTAssertTrue(chosen.sure)
        XCTAssertEqual(chosen.film.titles, ["Dune: Part Two"])
        XCTAssertEqual(chosen.film.originalLanguage, "en")
        XCTAssertEqual(chosen.film.videos, [.init(id: "Way9Dexny3w", language: "en"), .init(id: "abcdefghijk", language: "fr")])
        // Another year is another film; one year apart is the same film, unless a better one is found.
        XCTAssertNil(try choose([("Q1", older)], names: ["Dune"], year: 2021))
        XCTAssertEqual(try choose([("Q1", item("Superman", year: 2024))], names: ["Superman"], year: 2025)?.sure, false)
        // A saga, a game or a book of that name is not the film.
        XCTAssertNil(try choose([("Q1", item("Dune", year: 2024, kind: "Q24856")), ("Q3", item("Dune", year: 2024, director: false))], names: ["Dune"], year: 2024))
        // Its number says it all.
        XCTAssertEqual(try choose([("Q2", part)], names: ["FR| Dune 2 TRUEFRENCH"], year: nil, trusted: true)?.film.titles, ["Dune: Part Two"])
    }

    func testANameTwoFilmsBearNamesNeitherWithoutItsYear() throws {
        let remake = item("Le Roi lion", english: "The Lion King", year: 2019), first = item("Le Roi lion", english: "The Lion King", year: 1994)
        XCTAssertNil(try choose([("Q1", remake), ("Q2", first)], names: ["Le Roi Lion"], year: nil))
        XCTAssertNotNil(try choose([("Q1", remake), ("Q2", first)], names: ["Le Roi Lion"], year: 1994))
        XCTAssertNotNil(try choose([("Q1", remake)], names: ["Le Roi Lion"], year: nil))
    }

    func testASeriesIsASeriesAtWikidataNeverAFilmOfTheSameName() throws {
        // A series bears its kind and its start (P580), and has no director.
        let serie = item("Breaking Bad", english: "Breaking Bad", year: nil, kind: "Q5398426", director: false,
                         videos: [("HhesaQXLuRY", "Q1860")], started: 2008)
        let chosen = try XCTUnwrap(choose([("Q1", serie)], names: ["Breaking Bad"], year: 2008, series: true))
        XCTAssertTrue(chosen.sure)
        XCTAssertEqual(chosen.film.videos, [.init(id: "HhesaQXLuRY", language: "en")])
        XCTAssertEqual(chosen.film.originalLanguage, "en")
        // A film of the same name is not its trailer.
        XCTAssertNil(try choose([("Q2", item("Breaking Bad", year: 2008))], names: ["Breaking Bad"], year: 2008, series: true))
        // …and a series is never taken for a film: it has no director.
        XCTAssertNil(try choose([("Q3", serie)], names: ["Breaking Bad"], year: 2008))
        // The year of a series is its start, and one year apart is the same series.
        let started = item("Chernobyl", year: nil, kind: "Q1259759", director: false, started: 2019)
        XCTAssertNotNil(try choose([("Q4", started)], names: ["Chernobyl"], year: 2019, series: true))
        XCTAssertNotNil(try choose([("Q5", started)], names: ["Chernobyl"], year: 2020, series: true))
        XCTAssertNil(try choose([("Q6", started)], names: ["Chernobyl"], year: 2005, series: true))
    }

    func testTheTitleOfAFilmIsTheOneInItsLanguage() throws {
        let film = item("Parasite", english: "Parasite", year: 2019, title: ("기생충", "ko"), language: "Q9176")
        let chosen = try XCTUnwrap(choose([("Q1", film)], names: ["Parasite"], year: 2019))
        XCTAssertEqual(chosen.film.titles, ["기생충", "Parasite"])
        XCTAssertEqual(chosen.film.originalLanguage, "ko")
        // Known by another of its names.
        let alias = item("Le Batman", english: "The Batman", year: 2022, aliases: ["Batman 2022", "Batman"])
        XCTAssertNotNil(try choose([("Q1", alias)], names: ["Batman"], year: 2022))
        // Where no language is filed, that of its title.
        let untold = item("Le Film", title: ("Il film", "it"), language: nil)
        XCTAssertEqual(try choose([("Q1", untold)], names: ["Le Film"], year: 2024)?.film.originalLanguage, "ru")
    }

    func testWhatTheAnswersAreKeptUnder() {
        let film = TrailerFilm(name: "FR - Dune : Deuxième partie (2024) 4K", year: 2024, tmdbID: "693134")
        XCTAssertEqual(film.key(interface: "fr"), "dune deuxieme partie|2024|693134|fr")
        XCTAssertNotEqual(film.key(interface: "fr"), film.key(interface: "en"))
    }
}
