import Foundation

/// A film as its provider names it: what can be asked about its trailer. No
/// part of an address, of an account or of a source is in it.
public struct TrailerFilm: Equatable, Sendable {
    public var name: String
    public var originalTitle: String?
    public var year: Int?
    /// Its number in The Movie Database, which many providers give.
    public var tmdbID: String?
    /// A whole series: one trailer for it, never one per episode (« je veux
    /// les bandes anonces dans la fiche série aussi comme pour les films, pas
    /// pour chaque episode, juste pour chaque serie », David, 10/12).
    public var series: Bool

    public init(name: String, originalTitle: String? = nil, year: Int? = nil, tmdbID: String? = nil, series: Bool = false) {
        self.name = name; self.originalTitle = originalTitle; self.year = year; self.tmdbID = tmdbID; self.series = series
    }

    /// What the answers are kept under.
    public func key(interface: String) -> String {
        [TrailerTitleMatch.comparable(TrailerTitleMatch.readableName(ofCatalogueName: name)), year.map(String.init) ?? "", tmdbID ?? "", interface]
            .joined(separator: "|") + (series ? "|série" : "")
    }
}

/// What Wikidata, the open base of Wikipedia, knows of a film: the names it
/// is known by elsewhere, the language it was made in, and the videos of
/// YouTube filed under it. A provider names a film in the language of its
/// subscribers; its trailer is filed under its own.
public struct FilmIdentity: Codable, Equatable, Sendable {
    public struct Video: Codable, Equatable, Sendable {
        public let id: String
        public let language: String?
        public init(id: String, language: String?) { self.id = id; self.language = language }
    }

    /// Its own title, then the English one.
    public var titles: [String]
    public var originalLanguage: String?
    public var videos: [Video]

    public init(titles: [String] = [], originalLanguage: String? = nil, videos: [Video] = []) {
        self.titles = titles; self.originalLanguage = originalLanguage; self.videos = videos
    }
}

/// The public interface of Wikidata: which questions to ask, and how to read
/// the answers.
public enum WikidataFilms {
    private static let service = "https://www.wikidata.org/w/api.php"
    private static let languages: [String: String] = [
        "Q1860": "en", "Q150": "fr", "Q1321": "es", "Q5146": "pt", "Q7737": "ru", "Q5287": "ja", "Q7850": "zh", "Q9192": "zh", "Q9186": "zh",
        "Q727694": "zh", "Q13955": "ar", "Q29919": "ar", "Q188": "de", "Q652": "it", "Q9176": "ko", "Q1568": "hi", "Q256": "tr", "Q9027": "sv",
        "Q9035": "da", "Q9043": "no", "Q1412": "fi", "Q7411": "nl", "Q809": "pl", "Q9168": "fa", "Q9288": "he", "Q9217": "th", "Q5885": "ta",
        "Q8097": "te", "Q36236": "ml", "Q33673": "kn", "Q9610": "bn", "Q58635": "pa", "Q9129": "el", "Q7913": "ro", "Q9067": "hu", "Q9056": "cs",
        "Q8798": "uk", "Q7918": "bg", "Q9299": "sr", "Q6654": "hr", "Q7026": "ca", "Q9240": "id", "Q9199": "vi", "Q294": "is", "Q1617": "ur"
    ]
    /// Sagas, games, series, albums and programmes bear the names of films.
    private static let otherKinds: Set<String> = ["Q24856", "Q7889", "Q5398426", "Q1259759", "Q482994", "Q15416", "Q196600", "Q7725634", "Q8261",
                                                  "Q105543609", "Q134556", "Q4167410", "Q21191270", "Q1983062", "Q3464665"]
    /// What a series is at Wikidata: a television, animated, anime or web series,
    /// a miniseries, a programme. « pas pour chaque episode, juste pour chaque
    /// serie » (David, 10/12) — a series bears its trailer too, one for the
    /// whole series, and it is never a film of the same name.
    private static let seriesKinds: Set<String> = ["Q5398426", "Q1259759", "Q526877", "Q63952888", "Q581714", "Q117467246", "Q15416"]

