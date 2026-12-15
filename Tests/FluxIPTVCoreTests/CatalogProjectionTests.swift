import XCTest
@testable import FluxIPTVCore

final class CatalogProjectionTests: XCTestCase {
    let source = UUID()
    func movie(_ id: String, _ name: String, year: String = "2024", tmdb: String? = "41", director: String? = nil,
               source: UUID? = nil) -> IPTVItem {
        IPTVItem(id: id, sourceID: source ?? self.source, name: name, group: "Films", logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: id, fileExtension: "mp4",
                 details: IPTVDetails(year: year, duration: "1h28", genre: "Comédie", director: director, tmdbID: tmdb))
    }

    func testExpandingManyFavouritesOfOneWorkIncludesEachVersionOnce() {
        let titles = (0..<500).map { movie(String($0), "Film HD") }
        let versions = CatalogIndex(titles).versions
        let ids = Set(titles.map(\.id)).union(["unknown"])
        let start = ContinuousClock.now
        let all = versions.expanding(ids)
        print("PERF|expand-versions|\(ContinuousClock.now - start)")
        XCTAssertEqual(all, ids)
        XCTAssertEqual(versions.expanding(["3", "7", "unknown"]), ids)
        XCTAssertEqual(versions.equivalentIDs(to: "2"), Set(titles.map(\.id)))
    }

    func testProfileCorrectionsKeepProviderIdentitiesWithoutLeakingHiddenTitles() {
        let hd = movie("b","Film HD"), uhd = movie("a","Film 4K"), other = movie("c","Other",tmdb:"9")
        let provider = CatalogIndex([hd, uhd, other]).versions
        let changed = movie("b","New title",tmdb:"19")
        let corrected = CatalogIndex([changed, uhd, other], sourceVersions: provider)
        XCTAssertEqual(corrected.versions.rawItem(id: "b")?.name, "New title")
        XCTAssertEqual(corrected.versions.key(for: "b"), provider.key(for: "b"))
        XCTAssertEqual(corrected.versions.representativeID(for: "b"), "a")
        XCTAssertEqual(corrected.unfiltered(.movie).all.items.map(\.id), ["a","c"])
        let reordered = CatalogIndex([other, uhd, changed], sourceVersions: provider)
        XCTAssertEqual(reordered.unfiltered(.movie).all.items.map(\.id), ["c","a"])
        let replaced = CatalogIndex([changed, movie("x","New"), other], sourceVersions: provider)
        XCTAssertNil(replaced.versions.rawItem(id: "a"))
        XCTAssertNil(replaced.versions.key(for: "x"))
        XCTAssertEqual(replaced.versions.representativeID(for: "b"), "b")
        XCTAssertFalse(replaced.versions.hasGroups)
    }

    func testVariantKeysSurviveProfileProjectionWithContradictoryEvidence() {
        let titles = [movie("z","Film HD",director:"Jean"), movie("a","Film 4K",director:"Jean"),
                      movie("b","Film HD",year:"1980",director:"Jean"), movie("d","Film",director:"Margot"),
                      movie("x","Film",year:""), movie("q","Film",year:""), movie("solo","Autre",tmdb:"12")]
        let provider = CatalogIndex(titles).versions
        XCTAssertEqual(provider.aliases, ["z":"a"])
        XCTAssertEqual(provider.key(for: "z"), provider.key(for: "a"))
        XCTAssertNotEqual(provider.key(for: "x"), provider.key(for: "q"))
        XCTAssertNotEqual(provider.key(for: "d"), provider.key(for: "a"))
        let visible = [titles[0], titles[2], titles[4], titles[6]]
        let filtered = CatalogIndex(visible, sourceVersions: provider).versions
        XCTAssertFalse(filtered.hasGroups)
        for title in visible {
            let key = provider.key(for: title.id)
            XCTAssertNotNil(key)
            XCTAssertEqual(filtered.key(for: title.id), key)
            XCTAssertEqual(key.flatMap { filtered.representativeID(forKey: $0) }, title.id)
        }
    }

    func testVisibleWorksKeepAllRawVersionsSearchable() throws {
        let hd = movie("a", "Film HD"), uhd = movie("b", "Film 4K"), unrelated = movie("c", "Film 2", tmdb: "42")
        let index = CatalogIndex([hd, uhd, unrelated])
        XCTAssertEqual(index.items.count, 3)
        XCTAssertEqual(index.unfiltered(.movie).all.items.map(\.id), ["a", "c"])
        XCTAssertEqual(try index.matching(kind: .movie, search: "4k").all.items.map(\.id), ["b"])
        XCTAssertEqual(try index.count(kind: .movie, search: "film"), 2)
        XCTAssertEqual(try index.matching(kind: .movie, search: "", membership: ["b"]).all.items.count, 1)
        var pref = CatalogVersionPreferences()
        XCTAssertTrue(pref.choose("b", for: hd, in: index.versions))
        let restored = CatalogVersionPreferences.decoded(try JSONEncoder().encode(pref))
        XCTAssertEqual(index.versions.choice(for: hd, preferences: restored).id, uhd.id)
        XCTAssertEqual(CatalogIndex([hd]).versions.choice(for: hd, preferences: restored).id, hd.id)
        XCTAssertEqual(CatalogIndex([uhd, hd]).versions.choice(for: hd, preferences: restored).id, uhd.id)
    }

    func titled(_ id: String, _ name: String, in group: String, tmdb: String, added: Int? = nil) -> IPTVItem {
        IPTVItem(id: id, sourceID: source, name: name, group: group, logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: id, fileExtension: "mp4",
                 details: IPTVDetails(year: "2024", duration: "1h28", genre: "Comédie", tmdbID: tmdb))
    }

    /// The category of the films in 4K lost every film that is also listed in
    /// HD elsewhere, and left the menu when it held nothing else.
    func testEachCategoryListsItsOwnVersionOfAWork() throws {
        let titles = [titled("a", "Film HD", in: "Nouveautés", tmdb: "41"), titled("b", "Film 4K", in: "4K", tmdb: "41"),
                      titled("c", "Film VF HD", in: "Nouveautés", tmdb: "41"), titled("d", "Autre", in: "Nouveautés", tmdb: "42"),
                      titled("z", "Zoo 4K", in: "Action", tmdb: "43"), titled("y", "Zoo HD", in: "Action", tmdb: "43")]
        let index = CatalogIndex(titles)
        let base = index.unfiltered(.movie)
        XCTAssertEqual(base.all.items.map(\.id), ["a", "d", "y"])
        XCTAssertEqual(Set(base.groups), ["Nouveautés", "4K", "Action"])
        XCTAssertEqual(base.slice(group: "Nouveautés").items.map(\.id), ["a", "d"])
        XCTAssertEqual(base.slice(group: "4K").items.map(\.id), ["b"])
        XCTAssertEqual(base.slice(group: "Action").items.map(\.id), ["y"])
        XCTAssertEqual(index.facetCount(.movie, group: "4K", codes: []), 1)

        // Ordered, each category still answers the place of each of its titles.
        let sorted = try index.unfiltered(.movie, order: .name)
        XCTAssertEqual(sorted.all.items.map(\.id), ["d", "a", "y"])
        for group in sorted.groups {
            let slice = sorted.slice(group: group)
            for (position, item) in slice.items.enumerated() { XCTAssertEqual(slice.index(of: item.id), position) }
        }
        XCTAssertNil(sorted.slice(group: "4K").index(of: "a"))
        XCTAssertNil(sorted.slice(group: "Nouveautés").index(of: "b"))

        // A search and a filter as well, in both orders.
        for order in [CatalogOrder.provider, .name] {
            let found = try index.matching(kind: .movie, search: "film", countryCodes: [], order: order)
            XCTAssertEqual(found.all.items.map(\.id), ["a"])
            XCTAssertEqual(found.slice(group: "4K").items.map(\.id), ["b"])
            XCTAssertEqual(found.slice(group: "Nouveautés").items.map(\.id), ["a"])
        }
        XCTAssertEqual(try index.count(kind: .movie, search: "film"), 1)
        // The version that the category lists is the one that opens.
        XCTAssertEqual(index.versions.choice(for: titles[1], preferences: CatalogVersionPreferences()).id, "b")
        // What was begun in HD is found in the category of the 4K ones.
        XCTAssertEqual(base.slice(group: "4K").retaining(ids: index.versions.expanding(["a"])).items.map(\.id), ["b"])
    }

