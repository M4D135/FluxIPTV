import XCTest
@testable import FluxIPTVCore

final class CatalogIndexTests: XCTestCase {
    private let source = UUID()
    private func item(_ i: Int, kind: IPTVMediaKind = .movie, group: String = "France", name: String? = nil) -> IPTVItem {
        IPTVItem(id:"\(kind.rawValue)-\(i)",sourceID:source,name:name ?? "Film \(i)",group:group,logoURL:nil,kind:kind,directURL:nil,xtreamStreamID:String(i),fileExtension:"mp4")
    }
    func testMissingKindsCanBeSearchedAndSortedWithoutAnIndex() throws {
        for index in [CatalogIndex(), CatalogIndex([item(1,kind:.live)])] {
            for term in ["", "e", "paris"] {
                XCTAssertEqual(try index.count(kind:.movie, search:term),0)
                let empty = try index.matching(kind:.movie,search:term,order:.name)
                XCTAssertTrue(empty.all.items.isEmpty)
                XCTAssertTrue(empty.groups.isEmpty)
                XCTAssertTrue(try index.matching(kind:.series,search:term,countryCodes:["fr"]).all.items.isEmpty)
            }
        }
    }

    func testBroadSearchSharesTheProviderListButRespectsSubsetsAndOrdering() throws {
        let movies = (0..<300).map { item($0, group: "Cinéma \($0 % 7)", name: "Jour \($0)") }
        let index = CatalogIndex(movies + [item(301, kind: .live)])
        let base = index.unfiltered(.movie)
        for term in [" CINÉ ", "j", "ou", "jour"] {
            let all = try index.matching(kind: .movie, search: term)
            XCTAssertEqual(all.revision, base.revision)
            XCTAssertEqual(try index.count(kind: .movie, search: term), movies.count)
            XCTAssertEqual(all.slice(group: "Cinéma 0").items, base.slice(group: "Cinéma 0").items)
            let subset = try index.matching(kind: .movie, search: term, membership: ["movie-8"])
            XCTAssertEqual(subset.all.items, [movies[8]])
        }
        let ordered = try index.matching(kind: .movie, search: "cinema", countryCodes: [], sequence: ["movie-5", "movie-2"])
        XCTAssertEqual(Array(ordered.all.items.prefix(3)).map(\.id), ["movie-5", "movie-2", "movie-0"])
        for term in ["ma 1", "99", "2", "jour 20", "inconnu"] {
            let expected = movies.filter { $0.group.contains(term) || $0.name.lowercased().contains(term) }
            XCTAssertEqual(try index.count(kind: .movie, search: term), expected.count)
            XCTAssertEqual(try index.matching(kind: .movie, search: term).all.items.map(\.id), expected.map(\.id))
        }
    }
    func testKindGroupSearchAndFavorites() throws {
        let one = item(1,name:"Été à Paris"), two = item(2,group:"Québec",name:"Automne"), live = item(3,kind:.live)
        let index = CatalogIndex([one,two,live,one])
        XCTAssertEqual(index.items.count,3)
        XCTAssertEqual(index.unfiltered(.movie).all.items.map(\.id),[one.id,two.id])
        XCTAssertEqual(index.unfiltered(.movie).slice(group:"Québec").items,[two])
        XCTAssertEqual(try index.matching(kind:.movie,search:"ete").all.items,[one])
        XCTAssertEqual(try index.matching(kind:.movie,search:"quebec").all.items,[two])
        XCTAssertEqual(try index.matching(kind:.movie,search:"",membership:[live.id,two.id]).all.items,[two])
        XCTAssertTrue(try index.matching(kind:.movie,search:"inexistant").all.items.isEmpty)
        XCTAssertEqual(index.item(id:live.id),live)
    }
    /// Lot P3 (mission 0.9.64) : what the screen reconciles after a list is
    /// replaced — the presence of each kind — is answered by the counts the
    /// index built at installation, never by a scan of the whole list on the
    /// main thread. The counts must say exactly what a scan says.
    func testTheKindCountsOfTheIndexSayWhatAScanOfTheListSays() {
        let items = [item(1, kind: .live), item(2, kind: .movie), item(3, kind: .movie), item(4, kind: .series)]
        let index = CatalogIndex(items)
        let counts = index.totals()
        for kind in IPTVMediaKind.allCases {
            XCTAssertEqual(counts[kind.rawValue, default: 0], items.filter { $0.kind == kind }.count, "\(kind.rawValue)")
        }
        XCTAssertEqual(IPTVMediaKind.allCases.first(where: { counts[$0.rawValue, default: 0] > 0 }),
                       IPTVMediaKind.allCases.first(where: { kind in items.contains { $0.kind == kind } }))
        // A kind absent of the list counts zero, as its scan finds nothing.
        let moviesOnly = CatalogIndex([item(1), item(2)])
        let only = moviesOnly.totals()
        XCTAssertEqual(only["live", default: 0], 0)
        XCTAssertEqual(only["series", default: 0], 0)
        XCTAssertEqual(IPTVMediaKind.allCases.first(where: { only[$0.rawValue, default: 0] > 0 }), .movie)
    }
    func testUnlimitedPageSizeAndExtremePageNumbersAreClamped() {
        let slice = CatalogSlice([item(0), item(1)])
        XCTAssertEqual(slice.pageCount(size: .max), 1)
        XCTAssertEqual(slice.window(page: .max, size: .max).map(\.id), ["movie-0", "movie-1"])
        XCTAssertEqual(slice.window(page: .min, size: .min).map(\.id), ["movie-0"])
        XCTAssertTrue(CatalogSlice().window(page: .max, size: .max).isEmpty)
    }

