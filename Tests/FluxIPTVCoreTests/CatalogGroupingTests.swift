import XCTest
@testable import FluxIPTVCore

/// The column of the films and of the series gathers their titles by the
/// categories of the provider, or by a fact of each title (David, 15/12/2026,
/// from the photographs of the film settings of another application): its
/// first letter, its year, its genre, its rating, the month it came. A title
/// whose fact is unknown waits in a group of its own, at the end.
final class CatalogGroupingTests: XCTestCase {
    private let source = UUID()
    private func item(_ i: Int, _ name: String, group: String = "FR - ACTION", kind: IPTVMediaKind = .movie,
                      year: String? = nil, rating: String? = nil, genre: String? = nil, added: Int? = nil) -> IPTVItem {
        IPTVItem(id: "\(kind.rawValue)-\(i)", sourceID: source, name: name, group: group, logoURL: nil,
                 kind: kind, directURL: nil, xtreamStreamID: String(i), fileExtension: "mp4",
                 details: IPTVDetails(year: year, rating: rating, genre: genre), addedOn: added)
    }

    // MARK: - The facts of a title

    func testLargeNumericOrdersKeepTiesAndPutMissingValuesAfterDayZero() throws {
        let days: [Int?] = [nil, 0, 65_535, 0, 1, nil, 12_345]
        let titles = (0..<8_200).map { n in
            item(n, "Titre \(n)", group: n.isMultiple(of: 3) ? "A" : "B",
                 year: n.isMultiple(of: 4) ? nil : String(1950 + n % 50),
                 rating: n.isMultiple(of: 5) ? nil : "7.00\(n % 10)", added: days[n % days.count])
        }
        let index = CatalogIndex(titles)
        for order in [CatalogOrder.recent, .year, .rating] {
            let facts = titles.indices.map { n -> Int in
                if order == .recent { return days[n % days.count] ?? -1 }
                if order == .year { return n.isMultiple(of: 4) ? -1 : 1950 + n % 50 }
                return n.isMultiple(of: 5) ? -1 : 7_000 + n % 10
            }
            let expected = titles.indices.sorted { facts[$0] > facts[$1] }
            let start = ContinuousClock.now
            let result = try index.unfiltered(.movie, order: order)
            print("PERF|numeric-\(order.rawValue)|\(ContinuousClock.now - start)")
            XCTAssertEqual(result.all.items.map(\.id), expected.map { titles[$0].id })
            XCTAssertEqual(result.slice(group: "A").items.map(\.id), expected.filter { $0.isMultiple(of: 3) }.map { titles[$0].id })
        }
    }

    func testTheYearOfItsFactsThenTheOneItsNameGives() {
        XCTAssertEqual(CatalogGrouping.year(of: "2021", name: "Dune"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: "2021-10-22", name: "Dune"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: "22/10/2021", name: "Dune"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: nil, name: "FR - Dune (2021)"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: "", name: "FR - WandaVision (2021) (US)"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: "0", name: "Blade Runner [1982]"), 1982)
        // A run of more figures, or a year out of the cinema, is not one.
        XCTAssertNil(CatalogGrouping.year(of: "20211022", name: "Dune"))
        XCTAssertNil(CatalogGrouping.year(of: nil, name: "2001 l'odyssée de l'espace"))
        XCTAssertNil(CatalogGrouping.year(of: nil, name: "Film (1234)"))
        XCTAssertEqual(CatalogGrouping.year(of: nil, name: "Film (1999) (2001)"), 2001)
        // The labels of its file may follow the year in its brackets.
        XCTAssertEqual(CatalogGrouping.year(of: nil, name: "Dune (2021 VF) HD"), 2021)
        XCTAssertEqual(CatalogGrouping.year(of: nil, name: "Dune [2021 MULTI 4K]"), 2021)
        XCTAssertNil(CatalogGrouping.year(of: nil, name: "Dune (2021 été)"))
        XCTAssertNil(CatalogGrouping.year(of: nil, name: "Dune (2021 "))
        XCTAssertNil(CatalogGrouping.year(of: nil, name: "Dune (VF)"))
    }

