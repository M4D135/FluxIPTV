import Foundation

// Looking a trailer up outside the provider: "et que les bandes annonces, si
// pas sur youtube, trouve ailleurs et si ailleurs c mieux que youtube prend le
// en main", "si la bande annonce youtube est hs il fallback", "aussi faut
// penser international pour les bande annonces" (David, 2/12). Nothing here
// opens a connection: these values say what to ask and how to read the
// answer, and the application asks. A wrong trailer is worse than none: a
// film is matched by its whole name, and by its year when both are known.

/// The name of a film as it can be compared with the name of a video.
public enum TrailerTitleMatch {
    /// What a provider writes around a name: marks of quality, of sound and of language.
    private static let marks: Set<String> = [
        "4k", "uhd", "fhd", "hd", "sd", "hdr", "hdr10", "dv", "hevc", "h264", "h265", "x264", "x265", "avc",
        "2160p", "1080p", "720p", "480p", "bluray", "bdrip", "brrip", "webrip", "webdl", "web", "dvdrip", "hdtv", "cam", "ts",
        "multi", "vf", "vff", "vfq", "vo", "vost", "vostfr", "truefrench", "french", "english", "subfrench", "dual", "audio",
        "aac", "ac3", "dts", "atmos", "extended", "remastered", "imax"
    ]
    /// A leading article is not part of how a film is filed.
    private static let articles: Set<String> = ["the", "a", "an", "le", "la", "les", "l", "un", "une", "el", "los", "las", "il", "lo", "i", "gli", "der", "die", "das", "o", "os", "as"]

    /// Lowercased, without accents or punctuation, one space between words.
    public static func folded(_ text: String) -> String {
        words(text).joined(separator: " ")
    }

    static func words(_ text: String) -> [String] {
        let plain = text.folding(options: [.diacriticInsensitive, .caseInsensitive, .widthInsensitive], locale: Locale(identifier: "en_US_POSIX"))
        var result: [String] = []
        var word = String.UnicodeScalarView()
        for scalar in plain.unicodeScalars {
            if CharacterSet.alphanumerics.contains(scalar) {
                word.append(scalar)
            } else if !word.isEmpty {
                result.append(String(word).lowercased())
                word = String.UnicodeScalarView()
            }
        }
        if !word.isEmpty { result.append(String(word).lowercased()) }
        return result
    }

    /// The first year a text carries, between 1900 and 2099.
    public static func year(in text: String) -> Int? {
        for word in words(text) where word.utf8.count == 4 {
            if let value = Int(word), (1900...2099).contains(value) { return value }
        }
        return nil
    }

    /// The words of the name of a film as a catalogue writes it, without its
    /// label of language, what a provider adds between brackets (a year, a
    /// quality) and the marks at its ends, and without a leading article. A
    /// year that is not between brackets belongs to the name: "Blade Runner
    /// 2049", "1917".
    public static func nameWords(ofCatalogueName name: String) -> [String] {
        var all = words(split(MediaLanguage.bareTitle(of: name)).outside)
        while all.count > 1, let last = all.last, marks.contains(last) { all.removeLast() }
        while all.count > 1, let first = all.first, marks.contains(first) { all.removeFirst() }
        return withoutArticle(all)
    }

    /// A text without what it holds between round or square brackets, and those parts.
    static func split(_ text: String) -> (outside: String, bracketed: [String]) {
        var outside = "", inside = "", parts: [String] = []
        var depth = 0
        for character in text {
            if character == "(" || character == "[" {
                depth += 1
                if depth == 1 { inside = ""; continue }
            } else if (character == ")" || character == "]"), depth > 0 {
                depth -= 1
                if depth == 0 { parts.append(inside); outside.append(" "); continue }
            }
            if depth > 0 { inside.append(character) } else { outside.append(character) }
        }
        // An unclosed bracket hides nothing.
        if depth > 0 { outside.append(" " + inside) }
        return (outside, parts)
    }

    static func isMark(_ word: String) -> Bool { marks.contains(word) }

    static func withoutArticle(_ all: [String]) -> [String] {
        if all.count > 1, let first = all.first, articles.contains(first) { return Array(all.dropFirst()) }
        return all
    }

    static func isYear(_ word: String) -> Bool {
        word.utf8.count == 4 && Int(word).map { (1900...2099).contains($0) } == true
    }
}

/// The languages a trailer is looked for in, best first.
public enum TrailerLanguages {
    private static let archiveCodes: [String: String] = [
        "eng": "en", "english": "en", "en": "en", "fre": "fr", "fra": "fr", "french": "fr", "francais": "fr", "fr": "fr",
        "spa": "es", "spanish": "es", "espanol": "es", "es": "es", "por": "pt", "portuguese": "pt", "pt": "pt",
        "rus": "ru", "russian": "ru", "ru": "ru", "jpn": "ja", "japanese": "ja", "ja": "ja",
        "chi": "zh", "zho": "zh", "chinese": "zh", "zh": "zh", "ara": "ar", "arabic": "ar", "ar": "ar",
        "ger": "de", "deu": "de", "german": "de", "de": "de", "ita": "it", "italian": "it", "it": "it"
    ]

