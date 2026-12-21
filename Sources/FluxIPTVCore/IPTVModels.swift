import Foundation

public enum IPTVSourceKind: String, Codable, Sendable {
    case xtream
    case m3uURL
    case m3uFile
}

public enum IPTVMediaKind: String, Codable, CaseIterable, Sendable {
    case live
    case movie
    case series

    public var frenchTitle: String {
        switch self {
        case .live: return "Chaînes TV"
        case .movie: return "Films"
        case .series: return "Séries"
        }
    }
}

public struct IPTVItem: Identifiable, Hashable, Codable, Sendable {
    public let id: String
    public let sourceID: UUID
    public let name: String
    public let group: String
    // The addresses are kept as their text: a URL weighs about 400 bytes in
    // memory, its text about 100, and a catalogue keeps one or two per title
    // (92 000 entries of a list: 74 MB of URLs). The URL is built again when it
    // is read, by the few tiles on screen; the artwork cache keys on the text.
    private let logo: String?
    private let backdrop: String?
    private let direct: String?
    public let epgChannelID: String?
    public let xtreamStreamID: String?
    public let fileExtension: String?
    public let details: IPTVDetails
    public let seasonNumber: Int?
    public let episodeNumber: Int?
    public let kind: IPTVMediaKind
    /// True for a series catalogue entry; false for a playable episode.
    public let isSeriesCollection: Bool
    /// The number of a channel in the list of its provider, and the days it
    /// can be watched again, when the list gives them. Small integers, not
    /// texts: every title of a catalogue carries the room for them.
    public let channelNumber: Int32?
    public let catchupDays: UInt8?
    /// Only present when the source explicitly describes an archive route.
    public let catchup: IPTVCatchup?
    /// The day the provider added the title to its list, counted from the
    /// first of January 2000, when the list gives it («added» or
    /// «last_modified»). A small integer, like the two above: the order «les
    /// plus récents» sorts by it without reading a single text (lot C,
    /// mission 0.9.64).
    public let addedOn: UInt16?

    public var logoURL: URL? { Self.url(logo) }
    /// Whether a picture was given for it, without building its address.
    public var hasPicture: Bool { logo?.isEmpty == false }
    /// Optional wide artwork supplied by the provider.
    public var backdropURL: URL? { Self.url(backdrop) }
    public var directURL: URL? { Self.url(direct) }

    public init(
        id: String, sourceID: UUID, name: String, group: String,
        logoURL: URL?, kind: IPTVMediaKind, directURL: URL?,
        xtreamStreamID: String?, fileExtension: String?, isSeriesCollection: Bool = false, backdropURL: URL? = nil, details: IPTVDetails = IPTVDetails(), seasonNumber: Int? = nil, episodeNumber: Int? = nil, epgChannelID: String? = nil,
        channelNumber: Int? = nil, catchupDays: Int? = nil, addedOn: Int? = nil, catchup: IPTVCatchup? = nil
    ) {
        self.id = id
        self.sourceID = sourceID
        self.name = name
        self.group = group
        self.logo = logoURL?.absoluteString
        self.backdrop = backdropURL?.absoluteString
        self.kind = kind
        self.direct = directURL?.absoluteString
        let guideID = epgChannelID?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.epgChannelID = kind == .live && guideID?.isEmpty == false ? guideID : nil
        self.xtreamStreamID = xtreamStreamID
        self.fileExtension = fileExtension
        self.isSeriesCollection = isSeriesCollection
        self.details = details
        self.seasonNumber = seasonNumber
        self.episodeNumber = episodeNumber
        self.channelNumber = kind == .live ? channelNumber.flatMap { (1..<100_000).contains($0) ? Int32($0) : nil } : nil
        self.catchupDays = kind == .live ? catchupDays.flatMap { $0 > 0 ? UInt8(min($0, 90)) : nil } : nil
        self.catchup = kind == .live ? catchup : nil
        self.addedOn = addedOn.flatMap { (0..<65_536).contains($0) ? UInt16($0) : nil }
    }

    private static func url(_ text: String?) -> URL? {
        guard let text else { return nil }
        return URL(string: text)
    }
}