    func testTheRatingInTenths() throws {
        XCTAssertEqual(CatalogGrouping.ratingTenths("7.2"), 72)
        XCTAssertEqual(CatalogGrouping.ratingTenths("7,25"), 73)
        // To the nearest tenth: the screens write « 8,0 » of 7.96.
        XCTAssertEqual(CatalogGrouping.ratingTenths("7.96"), 80)
        XCTAssertEqual(CatalogGrouping.ratingKey(tenths: try XCTUnwrap(CatalogGrouping.ratingTenths("8.96"))), "★ 9 – 10")
        // The order of the best rated reads more: 7.91 and 7.99 are not tied.
        XCTAssertEqual(CatalogGrouping.ratingThousandths("7.91"), 7_910)
        XCTAssertEqual(CatalogGrouping.ratingThousandths("7.99"), 7_990)
        XCTAssertEqual(CatalogGrouping.ratingThousandths("7.2567"), 7_256)
        XCTAssertEqual(CatalogGrouping.ratingThousandths("72"), 7_200)
        XCTAssertEqual(CatalogGrouping.ratingThousandths("10"), 10_000)
        XCTAssertEqual(CatalogGrouping.ratingTenths(" 8"), 80)
        XCTAssertEqual(CatalogGrouping.ratingTenths("10"), 100)
        XCTAssertEqual(CatalogGrouping.ratingTenths("72"), 72)
        XCTAssertEqual(CatalogGrouping.ratingTenths("7.5/10"), 75)
        for none in [nil, "", "0", "0.0", "N/A", "abc", "1000", "72.5"] as [String?] {
            XCTAssertNil(CatalogGrouping.ratingTenths(none), String(describing: none))
        }
        XCTAssertEqual(CatalogGrouping.ratingKey(tenths: 95), "★ 9 – 10")
        XCTAssertEqual(CatalogGrouping.ratingKey(tenths: 80), "★ 8 – 9")
        XCTAssertEqual(CatalogGrouping.ratingKey(tenths: 49), "★ 0 – 5")
    }