    func testRestoringTheVersionShownInACategoryOrFavourite() throws {
        let hd = titled("a", "Film HD", in: "Nouveautés", tmdb: "41")
        let uhd = titled("b", "Film 4K", in: "4K", tmdb: "41")
        let index = CatalogIndex([hd, uhd])
        let category = CatalogBrowsingState(group: "4K", catalogPage: 3, browseItemID: uhd.id)
        XCTAssertEqual(category.validated(kind: .movie, index: index, presets: FavoritePresets()), category)
        let filtered = CatalogBrowsingState(search: "4k", browseItemID: uhd.id)
        XCTAssertEqual(filtered.validated(kind: .movie, index: index, presets: FavoritePresets()), filtered)
        var presets = FavoritePresets()
        let id = FavoritePresets.defaultID(for: .movie)
        XCTAssertTrue(presets.toggle(hd, in: id))
        let favourite = CatalogBrowsingState(group: "4K", presetID: id, browseItemID: uhd.id)
        XCTAssertEqual(favourite.validated(kind: .movie, index: index, presets: presets), favourite)
        XCTAssertNil(category.validated(kind: .series, index: index, presets: presets).browseItemID)
    }

    func testRestoringFavouritesAndResumeIgnoresTheCatalogueLanguage() {
        let titles = (1...3).flatMap { n in
            [titled("a\(n)", "EN - One \(n)", in: "Films", tmdb: "\(n)"),
             titled("b\(n)", "FR - Deux \(n)", in: "Films", tmdb: "\(n + 10)")]
        }
        let index = CatalogIndex(titles)
        XCTAssertFalse(index.includes(titles[0], codes: ["fr"]))
        var presets = FavoritePresets()
        let id = FavoritePresets.defaultID(for: .movie)
        XCTAssertTrue(presets.toggle(titles[0], in: id))
        for state in [CatalogBrowsingState(countryCode: "fr", presetID: id, browseItemID: "a1"),
                      CatalogBrowsingState(countryCode: "fr", continueOnly: true, browseItemID: "a1")] {
            XCTAssertEqual(state.validated(kind: .movie, index: index, presets: presets), state)
        }
    }

    func testLanguagesCountWorksAndNotTheirVersions() throws {
        var titles: [IPTVItem] = []
        for n in 1...5 {
            titles.append(titled("hd\(n)", "FR - Film \(n) HD", in: "FR | HD", tmdb: "\(n)"))
            titles.append(titled("uhd\(n)", "FR - Film \(n) 4K", in: "FR | 4K", tmdb: "\(n)"))
        }
        let index = CatalogIndex(titles)
        XCTAssertEqual(index.languages(for: .movie).first { $0.code == "fr" }?.titleCount, 5)
        XCTAssertEqual(index.facetCount(.movie, codes: ["fr"]), 5)
        XCTAssertEqual(index.facetCount(.movie, group: "FR | 4K", codes: ["fr"]), 5)
        XCTAssertEqual(try index.matching(kind: .movie, search: "", countryCodes: ["fr"]).all.items.count, 5)
    }

    func testProgressFilterUsesTheSavedAnchorWhenTheOriginalVersionIsAbsent() throws {
        let hd = movie("a", "Film HD"), uhd = movie("b", "Film 4K"), unrelated = movie("c", "Film 2", tmdb: "42")
        let working = CatalogIndex([hd, uhd, unrelated]), refreshed = CatalogIndex([hd, unrelated])
        let work = try XCTUnwrap(working.versions.key(for: uhd.id))
        var history = ViewingHistory()
        history.record(id: uhd.id, seconds: 100, duration: 3600)
        for index in [working, refreshed] {
            let progress = try index.matching(kind: .movie, search: "", countryCodes: [],
                query: CatalogQuery(watched: .progress), history: history, historyAnchors: [work: uhd.id])
            XCTAssertEqual(progress.all.items.map(\.id), [hd.id])
        }
    }

    func testEditionsYearsSourcesAndAmbiguousRecordsRemainSeparate() throws {
        let titles = [movie("a","Film HD"), movie("b","Film Extended HD"), movie("c","Film HD",year: "1980"),
                      movie("d","Film HD",year: ""), movie("e","Film HD",source: UUID())]
        XCTAssertEqual(CatalogIndex(titles).unfiltered(.movie).all.items.count, titles.count)
    }

    func testReplayOfCompletedWorkKeepsPositionAndManualMarkCanBeUndone() {
        let hd = movie("a","Film HD"), uhd = movie("b","Film 4K"), versions = CatalogVersions([hd,uhd])
        let first = Date(timeIntervalSince1970: 1), last = Date(timeIntervalSince1970: 2)
        var history = ViewingHistory()
        history.record(id: hd.id, seconds: 1000, duration: 1000, now: first)
        history.record(id: uhd.id, seconds: 240, duration: 1000, now: last)
        var merged = versions.reconciledHistory(history)
        XCTAssertEqual(merged.resumeSeconds(for: hd.id),240); XCTAssertEqual(merged.entries[hd.id]?.completed,true)
        history = ViewingHistory(); history.record(id: uhd.id, seconds: 150, duration: 1000, now: last)
        history.markWatched(id: uhd.id)
        merged = versions.reconciledHistory(history); merged.markUnwatched(id: hd.id)
        XCTAssertEqual(merged.resumeSeconds(for: hd.id),150); XCTAssertEqual(merged.entries[hd.id]?.completed,false)
    }

    /// « Johnny English » was taken for a version of « Johnny » in English,
    /// and « La Longue Marche » for the long cut of a film.
    func testALanguageInANameIsNoLabelAndALabelStillIs() {
        func merged(_ a: String, _ b: String) -> Bool {
            let titles = [movie("a", a, year: "", tmdb: nil), movie("b", b, year: "", tmdb: nil)]
            return CatalogIndex(titles).unfiltered(.movie).all.items.count == 1
        }
        XCTAssertFalse(merged("Johnny English (2003)", "Johnny (2003)"))
        XCTAssertTrue(merged("Johnny English (2003) 1080p", "FR - Johnny English (2003)"))
        XCTAssertTrue(merged("Dune FRENCH (2021)", "Dune (2021)"))
        XCTAssertTrue(merged("Dune | English (2021)", "Dune (2021)"))
        XCTAssertTrue(merged("Dune TRUEFRENCH HD (2021)", "Dune (2021)"))
        XCTAssertTrue(merged("Dune (2021 VF) HD", "Dune (2021)"))
        XCTAssertTrue(merged("Dune (VF)(2021)", "Dune (2021)"))
        XCTAssertFalse(merged("Archives (1914-1918) (2021)", "Archives (2021)"))
        func works(_ a: String, _ b: String) -> Int { CatalogIndex([movie("a", a), movie("b", b)]).unfiltered(.movie).all.items.count }
        XCTAssertEqual(works("La Longue Marche", "The Long Walk"), 1)
        XCTAssertEqual(works("Film version longue", "Film"), 2)
    }

