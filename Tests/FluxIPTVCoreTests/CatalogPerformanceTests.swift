import XCTest
import Foundation
@testable import FluxIPTVCore

/// Measurements at the scale of David's kept list (lot P2, mission 0.9.64):
/// his Apple TV HD is 15 to 20 times slower than this Mac, and anything that
/// costs more than 5 ms here per press of the remote is a jolt there. The
/// lists come from `claude-qa/release-0.9.64/perf-apple/generer_liste.py`
/// (fake Xtream answers, nothing real); the test is skipped unless
/// FLUX_PERF_LISTE names the directory of those files, so the swift gate
/// never waits on a 45 Mo list. Every measurement prints a `PERF|` line.
final class CatalogPerformanceTests: XCTestCase {
    private let source = UUID()

    private func directory() throws -> URL {
        let path = ProcessInfo.processInfo.environment["FLUX_PERF_LISTE"] ?? ""
        try XCTSkipIf(path.isEmpty, "FLUX_PERF_LISTE non défini : liste factice du lot P1 absente")
        let url = URL(fileURLWithPath: path, isDirectory: true)
        var isDirectory: ObjCBool = false
        XCTAssertTrue(FileManager.default.fileExists(atPath: url.path, isDirectory: &isDirectory) && isDirectory.boolValue,
                      "FLUX_PERF_LISTE doit nommer un dossier : \(path)")
        return url
    }

    private func rows(_ name: String, in directory: URL) throws -> [[String: Any]] {
        let data = try Data(contentsOf: directory.appendingPathComponent(name))
        let object = try JSONSerialization.jsonObject(with: data)
        let rows = try XCTUnwrap(object as? [[String: Any]], "\(name) n'est pas une liste de lignes")
        XCTAssertFalse(rows.isEmpty, "\(name) est vide")
        return rows
    }

    /// Mirrors CatalogStore.Stored: the kept list is that shape, sealed.
    private struct Stored: Codable {
        let version: Int
        let build: String
        let fetched: Date
        let guide: String?
        let items: [IPTVItem]
    }

    private func timed(_ label: String, runs: Int, _ body: () throws -> Void) rethrows -> Double {
        var best = Double.greatestFiniteMagnitude
        let clock = ContinuousClock()
        for _ in 0..<max(1, runs) {
            let start = clock.now
            try body()
            let elapsed = (clock.now - start).components
            let milliseconds = Double(elapsed.attoseconds) / 1e15 + Double(elapsed.seconds) * 1000
            best = min(best, milliseconds)
        }
        print("PERF|\(label)|\(String(format: "%.2f", best))")
        return best
    }

    private func perCall(_ label: String, calls: Int, runs: Int = 5, _ body: (Int) throws -> Void) rethrows -> Double {
        var best = Double.greatestFiniteMagnitude
        let clock = ContinuousClock()
        for _ in 0..<max(1, runs) {
            let start = clock.now
            for call in 0..<calls { try body(call) }
            let elapsed = (clock.now - start).components
            let milliseconds = (Double(elapsed.attoseconds) / 1e15 + Double(elapsed.seconds) * 1000) / Double(calls)
            best = min(best, milliseconds)
        }
        print("PERF|\(label)|\(String(format: "%.4f", best))")
        return best
    }