    /// The language of the interface, the other languages of the device in
    /// their order, then English, which most trailers on line speak.
    public static func preferred(interface: String, device: [String]) -> [String] {
        var result: [String] = []
        for identifier in [interface] + device + ["en"] {
            let code = String(identifier.split(whereSeparator: { $0 == "-" || $0 == "_" }).first ?? "").lowercased()
            if code.utf8.count == 2 || code.utf8.count == 3, !result.contains(code) { result.append(code) }
        }
        return result
    }

    /// The two-letter code of a language as an archive writes it, when it is one of those the application knows.
    public static func code(of value: String?) -> String? {
        guard let value else { return nil }
        return archiveCodes[TrailerTitleMatch.folded(value)]
    }
}

/// Whether a video of YouTube named by a provider is still on line. The
/// public oEmbed address answers 200 for a video that can be shown, and 400,
/// 401, 403 or 404 for one that is private, removed, or never existed. Any
/// other answer says nothing, and a video is not discarded on it.
public enum YouTubeAvailability: Equatable, Sendable {
    case available, unavailable, unknown

    public static func checkURL(for video: YouTubeTrailer) -> URL {
        // The address of the video is one value of the question: nothing of it is left bare.
        var plain = CharacterSet.alphanumerics
        plain.insert(charactersIn: "-._~")
        let watch = video.watchURL.absoluteString.addingPercentEncoding(withAllowedCharacters: plain) ?? ""
        return URL(string: "https://www.youtube.com/oembed?url=\(watch)&format=json")!
    }

    public static func read(status: Int) -> YouTubeAvailability {
        switch status {
        case 200: return .available
        case 400, 401, 403, 404: return .unavailable
        default: return .unknown
        }
    }
}

/// Trailers kept by the Internet Archive in its collection of film
/// trailers, whose files a television plays by itself.
public enum ArchiveTrailers {
    public struct Candidate: Equatable, Sendable {
        public let identifier: String
        public let title: String
        /// The year the archive files it under, which is that of the trailer, not always that of the film.
        public let year: Int?
        public let language: String?

        public init(identifier: String, title: String, year: Int? = nil, language: String? = nil) {
            self.identifier = identifier; self.title = title; self.year = year; self.language = language
        }
    }

    /// What the name of a trailer may say after the name of its film. Any
    /// other word there belongs to another film, or to a video about the film.
    private static let tail: Set<String> = [
        "trailer", "trailers", "teaser", "official", "theatrical", "international", "intl", "final", "imax", "original",
        "bande", "annonce", "officielle", "anuncio", "avance", "oficial", "ufficiale", "offizieller",
        "prores", "open", "matte", "red", "band", "movie", "film", "version", "us", "uk", "domestic"
    ]

    public static func searchURL(title: String) -> URL? {
        let words = TrailerTitleMatch.nameWords(ofCatalogueName: title)
        guard !words.isEmpty, words.joined().utf8.count >= 2 else { return nil }
        var components = URLComponents(string: "https://archive.org/advancedsearch.php")!
        components.queryItems = [
            URLQueryItem(name: "q", value: "collection:(movie_trailers) AND title:(\(words.joined(separator: " ")))"),
            URLQueryItem(name: "fl[]", value: "identifier"), URLQueryItem(name: "fl[]", value: "title"),
            URLQueryItem(name: "fl[]", value: "year"), URLQueryItem(name: "fl[]", value: "language"),
            URLQueryItem(name: "rows", value: "30"), URLQueryItem(name: "sort[]", value: "downloads desc"),
            URLQueryItem(name: "output", value: "json")
        ]
        return components.url
    }

    public static func candidates(in data: Data) -> [Candidate] {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let response = root["response"] as? [String: Any], let documents = response["docs"] as? [[String: Any]] else { return [] }
        return documents.compactMap { document in
            guard let identifier = document["identifier"] as? String, !identifier.isEmpty,
                  identifier.unicodeScalars.allSatisfy({ CharacterSet.alphanumerics.contains($0) || "-_.".unicodeScalars.contains($0) }),
                  let title = text(document["title"]) else { return nil }
            let year = (document["year"] as? Int) ?? text(document["year"]).flatMap { Int($0) }
            return Candidate(identifier: identifier, title: title, year: year, language: TrailerLanguages.code(of: text(document["language"])))
        }
    }