    private static func url(_ items: [(String, String)]) -> URL? {
        guard var components = URLComponents(string: service) else { return nil }
        components.queryItems = items.map { URLQueryItem(name: $0.0, value: $0.1) } + [URLQueryItem(name: "format", value: "json")]
        // A "+" in a name is a plus, not a space.
        let query = components.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
        components.percentEncodedQuery = query
        return components.url
    }

    /// The film, or the series, that has this number in The Movie Database: its
    /// movie number (P4947) or its series number (P4983).
    public static func identifierSearchURL(tmdb: String, series: Bool = false) -> URL? {
        guard (1...9).contains(tmdb.utf8.count), tmdb.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return url([("action", "query"), ("list", "search"), ("srsearch", "haswbstatement:\(series ? "P4983" : "P4947")=\(tmdb)"), ("srlimit", "2")])
    }

    /// The items of this name in this language.
    public static func nameSearchURL(name: String, language: String) -> URL? {
        guard !name.isEmpty, name.count <= 200 else { return nil }
        return url([("action", "wbsearchentities"), ("search", name), ("language", language), ("uselang", language), ("type", "item"), ("limit", "15")])
    }

    /// The items that have a director and hold these words — or, a series, the
    /// series number: a series has no director.
    public static func textSearchURL(name: String, series: Bool = false) -> URL? {
        guard !name.isEmpty, name.count <= 200 else { return nil }
        return url([("action", "query"), ("list", "search"), ("srsearch", "\(name) haswbstatement:\(series ? "P4983" : "P57")"), ("srlimit", "15")])
    }