public struct IPTVDetails: Hashable, Codable, Sendable {
    public var synopsis: String?
    public var year: String?
    public var duration: String?
    public var rating: String?
    public var genre: String?
    public var cast: String?
    public var director: String?
    /// The title of the film in its own language, and its number in The Movie
    /// Database: what its trailer is looked up with.
    public var originalTitle: String?
    public var tmdbID: String?
    /// Kept as its text, as the addresses of a title are.
    private var trailer: String?
    public var trailerURL: URL? {
        get { trailer.flatMap { URL(string: $0) } }
        set { trailer = newValue?.absoluteString }
    }
    public init(synopsis: String? = nil, year: String? = nil, duration: String? = nil, rating: String? = nil, genre: String? = nil, cast: String? = nil, director: String? = nil, trailerURL: URL? = nil, originalTitle: String? = nil, tmdbID: String? = nil) {
        self.synopsis = synopsis; self.year = year; self.duration = duration; self.rating = rating; self.genre = genre; self.cast = cast; self.director = director; self.trailer = trailerURL?.absoluteString
        self.originalTitle = originalTitle; self.tmdbID = tmdbID
    }
    public func fillingMissing(from fallback: IPTVDetails) -> IPTVDetails {
        var filled = IPTVDetails(synopsis: synopsis ?? fallback.synopsis, year: year ?? fallback.year, duration: duration ?? fallback.duration, rating: rating ?? fallback.rating, genre: genre ?? fallback.genre, cast: cast ?? fallback.cast, director: director ?? fallback.director,
                                 originalTitle: originalTitle ?? fallback.originalTitle, tmdbID: tmdbID ?? fallback.tmdbID)
        filled.trailer = TrailerPreviewRoute.preferredURL(from: [trailerURL, fallback.trailerURL].compactMap { $0 })?.absoluteString
            ?? trailer ?? fallback.trailer
        return filled
    }
}

/// How a title is kept on the device (`PackedCatalog`): what it has, told in
/// one or two figures, then each of these fields in this order. Another order
/// or another field is another way of writing, and takes another number there.
extension IPTVItem {
    func write(to writer: inout PackedWriter) {
        var held = IPTVMediaKind.allCases.firstIndex(of: kind) ?? 0
        func hold(_ place: Int, _ present: Bool) { if present { held |= 1 << place } }
        hold(2, isSeriesCollection); hold(3, logo != nil); hold(4, xtreamStreamID != nil); hold(5, fileExtension != nil); hold(6, addedOn != nil)
        hold(7, details != IPTVDetails()); hold(8, epgChannelID != nil); hold(9, channelNumber != nil); hold(10, catchupDays != nil)
        hold(11, catchup != nil); hold(12, direct != nil); hold(13, backdrop != nil); hold(14, seasonNumber != nil); hold(15, episodeNumber != nil)
        writer.add(count: held)
        writer.add(sourceID.uuidString, .source); writer.add(id, .id); writer.add(name, .name); writer.add(shared: group)
        if let logo { writer.add(logo, .logo) }
        if let xtreamStreamID { writer.add(xtreamStreamID, .stream) }
        if let fileExtension { writer.add(shared: fileExtension) }
        if let addedOn { writer.add(count: Int(addedOn)) }
        if details != IPTVDetails() { details.write(to: &writer) }
        if let epgChannelID { writer.add(epgChannelID, .guide) }
        if let channelNumber { writer.add(number: Int(channelNumber)) }
        if let catchupDays { writer.add(count: Int(catchupDays)) }
        // Few lists say how their past programmes are asked for, and those
        // that do say the same for each channel.
        if let catchup { writer.add(shared: (try? JSONEncoder().encode(catchup)).map { String(decoding: $0, as: UTF8.self) } ?? "") }
        if let direct { writer.add(direct, .direct) }
        if let backdrop { writer.add(backdrop, .backdrop) }
        if let seasonNumber { writer.add(number: seasonNumber) }
        if let episodeNumber { writer.add(number: episodeNumber) }
    }

