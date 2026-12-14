import XCTest
@testable import FluxIPTVCore

final class PackedCatalogTests: XCTestCase {
    private let source = UUID()

    /// Every field, there and not there, short and long.
    private func items(_ count: Int) -> [IPTVItem] {
        let words = ["", "a", "Été à la mer", "« Œuvre » ﷽ 日本 🎬", String(repeating: "Un long résumé, qui tient sur plusieurs lignes. ", count: 9)]
        func word(_ number: Int, _ every: Int) -> String? { number % every == 0 ? nil : words[number % words.count] + "\(number)" }
        return (0..<count).map { n in
            let kind = IPTVMediaKind.allCases[n % 3]
            var details = IPTVDetails()
            if n % 4 != 0 {
                details = IPTVDetails(synopsis: word(n, 3), year: word(n, 5), duration: word(n, 7), rating: n % 2 == 0 ? "7.\(n % 10)" : nil, genre: word(n % 6, 4),
                                      cast: word(n, 11), director: word(n, 13), trailerURL: n % 5 == 0 ? URL(string: "https://example.org/b/\(n)") : nil,
                                      originalTitle: word(n, 9), tmdbID: n % 3 == 0 ? "\(n)" : nil)
            }
            return IPTVItem(id: "\(source.uuidString):\(kind.rawValue):\(n)", sourceID: n % 50 == 49 ? UUID(uuidString: "00000000-0000-0000-0000-00000000000A")! : source,
                            name: word(n, 1_000_003) ?? "", group: "Catégorie \(n % 7)",
                            logoURL: n % 3 == 0 ? nil : URL(string: "https://example.org/images/\(n % 11)/\(n).jpg"), kind: kind,
                            directURL: n % 5 == 0 ? URL(string: "http://example.org/live/\(n).ts") : nil, xtreamStreamID: n % 6 == 0 ? nil : "\(n * 37)",
                            fileExtension: n % 4 == 0 ? "mkv" : nil, isSeriesCollection: kind == .series && n % 2 == 0,
                            backdropURL: n % 8 == 0 ? URL(string: "https://example.org/fonds/\(n)") : nil, details: details,
                            seasonNumber: n % 10 == 0 ? n - 20 : nil, episodeNumber: n % 10 == 0 ? n : nil, epgChannelID: n % 2 == 0 ? "chaine.\(n)" : nil,
                            channelNumber: n, catchupDays: n % 100, addedOn: n * 31 % 70_000,
                            catchup: n % 9 == 0 ? IPTVCatchup(kind: n % 2 == 0 ? .xtream : .template, days: n % 4, mode: "default", template: "{utc}", correctionSeconds: -3600) : nil)
        }
    }

    func testAListIsReadBackAsItWas() throws {
        let list = PackedCatalog(build: "114", fetched: Date(), guide: "http://example.org/guide?a=é", items: items(3_000))
        let data = list.packed()
        XCTAssertEqual(PackedCatalog(data), list)
        // What is read in the middle of other bytes does not count on its place.
        XCTAssertEqual(PackedCatalog((Data([1, 2, 3]) + data).dropFirst(3)), list)
        XCTAssertLessThan(data.count, try JSONEncoder().encode(list.items).count)
        let none = PackedCatalog(build: "", fetched: .distantPast, guide: nil, items: [])
        XCTAssertEqual(PackedCatalog(none.packed()), none)
    }

    /// A file that was cut, or altered, is no list, and never stops the application.
    func testWhatIsNotAListIsRefused() {
        let data = PackedCatalog(build: "114", fetched: Date(), guide: nil, items: items(14)).packed()
        for length in 0..<data.count { XCTAssertNil(PackedCatalog(data.prefix(length)), "cut at \(length)") }
        XCTAssertNil(PackedCatalog(data + [0]))
        XCTAssertNil(PackedCatalog(Data("{\"version\":1}".utf8)))
        var other = data
        other[4] = 3
        XCTAssertNil(PackedCatalog(other))
        for place in data.indices {
            for value in [UInt8(0), 0x7F, 0x80, 0xFF] {
                var altered = data
                altered[place] = value
                _ = PackedCatalog(altered)
            }
        }
    }
}