    func testTheKeptListAndTheIndexAtDavidsScale() throws {
        let directory = try self.directory()
        let liveRows = try rows("live-streams.json", in: directory)
        let liveCategories = try rows("live-categories.json", in: directory)
        let movieRows = try rows("vod-streams.json", in: directory)
        let movieCategories = try rows("vod-categories.json", in: directory)
        let seriesRows = try rows("series.json", in: directory)
        let seriesCategories = try rows("series-categories.json", in: directory)

        var live: [IPTVItem] = []
        try timed("decode-live", runs: 3) {
            live = try XCTUnwrap(XtreamClient.decodeItems(liveRows, categories: liveCategories, sourceID: source, kind: .live))
            XCTAssertEqual(live.count, liveRows.count, "chaque ligne doit devenir un titre")
        }
        var movies: [IPTVItem] = []
        var series: [IPTVItem] = []
        try timed("decode-movies", runs: 3) {
            movies = try XCTUnwrap(XtreamClient.decodeItems(movieRows, categories: movieCategories, sourceID: source, kind: .movie))
            XCTAssertEqual(movies.count, movieRows.count)
        }
        try timed("decode-series", runs: 3) {
            series = try XCTUnwrap(XtreamClient.decodeItems(seriesRows, categories: seriesCategories, sourceID: source, kind: .series))
            XCTAssertEqual(series.count, seriesRows.count)
        }
        XCTAssertFalse(live.isEmpty)
        XCTAssertFalse(movies.isEmpty)
        XCTAssertFalse(series.isEmpty)

        // The kept list: the shape CatalogStore seals, the three kinds of the
        // source together. Its size is what the 45 to 50 Mo of David's file
        // say about the list.
        let stored = Stored(version: 1, build: "0.9.64", fetched: Date(timeIntervalSince1970: 1_765_000_000),
                            guide: nil, items: live + movies + series)
        try timed("stored-encode", runs: 3) {
            _ = try JSONEncoder().encode(stored)
        }
        let data = try JSONEncoder().encode(stored)
        print("PERF|stored-size-mo|\(String(format: "%.1f", Double(data.count) / 1e6))")
        var decoded: [IPTVItem] = []
        try timed("stored-decode", runs: 3) {
            decoded = try XCTUnwrap(try JSONDecoder().decode(Stored.self, from: data).items)
            XCTAssertEqual(decoded.count, stored.items.count)
        }

        try timed("catalog-index-init", runs: 2) {
            _ = CatalogIndex(decoded)
        }
        let catalogue = CatalogIndex(decoded)
        XCTAssertEqual(catalogue.items.count, stored.items.count)
        XCTAssertEqual(catalogue.totals()["movie"], movies.count)

        // What installCatalog asked of the main thread before lot P3 (mission
        // 0.9.64), kept as the reference: the kind scans of reconcileCatalog,
        // a kind present and a kind absent, over every kept title.
        try perCall("reconcile-scan-avant", calls: 10) { _ in
            XCTAssertTrue(decoded.contains { $0.kind == .series })
            XCTAssertFalse(decoded.contains { $0.kind == .live && $0.name.hasPrefix("zzz-absent") })
        }
        // What it asks now (lot P3): the counts the index built at installation
        // answer the same question, and the first kind present is found.
        try perCall("reconcile-kinds", calls: 10) { _ in
            let counts = catalogue.totals()
            XCTAssertEqual(counts["series"], series.count)
            XCTAssertNotNil(IPTVMediaKind.allCases.first(where: { counts[$0.rawValue, default: 0] > 0 }))
        }

        // Category switch: the sections are built once, the switch is a lookup.
        let movieResults = catalogue.unfiltered(.movie)
        for group in movieResults.groups {
            try perCall("slice-group[\(group)]", calls: 200) { _ in
                XCTAssertFalse(movieResults.slice(group: group).items.isEmpty)
            }
        }

        // A search per keystroke, as the search field calls it.
        guard let title = movies.first?.name else { return }
        let typed = Array(title.prefix(8))
        var typedQuery = ""
        for character in typed {
            typedQuery.append(character)
            let query = typedQuery
            try perCall("matching-typed[\(query.count)]", calls: 5) { _ in
                _ = try catalogue.matching(kind: .movie, search: query)
            }
        }
        try perCall("matching-broad", calls: 5) { _ in
            _ = try catalogue.matching(kind: .movie, search: "e")
        }
        try perCall("matching-rare", calls: 5) { _ in
            _ = try catalogue.matching(kind: .movie, search: "zzqx")
        }
        try perCall("count-search", calls: 5) { _ in
            _ = try catalogue.count(kind: .movie, search: "e")
        }

        // Paging, addressing, moving: what every press of the remote does.
        let slice = movieResults.all
        try perCall("window-page", calls: 200) { call in
            _ = slice.window(page: call % max(1, slice.pageCount(size: 48)), size: 48)
        }
        let ids = slice.items.map(\.id)
        try perCall("index-of", calls: 500) { call in
            XCTAssertNotNil(slice.index(of: ids[call % ids.count]))
        }
        try perCall("adjacent", calls: 200) { call in
            _ = slice.adjacent(to: ids[call % ids.count], offset: 1)
        }
        try perCall("move-grid", calls: 200) { call in
            _ = slice.move(from: ids[call % ids.count], action: [.down, .up, .left, .right][call % 4], prefix: [], columns: 6)
        }

        // Favorites under a language filter: at most 1000 ids kept.
        let favorites = Set(ids.prefix(1000))
        try perCall("retaining-favorites", calls: 20) { _ in
            XCTAssertEqual(slice.retaining(ids: favorites).items.count, favorites.count)
        }
        let french = catalogue.languages(for: .movie).map(\.code)
        XCTAssertFalse(french.isEmpty)
        try perCall("facet-count", calls: 100) { _ in
            _ = catalogue.facetCount(.movie, codes: Set([french[0]]))
        }
        try perCall("includes-language", calls: 200) { call in
            _ = catalogue.includes(movies[call % movies.count], codes: Set([french[0]]))
        }
        try perCall("language-of", calls: 200) { call in
            _ = catalogue.language(of: movies[call % movies.count])
        }
    }
}