    init?(from reader: inout PackedReader) {
        guard let held = reader.count(), held & 3 < IPTVMediaKind.allCases.count, held < 1 << 16,
              let source = reader.source(), let id = reader.text(.id), let name = reader.text(.name), let group = reader.sharedText() else { return nil }
        func has(_ place: Int) -> Bool { held & 1 << place != 0 }
        self.id = id; self.name = name; self.group = group; sourceID = source
        kind = IPTVMediaKind.allCases[held & 3]
        isSeriesCollection = has(2)
        // A field that is said to be there and is not makes the file void.
        var whole = true
        func read<Value>(_ place: Int, _ value: () -> Value?) -> Value? {
            guard has(place) else { return nil }
            let value = value()
            if value == nil { whole = false }
            return value
        }
        logo = read(3) { reader.text(.logo) }
        xtreamStreamID = read(4) { reader.text(.stream) }
        fileExtension = read(5) { reader.sharedText() }
        addedOn = read(6) { reader.count().flatMap(UInt16.init(exactly:)) }
        details = read(7) { IPTVDetails(from: &reader) } ?? IPTVDetails()
        epgChannelID = read(8) { reader.text(.guide) }
        channelNumber = read(9) { reader.number().flatMap(Int32.init(exactly:)) }
        catchupDays = read(10) { reader.count().flatMap(UInt8.init(exactly:)) }
        catchup = read(11) { reader.catchup() }
        direct = read(12) { reader.text(.direct) }
        backdrop = read(13) { reader.text(.backdrop) }
        seasonNumber = read(14) { reader.number() }
        episodeNumber = read(15) { reader.number() }
        guard whole else { return nil }
    }
}

extension IPTVDetails {
    fileprivate func write(to writer: inout PackedWriter) {
        let own: [(String?, PackedField)] = [(synopsis, .synopsis), (duration, .duration), (cast, .cast), (director, .director),
                                             (originalTitle, .original), (tmdbID, .tmdb), (trailer, .trailer)]
        // Alike from one title to another.
        let common = [year, rating, genre]
        var held = 0
        for (place, field) in own.enumerated() where field.0 != nil { held |= 1 << place }
        for (place, field) in common.enumerated() where field != nil { held |= 1 << (place + own.count) }
        writer.add(count: held)
        for case let (text?, field) in own { writer.add(text, field) }
        for case let text? in common { writer.add(shared: text) }
    }
    fileprivate init?(from reader: inout PackedReader) {
        guard let held = reader.count(), held < 1 << 10 else { return nil }
        var whole = true
        func read(_ place: Int, _ value: () -> String?) -> String? {
            guard held & 1 << place != 0 else { return nil }
            let value = value()
            if value == nil { whole = false }
            return value
        }
        synopsis = read(0) { reader.text(.synopsis) }; duration = read(1) { reader.text(.duration) }; cast = read(2) { reader.text(.cast) }
        director = read(3) { reader.text(.director) }; originalTitle = read(4) { reader.text(.original) }; tmdbID = read(5) { reader.text(.tmdb) }
        trailer = read(6) { reader.text(.trailer) }
        year = read(7) { reader.sharedText() }; rating = read(8) { reader.sharedText() }; genre = read(9) { reader.sharedText() }
        guard whole else { return nil }
    }
}

/// One credit explicitly supplied by the source. A missing character, job,
/// or portrait stays absent; the app never infers a person from a film title.
public struct IPTVPersonCredit: Identifiable, Hashable, Codable, Sendable {
    public let name: String
    public let role: String?
    private let portrait: String?
    public var portraitURL: URL? { portrait.flatMap { URL(string: $0) } }
    public var id: String { StableID.hash(name.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()) }

    public init(name: String, role: String? = nil, portraitURL: URL? = nil) {
        self.name = name
        self.role = role
        portrait = portraitURL?.absoluteString
    }
}

/// Rich credits live on the few fetched title details, not on every item of
/// a large catalogue. The order within a category is the provider's order.
public struct IPTVTitleCredits: Hashable, Codable, Sendable {
    public var cast: [IPTVPersonCredit]
    public var directors: [IPTVPersonCredit]
    public var producers: [IPTVPersonCredit]
    public var isEmpty: Bool { cast.isEmpty && directors.isEmpty && producers.isEmpty }

    public init(cast: [IPTVPersonCredit] = [], directors: [IPTVPersonCredit] = [], producers: [IPTVPersonCredit] = []) {
        self.cast = Self.merge(cast, [])
        self.directors = Self.merge(directors, [])
        self.producers = Self.merge(producers, [])
    }