    /// The list learned the director of a film, or its number: its key
    /// changed, and its position, its shortcut and its version were lost.
    func testWhatIsKeptOfAWorkFollowsItsNewKey() throws {
        let first = movie("42", "Dune (2021)", year: "", tmdb: nil), other = movie("50", "Dune (2021) 4K", year: "", tmdb: nil)
        let before = CatalogIndex([first, other]).versions
        let key = try XCTUnwrap(before.key(for: "42"))
        var choices = CatalogVersionPreferences()
        XCTAssertTrue(choices.choose("50", for: first, in: before))
        let kept = PersonalLibraryStore.WorkReferences(keys: ["42": key, "50": key, "gone": key], anchors: [key: "50"])
        for next in [[movie("42", "Dune (2021)", year: "", tmdb: nil, director: "Denis Villeneuve"), other],
                     [movie("42", "Dune (2021)", year: "", tmdb: "438631"), movie("50", "Dune (2021) 4K", year: "", tmdb: "438631")],
                     [movie("42", "Dune : première partie (2021)", year: "", tmdb: nil), movie("50", "Dune : première partie (2021) 4K", year: "", tmdb: nil)]] {
            let versions = CatalogIndex(next).versions
            var references = kept, pref = choices
            let followed = references.follow(versions, source: source)
            let now = try XCTUnwrap(versions.key(for: "42"))
            XCTAssertNotEqual(now, key)
            XCTAssertTrue(followed.changed)
            XCTAssertEqual(followed.renamed, [key: now])
            XCTAssertEqual(references.keys, ["42": now, "50": now, "gone": now])
            XCTAssertEqual(references.anchors, [now: "50"])
            XCTAssertTrue(pref.follow(followed.renamed))
            XCTAssertEqual(versions.choice(for: next[0], preferences: pref).id, "50")
            // Nothing more to follow the next time.
            XCTAssertFalse(references.follow(versions, source: source).changed)
        }
    }

    /// The provider gave the place to another film: what was kept is not its.
    func testANumberGivenToAnotherTitleKeepsNothingOfTheFormer() throws {
        let named = try XCTUnwrap(CatalogIndex([movie("42", "Dune (2021)", year: "", tmdb: nil)]).versions.key(for: "42"))
        let numbered = try XCTUnwrap(CatalogIndex([movie("42", "Dune", tmdb: "438631")]).versions.key(for: "42"))
        let another = CatalogIndex([movie("42", "Alien (1979)", year: "", tmdb: "348")]).versions
        for key in [named, numbered] {
            XCTAssertFalse(another.continues(key, at: "42"))
            var references = PersonalLibraryStore.WorkReferences(keys: ["42": key], anchors: [key: "42"])
            XCTAssertFalse(references.follow(another, source: source).changed)
            XCTAssertEqual(references.keys, ["42": key])
        }
        // Another source, or a title no longer listed, is left alone.
        XCTAssertFalse(another.continues(named, at: "43"))
        var elsewhere = PersonalLibraryStore.WorkReferences(keys: ["42": named], anchors: [:])
        XCTAssertFalse(elsewhere.follow(another, source: UUID()).changed)
    }

    func channel(_ name: String, group: String = "TV", guide: String? = nil) -> IPTVItem {
        IPTVItem(id: "7", sourceID: source, name: name, group: group, logoURL: nil, kind: .live, directURL: nil,
                 xtreamStreamID: "7", fileExtension: nil, epgChannelID: guide)
    }

    func testTheNameOfATitleIsToldFromTheLabelsOfItsFile() {
        for (former, now) in [("FR - TF1 HD", "|FR| TF1 4K"), ("FR| TF1", "TF1"), ("TF1", "TF1 FHD"), ("Dune (2021)", "Dune"), ("4K", "4K"),
                              ("FR - Dune (1984)", "4K-FR - Dune (1984)"), ("Canal+", "Canal +"), ("Ciné+1", "Ciné +1"), ("FR Gulli - HD", "FR Gulli HD"),
                              ("US - Disney Channel HD", "Disney Channel HD"), ("ENG - Dune", "Dune"), ("BR - Dune", "Dune"),
                              ("US - Disney Channel HD", "|US| Disney Channel HD"), ("|US| Disney Channel HD", "US| Disney Channel HD"),
                              ("US| Disney Channel HD", "Disney Channel HD")] {
            XCTAssertTrue(CatalogVersions.isSameTitle(former, now), "\(former) / \(now)")
            XCTAssertTrue(CatalogVersions.isSameTitle(now, former), "\(now) / \(former)")
        }
        for (former, now) in [("Canal+", "Canal+ X"), ("Canal+ Kids", "Canal+ X"), ("Canal+ Sport 1", "Canal+ Sport 2"),
                              ("Dune (1984)", "Dune (2021)"), ("4K", "HD"), ("", "Alien"), ("En corps", "Corps"), ("Ciné 1", "Ciné +1"), ("FR Gulli - HD", "FR Polar+ - HD")] {
            XCTAssertFalse(CatalogVersions.isSameTitle(former, now), "\(former) / \(now)")
            XCTAssertFalse(CatalogVersions.isSameTitle(now, former), "\(now) / \(former)")
        }
    }

