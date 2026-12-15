import Foundation

/// How the column of the films and of the series gathers their titles: the
/// categories of the provider, as before, or a fact of each title, its first
/// letter, its year, its genre, its rating or the month it came (David,
/// 15/12/2026: five photographs of the film settings of another application,
/// for their ideas; nothing of it is copied). A title whose fact is unknown
/// stands in a group of its own, at the end, until its provider gives it.
public enum CatalogGrouping: String, CaseIterable, Identifiable, Codable, Sendable {
    case provider, letter, year, genre, rating, added

    public static let storageKey = "fluxiptv.catalog.grouping.v1"
    public static let defaultValue = Self.provider
    /// The group of the titles whose fact is not known.
    public static let unknownKey = "?"
    /// The group of the names that begin with a figure.
    public static let figuresKey = "0–9"
    /// The group of the names that begin with a letter of another alphabet.
    public static let othersKey = "#"

    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .provider: "Catégories du fournisseur"
        case .letter: "Première lettre"
        case .year: "Année de sortie"
        case .genre: "Genre"
        case .rating: "Note"
        case .added: "Date d’ajout"
        }
    }
    /// What the column says above the groups.
    public var heading: String {
        switch self {
        case .provider: "CATÉGORIES"
        case .letter: "DE A À Z"
        case .year: "PAR ANNÉE"
        case .genre: "PAR GENRE"
        case .rating: "PAR NOTE"
        case .added: "PAR DATE D’AJOUT"
        }
    }
    /// The mark of each group in the column.
    public var symbol: String {
        switch self {
        case .provider: "folder"
        case .letter: "textformat"
        case .year: "calendar"
        case .genre: "theatermasks"
        case .rating: "star"
        case .added: "sparkles"
        }
    }
    /// The name of the group of the titles whose fact is unknown.
    public var unknownTitle: String {
        switch self {
        case .provider, .letter: "Autres"
        case .year: "Année inconnue"
        case .genre: "Genre inconnu"
        case .rating: "Sans note"
        case .added: "Date inconnue"
        }
    }
    /// Whether the name of a group is said as it is written: a year, a
    /// letter, a genre of the provider. The months and the unknown group are
    /// written in the language of the interface.
    public func isVerbatim(_ key: String) -> Bool {
        key != Self.unknownKey && self != .added
    }

    // MARK: - The facts of a title

    /// The year a title came out: that of its facts, else the one its name
    /// gives between brackets, « Dune (2021) ».
    public static func year(of facts: String?, name: String) -> Int? {
        if let facts, let year = firstYear(facts) { return year }
        return bracketedYear(name)
    }

    /// The first run of four figures that reads as a year: « 2021-10-22 »,
    /// « 2021 ».
    static func firstYear(_ text: String) -> Int? {
        var value = 0, length = 0
        for byte in text.utf8 {
            if byte &- 48 < 10 {
                if length < 5 { value = value * 10 + Int(byte &- 48) }
                length += 1
                continue
            }
            if length == 4, (1880...2100).contains(value) { return value }
            value = 0; length = 0
        }
        return length == 4 && (1880...2100).contains(value) ? value : nil
    }

    /// The last year a name gives between brackets: « FR - Dune (2021) (US) »,
    /// and « Dune (2021 VF) », where the labels of its file follow it.
    static func bracketedYear(_ name: String) -> Int? {
        var text = name
        return text.withUTF8 { bytes -> Int? in
            guard bytes.count >= 6 else { return nil }
            var found: Int?
            var index = 0
            while index + 5 < bytes.count {
                let open = bytes[index]
                if open == 40 || open == 91 {
                    var value = 0, figures = true
                    for offset in 1...4 {
                        let digit = bytes[index + offset] &- 48
                        guard digit < 10 else { figures = false; break }
                        value = value * 10 + Int(digit)
                    }
                    if figures, (1880...2100).contains(value), closes(bytes, after: index + 5) { found = value }
                }
                index += 1
            }
            return found
        }
    }
    /// Whether the bracket closes at `place`, or after a space and a few
    /// labels of a file, « VF », « MULTI 4K », within sixteen bytes.
    private static func closes(_ bytes: UnsafeBufferPointer<UInt8>, after place: Int) -> Bool {
        guard place < bytes.count else { return false }
        if bytes[place] == 41 || bytes[place] == 93 { return true }
        guard bytes[place] == 32 else { return false }
        var index = place + 1
        while index < min(bytes.count, place + 17) {
            let byte = bytes[index]
            if byte == 41 || byte == 93 { return index > place + 1 }
            // Letters, figures, spaces, « + », « - » and « . » only.
            guard byte &- 65 < 26 || byte &- 97 < 26 || byte &- 48 < 10 || byte == 32 || byte == 43 || byte == 45 || byte == 46 else { return false }
            index += 1
        }
        return false
    }

    /// A rating out of ten, in tenths, to the nearest: « 7.2 », « 7,2 » and
    /// « 72 » are 72, « 7.96 » is 80, which the screens write « 8,0 ».
    /// Nothing for a zero, a word or a rating out of range.
    public static func ratingTenths(_ raw: String?) -> Int? {
        ratingThousandths(raw).map { ($0 + 50) / 100 }
    }

    /// A rating out of ten, in thousandths, for the order of the best rated:
    /// « 7.91 » comes after « 7.99 », which the tenths would tie.
    public static func ratingThousandths(_ raw: String?) -> Int? {
        guard let raw else { return nil }
        var whole = 0, fraction = 0, seenFigure = false, decimals = -1
        for byte in raw.utf8 {
            if byte == 32, !seenFigure { continue }
            if byte &- 48 < 10 {
                seenFigure = true
                if decimals < 0 {
                    guard whole < 1000 else { return nil }
                    whole = whole * 10 + Int(byte &- 48)
                } else {
                    if decimals < 3 { fraction = fraction * 10 + Int(byte &- 48) }
                    decimals += 1
                }
                continue
            }
            if (byte == 46 || byte == 44), seenFigure, decimals < 0 { decimals = 0; continue }
            break
        }
        guard seenFigure else { return nil }
        var places = max(0, decimals)
        while places < 3 { fraction *= 10; places += 1 }
        var value = whole * 1000 + fraction
        // « 72 » of a provider that rates out of a hundred.
        if decimals < 0, whole > 10, whole <= 100 { value = whole * 100 }
        guard value > 0, value <= 10_000 else { return nil }
        return value
    }

    /// The first genre a provider gives to a title.
    public static func firstGenre(_ raw: String?) -> String? {
        TitleFacts.genres(raw, limit: 1).first
    }

    /// Which of two ways of writing one genre names its group, whatever the
    /// order of the list: « Action » rather than « action » or « ACTION ».
    /// The group a person chose keeps its name when the list comes again.
    static func prefers(_ spelling: String, over other: String) -> Bool {
        func rank(_ text: String) -> (Bool, Bool) {
            (text.contains { $0.isLowercase }, text.first?.isUppercase ?? false)
        }
        let a = rank(spelling), b = rank(other)
        if a != b { return a.0 != b.0 ? a.0 : a.1 }
        return Array(spelling.utf8).lexicographicallyPrecedes(Array(other.utf8))
    }

    /// The month of a day counted from the first of January 2000, as the
    /// lists date their titles (`IPTVItem.addedOn`), written « 2026-12 ».
    public static func monthKey(ofDay day: Int) -> String {
        // The civil calendar from a count of days (H. Hinnant), from 1970.
        let z = day + 10_957 + 719_468
        let era = (z >= 0 ? z : z - 146_096) / 146_097
        let dayOfEra = z - era * 146_097
        let yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
        let dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
        let shifted = (5 * dayOfYear + 2) / 153
        let month = shifted < 10 ? shifted + 3 : shifted - 9
        let year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0)
        return String(year) + (month < 10 ? "-0" : "-") + String(month)
    }

    /// The group of a rating, in tenths: from nine up, each whole figure
    /// down to five, then all the rest.
    public static func ratingKey(tenths: Int) -> String {
        switch tenths {
        case 90...: "★ 9 – 10"
        case 80..<90: "★ 8 – 9"
        case 70..<80: "★ 7 – 8"
        case 60..<70: "★ 6 – 7"
        case 50..<60: "★ 5 – 6"
        default: "★ 0 – 5"
        }
    }

    /// The letter a name is filed under, from `start`, its first byte after
    /// the label of its language: its first letter without its accent, a
    /// figure, or another alphabet. Signs before it are passed over.
    static func letter(in bytes: UnsafeBufferPointer<UInt8>, from start: Int) -> String {
        var index = start
        while index < bytes.count {
            let byte = bytes[index]
            if byte < 0x80 {
                if byte &- 65 < 26 { return String(UnicodeScalar(byte)) }
                if byte &- 97 < 26 { return String(UnicodeScalar(byte - 32)) }
                if byte &- 48 < 10 { return figuresKey }
                index += 1
                continue
            }
            // A character beyond ASCII: the length its first byte says.
            let length = byte >= 0xF0 ? 4 : byte >= 0xE0 ? 3 : byte >= 0xC0 ? 2 : 1
            let end = min(bytes.count, index + length)
            let text = String(decoding: UnsafeBufferPointer(rebasing: bytes[index..<end]), as: UTF8.self)
            if let character = text.first, character.isLetter || character.isNumber {
                let folded = CatalogSearch.fold(text)
                if let first = folded.first {
                    if first &- 97 < 26 { return String(UnicodeScalar(first - 32)) }
                    if first &- 48 < 10 { return figuresKey }
                }
                // « Œdipe » is filed under O, as a dictionary files it.
                return ligatures[Character(character.lowercased())] ?? othersKey
            }
            index = end
        }
        return othersKey
    }

    /// The letters that no folding of accents takes apart.
    private static let ligatures: [Character: String] = ["œ": "O", "æ": "A", "ß": "S", "ø": "O", "đ": "D", "ł": "L", "þ": "T"]

    /// The letter a whole name is filed under, its label of language and its
    /// article aside: « FR - été » is filed under E, « Les Misérables » under M.
    public static func letter(of name: String) -> String {
        var text = name
        return text.withUTF8 { bytes in
            letter(in: bytes, from: afterArticle(in: bytes, from: bareStart(of: bytes) { label in MediaLanguage.detectCode(in: label) != nil } ?? 0))
        }
    }

    /// The articles a name is not filed under, as a library files « Les
    /// Misérables » under M and « The Matrix » under M (David, 15/12/2026:
    /// otherwise the French titles crowd under L): those of French and English.
    private static let articles: [[UInt8]] = ["le", "la", "les", "un", "une", "des", "the", "a", "an"].map { Array($0.utf8) }

    /// Where the name begins past its article, « Le », « L’ », « The » and a
    /// space; `start` when it has none, or when nothing follows it.
    static func afterArticle(in bytes: UnsafeBufferPointer<UInt8>, from start: Int) -> Int {
        var index = start
        // Spaces and the signs that open a name: « « Le Parrain » » is filed under P.
        while index < bytes.count {
            let byte = bytes[index]
            if byte == 32 || byte == 34 || byte == 39 || byte == 40 || byte == 91 { index += 1; continue }
            // « « », « ¡ », « ¿ » and a space that does not break.
            if byte == 0xC2, index + 1 < bytes.count, [0xAB, 0xA1, 0xBF, 0xA0].contains(bytes[index + 1]) { index += 2; continue }
            // « “ », « ‘ » and a thin space that does not break.
            if byte == 0xE2, index + 2 < bytes.count, bytes[index + 1] == 0x80, [0x9C, 0x98, 0xAF].contains(bytes[index + 2]) { index += 3; continue }
            break
        }
        // « L’ » and « L' », glued to the word that follows.
        if index + 2 < bytes.count, bytes[index] | 0x20 == 0x6C {
            var next = index + 1
            if bytes[next] == 0x27 { next += 1 }
            else if next + 2 < bytes.count, bytes[next] == 0xE2, bytes[next + 1] == 0x80, bytes[next + 2] == 0x99 { next += 3 }
            if next > index + 1, next < bytes.count, bytes[next] != 32 { return next }
        }
        for article in articles {
            let end = index + article.count
            guard end < bytes.count, bytes[end] == 32 else { continue }
            var same = true
            for (offset, byte) in article.enumerated() where bytes[index + offset] | 0x20 != byte { same = false; break }
            guard same else { continue }
            var rest = end
            while rest < bytes.count, bytes[rest] == 32 { rest += 1 }
            if rest < bytes.count { return rest }
        }
        return start
    }

    /// Where the title begins after the label of its language, « FR - »,
    /// « 4K-FR | »; nil when it has none. `isLanguage` says whether a label
    /// names a language, and a list asks it once per label.
    static func bareStart(of bytes: UnsafeBufferPointer<UInt8>, isLanguage: (String) -> Bool) -> Int? {
        let end: Int
        switch MediaLanguage.titleLabel(in: bytes, 0..<bytes.count) {
        case .none:
            return nil
        case .some(let label):
            guard isLanguage(String(decoding: UnsafeBufferPointer(rebasing: bytes[label]), as: UTF8.self)) else { return nil }
            end = label.upperBound
        case .unsure:
            // Letters that the quick reading does not judge, « FR - Брат »:
            // the long way, for these few names.
            guard let label = MediaLanguage.slowTitleLabel(of: String(decoding: bytes, as: UTF8.self)), isLanguage(label) else { return nil }
            var low = 0
            while low < bytes.count, bytes[low] == 32 || bytes[low] == 9 { low += 1 }
            end = low + label.utf8.count
            guard end < bytes.count, bytes[end] == 32 || bytes[end] == 9 else { return nil }
        }
        // The sign that ends the label, between two spaces.
        var index = end
        while index < bytes.count, bytes[index] == 32 || bytes[index] == 9 { index += 1 }
        guard index < bytes.count else { return nil }
        if bytes[index] == 0xE2, index + 2 < bytes.count { index += 3 } else { index += 1 }
        while index < bytes.count, bytes[index] == 32 || bytes[index] == 9 { index += 1 }
        return index < bytes.count ? index : nil
    }

    // MARK: - The order of the groups

    /// Whether the group `left` comes before the group `right` in the
    /// column; the unknown group comes last.
    public func precedes(_ left: String, _ right: String) -> Bool {
        if left == right { return false }
        if left == Self.unknownKey { return false }
        if right == Self.unknownKey { return true }
        switch self {
        case .provider, .genre:
            return left.localizedStandardCompare(right) == .orderedAscending
        case .letter:
            func rank(_ key: String) -> Int { key == Self.figuresKey ? 1 : key == Self.othersKey ? 2 : 0 }
            let a = rank(left), b = rank(right)
            return a != b ? a < b : left < right
        case .year, .rating, .added:
            // The latest years, the best ratings and the last months first.
            return left > right
        }
    }
}

/// The order of the categories of the provider in the column: from A to Z,
/// or as the list gives them.
public enum CatalogGroupOrder: String, CaseIterable, Identifiable, Sendable {
    case name, list

    public static let storageKey = "fluxiptv.catalog.group-order.v1"
    public static let defaultValue = Self.name
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .name: "A à Z"
        case .list: "Ordre de la liste"
        }
    }
}
