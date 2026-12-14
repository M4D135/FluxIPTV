import Foundation

// Excerpts of the Apple iTunes Store, a further source when the provider names
// no trailer this device plays and the Internet Archive keeps none: « et
// parfois aucune bande annonce » (David, 4/12), « oui plusieurs fallback si
// besoin ». The public search API needs no key; only the title of the film and
// the country of the store are asked, and nothing else leaves the machine. Its
// excerpt is a video file (m4v) that AVPlayer reads on every device, the Apple
// TV included, where the YouTube links of a provider cannot be read. A wrong
// trailer is worse than none: the same strict matching as everywhere else,
// built on TrailerTitleMatch, decides which answer is this film.

/// The iTunes Store of the country of the language of the interface, and the
/// US store for the original version (David, 4/12). Russian and Simplified
/// Chinese ask the US store directly.
public enum TrailerStoreSearch {
    private static let countries: [String: String] = [
        "fr": "FR", "de": "DE", "es": "ES", "ca": "ES", "it": "IT", "pt": "PT", "pt-br": "BR", "nl": "NL",
        "sv": "SE", "da": "DK", "nb": "NO", "no": "NO", "fi": "FI", "pl": "PL", "cs": "CZ", "sk": "SK",
        "hu": "HU", "ro": "RO", "hr": "HR", "el": "GR", "tr": "TR", "uk": "UA", "he": "IL", "ar": "AE",
        "hi": "IN", "ja": "JP", "ko": "KR", "zh-hant": "TW", "th": "TH", "vi": "VN", "id": "ID", "ms": "MY",
    ]

    /// The store a language asks: the whole tag first, then its language.
    public static func country(interface: String) -> String {
        let tag = interface.lowercased().replacingOccurrences(of: "_", with: "-")
        if let country = countries[tag] { return country }
        let base = String(tag.split(separator: "-").first ?? Substring(tag))
        return countries[base] ?? "US"
    }

    /// Whether the store a language asks keeps the trailer of that language:
    /// its own country, or English, whose store is the US one. A language
    /// without its own store asks the US store, which keeps the version of
    /// the film, not one of the interface (« dans la langue du logiciel si
    /// possible ou l'originale sinon », David 3/12).
    public static func speaksTheInterface(interface: String) -> Bool {
        let tag = interface.lowercased().replacingOccurrences(of: "_", with: "-")
        let base = String(tag.split(separator: "-").first ?? Substring(tag))
        return countries[tag] != nil || countries[base] != nil || base == "en"
    }

    /// The questions to ask, best first: the cleaned catalogue title, then the
    /// original title, then the title without its subtitle, before « : » or
    /// « - » (David, 4/12).
    public static func queries(for film: TrailerFilm) -> [String] {
        var result: [String] = []
        func keep(_ term: String) {
            let cleaned = TrailerTitleMatch.readableName(ofCatalogueName: term)
            guard cleaned.utf8.count >= 2, !result.contains(cleaned) else { return }
            result.append(cleaned)
        }
        keep(film.name)
        if let original = film.originalTitle { keep(original) }
        if let first = result.first {
            let head = first.split(whereSeparator: { $0 == ":" || $0 == "-" }).first
                .map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
            if head.utf8.count >= 2, !result.contains(head), result.count < 3 { result.append(head) }
        }
        return result
    }

    /// The names an answer may carry: those asked for, without the one that
    /// lost its subtitle when the year of the film is not known. « Dune :
    /// Deuxième Partie » asked as « Dune » would receive the trailer of the
    /// first film, and only the year tells them apart.
    public static func accepted(_ queries: [String], year: Int?) -> [String] {
        guard year == nil, let first = queries.first else { return queries }
        return queries.filter { query in
            query == first || !(first.hasPrefix(query) && first.dropFirst(query.count).contains { $0 == ":" || $0 == "-" })
        }
    }

    /// One answer of the store: the title, the year of its release, and the
    /// preview, a video file every device plays.
    public struct Item: Equatable, Sendable {
        public let title: String
        public let year: Int?
        public let previewURL: URL

        public init(title: String, year: Int?, previewURL: URL) {
            self.title = title; self.year = year; self.previewURL = previewURL
        }
    }

    /// The public question: a title, a country, ten answers at most. The bare
    /// question answers every kind of content, and `items` keeps the films
    /// among them: the `media` and `entity` filters of the documented question
    /// answer nothing at all since the end of 2026, whatever the title (5/12).
    public static func searchURL(term: String, country: String, limit: Int = 10) -> URL? {
        guard term.utf8.count >= 2 else { return nil }
        var components = URLComponents(string: "https://itunes.apple.com/search")!
        components.queryItems = [
            URLQueryItem(name: "country", value: country),
            URLQueryItem(name: "limit", value: String(limit)),
            URLQueryItem(name: "term", value: term),
        ]
        return components.url
    }

    public static func items(in data: Data) -> [Item] {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let results = root["results"] as? [[String: Any]] else { return [] }
        return results.compactMap { result in
            // Songs, episodes and books come back beside the films.
            guard (result["kind"] as? String) == "feature-movie",
                  let title = (result["trackName"] as? String) ?? (result["title"] as? String), !title.isEmpty,
                  let preview = result["previewUrl"] as? String, let url = URL(string: preview),
                  ["http", "https"].contains(url.scheme?.lowercased() ?? "") else { return nil }
            let released = (result["releaseDate"] as? String).flatMap { TrailerTitleMatch.year(in: $0) }
            return Item(title: title, year: released, previewURL: url)
        }
    }

    /// The excerpt of this film among the answers, or none. The whole title,
    /// normalized, identical to the title of the catalogue or to the original
    /// one, and the year of the release within one year when the year of the
    /// film is known. A suite never passes for the first film, nor the first
    /// for its suite: « Dune » is not « Dune: Part Two ». With no year known,
    /// a title several answers share is refused: the same name was filmed
    /// many times, and the store files every one of them under it.
    public static func excerpt(in items: [Item], titles: [String], year: Int?) -> Item? {
        let wanted = Set(titles.map { TrailerTitleMatch.comparable($0) }.filter { !$0.isEmpty })
        guard !wanted.isEmpty else { return nil }
        let matched = items.filter { item in
            guard wanted.contains(TrailerTitleMatch.comparable(item.title)) else { return false }
            if let year { guard let released = item.year, abs(released - year) <= 1 else { return false } }
            return true
        }
        if year == nil, matched.count > 1 { return nil }
        return matched.first
    }
}