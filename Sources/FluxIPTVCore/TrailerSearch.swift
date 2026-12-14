import Foundation

// Looking a trailer up outside the provider: "et que les bandes annonces, si
// pas sur youtube, trouve ailleurs et si ailleurs c mieux que youtube prend le
// en main", "si la bande annonce youtube est hs il fallback", "aussi faut
// penser international pour les bande annonces" (David, 2/12), then "extrait
// du film tu demarres le film, c nase, on avait dit bande annonce youtube,
// fallback autre site de bande annonce, et bande annonce dans la langue du
// logiciel si possible ou l'originale sinon" (3/12): the film itself is never
// its own trailer. Nothing here opens a connection: these values say what to
// ask and how to read the answer, and the application asks. A wrong trailer is
// worse than none: a film is matched by its whole name, and by its year when
// both are known.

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

    /// The same name as people write it: what is asked of a service that
    /// reads names, accents and punctuation included.
    /// None for an address: a list that names a stream by its own address
    /// carries the account in it, and this name is asked of other sites.
    public static func readableName(ofCatalogueName name: String) -> String {
        guard !name.contains("://") else { return "" }
        var parts = split(MediaLanguage.bareTitle(of: name)).outside.split(whereSeparator: { $0.isWhitespace }).map(String.init)
        func isNoise(_ part: String) -> Bool {
            let inside = words(part)
            return inside.isEmpty || inside.allSatisfy { marks.contains($0) }
        }
        while parts.count > 1, let last = parts.last, isNoise(last) { parts.removeLast() }
        while parts.count > 1, let first = parts.first, isNoise(first) { parts.removeFirst() }
        return parts.joined(separator: " ")
    }

    /// The year a catalogue writes between brackets after the name.
    public static func bracketedYear(ofCatalogueName name: String) -> Int? {
        split(name).bracketed.compactMap { year(in: $0) }.last
    }

    /// Two names are the same: folded, without their leading article, "&"
    /// read as the word it stands for.
    public static func comparable(_ name: String) -> String {
        withoutArticle(words(name.replacingOccurrences(of: "&", with: " ")).filter { !conjunctions.contains($0) }).joined(separator: " ")
    }
    private static let conjunctions: Set<String> = ["and", "et", "y", "e", "und"]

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
public enum YouTubeAvailability: String, Codable, Equatable, Sendable {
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

/// What the same public address tells of a video: whether it can be shown,
/// its name and who put it on line.
public struct YouTubeVideo: Codable, Equatable, Sendable {
    public var availability: YouTubeAvailability
    public var title: String?
    public var author: String?

    public init(availability: YouTubeAvailability, title: String? = nil, author: String? = nil) {
        self.availability = availability; self.title = title; self.author = author
    }

    public init(status: Int, data: Data) {
        availability = YouTubeAvailability.read(status: status)
        guard availability == .available,
              let answer = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return }
        title = answer["title"] as? String
        author = answer["author_name"] as? String
    }

