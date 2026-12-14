import XCTest
@testable import FluxIPTVCore

/// The titles of a list are read at each launch without asking the system for
/// each of them: whatever is read that way must say what the system says.
final class PlainTextTests: XCTestCase {
    private struct Dice: RandomNumberGenerator {
        var state: UInt64
        mutating func next() -> UInt64 { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return state }
    }
    private let pieces = ["Dune", "MÉTROPOLE", "Été", "L’Affaire", "L'Été", "œuvre", "Œdipe", "ß", "Straße", "İstanbul", "ı", "ŉ", "Ǆ", "ǅ", "Ĳ", "naïve",
        "Johnny English", "ENGLISH", "English", "french", "FRENCH", "4K", "UHD", "HDR10", "2160p", "1080p", "VF", "VOSTFR", "multi", "MULTi", "version longue",
        "La Longue Marche", "Version", "LONGUE", "Extended", "Remastered", "IMAX", "uncut", "Director's cut", "2021", "1917", "2049", "1800", "(2021)", "(1999 VF)",
        "[VF]", "[4K]", "(US)", "(2021-05)", "()", "[]", "(", ")", "[", "]", "( 2020 )", "(2020)(VF)", "[MULTI] ", "-", "–", "—", "|", ":", "_", "__", "- -", "FR -",
        "FR |", "|FR|", "4K-FR -", "EN –", "VOSTFR —", "AR:", "[FR]", "日本", "アニメ", "ｆｕｌｌ", "Москва", "Ёлка", "Ελλάδα", "ΣΑΣ", "ς", "العربية", "עברית", "🎬",
        "👨‍👩‍👧", "e\u{301}te\u{301}", "\u{301}", "\u{A0}", "\u{200B}", "\u{AD}", "\u{2028}", "\r\n", "\r", "\t", "\n", "\u{B}", "\u{85}", "\u{0}", "\u{7F}", "²", "½",
        "№", "ª", "«Titre»", "¿Qué?", "…", "“Mot”", "•", "™", "×", "`", "^", "~", "¨", "´", "007", "S01", "x264", "web-dl", "h.264", "ﬁ", "ſ", "K", "Å", "ệ", "ǳ", "🇫🇷",
        "FR \u{301}- X", "FR -\u{301} X", "FR - \u{301}X"]

    private func titles(_ count: Int) -> [String] {
        var dice = Dice(state: 20_261_214)
        let joins = ["", " ", " ", " ", " ", "  ", " - ", " | ", ".", "_", "-", " : "]
        return (0..<count).map { number in
            var title = ""
            for _ in 0..<Int.random(in: 1...6, using: &dice) { title += pieces.randomElement(using: &dice)! + joins.randomElement(using: &dice)! }
            return number % 7 == 0 ? title.uppercased() : number % 11 == 0 ? title.lowercased() : title
        }
    }

    func testEachLetterFoldsAsTheSystemFoldsIt() throws {
        let scalars = (UInt32(0x20)...0x2FF).compactMap(Unicode.Scalar.init) + (UInt32(0x2010)...0x2040).compactMap(Unicode.Scalar.init)
        for scalar in scalars {
            for text in [String(Character(scalar)), "a\(Character(scalar))b", "é\(Character(scalar)) \(Character(scalar))É"] {
                XCTAssertEqual(PlainText.folded(text), PlainText.system(text), "U+\(String(scalar.value, radix: 16))")
                XCTAssertEqual(String(decoding: CatalogSearch.fold(text), as: UTF8.self), CatalogSearch.systemFold(text), "U+\(String(scalar.value, radix: 16))")
            }
        }
    }

    func testTitlesReadByteByByteSayWhatTheLongWaySays() {
        var short = 0
        for title in titles(40_000) {
            let long = CatalogVersions.title(of: title)
            if let quick = CatalogVersions.plainTitle(title) {
                short += 1
                XCTAssertEqual(quick.name, long.name, title.debugDescription)
                XCTAssertEqual(quick.year, long.year, title.debugDescription)
            }
            XCTAssertEqual(MediaLanguage.titleLabel(of: title), MediaLanguage.slowTitleLabel(of: title), title.debugDescription)
            XCTAssertEqual(PlainText.folded(title), PlainText.system(title), title.debugDescription)
            XCTAssertEqual(String(decoding: CatalogSearch.fold(title), as: UTF8.self), CatalogSearch.systemFold(title), title.debugDescription)
        }
        XCTAssertGreaterThan(short, 8_000)
    }

    /// The titles that lists are made of take the short way: without it a
    /// launch on an Apple TV HD waits for seconds.
    func testUsualTitlesTakeTheShortWay() throws {
        for (title, name, year) in [("FR - Dune (2021)", "dune", 2021), ("4K-FR - L’Été meurtrier (1983)", "4k-fr - l’ete meurtrier", 1983),
                                    ("VF | Amélie Poulain [MULTI] (2001 VF) 1080p", "amelie poulain", 2001), ("Œdipe Roi", "œdipe roi", nil),
                                    ("Les Bronzés font du ski - 4K", "les bronzes font du ski", nil)] as [(String, String, Int?)] {
            let read = try XCTUnwrap(CatalogVersions.plainTitle(title), title)
            XCTAssertEqual(read.name, CatalogVersions.title(of: title).name)
            XCTAssertEqual(read.name, name)
            XCTAssertEqual(read.year, year)
        }
    }
}