    func testTheMonthOfTheDayATitleCame() {
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: 0), "2000-01")
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: 31), "2000-02")
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: 59), "2000-02")
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: 60), "2000-03")
        // The 15th of December 2026.
        let day = Calendar(identifier: .gregorian).dateComponents([.day], from: DateComponents(calendar: Calendar(identifier: .gregorian), timeZone: TimeZone(identifier: "UTC"), year: 2000, month: 1, day: 1).date!,
                                                                     to: DateComponents(calendar: Calendar(identifier: .gregorian), timeZone: TimeZone(identifier: "UTC"), year: 2026, month: 12, day: 15).date!).day!
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: day), "2026-12")
        XCTAssertEqual(CatalogGrouping.monthKey(ofDay: day - 15), "2026-11")
    }

    func testTheLetterOfANameWithoutTheLabelOfItsLanguage() {
        XCTAssertEqual(CatalogGrouping.letter(of: "Dune"), "D")
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - été indien"), "E")
        XCTAssertEqual(CatalogGrouping.letter(of: "4K-FR - Zodiac"), "Z")
        XCTAssertEqual(CatalogGrouping.letter(of: "EN | alien"), "A")
        XCTAssertEqual(CatalogGrouping.letter(of: "FR – Œdipe"), "O")
        XCTAssertEqual(CatalogGrouping.letter(of: "« Ça » (2017)"), "C")
        XCTAssertEqual(CatalogGrouping.letter(of: "'71"), CatalogGrouping.figuresKey)
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - 2001 l'odyssée"), CatalogGrouping.figuresKey)
        XCTAssertEqual(CatalogGrouping.letter(of: "Брат"), CatalogGrouping.othersKey)
        XCTAssertEqual(CatalogGrouping.letter(of: "★★★"), CatalogGrouping.othersKey)
        // A first part that names no language belongs to the title.
        XCTAssertEqual(CatalogGrouping.letter(of: "Rocky - Balboa"), "R")
        // Nor is a name filed under its article (otherwise the French titles crowd under L).
        XCTAssertEqual(CatalogGrouping.letter(of: "Les Misérables"), "M")
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - Le Parrain (1972)"), "P")
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - L’Odyssée"), "O")
        XCTAssertEqual(CatalogGrouping.letter(of: "l'été meurtrier"), "E")
        XCTAssertEqual(CatalogGrouping.letter(of: "EN - The Matrix"), "M")
        XCTAssertEqual(CatalogGrouping.letter(of: "Un homme et une femme"), "H")
        XCTAssertEqual(CatalogGrouping.letter(of: "A Quiet Place"), "Q")
        // An article that is the whole name, or a word that begins like one, stays.
        XCTAssertEqual(CatalogGrouping.letter(of: "Le"), "L")
        XCTAssertEqual(CatalogGrouping.letter(of: "Lesbos"), "L")
        XCTAssertEqual(CatalogGrouping.letter(of: "A.I. Intelligence artificielle"), "A")
        XCTAssertEqual(CatalogGrouping.letter(of: "Anatomie d'une chute"), "A")
        XCTAssertEqual(CatalogGrouping.letter(of: "Lola"), "L")
        // Nor under the signs that open it.
        XCTAssertEqual(CatalogGrouping.letter(of: "« Le Parrain »"), "P")
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - « Le Parrain »"), "P")
        XCTAssertEqual(CatalogGrouping.letter(of: "\u{201C}The Matrix\u{201D}"), "M")
        XCTAssertEqual(CatalogGrouping.letter(of: "(Les) Misérables"), "L")
        // Another alphabet after the label of a language.
        XCTAssertEqual(CatalogGrouping.letter(of: "FR - Брат"), CatalogGrouping.othersKey)
        XCTAssertEqual(CatalogGrouping.letter(of: "JP - 千と千尋"), CatalogGrouping.othersKey)
    }

    func testALabelCountsAsALanguageWhereTheCatalogueCountsIt() throws {
        // A lone « It - » is the first word of a title; « FR - », shared by
        // enough titles, is a language, even before another alphabet.
        let index = CatalogIndex([
            item(1, "It - Chapter Two"), item(2, "FR - Zodiac"), item(3, "FR - Alien"), item(4, "FR - Брат"), item(5, "FR - Babel"),
        ])
        let table = try XCTUnwrap(index.groupingTable(.letter, kind: .movie))
        let letters = try index.regrouped(index.unfiltered(.movie), by: table)
        XCTAssertEqual(letters.slice(group: "I").items.map(\.name), ["It - Chapter Two"])
        XCTAssertEqual(letters.slice(group: "Z").items.map(\.name), ["FR - Zodiac"])
        XCTAssertEqual(letters.slice(group: CatalogGrouping.othersKey).items.map(\.name), ["FR - Брат"])
        XCTAssertNil(letters.groups.first { $0 == "F" })
    }

    func testTheOrderOfTheGroupsInTheColumn() {
        let years = ["1999", CatalogGrouping.unknownKey, "2024", "2001"]
        XCTAssertEqual(years.sorted(by: CatalogGrouping.year.precedes), ["2024", "2001", "1999", "?"])
        let letters = ["#", "B", "0–9", "A", "?"]
        XCTAssertEqual(letters.sorted(by: CatalogGrouping.letter.precedes), ["A", "B", "0–9", "#", "?"])
        let ratings = ["★ 0 – 5", "★ 9 – 10", "?", "★ 7 – 8"]
        XCTAssertEqual(ratings.sorted(by: CatalogGrouping.rating.precedes), ["★ 9 – 10", "★ 7 – 8", "★ 0 – 5", "?"])
        let genres = ["Western", "?", "Action", "Comédie"]
        XCTAssertEqual(genres.sorted(by: CatalogGrouping.genre.precedes), ["Action", "Comédie", "Western", "?"])
    }

    // MARK: - The column gathered by a fact

    func testTheTitlesGatheredByYearKeepTheirOrderAndTheUnknownLast() throws {
        let index = CatalogIndex([
            item(1, "FR - Zulu (2001)"), item(2, "FR - Alpha", year: "1999"), item(3, "FR - Mike"),
            item(4, "FR - Bravo (2001)"), item(5, "FR - Delta", year: "2024-05-01"),
        ])
        let table = try XCTUnwrap(index.groupingTable(.year, kind: .movie))
        XCTAssertEqual(table.names, ["2024", "2001", "1999", "?"])
        let byName = try index.regrouped(index.unfiltered(.movie, order: .name), by: table)
        XCTAssertEqual(byName.groups, ["2024", "2001", "1999", "?"])
        XCTAssertEqual(byName.slice(group: "2001").items.map(\.name), ["FR - Bravo (2001)", "FR - Zulu (2001)"])
        XCTAssertEqual(byName.slice(group: "?").items.map(\.name), ["FR - Mike"])
        XCTAssertEqual(byName.all.items.count, 5)
        // The provider's own order, gathered the same way.
        let listed = try index.regrouped(index.unfiltered(.movie), by: table)
        XCTAssertEqual(listed.slice(group: "2001").items.map(\.name), ["FR - Zulu (2001)", "FR - Bravo (2001)"])
        // A title is found in its group, and each group finds its titles.
        XCTAssertEqual(byName.slice(group: "2001").index(of: "movie-1"), 1)
        XCTAssertNil(byName.slice(group: "1999").index(of: "movie-1"))
        XCTAssertEqual(index.group(of: "movie-5", in: table), "2024")
        XCTAssertEqual(index.group(of: "movie-3", in: table), "?")
        XCTAssertNil(index.group(of: "nowhere", in: table))
    }

    func testAGenreWrittenSeveralWaysIsOneGroup() throws {
        let index = CatalogIndex([
            item(1, "Un", genre: "Action, Aventure"), item(2, "Deux", genre: "ACTION"), item(3, "Trois", genre: "Comédie / Drame"),
            item(4, "Quatre"), item(5, "Cinq", genre: "action"),
        ])
        let table = try XCTUnwrap(index.groupingTable(.genre, kind: .movie))
        XCTAssertEqual(table.names, ["Action", "Comédie", "?"])
        let results = try index.regrouped(index.unfiltered(.movie), by: table)
        XCTAssertEqual(results.slice(group: "Action").items.map(\.name), ["Un", "Deux", "Cinq"])
        XCTAssertEqual(results.slice(group: "?").items.map(\.name), ["Quatre"])
        // Named the same way whatever comes first in the list.
        let other = CatalogIndex([item(2, "Deux", genre: "ACTION"), item(5, "Cinq", genre: "action"), item(1, "Un", genre: "Action")])
        XCTAssertEqual(try XCTUnwrap(other.groupingTable(.genre, kind: .movie)).names, ["Action"])
    }

    func testTheRatingsTheLettersAndTheMonths() throws {
        let index = CatalogIndex([
            item(1, "FR - Zodiac", rating: "8.1", added: 9_480), item(2, "FR - alien", rating: "0", added: 9_449),
            item(3, "FR - été", rating: "9.3"), item(4, "Брат", rating: "6", added: 9_480), item(5, "FR - 1917", rating: "8.6"),
        ])
        let ratings = try index.regrouped(index.unfiltered(.movie), by: try XCTUnwrap(index.groupingTable(.rating, kind: .movie)))
        XCTAssertEqual(ratings.groups, ["★ 9 – 10", "★ 8 – 9", "★ 6 – 7", "?"])
        XCTAssertEqual(ratings.slice(group: "★ 8 – 9").items.map(\.name), ["FR - Zodiac", "FR - 1917"])
        let letters = try index.regrouped(index.unfiltered(.movie), by: try XCTUnwrap(index.groupingTable(.letter, kind: .movie)))
        XCTAssertEqual(letters.groups, ["A", "E", "Z", "0–9", "#"])
        let months = try index.regrouped(index.unfiltered(.movie), by: try XCTUnwrap(index.groupingTable(.added, kind: .movie)))
        XCTAssertEqual(months.groups, [CatalogGrouping.monthKey(ofDay: 9_480), CatalogGrouping.monthKey(ofDay: 9_449), "?"])
        XCTAssertEqual(months.slice(group: "?").items.map(\.name), ["FR - été", "FR - 1917"])
    }

    func testTheChannelsAndTheCategoriesOfTheProviderKeepTheirs() throws {
        let index = CatalogIndex([item(1, "TF1", group: "FR | GÉNÉRALISTES", kind: .live), item(2, "Dune", year: "2021")])
        XCTAssertNil(try index.groupingTable(.year, kind: .live))
        XCTAssertNil(try index.groupingTable(.provider, kind: .movie))
    }

    func testResultsFromAnotherListNeverUseTheCurrentTable() throws {
        let current = CatalogIndex([item(1, "Un", year: "2001")])
        let table = try XCTUnwrap(current.groupingTable(.year, kind: .movie))
        let previous = CatalogIndex([item(2, "Deux", year: "2002")])
        let results = try previous.unfiltered(.movie, order: .name)
        XCTAssertEqual(try current.regrouped(results, by: table).revision, results.revision)
        let longer = CatalogIndex([item(2, "Deux"), item(3, "Trois")]).unfiltered(.movie)
        XCTAssertEqual(try current.regrouped(longer, by: table).revision, longer.revision)
        let state = CatalogBrowsingState(group: "2002", browseItemID: "movie-2", gathering: .year)
        XCTAssertEqual(state.validated(kind: .movie, index: previous, presets: FavoritePresets(),
                                       grouping: .year, table: table), state)
    }

    func testATableOfAnotherListLeavesTheResultsAsTheyAre() throws {
        let first = CatalogIndex([item(1, "Un", year: "2001"), item(2, "Deux", year: "2002")])
        let table = try XCTUnwrap(first.groupingTable(.year, kind: .movie))
        let second = CatalogIndex([item(1, "Un", year: "2001"), item(2, "Deux", year: "2002")])
        let results = second.unfiltered(.movie)
        XCTAssertEqual(try second.regrouped(results, by: table).groups, results.groups)
        XCTAssertNil(second.group(of: "movie-1", in: table))
    }

    /// What a section remembers is judged on the groups of the way of
    /// gathering in use: kept while they are not read yet, then left when
    /// they no longer hold it, the title the remote rested on with it.
    func testTheGroupASectionRemembersIsJudgedOnTheWayOfGathering() throws {
        let index = CatalogIndex([item(1, "Un", year: "2001"), item(2, "Deux", year: "2002"), item(3, "Trois")])
        let table = try XCTUnwrap(index.groupingTable(.year, kind: .movie))
        let year = CatalogBrowsingState(group: "2002", browseItemID: "movie-2", gathering: .year)
        let kept = year.validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year, table: table)
        XCTAssertEqual(kept.group, "2002")
        XCTAssertEqual(kept.browseItemID, "movie-2")
        // The title the remote rested on, out of the year chosen, is let go.
        let elsewhere = CatalogBrowsingState(group: "2002", browseItemID: "movie-1", gathering: .year)
            .validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year, table: table)
        XCTAssertEqual(elsewhere.group, "2002")
        XCTAssertNil(elsewhere.browseItemID)
        // The unknown year is a group too.
        XCTAssertEqual(CatalogBrowsingState(group: CatalogGrouping.unknownKey, browseItemID: "movie-3", gathering: .year)
            .validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year, table: table).browseItemID, "movie-3")
        // A category of the provider is no group of the years, read or not:
        // all the titles stand, and the remote stays on its own.
        let category = CatalogBrowsingState(group: "FR - ACTION", browseItemID: "movie-1")
        let gathered = category.validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year, table: table)
        XCTAssertNil(gathered.group)
        XCTAssertEqual(gathered.browseItemID, "movie-1")
        XCTAssertEqual(gathered.gathering, .year)
        XCTAssertNil(category.validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year).group)
        // Until the years are read, a year remembered waits for them.
        let waiting = CatalogBrowsingState(group: "2002", browseItemID: "movie-1", gathering: .year)
            .validated(kind: .movie, index: index, presets: FavoritePresets(), grouping: .year)
        XCTAssertEqual(waiting.group, "2002")
        XCTAssertEqual(waiting.browseItemID, "movie-1")
        // And a year is no category of the provider.
        XCTAssertNil(year.validated(kind: .movie, index: index, presets: FavoritePresets()).group)
        // « ? » of the years is not « ? » of the ratings, though both exist.
        let rated = CatalogIndex([item(1, "Un", year: "2001"), item(2, "Deux", rating: "7"), item(3, "Trois")])
        let ratings = try XCTUnwrap(rated.groupingTable(.rating, kind: .movie))
        XCTAssertTrue(ratings.names.contains(CatalogGrouping.unknownKey))
        let unknownYear = CatalogBrowsingState(group: CatalogGrouping.unknownKey, browseItemID: "movie-2", gathering: .year)
            .validated(kind: .movie, index: rated, presets: FavoritePresets(), grouping: .rating, table: ratings)
        XCTAssertNil(unknownYear.group)
        XCTAssertEqual(unknownYear.browseItemID, "movie-2")
        // Nor is the category « Action » the genre « Action ».
        let named = CatalogIndex([item(1, "Un", group: "Action", genre: "Action"), item(2, "Deux", group: "Action", genre: "Drame")])
        let genres = try XCTUnwrap(named.groupingTable(.genre, kind: .movie))
        XCTAssertNil(CatalogBrowsingState(group: "Action").validated(kind: .movie, index: named, presets: FavoritePresets(),
                                                                       grouping: .genre, table: genres).group)
    }

    /// Past the most groups a table numbers, a genre waits among the
    /// unknown, whatever way it is written: that group keeps its name, and
    /// no number runs past two bytes.
    func testPastTheMostGroupsAGenreWaitsAmongTheUnknown() throws {
        let most = CatalogGroupingTable.most
        var items = (0..<most).map { item($0, "T\($0)", genre: "G\($0)") }
        items += [item(most, "A", genre: "EXTRA"), item(most + 1, "B", genre: "Extra"), item(most + 2, "C", genre: "OTHER"), item(most + 3, "D", genre: "Other")]
        let index = CatalogIndex(items)
        let table = try XCTUnwrap(index.groupingTable(.genre, kind: .movie))
        XCTAssertEqual(table.names.count, most + 1)
        XCTAssertEqual(table.names.last, CatalogGrouping.unknownKey)
        XCTAssertFalse(table.names.contains("Extra"))
        let results = try index.regrouped(index.unfiltered(.movie), by: table)
        XCTAssertEqual(results.slice(group: CatalogGrouping.unknownKey).items.map(\.name), ["A", "B", "C", "D"])
    }

    func testTheWayOfGatheringIsKeptWithTheSection() throws {
        let state = CatalogBrowsingState(group: "2002", gathering: .year)
        let copy = try JSONDecoder().decode(CatalogBrowsingState.self, from: JSONEncoder().encode(state))
        XCTAssertEqual(copy, state)
        // Saved before 0.9.72, or by a later version that gathers otherwise.
        let older = try JSONDecoder().decode(CatalogBrowsingState.self, from: Data(#"{"group":"FR - ACTION","countryCodes":[]}"#.utf8))
        XCTAssertEqual(older.gathering, .provider)
        let later = try JSONDecoder().decode(CatalogBrowsingState.self, from: Data(#"{"group":"x","gathering":"studio"}"#.utf8))
        XCTAssertEqual(later.gathering, .provider)
        XCTAssertEqual(later.group, "x")
    }

    func testASearchAndAListAreGatheredToo() throws {
        let index = CatalogIndex([
            item(1, "Film un (2001)"), item(2, "Autre (2001)"), item(3, "Film deux (1999)"), item(4, "Film trois"),
        ])
        let table = try XCTUnwrap(index.groupingTable(.year, kind: .movie))
        let found = try index.regrouped(index.matching(kind: .movie, search: "film"), by: table)
        XCTAssertEqual(found.groups, ["2001", "1999", "?"])
        XCTAssertEqual(found.slice(group: "2001").items.map(\.name), ["Film un (2001)"])
        let kept = try index.regrouped(index.matching(kind: .movie, search: "", membership: ["movie-2", "movie-4"]), by: table)
        XCTAssertEqual(kept.groups, ["2001", "?"])
    }

    /// The versions of a work stand once in the whole kind: gathered, they
    /// stand once in the group of the one that stands for the work.
    func testTheVersionsOfAWorkStandOnce() throws {
        let index = CatalogIndex([
            item(1, "FR - Dune (2021)", group: "FR - SF"), item(2, "FR - Dune (2021) 4K", group: "FR - 4K"),
            item(3, "FR - Alien (1979)", group: "FR - SF"),
        ])
        let table = try XCTUnwrap(index.groupingTable(.year, kind: .movie))
        let results = try index.regrouped(index.unfiltered(.movie), by: table)
        let shown = results.all.items.count
        XCTAssertEqual(results.groups.reduce(0) { $0 + results.slice(group: $1).items.count }, shown)
    }

    func testTheCategoriesInTheOrderOfTheList() {
        let index = CatalogIndex([item(1, "Un", group: "Z - NOUVEAUTÉS"), item(2, "Deux", group: "A - CLASSIQUES"),
                                  item(3, "Trois", group: "Z - NOUVEAUTÉS"), item(4, "Quatre", group: "M - DRAME")])
        XCTAssertEqual(index.listedGroups(.movie), ["Z - NOUVEAUTÉS", "A - CLASSIQUES", "M - DRAME"])
        XCTAssertEqual(index.unfiltered(.movie).groups, ["A - CLASSIQUES", "M - DRAME", "Z - NOUVEAUTÉS"])
    }

    // MARK: - The orders of the titles

    func testTheLatestYearsAndTheBestRatingsFirst() throws {
        let index = CatalogIndex([
            item(1, "Un (1999)", rating: "6.1"), item(2, "Deux", year: "2024", rating: "8.4"), item(3, "Trois"),
            item(4, "Quatre (2024)", rating: "8.4"), item(5, "Cinq", year: "2001", rating: "9"),
        ])
        XCTAssertEqual(try index.unfiltered(.movie, order: .year).all.items.map(\.name),
                       ["Deux", "Quatre (2024)", "Cinq", "Un (1999)", "Trois"])
        XCTAssertEqual(try index.unfiltered(.movie, order: .rating).all.items.map(\.name),
                       ["Cinq", "Deux", "Quatre (2024)", "Un (1999)", "Trois"])
        // A search keeps the order chosen.
        XCTAssertEqual(try index.matching(kind: .movie, search: "u", order: .rating).all.items.map(\.name),
                       ["Deux", "Quatre (2024)", "Un (1999)"])
        // Two ratings that the tenths would tie keep their order.
        let close = CatalogIndex([item(1, "Un", rating: "7.91"), item(2, "Deux", rating: "7.99"), item(3, "Trois", rating: "7.9")])
        XCTAssertEqual(try close.unfiltered(.movie, order: .rating).all.items.map(\.name), ["Deux", "Un", "Trois"])
    }

    func testTheOrdersOfferedAndThoseAListThatFillsItselfKeeps() {
        XCTAssertEqual(CatalogOrder.allCases, [.provider, .name, .recent, .year, .rating])
        XCTAssertEqual(CatalogOrder.shelfOrders, [.provider, .name, .recent])
        XCTAssertEqual(CatalogGrouping.allCases.first, .provider)
        XCTAssertEqual(CatalogGrouping(rawValue: "year"), .year)
        XCTAssertNil(CatalogGrouping(rawValue: "none"))
        XCTAssertEqual(CatalogGroupOrder.defaultValue, .name)
    }

    /// At the scale of David's list: the reading of the facts and the
    /// gathering are each a single pass, without a text of a title read twice.
    func testAtTheScaleOfDavidsList() throws {
        let categories = ["FR - ACTION", "FR - DRAME", "EN - COMEDY", "ES - ACCIÓN", "IT - DRAMMA"]
        let genres = ["Action, Aventure", "Drame", "Comédie", "Science-Fiction / Action", "Horreur"]
        let items = (0..<58_093).map { i in
            item(i, "\(categories[i % 5].prefix(2)) - Titre \(i) (\(1950 + i % 75))", group: categories[i % 5],
                 rating: i % 7 == 0 ? nil : String(format: "%.1f", Double(i % 90) / 10 + 1), genre: i % 3 == 0 ? nil : genres[i % 5],
                 added: 8_000 + i % 1_500)
        }
        let index = CatalogIndex(items)
        let clock = ContinuousClock()
        for grouping in CatalogGrouping.allCases where grouping != .provider {
            let start = clock.now
            let table = try XCTUnwrap(index.groupingTable(grouping, kind: .movie))
            let built = clock.now
            let results = try index.regrouped(index.unfiltered(.movie), by: table)
            let gathered = clock.now
            XCTAssertEqual(results.groups.reduce(0) { $0 + results.slice(group: $1).items.count }, results.all.items.count)
            print("PERF|grouping-\(grouping.rawValue)|table \(built - start)|gathering \(gathered - built)|groups \(table.names.count)")
        }
        for order in [CatalogOrder.year, .rating] {
            let start = clock.now
            _ = try index.unfiltered(.movie, order: order)
            print("PERF|order-\(order.rawValue)|\(clock.now - start)")
        }
    }
}