    /// Nil when nothing is known of it.
    public var speech: TrailerSpeech? { title.map(TrailerSpeech.read) }
    /// A film YouTube sells is filed under the name of that film: it is not
    /// its trailer, and the player of an application does not show it.
    public var sellsTheFilm: Bool { author.map { TrailerTitleMatch.folded($0) == "youtube movies" } ?? false }
    /// It cannot be the trailer of a fiche.
    public var unusable: Bool { availability == .unavailable || sellsTheFilm }
    /// It is on line, and its name says that it is a trailer.
    public var isATrailer: Bool { availability == .available && !sellsTheFilm && (title.map(TrailerSpeech.namesATrailer) ?? false) }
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
        "prores", "open", "matte", "red", "band", "movie", "film", "version", "us", "uk", "domestic",
        "francaise", "francais", "sous", "titree", "titre", "titres", "st", "deutsch", "german", "italiano", "espanol"
    ]

    /// The film under every name it is known by, in one question. `everywhere`
    /// asks for the trailers the archive keeps outside its collection too.
    public static func searchURL(titles: [String], everywhere: Bool = false) -> URL? {
        var asked: [String] = []
        for title in titles {
            let name = TrailerTitleMatch.nameWords(ofCatalogueName: title).joined(separator: " ")
            guard name.replacingOccurrences(of: " ", with: "").utf8.count >= 2, !asked.contains(name) else { continue }
            asked.append(name)
        }
        guard !asked.isEmpty else { return nil }
        let names = asked.map { "title:(\($0))" }.joined(separator: " OR ")
        let named = asked.count > 1 ? "(\(names))" : names
        let question = everywhere
            ? "mediatype:(movies) AND \(named) AND title:(trailer OR teaser OR \"bande annonce\")"
            : "collection:(movie_trailers) AND \(named)"
        var components = URLComponents(string: "https://archive.org/advancedsearch.php")!
        components.queryItems = [
            URLQueryItem(name: "q", value: question),
            URLQueryItem(name: "fl[]", value: "identifier"), URLQueryItem(name: "fl[]", value: "title"),
            URLQueryItem(name: "fl[]", value: "year"), URLQueryItem(name: "fl[]", value: "language"),
            URLQueryItem(name: "rows", value: "50"), URLQueryItem(name: "sort[]", value: "downloads desc"),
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

    /// The trailers of this film among the answers, the best first. The name
    /// of the video must begin with one of the whole names of the film, and
    /// say after it nothing but what a trailer says: "Dune" is not "Dune: Part
    /// Two", and "Avatar" is not a video about Pandora. A year written in the
    /// name of the video must be that of the film; the year the archive files
    /// the trailer under may precede it, as a trailer precedes its film.
    /// A video that carries no year at all is refused when that of the film is
    /// known: "The Count of Monte Cristo" was filmed ten times. `anyVideo`
    /// also refuses one whose name does not say it is a trailer: outside the
    /// collection, it can be the film.
    public static func ranked(_ candidates: [Candidate], titles: [String], year: Int?,
                              interface: String, original: String?, anyVideo: Bool = false) -> [Candidate] {
        let names = titles.map { TrailerTitleMatch.nameWords(ofCatalogueName: $0) }.filter { !$0.isEmpty }
        guard !names.isEmpty else { return [] }
        var kept: [(candidate: Candidate, rank: Int)] = []
        for (position, candidate) in candidates.enumerated() {
            let parts = TrailerTitleMatch.split(candidate.title)
            let words = TrailerTitleMatch.withoutArticle(TrailerTitleMatch.words(parts.outside))
            guard let rest = names.lazy.compactMap({ wanted -> ArraySlice<String>? in
                guard words.count >= wanted.count, Array(words.prefix(wanted.count)) == wanted else { return nil }
                let rest = words.dropFirst(wanted.count)
                // « Dune 2 Official Trailer » is of another film; « Dune
                // Trailer 2 » is of this one.
                if let first = rest.first, first.utf8.count <= 2, Int(first) != nil { return nil }
                let says = rest.allSatisfy { word in
                    tail.contains(word) || TrailerTitleMatch.isMark(word) || (word.utf8.count <= 2 && Int(word) != nil)
                        || (year != nil && TrailerTitleMatch.isYear(word))
                }
                return says ? rest : nil
            }).first else { continue }
            if let year {
                let written = parts.bracketed.compactMap { TrailerTitleMatch.year(in: $0) }.first
                    ?? rest.lazy.filter { TrailerTitleMatch.isYear($0) }.compactMap { Int($0) }.first
                if let written, abs(written - year) > 1 { continue }
                if written == nil, let filed = candidate.year, !(year - 3...year + 1).contains(filed) { continue }
                // Films of the same name are many, and a video without a year can
                // be the trailer of any of them.
                if written == nil, candidate.year == nil { continue }
            } else if anyVideo { continue }
            if anyVideo, !TrailerSpeech.namesATrailer(candidate.title) { continue }
            let distance = speech(of: candidate).rank(interface: interface, original: original)
            guard distance <= TrailerSpeech.farthestLookedUp else { continue }
            let teaser = rest.contains("teaser") ? 1 : 0
            kept.append((candidate, distance * 10_000 + teaser * 1_000 + position))
        }
        return kept.sorted { $0.rank < $1.rank }.map(\.candidate)
    }

    /// What its name says it speaks, then what the archive files it under.
    public static func speech(of candidate: Candidate) -> TrailerSpeech {
        let said = TrailerSpeech.read(candidate.title)
        if said == .original, let language = candidate.language { return .spoken(language) }
        return said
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
            // Files of other codecs are filed as MPEG4 too, and say so in their name only.
            guard !["x265", "h265", "h.265", "hevc", "av1", "vp9", "10bit", "10-bit"].contains(where: { lower.contains($0) }) else { continue }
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

/// A trailer that was looked up: a stream, or a video of YouTube.
public struct TrailerCandidate: Codable, Equatable, Sendable {
    private var stream: String?
    private var video: String?
    public var speech: TrailerSpeech

    public init(stream: URL, speech: TrailerSpeech) { self.stream = stream.absoluteString; self.speech = speech }
    public init(video: YouTubeTrailer, speech: TrailerSpeech) { self.video = video.videoID; self.speech = speech }

    /// Nil when it no longer reads as one.
    public var route: TrailerPreviewRoute? {
        if let video = video.flatMap({ YouTubeTrailer(videoID: $0) }) { return .youtube(video) }
        if let url = stream.flatMap({ URL(string: $0) }), case .native = TrailerPreviewRoute.resolve(url) { return .native(url) }
        return nil
    }
}

/// What a fiche can play as its trailer, from what is known when it is asked.
public struct TrailerPlan: Equatable, Sendable {
    /// What the provider names.
    public var provider: TrailerPreviewRoute
    /// What YouTube says of its video, once asked.
    public var providerVideo: YouTubeVideo?
    /// The language of the film, when it is known.
    public var originalLanguage: String?
    /// What was found elsewhere.
    public var found: [TrailerCandidate]

    public init(provider: TrailerPreviewRoute, providerVideo: YouTubeVideo? = nil,
                originalLanguage: String? = nil, found: [TrailerCandidate] = []) {
        self.provider = provider; self.providerVideo = providerVideo
        self.originalLanguage = originalLanguage; self.found = found
    }

    /// Everything this device can play, the best first: the next one is tried
    /// when one does not answer. A stream of the provider carries no language:
    /// it never comes before a trailer that speaks the language of the
    /// interface (« un flux fournisseur sans langue connue … ne doit pas
    //  écraser une VF incrustable disponible », David 6/12), and stays first
    /// when nothing better is known. Then what speaks the language of the
    /// interface, or is subtitled in it, then the version of the film;
    /// YouTube, where it plays inside the application, comes before the other
    /// sites. Never the film itself, and never a page opened outside.
    public func routes(playsYouTube: Bool, interface: String) -> [TrailerPreviewRoute] {
        var ranked: [(route: TrailerPreviewRoute, rank: Int)] = []
        var speaksTheInterface = false
        for (position, candidate) in found.enumerated() {
            guard let route = candidate.route else { continue }
            let distance = candidate.speech.rank(interface: interface, original: originalLanguage)
            guard distance <= TrailerSpeech.farthestLookedUp else { continue }
            var elsewhere = 500
            if case .youtube = route {
                guard playsYouTube else { continue }
                elsewhere = 100
            }
            speaksTheInterface = speaksTheInterface || distance <= 1
            ranked.append((route, distance * 1_000 + elsewhere + min(position, 99)))
        }
        switch provider {
        case .native: ranked.append((provider, speaksTheInterface ? 1_700 : -1))
        case .youtube where playsYouTube && providerVideo?.unusable != true:
            let speech = providerVideo?.speech ?? .original
            ranked.append((provider, speech.rank(interface: interface, original: originalLanguage) * 1_000))
        default: break
        }
        var routes: [TrailerPreviewRoute] = []
        for candidate in ranked.sorted(by: { $0.rank < $1.rank }) where !routes.contains(candidate.route) { routes.append(candidate.route) }
        return routes
    }
}