    /// The items either search names.
    public static func identifiers(in data: Data) -> [String] {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return [] }
        let found: [String]
        if let items = root["search"] as? [[String: Any]] { found = items.compactMap { $0["id"] as? String } }
        else if let query = root["query"] as? [String: Any], let items = query["search"] as? [[String: Any]] { found = items.compactMap { $0["title"] as? String } }
        else { return [] }
        return found.filter { $0.first == "Q" && (2...12).contains($0.utf8.count) && $0.dropFirst().allSatisfy(\.isNumber) }
    }

    /// Labels are asked for in the language of the interface, in English, and
    /// in what Wikidata keeps for every language at once.
    public static func entitiesURL(identifiers: [String], language: String) -> URL? {
        guard !identifiers.isEmpty else { return nil }
        var asked: [String] = []
        for code in [language, "en", "mul"] where !asked.contains(code) { asked.append(code) }
        return url([("action", "wbgetentities"), ("ids", identifiers.prefix(20).joined(separator: "|")), ("props", "labels|aliases|claims"), ("languages", asked.joined(separator: "|"))])
    }

    /// Which of these items is the film, and what is known of it. `trusted`
    /// items were found by the number of the film, and are it. The others
    /// must bear one of its names, and come out in its year; when its year is
    /// not known, a name two of them bear names neither. A `series` is looked
    /// for among the series of Wikidata, never a film of the same name, and
    /// its year is its start (P580) as well as its first broadcast (P577).
    /// The second value says that no doubt is left.
    public static func choose(in data: Data, identifiers: [String], names: [String], year: Int?, trusted: Bool = false,
                              series: Bool = false) -> (film: FilmIdentity, sure: Bool)? {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let entities = root["entities"] as? [String: Any] else { return nil }
        let wanted = Set(names.map { TrailerTitleMatch.comparable($0) }.filter { !$0.isEmpty })
        var best: (entity: [String: Any], rank: Int)?
        var rivals = 0
        for (position, identifier) in identifiers.enumerated() {
            guard let entity = entities[identifier] as? [String: Any], let claims = entity["claims"] as? [String: Any] else { continue }
            if trusted { best = (entity, 0); break }
            if series {
                // A series is a series at Wikidata: never a film of the same name.
                guard Set(itemIDs(claims["P31"])).contains(where: { seriesKinds.contains($0) }) else { continue }
            } else {
                guard claims["P57"] != nil, Set(itemIDs(claims["P31"])).isDisjoint(with: otherKinds) else { continue }
            }
            let labels = (entity["labels"] as? [String: Any] ?? [:]).values.compactMap { ($0 as? [String: Any])?["value"] as? String }
            let titles = texts(claims["P1476"]).map(\.text)
            let aliases = (entity["aliases"] as? [String: Any] ?? [:]).values.flatMap { ($0 as? [[String: Any]] ?? []).compactMap { $0["value"] as? String } }
            var rank: Int
            if (labels + titles).contains(where: { wanted.contains(TrailerTitleMatch.comparable($0)) }) { rank = 0 }
            else if aliases.contains(where: { wanted.contains(TrailerTitleMatch.comparable($0)) }) { rank = 1_000 }
            else { continue }
            let years = releaseYears(series ? ((claims["P580"] as? [[String: Any]] ?? []) + (claims["P577"] as? [[String: Any]] ?? [])) : claims["P577"])
            if let year {
                if years.contains(year) { rank += 0 }
                else if years.isEmpty { rank += 4_000 }
                else if years.contains(where: { abs($0 - year) <= 1 }) { rank += 2_000 }
                else { continue }
            }
            rivals += 1
            rank += position
            if best == nil || rank < best!.rank { best = (entity, rank) }
        }
        guard let best else { return nil }
        if !trusted, year == nil, rivals > 1 { return nil }
        return (identity(of: best.entity), trusted || best.rank < 1_000)
    }

    private static func identity(of entity: [String: Any]) -> FilmIdentity {
        let claims = entity["claims"] as? [String: Any] ?? [:]
        let labels = entity["labels"] as? [String: Any] ?? [:]
        func label(_ language: String) -> String? { (labels[language] as? [String: Any])?["value"] as? String }
        let language = itemIDs(claims["P364"]).lazy.compactMap { languages[$0] }.first
        let written = texts(claims["P1476"])
        // The titles of a film are also filed as translated: its own is the
        // one in its language.
        let own = written.first { language != nil && code($0.language) == language } ?? written.first
        var titles: [String] = []
        for title in [own?.text, label("en"), label("mul")].compactMap({ $0 }) where !titles.contains(title) { titles.append(title) }
        let videos = (claims["P1651"] as? [[String: Any]] ?? []).compactMap { statement -> FilmIdentity.Video? in
            guard statement["rank"] as? String != "deprecated", let id = value(of: statement["mainsnak"]) as? String,
                  let video = YouTubeTrailer(videoID: id) else { return nil }
            let qualifiers = (statement["qualifiers"] as? [String: Any])?["P407"] as? [[String: Any]] ?? []
            let spoken = qualifiers.lazy.compactMap { (value(of: $0) as? [String: Any])?["id"] as? String }.compactMap { languages[$0] }.first
            return FilmIdentity.Video(id: video.videoID, language: spoken)
        }
        return FilmIdentity(titles: titles, originalLanguage: language ?? own.flatMap { code($0.language) }, videos: Array(videos.prefix(12)))
    }

    private static func code(_ language: String) -> String? {
        let code = language.split(separator: "-").first.map { $0.lowercased() } ?? ""
        return code.utf8.count == 2 || code.utf8.count == 3 ? code : nil
    }

    // MARK: Reading the statements of an item

    private static func value(of snak: Any?) -> Any? {
        ((snak as? [String: Any])?["datavalue"] as? [String: Any])?["value"]
    }
    private static func values(_ statements: Any?) -> [Any] {
        (statements as? [[String: Any]] ?? []).compactMap { $0["rank"] as? String == "deprecated" ? nil : value(of: $0["mainsnak"]) }
    }
    private static func itemIDs(_ statements: Any?) -> [String] {
        values(statements).compactMap { ($0 as? [String: Any])?["id"] as? String }
    }
    private static func texts(_ statements: Any?) -> [(text: String, language: String)] {
        values(statements).compactMap { value in
            guard let text = value as? [String: Any], let written = text["text"] as? String, let language = text["language"] as? String else { return nil }
            return (written, language)
        }
    }
    private static func releaseYears(_ statements: Any?) -> Set<Int> {
        Set(values(statements).compactMap { value in
            guard let time = (value as? [String: Any])?["time"] as? String else { return nil }
            return Int(time.dropFirst().prefix(4))
        })
    }
}