    func testPagingAndHistoryKeepOrder() {
        let slice = CatalogSlice((0..<145).map { item($0) })
        XCTAssertEqual(slice.pageCount(size:64),3)
        XCTAssertEqual(slice.window(page:2,size:64).count,17)
        XCTAssertEqual(slice.window(page:999,size:64).last?.id,"movie-144")
        XCTAssertEqual(slice.page(for:"movie-64",size:64),1)
        XCTAssertEqual(slice.retaining(ids:["movie-144","movie-3","movie-60","missing"]).items.map(\.id),["movie-3","movie-60","movie-144"])
        XCTAssertTrue(CatalogSlice().window(page:100,size:64).isEmpty)
    }
    func testContiguousCategoryAtAnOffsetAndSparseSelectionKeepCatalogueIDs() throws {
        let channel = item(0, kind: .live)
        let films = (0..<9).map { item($0, group: $0 < 3 ? "Avant" : "Après") }
        let index = CatalogIndex([channel] + films)
        let category = index.unfiltered(.movie).slice(group: "Après")
        XCTAssertEqual(category.window(page: 1, size: 2).map(\.id), [films[5].id, films[6].id])
        XCTAssertEqual(category.index(of: films[3].id), 0)
        XCTAssertNil(category.index(of: films[2].id))
        let retained = category.retaining(ids: [films[3].id, films[5].id, films[6].id])
        XCTAssertNil(retained.index(of: films[4].id))
        XCTAssertEqual(retained.adjacent(to: films[3].id, offset: 1)?.id, films[5].id)
        let matching = try index.matching(kind: .movie, search: "après").all
        XCTAssertEqual(matching.items.map(\.id), Array(films[3...].map(\.id)))
        XCTAssertNil(matching.index(of: channel.id))
    }
    func testVirtualGridMatchesOldFocusAlgorithm() {
        let slice = CatalogSlice((0..<23).map { item($0) })
        let prefix = [["header-a","header-b"],["filter"],[]]
        let ids = slice.items.map(\.id)
        for columns in [1,2,5,23] {
            let rows = prefix + stride(from:0,to:ids.count,by:columns).map { Array(ids[$0..<min($0+columns,ids.count)]) }
            for id in ids + prefix.flatMap({$0}) + ["missing"] {
                for direction in [RemoteAction.up,.down,.left,.right,.select] {
                    XCTAssertEqual(slice.move(from:id,action:direction,prefix:prefix,columns:columns),RemoteNavigation.move(from:id,action:direction,rows:rows),"\(id) \(direction) \(columns)")
                }
            }
        }
    }
    func testSixtyThousandTitlesRemainAddressableAcrossPages() throws {
        let indexStart = Date()
        let index = CatalogIndex((0..<60_000).map { item($0,group:"Rayon \($0 % 120)") })
        let slice = index.unfiltered(.movie).all
        let indexingMS = Date().timeIntervalSince(indexStart)*1000
        XCTAssertEqual(slice.items.count,60_000)
        XCTAssertEqual(slice.pageCount(size:64),938)
        XCTAssertEqual(slice.window(page:937,size:64).count,32)
        XCTAssertEqual(slice.move(from:"movie-63",action:.right,prefix:[],columns:slice.items.count),"movie-64")
        let start = Date()
        var id: String? = "movie-0"
        for _ in 0..<59_999 { id=slice.move(from:id,action:.right,prefix:[["header"]],columns:slice.items.count) }
        let elapsedMS=Date().timeIntervalSince(start)*1000
        XCTAssertEqual(id,"movie-59999")
        XCTAssertEqual(slice.page(for:id!,size:64),937)
        print(String(format:"CATALOG BENCH (Linux XCTest, debug): 60000 titres indexés en %.2f ms (génération incluse), 59999 déplacements en %.2f ms",indexingMS,elapsedMS))
    }
    /// The indexed search (lot P2, mission 0.9.64) must find exactly what the
    /// folded search found over the whole catalogue: one byte, a pair no name
    /// holds, a query its categories hold, accents and capitals alike.
    func testTheIndexedSearchFindsWhatTheFoldedSearchFinds() throws {
        var seed: UInt64 = 0x5EED
        func next() -> UInt64 { seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407; return seed >> 33 }
        let words = ["été", "au", "printemps", "film", "le", "nuit", "des", "choses", "qui", "viennent", "après", "la", "pluie", "zz"]
        var items: [IPTVItem] = []
        for i in 0..<4_000 {
            let name = (0..<3).map { _ in words[Int(next()) % words.count] }.joined(separator: " ")
            items.append(item(i, group: "Rayon \((i % 7) + 1)", name: name))
        }
        let index = CatalogIndex(items)
        let queries = ["", "e", "n", "z", "zz", "le", "nuit", "printemps", "été", "ETÉ", "rayon", "Rayon 3",
                       "la pluie", "choses qui", "pluiezz", "  ", "Au", "a ", " qui ", "zzz", "é"]
        for query in queries {
            let found = try index.matching(kind: .movie, search: query).all.items.map(\.id)
            let expected = items.filter {
                CatalogSearch.matches($0.name, term: query) || CatalogSearch.matches($0.group, term: query)
            }.map(\.id)
            XCTAssertEqual(found, expected, "requête « \(query) »")
        }
    }
}