    /// A child is allowed a title, and not the number that its provider gave it.
    func testATitleAllowedToAChildIsKnownWhenItsProviderGivesItsNumberToAnotherOne() throws {
        func versions(_ item: IPTVItem) -> CatalogVersions { CatalogIndex([item]).versions }
        let plain = channel("FR - Gulli HD"), guided = channel("Gulli", guide: "gulli.fr"), other = channel("Canal+ X"), guidedOther = channel("Canal+ X", guide: "x.fr")
        // Nothing but a name: it is what is learnt, once.
        var references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.recognizes(plain, in: versions(plain)), "Nothing was learnt yet.")
        XCTAssertFalse(references.learn("absent", from: versions(plain)))
        XCTAssertTrue(references.learn("7", from: versions(plain)))
        XCTAssertEqual(references.names, ["7": "FR - Gulli HD"]); XCTAssertEqual(references.keys, [:])
        XCTAssertFalse(references.learn("7", from: versions(plain)))
        XCTAssertFalse(references.learn("7", from: versions(other)), "Another title does not take its place.")
        XCTAssertFalse(references.learn("7", from: versions(guidedOther)))
        for same in [plain, channel("Gulli 4K"), guided] { XCTAssertTrue(references.recognizes(same, in: versions(same)), same.name) }
        for another in [other, guidedOther] { XCTAssertFalse(references.recognizes(another, in: versions(another)), another.name) }
        // Its provider gives it a guide: it has a key from then on.
        XCTAssertTrue(references.learn("7", from: versions(guided)))
        XCTAssertEqual(references.names, [:]); XCTAssertEqual(references.keys, ["7": try XCTUnwrap(versions(guided).key(for: "7"))])
        XCTAssertTrue(references.recognizes(guided, in: versions(guided)))
        for another in [other, guidedOther] { XCTAssertFalse(references.recognizes(another, in: versions(another)), another.name) }
        // A file written before 0.9.71 has no names.
        XCTAssertEqual(try JSONDecoder().decode(PersonalLibraryStore.WorkReferences.self, from: Data(#"{"keys":{"7":"k"},"anchors":{}}"#.utf8)), .init(keys: ["7": "k"]))
        references.names = ["8": "Titre"]
        XCTAssertEqual(try JSONDecoder().decode(PersonalLibraryStore.WorkReferences.self, from: JSONEncoder().encode(references)), references)
    }

    /// A name that only begins as the former one is another title as often as the same.
    func testANameThatOnlyBeginsAsTheFormerOneIsNotTheSameTitle() throws {
        let cars = try XCTUnwrap(CatalogIndex([movie("42", "Cars (2006)", year: "", tmdb: nil)]).versions.key(for: "42"))
        let sequel = CatalogIndex([movie("42", "Cars 2 (2011)", year: "", tmdb: nil)]).versions
        XCTAssertFalse(sequel.continues(cars, at: "42")); XCTAssertFalse(sequel.continues(cars, at: "42", certain: true))
        let longer = CatalogIndex([movie("42", "Cars Toon (2006)", year: "", tmdb: nil)]).versions
        XCTAssertTrue(longer.continues(cars, at: "42"), "What an adult kept goes on with it…")
        XCTAssertFalse(longer.continues(cars, at: "42", certain: true), "…what a child was allowed does not.")
        // Under another guide, a channel whose name only begins as that of the former one.
        let canal = try XCTUnwrap(CatalogIndex([channel("Canal+", guide: "canal.fr")]).versions.key(for: "7"))
        let other = CatalogIndex([channel("Canal+ X", guide: "x.fr")]).versions
        XCTAssertFalse(other.continues(canal, at: "7")); XCTAssertFalse(other.continues(canal, at: "7", certain: true))
        var references = PersonalLibraryStore.WorkReferences(keys: ["7": canal])
        XCTAssertFalse(references.follow(other, source: source, certain: true).changed)
        XCTAssertFalse(references.recognizes(channel("Canal+ X", guide: "x.fr"), in: other))
    }

    /// The « 0 » that some providers give every channel without a guide says nothing of a channel;
    /// a real guide that another channel shares is not enough for a child.
    func testAGuideThatSeveralChannelsShareDoesNotHandOneToAChild() throws {
        let gulli = try XCTUnwrap(CatalogIndex([channel("Gulli", guide: "0")]).versions.key(for: "7"))
        let other = CatalogIndex([channel("Adultes X", guide: "0")]).versions
        XCTAssertFalse(other.continues(gulli, at: "7")); XCTAssertFalse(other.continues(gulli, at: "7", certain: true))
        var references = PersonalLibraryStore.WorkReferences(keys: ["7": gulli])
        XCTAssertFalse(references.follow(other, source: source, certain: true).changed)
        XCTAssertFalse(references.recognizes(channel("Adultes X", guide: "0"), in: other))
        XCTAssertTrue(CatalogIndex([channel("Gulli HD", guide: "0")]).versions.continues(gulli, at: "7", certain: true))
        let tf1 = try XCTUnwrap(CatalogIndex([channel("TF1", guide: "tf1.fr")]).versions.key(for: "7"))
        let shared = CatalogIndex([channel("TF1 Séries Films", guide: "tf1.fr")]).versions
        XCTAssertTrue(shared.continues(tf1, at: "7"), "What an adult kept goes on with it…")
        XCTAssertFalse(shared.continues(tf1, at: "7", certain: true), "…what a child was allowed does not.")
        XCTAssertTrue(CatalogIndex([channel("TF1 HD", guide: "tf1.fr")]).versions.continues(tf1, at: "7", certain: true))
    }

    /// A child is allowed « Dune (1984) »: lists that give it without its year, or with a number of
    /// TMDB and no year, then one that gives « Dune (2021) » under its number, do not hand it the
    /// other film; the same film goes on through all of them.
    func testWhatAChildWasAllowedIsKnownByWhatItsListsSaidOfIt() throws {
        let first = CatalogIndex([movie("42", "Dune (1984)", year: "", tmdb: nil)]).versions
        var references = PersonalLibraryStore.WorkReferences()
        func allowed() { references = PersonalLibraryStore.WorkReferences(); XCTAssertTrue(references.learn("42", from: first)) }
        func steps(_ items: [IPTVItem]) -> Bool {
            let versions = CatalogIndex(items).versions
            // As the library does it: what was allowed, then the keys that follow, then what was allowed.
            func remember() { _ = references.learn("42", from: versions); _ = references.confirm(versions) }
            remember()
            _ = references.follow(versions, source: source, certain: true)
            remember()
            return references.recognizes(items[0], in: versions)
        }
        func step(_ name: String, tmdb: String? = nil, year: String = "") -> Bool { steps([movie("42", name, year: year, tmdb: tmdb)]) }
        allowed()
        XCTAssertEqual(references.facts["42"], PersonalLibraryStore.TitleFacts(name: "Dune (1984)", year: 1984))
        XCTAssertTrue(step("Dune")); XCTAssertFalse(step("Dune (2021)"))
        // Through a number of TMDB that comes without a year.
        allowed()
        XCTAssertTrue(step("Dune", tmdb: "438631")); XCTAssertFalse(step("Dune (2021)", tmdb: "438631"))
        // A number of TMDB learnt on the way: another one is another film.
        allowed()
        XCTAssertTrue(step("Dune", tmdb: "841")); XCTAssertEqual(references.facts["42"]?.tmdb, "841")
        XCTAssertFalse(step("Dune", tmdb: "438631"))
        // Its year told by another version of its work.
        allowed()
        XCTAssertFalse(steps([movie("42", "Dune", year: "", tmdb: "438631"), movie("50", "Dune (2021) 4K", year: "", tmdb: "438631")]))
        // The same film through all of it, and back after another one stood at its number.
        allowed()
        XCTAssertTrue(step("Dune")); XCTAssertTrue(step("Dune", tmdb: "841")); XCTAssertTrue(step("Dune (1984)", tmdb: "841", year: "1984"))
        allowed()
        XCTAssertTrue(step("Dune")); XCTAssertFalse(step("Dune (2021)")); XCTAssertTrue(step("Dune (1984)"))
        XCTAssertEqual(references.keys["42"], first.key(for: "42"))
        allowed()
        XCTAssertFalse(steps([movie("42", "Dune", year: "", tmdb: "438631"), movie("50", "Dune (2021) 4K", year: "", tmdb: "438631")]))
        XCTAssertEqual(references.keys["42"], first.key(for: "42"), "Its key does not go to the other film.")
        XCTAssertTrue(step("Dune (1984)"))
        // One number of TMDB that two years claim: for a child, not the same film.
        let film = try XCTUnwrap(CatalogIndex([movie("42", "Dune", year: "1984", tmdb: "841")]).versions.key(for: "42"))
        let elsewhere = CatalogIndex([movie("42", "Dune", year: "2021", tmdb: "841")]).versions
        XCTAssertNotEqual(elsewhere.key(for: "42"), film)
        XCTAssertTrue(elsewhere.continues(film, at: "42")); XCTAssertFalse(elsewhere.continues(film, at: "42", certain: true))
        // What was written before there were facts is read again without them…
        let written = try JSONEncoder().encode(["keys": ["42": try XCTUnwrap(first.key(for: "42"))], "anchors": [:]])
        let former = try JSONDecoder().decode(PersonalLibraryStore.WorkReferences.self, from: written)
        XCTAssertEqual(former.facts, [:])
        // …and the year that its key kept is not lost to a list that tells less, with a number of TMDB or not.
        for tmdb in [nil, "438631"] {
            references = former
            XCTAssertTrue(step("Dune", tmdb: tmdb)); XCTAssertEqual(references.facts["42"]?.year, 1984)
            XCTAssertFalse(step("Dune (2021)", tmdb: tmdb))
        }
        // Its number of TMDB gone again, the film that was allowed stays open, and its key follows it.
        allowed()
        XCTAssertTrue(step("Dune", tmdb: "841")); XCTAssertTrue(step("Dune (1984)")); XCTAssertEqual(references.keys["42"], first.key(for: "42"))
        // Labels of its file that change: the same film.
        let labelled = CatalogIndex([movie("42", "FR - Dune (1984)", year: "", tmdb: "841")]).versions
        references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.learn("42", from: labelled))
        XCTAssertTrue(step("4K-FR - Dune (1984)", tmdb: "841"))
        // Its key unchanged does not hide two years in its names, whatever its year field still says.
        let field = CatalogIndex([movie("42", "Dune (1984)", year: "1984", tmdb: nil)]).versions
        references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.learn("42", from: field))
        XCTAssertEqual(CatalogIndex([movie("42", "Dune (2021)", year: "1984", tmdb: nil)]).versions.key(for: "42"), field.key(for: "42"))
        XCTAssertFalse(step("Dune (2021)", year: "1984"))
        // Another name that its key gave it is known since: the next key does not lose it.
        let lion = CatalogIndex([movie("42", "Le Roi Lion", year: "1994", tmdb: "8587")]).versions
        references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.learn("42", from: lion))
        XCTAssertTrue(steps([movie("42", "The Lion King", year: "1994", tmdb: "8587")]))
        XCTAssertEqual(references.facts["42"]?.also, ["The Lion King"])
        XCTAssertTrue(steps([movie("42", "The Lion King", year: "1994", tmdb: "8587", director: "Roger Allers")]))
        XCTAssertTrue(steps([movie("42", "Le Roi Lion", year: "1994", tmdb: "8587", director: "Roger Allers")]))
        XCTAssertFalse(steps([movie("42", "Le Roi Lion", year: "2019", tmdb: "420818")]))
        // A name without a year that its key gave it hides neither the year that another of its
        // names writes nor the one that it was known by.
        for named in ["Le Roi Lion (1994)", "Le Roi Lion"] {
            references = PersonalLibraryStore.WorkReferences()
            XCTAssertTrue(references.learn("42", from: CatalogIndex([movie("42", named, year: "1994", tmdb: "8587")]).versions))
            XCTAssertTrue(steps([movie("42", "The Lion King", year: "1994", tmdb: "8587")]))
            XCTAssertFalse(steps([movie("42", "The Lion King (2019)", year: "1994", tmdb: nil)]), named)
        }
        // A year that its name writes, and a date of release a year later, learnt together: the film
        // stays open, list after list.
        references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.learn("42", from: CatalogIndex([movie("42", "Le Voyage de Chihiro", year: "", tmdb: nil)]).versions))
        for _ in 0..<3 { XCTAssertTrue(steps([movie("42", "Le Voyage de Chihiro (2001)", year: "2002", tmdb: nil)])) }
        XCTAssertEqual(references.facts["42"]?.year, 2002)
        XCTAssertFalse(steps([movie("42", "Le Voyage de Chihiro (2005)", year: "2002", tmdb: nil)]))
        // Two versions that 0.9.70 kept under one key, one of them out of the first list: its own
        // key stays, which tells its year when it comes back.
        let both = CatalogIndex([movie("42", "Dune", year: "1984", tmdb: "841"), movie("50", "Dune 4K", year: "1984", tmdb: "841")]).versions
        let shared = try XCTUnwrap(both.key(for: "42"))
        XCTAssertEqual(both.key(for: "50"), shared)
        var legacy = PersonalLibraryStore.WorkReferences(keys: ["42": shared, "50": shared])
        let without = CatalogIndex([movie("50", "Dune 4K", year: "", tmdb: "841")]).versions
        for id in ["42", "50"] { _ = legacy.learn(id, from: without) }
        // Its key goes with its work, its favourite and its progress too, and what its former key said
        // of it is kept with it.
        XCTAssertEqual(legacy.follow(without, source: source, certain: true).renamed[shared], without.key(for: "50"))
        XCTAssertEqual(legacy.keys["42"], without.key(for: "50"))
        XCTAssertEqual(legacy.facts["42"], PersonalLibraryStore.TitleFacts(name: "", year: 1984, tmdb: "841"))
        XCTAssertEqual(legacy.facts["50"]?.year, 1984)
        var returned = legacy
        let back = CatalogIndex([movie("42", "Dune", year: "2021", tmdb: "841")]).versions
        _ = legacy.follow(back, source: source, certain: true); _ = legacy.learn("42", from: back)
        XCTAssertFalse(legacy.recognizes(movie("42", "Dune", year: "2021", tmdb: "841"), in: back))
        // The same film back, beside the other version: open.
        let again = [movie("42", "Dune", year: "1984", tmdb: "841"), movie("50", "Dune 4K", year: "1984", tmdb: "841")]
        let same = CatalogIndex(again).versions
        _ = returned.learn("42", from: same); _ = returned.follow(same, source: source, certain: true); _ = returned.learn("42", from: same)
        XCTAssertTrue(returned.recognizes(again[0], in: same))
        XCTAssertEqual(returned.keys["42"], same.key(for: "42"))
        // A version that 0.9.70 kept, back alone under its own name after another one led its work: open.
        let pair = CatalogIndex([movie("42", "Le Roi Lion", year: "1994", tmdb: "8587"), movie("50", "The Lion King", year: "", tmdb: "8587")]).versions
        let common = try XCTUnwrap(pair.key(for: "42"))
        XCTAssertEqual(pair.key(for: "50"), common)
        var kept = PersonalLibraryStore.WorkReferences(keys: ["42": common, "50": common])
        func install(_ items: [IPTVItem]) -> CatalogVersions {
            let versions = CatalogIndex(items).versions
            func remember() { for id in ["42", "50"] { _ = kept.learn(id, from: versions) }; _ = kept.confirm(versions) }
            remember(); _ = kept.follow(versions, source: source, certain: true); remember()
            return versions
        }
        _ = install([movie("50", "The Lion King", year: "", tmdb: "8587")])
        let french = movie("42", "Le Roi Lion", year: "1994", tmdb: "8587")
        XCTAssertTrue(kept.recognizes(french, in: install([french])))
        XCTAssertFalse(kept.recognizes(movie("42", "Le Roi Lion", year: "2019", tmdb: "420818"), in: install([movie("42", "Le Roi Lion", year: "2019", tmdb: "420818")])))
    }

    /// A channel allowed to a child, whose guide a list leaves out, does not hand its number to
    /// another channel that only a « + » tells from it.
    func testAChannelOfAChildIsToldFromAnotherByItsPlus() {
        var references = PersonalLibraryStore.WorkReferences()
        func steps(_ item: IPTVItem) -> Bool {
            let versions = CatalogIndex([item]).versions
            func remember() { _ = references.learn("7", from: versions); _ = references.confirm(versions) }
            remember()
            _ = references.follow(versions, source: source, certain: true)
            remember()
            return references.recognizes(item, in: versions)
        }
        XCTAssertTrue(references.learn("7", from: CatalogIndex([channel("Ciné 1", guide: "cine1")]).versions))
        XCTAssertTrue(steps(channel("Ciné 1")))
        XCTAssertFalse(steps(channel("Ciné +1", guide: "cineplus1")))
        XCTAssertTrue(steps(channel("FR - Ciné 1 HD", guide: "cine1")))
    }

    /// A version that the child may not open keeps the key of the work: the one that it may open
    /// follows its own all the same, and where its progress stands.
    func testTheTitleOfAChildFollowsItsKeyBesideAVersionThatKeepsTheFormerOne() throws {
        let first = CatalogIndex([movie("42", "Dune (1984)", year: "", tmdb: nil)]).versions
        let allowed = try XCTUnwrap(first.key(for: "42"))
        var references = PersonalLibraryStore.WorkReferences()
        XCTAssertTrue(references.learn("42", from: first))
        references.anchors[allowed] = "42"
        for (now, key) in [("Dune", nil), ("Dune", "841")] as [(String, String?)] {
            var kept = references
            let versions = CatalogIndex([movie("42", now, year: "", tmdb: key), movie("50", "Dune (1984) 4K", year: "", tmdb: nil)]).versions
            XCTAssertEqual(versions.key(for: "50"), allowed)
            let followed = kept.follow(versions, source: source, certain: true)
            XCTAssertTrue(followed.changed)
            XCTAssertEqual(kept.keys["42"], versions.key(for: "42"))
            // The version that the child chose follows its key.
            XCTAssertEqual(followed.renamed[allowed], versions.key(for: "42"))
            if let current = versions.key(for: "42") { XCTAssertEqual(kept.anchors, [current: "42"]) } else { XCTAssertEqual(kept.anchors, [allowed: "42"]) }
            XCTAssertTrue(kept.recognizes(movie("42", now, year: "", tmdb: key), in: versions))
        }
    }

    /// A version allowed that leaves, while one that the child may not open keeps the key of the work,
    /// goes with the one that the child may open: its favourite and where its progress stands.
    func testAVersionOfAChildThatLeavesGoesWithTheOneThatItMayOpen() throws {
        let first = CatalogIndex([movie("42", "Dune (1984)", year: "", tmdb: nil), movie("50", "Dune (1984) FHD", year: "", tmdb: nil),
                                  movie("70", "Dune (1984) 4K", year: "", tmdb: nil)]).versions
        let former = try XCTUnwrap(first.key(for: "42"))
        var references = PersonalLibraryStore.WorkReferences()
        for id in ["42", "50"] { XCTAssertTrue(references.learn(id, from: first)) }
        references.anchors[former] = "42"
        let now = CatalogIndex([movie("50", "Dune (1984) FHD", year: "", tmdb: "841"), movie("70", "Dune (1984) 4K", year: "", tmdb: nil)]).versions
        XCTAssertEqual(now.key(for: "70"), former)
        let key = try XCTUnwrap(now.key(for: "50"))
        XCTAssertTrue(references.follow(now, source: source, certain: true).changed)
        XCTAssertEqual(references.keys["50"], key)
        XCTAssertEqual(references.keys["42"], key)
        XCTAssertEqual(references.anchors, [key: "42"])
        // Back as another film, it opens nothing.
        let other = CatalogIndex([movie("42", "Dune (2021)", year: "", tmdb: nil), movie("50", "Dune (1984) FHD", year: "", tmdb: "841")]).versions
        _ = references.follow(other, source: source, certain: true)
        XCTAssertFalse(references.recognizes(movie("42", "Dune (2021)", year: "", tmdb: nil), in: other))
    }

    /// The version that a child chose goes with its own key: not with another version of its work
    /// that the list names otherwise.
    func testTheVersionThatAChildChoseGoesWhereItStands() throws {
        func dune(_ tmdb: String?, _ ids: [String] = []) -> [IPTVItem] {
            [movie("42", "Dune (1984)", year: "", tmdb: ids.contains("42") ? tmdb : nil),
             movie("50", "Dune (1984) FHD", year: "", tmdb: ids.contains("50") ? tmdb : nil),
             movie("70", "Dune (1984) 4K", year: "", tmdb: ids.contains("70") ? tmdb : nil)]
        }
        let first = CatalogIndex(dune(nil)).versions
        let former = try XCTUnwrap(first.key(for: "42"))
        XCTAssertEqual(first.key(for: "70"), former)
        var references = PersonalLibraryStore.WorkReferences(), choices = CatalogVersionPreferences()
        for id in ["42", "50", "70"] { XCTAssertTrue(references.learn(id, from: first)) }
        XCTAssertTrue(choices.choose("70", for: dune(nil)[0], in: first))
        // Only 42 gains its number of TMDB: the 4K chosen stays chosen.
        let parted = CatalogIndex(dune("841", ["42"])).versions
        let followed = references.follow(parted, source: source, certain: true)
        XCTAssertEqual(references.keys["42"], parted.key(for: "42"))
        choices.follow(followed.renamed, in: parted)
        XCTAssertEqual(choices.choices, [former: "70"])
        XCTAssertEqual(parted.choice(for: dune(nil)[1], preferences: choices).id, "70")
        // All of them gain it: the choice goes with the 4K.
        let together = CatalogIndex(dune("841", ["42", "50", "70"])).versions
        let joined = references.follow(together, source: source, certain: true)
        choices.follow(joined.renamed, in: together)
        XCTAssertEqual(choices.choices, [try XCTUnwrap(together.key(for: "70")): "70"])
        XCTAssertEqual(together.choice(for: dune("841", ["42", "50", "70"])[0], preferences: choices).id, "70")
    }

    /// The keys of a child's titles follow them as those of an adult: the progress and the
    /// shortcuts of a title go on with it. What tells another title is what its lists said of it.
    func testTheKeysOfAChildsTitlesFollowThemAsThoseOfAnAdult() throws {
        let allowed = try XCTUnwrap(CatalogIndex([movie("42", "Dune (1984)", year: "", tmdb: nil)]).versions.key(for: "42"))
        let bare = CatalogIndex([movie("42", "Dune", year: "", tmdb: nil)]).versions
        XCTAssertNil(bare.key(for: "42"))
        for certain in [true, false] {
            var references = PersonalLibraryStore.WorkReferences(keys: ["42": allowed])
            XCTAssertTrue(references.follow(bare, source: source, certain: certain).changed)
            XCTAssertNil(references.keys["42"], "The title at its number keeps its progress and its shortcuts.")
            var through = PersonalLibraryStore.WorkReferences(keys: ["42": allowed], anchors: [allowed: "42"])
            let numbered = CatalogIndex([movie("42", "Dune", year: "", tmdb: "841")]).versions
            XCTAssertTrue(through.follow(numbered, source: source, certain: certain).changed)
            XCTAssertEqual(through.keys["42"], numbered.key(for: "42"))
            XCTAssertEqual(through.anchors, [try XCTUnwrap(numbered.key(for: "42")): "42"])
            // Another film at its number: the key stays with the one it named.
            var replaced = PersonalLibraryStore.WorkReferences(keys: ["42": allowed])
            XCTAssertFalse(replaced.follow(CatalogIndex([movie("42", "Alien (1979)", year: "", tmdb: nil)]).versions, source: source, certain: certain).changed)
            XCTAssertEqual(replaced.keys["42"], allowed)
        }
        // A year that another version gives the work: for a child, another film.
        let shared = CatalogIndex([movie("42", "Dune", year: "", tmdb: "438631"), movie("50", "Dune (2021) 4K", year: "", tmdb: "438631")]).versions
        XCTAssertFalse(shared.continues(allowed, at: "42", certain: true))
    }

    func testAChannelGoesOnThroughAnotherCategoryOrGuide() throws {
        let former = try XCTUnwrap(CatalogIndex([channel("BE | RTL TVI HD", group: "BE | Belgique", guide: "rtl.be")]).versions.key(for: "7"))
        func goesOn(_ item: IPTVItem) -> Bool { CatalogIndex([item]).versions.continues(former, at: "7") }
        XCTAssertTrue(goesOn(channel("BE | RTL TVI HD", group: "BE | Généralistes", guide: "rtl.be")))
        XCTAssertTrue(goesOn(channel("BE | RTL TVI FHD", group: "BE | Belgique", guide: "rtltvi.be")))
        XCTAssertTrue(goesOn(channel("BE | RTL TVI", group: "BE | Belgique", guide: nil)))
        XCTAssertFalse(goesOn(channel("BE | La Une HD", group: "BE | Belgique", guide: "laune.be")))
    }

    func testPreviousSourceCannotAliasAnAbsentIDAndEpisodesStaySeparate() {
        let previous = CatalogVersions([movie("old","Film HD")])
        let changedSource = CatalogVersions([movie("new","Film HD",source: UUID())], previous: previous)
        XCTAssertNil(changedSource.representative(for: "old"))
        let episode = { (id: String, number: Int) in
            IPTVItem(id: id, sourceID: self.source, name: "Épisode", group: "", logoURL: nil,
                     kind: .series, directURL: nil, xtreamStreamID: id, fileExtension: nil,
                     details: IPTVDetails(year: "2020",tmdbID: "42"), seasonNumber: 1, episodeNumber: number)
        }
        let catalog = CatalogIndex([episode("e1",1),episode("e2",2)])
        XCTAssertEqual(catalog.unfiltered(.series).all.items.count,2)
    }

    func testComposedRuleAndUnknownDuration() throws {
        var history = ViewingHistory(); history.markWatched(id: "a")
        let a = movie("a","Café 2",director: "Agnès"), b = movie("b","Film 10",tmdb: "45")
        let query = CatalogQuery(text: "cafe", genre: "comédie", person: "agnes", minYear: 2020, maxMinutes: 90, watched: .seen)
        let index = CatalogIndex([a,b])
        XCTAssertEqual(try index.matching(kind: .movie, search: query.text, countryCodes: [], query: query, history: history).all.items.map(\.id), ["a"])
        XCTAssertNil(CatalogQuery.minutes("unknown"))
        XCTAssertFalse(CatalogQuery(minMinutes: 91, maxMinutes: 90).isValid)
    }

    func testLocalStoreMigratesOnceAndRejectsBrokenDocumentWithoutReplacingIt() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let defaults = try XCTUnwrap(UserDefaults(suiteName: isolatedPreferences()))
        defaults.set(["old"], forKey: "favorites")
        try store.captureLegacy(defaults, keys: ["favorites"])
        defaults.set(["new"], forKey: "favorites"); try store.captureLegacy(defaults, keys: ["favorites"])
        let original = try Data(contentsOf: root.appendingPathComponent("principal-before-migration.plist"))
        XCTAssertEqual((try PropertyListSerialization.propertyList(from: original, format: nil) as? [String:[String]])?["favorites"], ["old"])
        let initial = try store.load()
        var invalid = initial; invalid.profiles = []
        XCTAssertThrowsError(try store.save(invalid))
        XCTAssertEqual(try store.load(), initial)
        let invalidFile = Data("invalid".utf8)
        let file = root.appendingPathComponent("profiles.json"); try invalidFile.write(to: file)
        XCTAssertThrowsError(try store.load()); XCTAssertEqual(try Data(contentsOf: file),invalidFile)
        let prefs = try JSONDecoder().decode(PersonalPreferences.self, from: Data(#"{"hideSpoilers":true}"#.utf8))
        XCTAssertTrue(prefs.hideSpoilers); XCTAssertEqual(prefs.homeSections, PersonalPreferences.sections)
    }

    func testWorkReferencesAreDurableAtomicAndScopedToExactProfileID() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let id = String(repeating: "A", count: 256)
        try store.saveWorkReferences(.init(keys: ["old": "work"], anchors: ["work": "old"]), for: id)
        let restored = try XCTUnwrap(PersonalLibraryStore(directory: root).workReferences(for: id))
        XCTAssertEqual(restored.keys["old"], "work")
        XCTAssertEqual(restored.anchors["work"], "old")
        XCTAssertNil(try store.workReferences(for: id.lowercased()))
        XCTAssertThrowsError(try store.saveWorkReferences(.init(), for: "../bad"))
        try store.removeWorkReferences(for: id)
        XCTAssertNil(try store.workReferences(for: id))
    }

    /// A television keeps the library in its preferences, the only lasting
    /// storage tvOS gives an application (0.9.66 could not open on an Apple
    /// TV, David, 13/12): the same rules, and not one file written.
    func testPreferencesKeepTheLibraryLikeFilesWithoutWritingAnyFile() throws {
        let preferences = try XCTUnwrap(UserDefaults(suiteName: isolatedPreferences()))
        let store = PersonalLibraryStore(preferences: preferences)
        let legacy = try XCTUnwrap(UserDefaults(suiteName: isolatedPreferences()))
        legacy.set(["old"], forKey: "favorites")
        try store.captureLegacy(legacy, keys: ["favorites"])
        legacy.set(["new"], forKey: "favorites"); try store.captureLegacy(legacy, keys: ["favorites"])
        let captured = try store.contents(of: store.directory.appendingPathComponent("principal-before-migration.plist"))
        XCTAssertEqual((try PropertyListSerialization.propertyList(from: captured, format: nil) as? [String: [String]])?["favorites"], ["old"])

        let initial = try store.load()
        XCTAssertEqual(try PersonalLibraryStore(preferences: preferences).load(), initial)
        var invalid = initial; invalid.profiles = []
        XCTAssertThrowsError(try store.save(invalid))
        XCTAssertEqual(try store.load(), initial)
        preferences.set(Data("invalid".utf8), forKey: "dockiptv.library/profiles.json")
        XCTAssertThrowsError(try store.load())
        XCTAssertEqual(preferences.data(forKey: "dockiptv.library/profiles.json"), Data("invalid".utf8))
        preferences.set("not data", forKey: "dockiptv.library/profiles.json")
        XCTAssertThrowsError(try store.load())

        let id = String(repeating: "A", count: 256)
        try store.saveWorkReferences(.init(keys: ["old": "work"], anchors: ["work": "old"]), for: id)
        let restored = try XCTUnwrap(PersonalLibraryStore(preferences: preferences).workReferences(for: id))
        XCTAssertEqual(restored.keys["old"], "work")
        XCTAssertEqual(restored.anchors["work"], "old")
        XCTAssertNil(try store.workReferences(for: id.lowercased()))
        XCTAssertThrowsError(try store.saveWorkReferences(.init(), for: "../bad"))
        try store.removeWorkReferences(for: id)
        XCTAssertNil(try store.workReferences(for: id))

        #if canImport(CommonCrypto)
        XCTAssertFalse(store.hasParentLock)
        let now = Date()
        try store.createParentLock(pin: "1742")
        XCTAssertTrue(PersonalLibraryStore(preferences: preferences).hasParentLock)
        for _ in 0..<3 { XCTAssertThrowsError(try store.verify(pin: "0000", now: now)) }
        let reopened = PersonalLibraryStore(preferences: preferences)
        XCTAssertThrowsError(try reopened.verify(pin: "1742", now: now.addingTimeInterval(2)))
        XCTAssertNoThrow(try reopened.verify(pin: "1742", now: now.addingTimeInterval(31)))
        #endif
        XCTAssertFalse(FileManager.default.fileExists(atPath: store.directory.path))
    }

    /// tvOS stops an application whose domain of preferences passes 1 MiB
    /// (13/12): the library compresses what it keeps there, and refuses what
    /// would still not fit, keeping what it had.
    func testPreferencesRefuseWhatWouldStopATelevisionAndKeepWhatTheyHad() throws {
        let preferences = try XCTUnwrap(UserDefaults(suiteName: isolatedPreferences()))
        let store = PersonalLibraryStore(preferences: preferences)
        let kept = try store.load()
        #if canImport(Darwin)
        // 20 000 versions of one source: more than 1 MB of JSON, a fraction once compressed.
        let source = UUID().uuidString
        var keys: [String: String] = [:]
        for n in 0..<20_000 { keys["\(source):movie:\(n)"] = "work:\(n % 5000)" }
        XCTAssertGreaterThan(try JSONEncoder().encode(PersonalLibraryStore.WorkReferences(keys: keys, anchors: [:])).count, 1_000_000)
        try store.saveWorkReferences(.init(keys: keys, anchors: [:]), for: "principal")
        XCTAssertEqual(try store.workReferences(for: "principal")?.keys, keys)
        #endif
        var random: [String: String] = [:]
        for _ in 0..<40_000 { random[UUID().uuidString] = UUID().uuidString }
        XCTAssertThrowsError(try store.saveWorkReferences(.init(keys: random, anchors: [:]), for: "child")) { error in
            XCTAssertTrue((error as? PersonalLibraryError)?.errorDescription?.contains("Apple TV") == true, "\(error)")
        }
        XCTAssertNil(try store.workReferences(for: "child"))
        XCTAssertEqual(try store.load(), kept)
    }

    #if canImport(CommonCrypto)
    func testParentLockPersistsCooldownBetweenInstances() throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = PersonalLibraryStore(directory: root)
        let now = Date()
        try store.createParentLock(pin: "1742")
        for _ in 0..<3 { XCTAssertThrowsError(try store.verify(pin: "0000",now: now)) }
        let reopened = PersonalLibraryStore(directory: root)
        XCTAssertThrowsError(try reopened.verify(pin: "1742",now: now.addingTimeInterval(2)))
        XCTAssertNoThrow(try reopened.verify(pin: "1742",now: now.addingTimeInterval(31)))
    }
    #endif

    func testObservationsKeepBaselineAcrossReopenAndIgnoreAnEmptyRefresh() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let store = CatalogObservationStore(directory: root)
        let a = movie("a","Film HD"), b = movie("b","Film 4K"), other = movie("c","Suite",tmdb: "52")
        let first = try await store.record(index: CatalogIndex([a]), source: source)
        XCTAssertNil(first)
        let versionsOnly = try await store.record(index: CatalogIndex([a,b]), source: source)
        XCTAssertNil(versionsOnly)
        _ = try await store.record(index: CatalogIndex([]), source: source)
        let reopened = CatalogObservationStore(directory: root)
        let report = try await reopened.record(index: CatalogIndex([b,other]), source: source)
        XCTAssertEqual(report?.addedIDs.count,1)
        XCTAssertEqual(report?.removedIDs.count,0)

        // A launch reads the report alone, hundreds of times lighter than the
        // inventory; read, it does not come back with the next list.
        let inventory = try XCTUnwrap(inventories(root).first)
        XCTAssertEqual(try inventories(root).count, 1)
        let kept = try Data(contentsOf: inventory)
        try FileManager.default.removeItem(at: inventory)
        let launched = CatalogObservationStore(directory: root)
        let told = try await launched.changes(for: source)
        XCTAssertEqual(told, report)
        try kept.write(to: inventory)
        try await launched.acknowledge(source, observedAt: report?.observedAt)
        let read = try await launched.changes(for: source)
        XCTAssertNil(read)
        let same = try await launched.record(index: CatalogIndex([b,other]), source: source, at: Date().addingTimeInterval(1))
        XCTAssertNil(same)
    }

    private func inventories(_ root: URL) throws -> [URL] {
        try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil).filter { !$0.lastPathComponent.hasSuffix(".report.json") }
    }

    /// The device is full, or the application stops, between the inventory and
    /// its report: that reading counts for nothing, and what it found is told
    /// once, by the next one.
    func testAReadingThatWasCutShortIsToldOnce() async throws {
        try await checkInterruptedReading(immutableReport: false)
        #if canImport(Darwin)
        // Also cover a readable report that cannot be replaced on Apple platforms.
        try await checkInterruptedReading(immutableReport: true)
        #endif
    }

    private func checkInterruptedReading(immutableReport: Bool) async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let a = movie("a","Un",tmdb: "1"), b = movie("b","Deux",tmdb: "2"), now = Date()
        _ = try await CatalogObservationStore(directory: root).record(index: CatalogIndex([a]), source: source, at: now)
        let file = root.appendingPathComponent(source.uuidString + ".report.json")
        let before = try Data(contentsOf: file)
        let manager = FileManager.default
        let saved: URL
        if immutableReport {
            try manager.setAttributes([.immutable: true], ofItemAtPath: file.path)
            saved = file
        } else {
            // Linux Foundation cannot mark a file immutable. A non-empty directory
            // blocks the atomic rename while leaving inventory writes possible.
            try manager.removeItem(at: file)
            try manager.createDirectory(at: file, withIntermediateDirectories: false)
            saved = file.appendingPathComponent("previous")
            try before.write(to: saved)
        }
        defer {
            if immutableReport { try? manager.setAttributes([.immutable: false], ofItemAtPath: file.path) }
        }
        let store = CatalogObservationStore(directory: root)
        struct Held: Decodable { let ids: Set<String> }
        struct Named: Decodable { let inventory: String }
        let former = try XCTUnwrap(inventories(root).first), standing = try Data(contentsOf: former)
        do { _ = try await store.record(index: CatalogIndex([a, b]), source: source, at: now.addingTimeInterval(10)); XCTFail("The report was written.") } catch {}
        // The inventory came first, beside the one that the report still names.
        let both = try inventories(root), another = try XCTUnwrap(both.first { $0.lastPathComponent != former.lastPathComponent })
        XCTAssertEqual(both.count, 2); XCTAssertEqual(try Data(contentsOf: former), standing)
        XCTAssertEqual(try JSONDecoder().decode(Held.self, from: standing).ids.count, 1)
        XCTAssertEqual(try JSONDecoder().decode(Held.self, from: Data(contentsOf: another)).ids.count, 2)
        XCTAssertEqual(try Data(contentsOf: saved), before)
        XCTAssertEqual(try JSONDecoder().decode(Named.self, from: before).inventory, former.lastPathComponent)
        if immutableReport {
            try manager.setAttributes([.immutable: false], ofItemAtPath: file.path)
        } else {
            try manager.removeItem(at: file)
            try before.write(to: file)
        }
        let next = CatalogObservationStore(directory: root)
        let quiet = try await next.changes(for: source)
        XCTAssertNil(quiet)
        let report = try await next.record(index: CatalogIndex([a, b]), source: source, at: now.addingTimeInterval(20))
        XCTAssertEqual(report?.addedIDs.count, 1)
        try await next.acknowledge(source, observedAt: report?.observedAt)
        let again = try await next.record(index: CatalogIndex([a, b]), source: source, at: now.addingTimeInterval(30))
        XCTAssertNil(again)
        XCTAssertEqual(try inventories(root).count, 1)
    }

    /// The system takes the report and leaves the inventory: what comes next
    /// is told against it, not taken for a first reading.
    func testAnInventoryAloneStillTellsWhatIsNew() async throws {
        let a = movie("a","Un",tmdb: "1"), b = movie("b","Deux",tmdb: "2"), c = movie("c","Trois",tmdb: "3"), now = Date()
        // After one reading, then after two: each of the two names is tried, in a folder of its own.
        for (turn, readings) in [[[a]], [[a], [a, b]]].enumerated() {
            let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: root) }
            for (n, before) in readings.enumerated() {
                _ = try await CatalogObservationStore(directory: root).record(index: CatalogIndex(before), source: source, at: now.addingTimeInterval(Double(n) * 100 + 10))
            }
            try FileManager.default.removeItem(at: root.appendingPathComponent(source.uuidString + ".report.json"))
            let left = try FileManager.default.contentsOfDirectory(atPath: root.path)
            XCTAssertEqual(left, [source.uuidString + (turn == 0 ? ".a.json" : ".b.json")])
            let next = CatalogObservationStore(directory: root)
            let quiet = try await next.changes(for: source)
            XCTAssertNil(quiet)
            let report = try await next.record(index: CatalogIndex(readings[readings.count - 1] + [c]), source: source, at: now.addingTimeInterval(1_000))
            XCTAssertEqual(report?.addedIDs.count, 1, "\(turn)"); XCTAssertEqual(report?.removedIDs.count, 0)
        }
    }

    /// 0.9.70 kept the report among the identifiers: it is found there, once.
    func testAReportOfAnEarlierVersionIsStillTold() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        struct Before: Codable { var ids: Set<String>, date: Date, changes: PersonalCatalogueChanges? }
        let changes = PersonalCatalogueChanges.compare(sourceID: source.uuidString, previous: ["a"], current: ["a", "b"], now: Date(timeIntervalSince1970: 1_000))
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let file = root.appendingPathComponent(source.uuidString + ".json")
        try JSONEncoder().encode(Before(ids: ["a", "b"], date: Date(timeIntervalSince1970: 1_000), changes: changes)).write(to: file)
        let first = try await CatalogObservationStore(directory: root).changes(for: source)
        XCTAssertEqual(first, changes)
        // Its copy among the identifiers is gone: read, it does not come back
        // when the system takes the report alone.
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
        let store = CatalogObservationStore(directory: root)
        let second = try await store.changes(for: source)
        XCTAssertEqual(second, changes)
        // Stopped before it let the former file go: that is done at the next launch.
        try JSONEncoder().encode(Before(ids: ["a", "b"], date: Date(timeIntervalSince1970: 1_000), changes: changes)).write(to: file)
        _ = try await CatalogObservationStore(directory: root).changes(for: source)
        XCTAssertFalse(FileManager.default.fileExists(atPath: file.path))
        try await store.acknowledge(source, observedAt: changes.observedAt)
        try FileManager.default.removeItem(at: root.appendingPathComponent(source.uuidString + ".report.json"))
        let third = try await CatalogObservationStore(directory: root).changes(for: source)
        XCTAssertNil(third)
    }
}