    /// Legacy Xtream responses contain only comma-separated names. These
    /// are still useful credits, without invented characters or portraits.
    public init(details: IPTVDetails) {
        func names(_ text: String?) -> [IPTVPersonCredit] {
            TitleFacts.people(text, limit: Int.max).filter { $0.lowercased() != "null" }
                .map { IPTVPersonCredit(name: $0) }
        }
        self.init(cast: names(details.cast), directors: names(details.director))
    }

    public func fillingMissing(from fallback: IPTVTitleCredits) -> IPTVTitleCredits {
        IPTVTitleCredits(cast: Self.merge(cast, fallback.cast),
                         directors: Self.merge(directors, fallback.directors),
                         producers: Self.merge(producers, fallback.producers))
    }

    private static func merge(_ preferred: [IPTVPersonCredit], _ fallback: [IPTVPersonCredit]) -> [IPTVPersonCredit] {
        var result: [IPTVPersonCredit] = []
        var positions: [String: Int] = [:]
        for person in preferred + fallback {
            let name = person.name.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !name.isEmpty, name != "0", name.lowercased() != "null" else { continue }
            let key = name.lowercased()
            if let index = positions[key] {
                let existing = result[index]
                result[index] = IPTVPersonCredit(name: existing.name, role: existing.role ?? person.role,
                                                portraitURL: existing.portraitURL ?? person.portraitURL)
            } else {
                positions[key] = result.count
                result.append(IPTVPersonCredit(name: name, role: person.role, portraitURL: person.portraitURL))
            }
        }
        return result
    }
}

/// What a source tells of one title when it is asked about it alone: its
/// details, and the wide picture that a list of titles seldom carries. Kept
/// for the few titles asked about, never for a whole catalogue: a field more
/// in `IPTVDetails` would weigh on each of the tens of thousands of titles.
public struct IPTVTitleInfo: Hashable, Codable, Sendable {
    public internal(set) var playbackExtension: String?
    public internal(set) var directMediaURL: URL?
    /// What the source says of the picture and the sound of the title
    /// ("4K", "Dolby Vision", "5.1"), of its country and of the day it came
    /// out. Optional: a title kept by an earlier version has none of them.
    public internal(set) var technical: [String]?
    public internal(set) var country: String?
    public internal(set) var released: String?
    public var details: IPTVDetails
    public var credits: IPTVTitleCredits
    /// Kept as its text, as the addresses of a title are.
    private var backdrop: String?
    public var backdropURL: URL? {
        get { backdrop.flatMap { URL(string: $0) } }
        set { backdrop = newValue?.absoluteString }
    }
    public init(details: IPTVDetails, backdropURL: URL? = nil, credits: IPTVTitleCredits = IPTVTitleCredits()) {
        self.details = details
        self.credits = credits.fillingMissing(from: IPTVTitleCredits(details: details))
        backdrop = backdropURL?.absoluteString
    }
    /// What a title of a list knows of itself.
    public init(item: IPTVItem) {
        self.init(details: item.details, backdropURL: item.backdropURL)
    }
}

public struct IPTVSeason: Identifiable, Hashable, Codable, Sendable {
    public let number: Int
    public let episodes: [IPTVItem]
    /// What the source says of the season itself, when it does: its name,
    /// its summary, its picture.
    public var name: String? = nil
    public var overview: String? = nil
    public var coverURL: URL? = nil
    /// The picture and the sound of the episodes the source describes, by
    /// the id of the episode: kept here, not on each title of a catalogue.
    public var technical: [String: [String]] = [:]
    public var id: Int { number }

    /// The name of the season worth showing beside its number: none when it
    /// only says the number again ("Saison 1", "Season 01", "S1").
    public var ownName: String? {
        guard let name = name?.trimmingCharacters(in: .whitespacesAndNewlines), !name.isEmpty else { return nil }
        let plain = name.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
        let numbered = #"^(saison|season|temporada|staffel|stagione|serie|series|s)?\s*0*"# + String(number) + "$"
        return plain.range(of: numbered, options: .regularExpression) == nil ? name : nil
    }
}