extension CatalogIndexTests {
    func testCompleteCatalogScopeNeverMeansHistoryOrPreset() {
        XCTAssertTrue(CatalogScope.isAll(group:nil,search:"  ",presetID:nil,resumeOnly:false))
        XCTAssertFalse(CatalogScope.isAll(group:nil,search:"",presetID:nil,resumeOnly:true))
        XCTAssertFalse(CatalogScope.isAll(group:nil,search:"",presetID:"favorite",resumeOnly:false))
        XCTAssertFalse(CatalogScope.isAll(group:"France",search:"",presetID:nil,resumeOnly:false))
        XCTAssertFalse(CatalogScope.isAll(group:nil,search:"Aladdin",presetID:nil,resumeOnly:false))
        let full=CatalogSlice((0..<150).map{item($0)})
        let history=full.retaining(ids:["movie-12","movie-100"])
        XCTAssertEqual(history.items.count,2)
        XCTAssertEqual(full.items.count,150)
        XCTAssertEqual(full.window(page:0,size:60).count,60)
        XCTAssertEqual(full.window(page:2,size:60).count,30)
    }
    func testInspectionCrossesGridPagesAndKeepsNeighborsFromSelectedScope() {
        let full=CatalogSlice((0..<150).map{item($0)})
        let selected=full.items[59]
        let opened=full.inspection(containing:selected,fallback:CatalogSlice())
        XCTAssertEqual(opened.adjacent(to:selected.id,offset:-1)?.id,"movie-58")
        XCTAssertEqual(opened.adjacent(to:selected.id,offset:1)?.id,"movie-60")
        XCTAssertEqual(opened.page(for:"movie-60",size:60),1)
        XCTAssertNil(opened.adjacent(to:"movie-0",offset:-1))
        XCTAssertNil(opened.adjacent(to:"movie-149",offset:1))
        XCTAssertNil(opened.adjacent(to:"movie-149",offset:Int.max))
        let filtered=full.retaining(ids:["movie-59","movie-90","movie-140"])
        let filteredOpen=filtered.inspection(containing:selected,fallback:full)
        XCTAssertEqual(filteredOpen.adjacent(to:selected.id,offset:1)?.id,"movie-90")
        XCTAssertEqual(filteredOpen.items.count,3)
        let fallback=CatalogSlice().inspection(containing:selected,fallback:full)
        XCTAssertEqual(fallback.items.count,150)
        let single=CatalogSlice().inspection(containing:selected,fallback:CatalogSlice())
        XCTAssertEqual(single.items,[selected])
    }
}
