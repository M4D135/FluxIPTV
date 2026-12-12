import Foundation

/// Deterministic local input for comparing two checked-out versions of the catalogue index.
@main struct CatalogSortBenchmark {
    static func main() throws {
        guard CommandLine.arguments.count == 2, let count = Int(CommandLine.arguments[1]),
              [60_000, 165_000].contains(count) else {
            throw BenchmarkError.invalidSize
        }
        let source = UUID(uuidString: "AE306D6D-0EA9-4B9D-B008-26ED09F6D6C8")!
        var items: [IPTVItem] = []
        items.reserveCapacity(count)
        for i in 0..<count {
            let n = (i * 7919) % count
            items.append(IPTVItem(id: "movie-\(n)", sourceID: source, name: "Film \(n)", group: "Rayon \(i % 7)", logoURL: nil,
                                  kind: .movie, directURL: nil, xtreamStreamID: String(n), fileExtension: "mp4"))
        }
        let start = ProcessInfo.processInfo.systemUptime
        let index = CatalogIndex(items)
        let built = ProcessInfo.processInfo.systemUptime
        let sorted = try index.unfiltered(.movie, order: .name).all
        let done = ProcessInfo.processInfo.systemUptime
        print("BENCH", count, "index_ms", (built-start)*1000, "sort_ms", (done-built)*1000, "rows", sorted.items.count)
    }
}

private enum BenchmarkError: Error { case invalidSize }