    /// The trailer of this film among the answers, or none. The name of the
    /// video must begin with the whole name of the film, and say after it
    /// nothing but what a trailer says: "Dune" is not "Dune: Part Two", and
    /// "Avatar" is not a video about Pandora. A year written between brackets
    /// in the name of the video must be that of the film; the year the archive
    /// files the trailer under may precede it, as a trailer precedes its film.
    public static func choose(_ candidates: [Candidate], title: String, year: Int?, languages: [String]) -> Candidate? {
        let wanted = TrailerTitleMatch.nameWords(ofCatalogueName: title)
        guard !wanted.isEmpty else { return nil }
        var best: (candidate: Candidate, rank: Int)?
        for (position, candidate) in candidates.enumerated() {
            let parts = TrailerTitleMatch.split(candidate.title)
            let words = TrailerTitleMatch.withoutArticle(TrailerTitleMatch.words(parts.outside))
            guard words.count >= wanted.count, Array(words.prefix(wanted.count)) == wanted else { continue }
            let rest = words.dropFirst(wanted.count)
            guard rest.allSatisfy({ tail.contains($0) || TrailerTitleMatch.isMark($0) || ($0.utf8.count <= 2 && Int($0) != nil) }) else { continue }
            if let year {
                let written = parts.bracketed.compactMap { TrailerTitleMatch.year(in: $0) }.first
                if let written, abs(written - year) > 1 { continue }
                if written == nil, let filed = candidate.year, !(year - 3...year + 1).contains(filed) { continue }
            }
            let language = candidate.language.flatMap { languages.firstIndex(of: $0) } ?? (candidate.language == nil ? languages.count : languages.count + 1)
            let teaser = rest.contains("teaser") ? 1 : 0
            let rank = language * 10_000 + teaser * 1_000 + position
            if best == nil || rank < best!.rank { best = (candidate, rank) }
        }
        return best?.candidate
    }

    public static func filesURL(for candidate: Candidate) -> URL? {
        URL(string: "https://archive.org/metadata/\(candidate.identifier)/files")
    }

    /// The file of the item that every device plays: H.264 in an MP4, the
    /// derivative the archive makes rather than a master of several gigabytes.
    public static func stream(in data: Data, identifier: String) -> URL? {
        guard let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let files = (root["result"] ?? root["files"]) as? [[String: Any]] else { return nil }
        let formats = ["h.264 ia", "h.264", "h.264 hd", "mpeg4", "512kb mpeg4"]
        var best: (name: String, rank: Int)?
        for file in files {
            guard let name = file["name"] as? String, let format = (file["format"] as? String)?.lowercased(),
                  let order = formats.firstIndex(of: format) else { continue }
            let lower = name.lowercased()
            guard lower.hasSuffix(".mp4") || lower.hasSuffix(".m4v") else { continue }
            let size = text(file["size"]).flatMap { Int($0) } ?? 0
            let height = text(file["height"]).flatMap { Int($0) } ?? 0
            guard size > 200_000, size < 400_000_000, height == 0 || height <= 1080 else { continue }
            let rank = order * 10_000 - min(height, 1080)
            if best == nil || rank < best!.rank { best = (name, rank) }
        }
        guard let best, let path = best.name.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) else { return nil }
        return URL(string: "https://archive.org/download/\(identifier)/\(path)")
    }

    private static func text(_ value: Any?) -> String? {
        if let string = value as? String { return string }
        if let strings = value as? [String] { return strings.first }
        if let number = value as? NSNumber { return number.stringValue }
        return nil
    }
}

/// What a fiche plays as its trailer, from what is known when it is asked.
public struct TrailerPlan: Equatable, Sendable {
    /// What the provider names.
    public var provider: TrailerPreviewRoute
    /// Its video of YouTube no longer answers.
    public var providerGone: Bool
    /// A stream found elsewhere that the device plays by itself, and whether it speaks the language of the interface.
    public var found: URL?
    public var foundInInterfaceLanguage: Bool
    /// The film itself, from which an excerpt is played when nothing else can be.
    public var excerpt: URL?

    public init(provider: TrailerPreviewRoute, providerGone: Bool = false, found: URL? = nil,
                foundInInterfaceLanguage: Bool = false, excerpt: URL? = nil) {
        self.provider = provider; self.providerGone = providerGone; self.found = found
        self.foundInInterfaceLanguage = foundInInterfaceLanguage; self.excerpt = excerpt
    }

    /// The best of what is known. A stream of the provider first. Where
    /// YouTube plays inside the application, its video while it is on line,
    /// unless a stream found elsewhere speaks the language of the interface;
    /// where it does not (a television), a stream found elsewhere. Then the
    /// excerpt of the film; a page of the web only when nothing plays here.
    public func route(playsYouTube: Bool) -> TrailerPreviewRoute {
        if case .native = provider { return provider }
        var video: TrailerPreviewRoute?
        if playsYouTube, case .youtube = provider, !providerGone { video = provider }
        if let found, video == nil || foundInInterfaceLanguage { return .native(found) }
        if let video { return video }
        if let excerpt { return .excerpt(excerpt) }
        if providerGone { return .unavailable }
        return provider
    }
}