/// What a provider says of a subscription when it is signed in to: until
/// when, how many screens at once, a trial. Never a name nor a password.
public struct IPTVSubscription: Hashable, Codable, Sendable {
    public var expires: Date?
    public var connections: Int?
    public var isTrial: Bool?
    public var isEmpty: Bool { expires == nil && connections == nil && isTrial != true }

    public init(expires: Date? = nil, connections: Int? = nil, isTrial: Bool? = nil) {
        self.expires = expires
        self.connections = connections.flatMap { (1..<1000).contains($0) ? $0 : nil }
        self.isTrial = isTrial == true ? true : nil
    }
}

public enum IPTVError: LocalizedError, Sendable {
    case invalidURL
    case unsupportedProtocol
    case invalidPlaylist
    case invalidResponse
    case authenticationFailed
    case serverError(Int)
    case xtreamUnavailable(catalogue: Bool, redirected: Bool, https: Bool)
    case missingCredentials
    case emptyCatalog
    case subscriptionExpired
    case subscriptionDisabled

    /// The server was asked too often, and answers again after a rest.
    public var asksToWait: Bool { if case .serverError(429) = self { return true } else { return false } }

    public var errorDescription: String? {
        switch self {
        case .subscriptionExpired: return "Le fournisseur indique que l’abonnement a expiré."
        case .subscriptionDisabled: return "Le fournisseur indique que l’abonnement est désactivé."
        case .invalidURL: return "Adresse incorrecte. Vérifiez l’URL complète du fournisseur."
        case .unsupportedProtocol: return "Seules les adresses HTTP et HTTPS sont acceptées."
        case .invalidPlaylist: return "La playlist ne contient aucun flux HTTP(S) utilisable."
        case .invalidResponse: return "Le serveur a renvoyé une réponse non reconnue."
        case .authenticationFailed: return "Identifiants Xtream incorrects ou compte non autorisé."
        case .xtreamUnavailable(let catalogue, let redirected, let https):
            let stage = catalogue ? "Compte vérifié. Catalogue indisponible." : "Vérification du compte impossible."
            let scheme = https ? "HTTPS" : "HTTP"
            let route = redirected ? "Redirection suivie vers \(scheme)." : "Requête \(scheme)."
            return "HTTP 521 · \(stage) \(route)"
        case .serverError(let code): return "Le serveur a répondu avec l’erreur HTTP \(code)."
        case .missingCredentials: return "Les identifiants de cette source sont introuvables. Reconnectez-la sans la supprimer."
        case .emptyCatalog: return "Aucun contenu trouvé pour cette source."
        }
    }
}

public enum IPTVURL {
    public static func validated(_ value: String) throws -> URL {
        let cleaned = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: cleaned),
              let scheme = url.scheme?.lowercased(),
              scheme == "https" || scheme == "http" else {
            throw IPTVError.invalidURL
        }
        guard url.host?.isEmpty == false, url.user == nil, url.password == nil else {
            throw IPTVError.invalidURL
        }
        return url
    }

    public static func remoteImage(_ raw: String?) -> URL? {
        guard let raw, !raw.isEmpty, let url = try? validated(raw) else { return nil }
        return url
    }
}

/// Deterministic, non-reversible identifier; never stores a URL with tokens in favorites.
public enum StableID {
    public static func hash(_ value: String) -> String {
        var result: UInt64 = 0xcbf29ce484222325
        for byte in value.utf8 {
            result = (result ^ UInt64(byte)) &* 0x100000001b3
        }
        return String(result, radix: 16)
    }
}


/// Process-local cache only. The caller owns synchronization (the macOS library
/// is MainActor-isolated). Never encode or persist this cache.
struct SessionCredentialCache<Value> {
    private var values: [UUID: Value] = [:]

    func cached(for sourceID: UUID) -> Value? { values[sourceID] }

    mutating func load(for sourceID: UUID, using read: () throws -> Value) rethrows -> Value {
        if let existing = values[sourceID] { return existing }
        let value = try read()
        values[sourceID] = value
        return value
    }

    mutating func store(_ value: Value, for sourceID: UUID) {
        values[sourceID] = value
    }

    mutating func remove(for sourceID: UUID) {
        values.removeValue(forKey: sourceID)
    }
}
