import Foundation

/// Local organisation shared by the Apple and web clients. Only opaque catalogue identifiers
/// cross a backup; provider addresses, passwords, parental credentials and caches never do.
public struct PersonalLibraryDocument: Codable, Equatable, Sendable {
    public static let schemaVersion = 1
    public var schemaVersion: Int = Self.schemaVersion
    public var activeProfileID: String
    public var profiles: [PersonalProfile]
    public init(profiles: [PersonalProfile] = [PersonalProfile(id: "principal", name: "Principal")], activeProfileID: String = "principal") {
        self.profiles = profiles; self.activeProfileID = activeProfileID
    }
    public var activeProfile: PersonalProfile? { profiles.first { $0.id == activeProfileID } }
    public func validated() throws -> Self {
        guard schemaVersion == Self.schemaVersion, (1...12).contains(profiles.count), profiles.contains(where: { !$0.isChild }),
              profiles.contains(where: { $0.id == activeProfileID }), Set(profiles.map(\.id)).count == profiles.count else {
            throw PersonalLibraryError.invalid("Profils, version ou profil actif invalides.")
        }
        for profile in profiles { try profile.validate() }; return self
    }
}

public enum PersonalLibraryError: LocalizedError, Equatable {
    case invalid(String)
    public var errorDescription: String? { if case .invalid(let message) = self { return message }; return nil }
}

public struct PersonalPreferences: Codable, Equatable, Sendable {
    public static let sections = ["continue", "followed", "favorites", "recent", "live", "collections", "smart"]
    public var hideSpoilers = false
    public var homeSections = Self.sections
    /// Zero means no duration filter. Unknown durations must not pretend to fit.
    public var availableMinutes = 0
    public var textScale = 1.0
    public var highContrast = false
    public var reduceMotion = false
    public init() {}
    public init(from decoder: Decoder) throws {
        self.init()
        let c = try decoder.container(keyedBy: CodingKeys.self)
        hideSpoilers = try c.decodeIfPresent(Bool.self, forKey: .hideSpoilers) ?? hideSpoilers
        homeSections = try c.decodeIfPresent([String].self, forKey: .homeSections) ?? homeSections
        availableMinutes = try c.decodeIfPresent(Int.self, forKey: .availableMinutes) ?? availableMinutes
        textScale = try c.decodeIfPresent(Double.self, forKey: .textScale) ?? textScale
        highContrast = try c.decodeIfPresent(Bool.self, forKey: .highContrast) ?? highContrast
        reduceMotion = try c.decodeIfPresent(Bool.self, forKey: .reduceMotion) ?? reduceMotion
    }

}

public struct PersonalCollection: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var itemIDs: [String]
    public init(id: String = UUID().uuidString, name: String, itemIDs: [String] = []) {
        self.id = id; self.name = name; self.itemIDs = Self.unique(itemIDs)
    }
    static func unique(_ ids: [String]) -> [String] { var seen: Set<String> = []; return ids.filter { seen.insert($0).inserted } }
    public mutating func move(itemID: String, by offset: Int) {
        guard let from = itemIDs.firstIndex(of: itemID), !itemIDs.isEmpty else { return }
        let to = min(max(0, from + offset), itemIDs.count - 1); guard from != to else { return }
        itemIDs.remove(at: from); itemIDs.insert(itemID, at: to)
    }
}

public struct PersonalHiddenGroup: Codable, Equatable, Hashable, Sendable {
    public var sourceID: String
    public var name: String
    public init(sourceID: String, name: String) { self.sourceID = sourceID; self.name = name }
}

public struct PersonalSeriesFollow: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var sourceID: String
    public var name: String
    public var episodeIDs: [String]
    public var newEpisodeIDs: [String] = []
    public var initialized: Bool
    public var observedAt: Date?
    public init(id: String, sourceID: String, name: String, episodeIDs: [String]? = nil, now: Date = Date()) {
        self.id = id; self.sourceID = sourceID; self.name = name; self.episodeIDs = PersonalCollection.unique(episodeIDs ?? [])
        initialized = episodeIDs != nil; observedAt = episodeIDs == nil ? nil : now
    }
    /// Whether `observe` would change anything but its date.
    public func differs(from ids: [String]) -> Bool { !initialized || episodeIDs != PersonalCollection.unique(ids) }
    /// A failed or partial fetch must not create additions or removals. The first successful
    /// fetch establishes a baseline, instead of announcing the complete series as new.
    @discardableResult public mutating func observe(_ ids: [String], successful: Bool, now: Date = Date()) -> [String] {
        guard successful else { return [] }
        let current = PersonalCollection.unique(ids), previous = Set(episodeIDs), available = Set(current)
        let added = initialized ? current.filter { !previous.contains($0) } : []
        newEpisodeIDs = PersonalCollection.unique(newEpisodeIDs + added).filter { available.contains($0) }
        episodeIDs = current; initialized = true; observedAt = now; return added
    }
}

public struct PersonalMetadataOverride: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var title: String?
    public var synopsis: String?
    public var artworkURL: String?
    public var tmdbID: String?
    public init(id: String, title: String? = nil, synopsis: String? = nil, artworkURL: String? = nil, tmdbID: String? = nil) {
        self.id = id; self.title = title; self.synopsis = synopsis; self.artworkURL = artworkURL; self.tmdbID = tmdbID
    }
    public func applying(to item: IPTVItem) -> IPTVItem {
        var details = item.details
        if let synopsis { details.synopsis = synopsis }
        if let tmdbID { details.tmdbID = tmdbID }
        return IPTVItem(id: item.id, sourceID: item.sourceID, name: title ?? item.name, group: item.group,
                        logoURL: artworkURL.flatMap(URL.init(string:)) ?? item.logoURL, kind: item.kind,
                        directURL: item.directURL, xtreamStreamID: item.xtreamStreamID, fileExtension: item.fileExtension,
                        isSeriesCollection: item.isSeriesCollection, backdropURL: item.backdropURL, details: details,
                        seasonNumber: item.seasonNumber, episodeNumber: item.episodeNumber, epgChannelID: item.epgChannelID,
                        channelNumber: item.channelNumber.map(Int.init), catchupDays: item.catchupDays.map(Int.init),
                        addedOn: item.addedOn.map(Int.init), catchup: item.catchup)
    }
}

public struct PersonalFavoriteList: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var kind: IPTVMediaKind
    public var itemIDs: [String]
    public var isDefault: Bool
    public init(id: String, name: String, kind: IPTVMediaKind, itemIDs: [String], isDefault: Bool = false) {
        self.id = id; self.name = name; self.kind = kind; self.itemIDs = PersonalCollection.unique(itemIDs); self.isDefault = isDefault
    }
}
public struct PersonalDockSection: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var itemIDs: [String]
    public var parentID: String?
    public var symbol: String?
    public init(id: String, name: String, itemIDs: [String], parentID: String? = nil, symbol: String? = nil) {
        self.id = id; self.name = name; self.itemIDs = PersonalCollection.unique(itemIDs); self.parentID = parentID; self.symbol = symbol
    }
}
public struct PersonalProgress: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var seconds: Double
    public var duration: Double
    public var completed: Bool
    public var updated: Date
    public var resumeAt: Double?
    public var seriesID: String?
    public var season: Int?
    public var episode: Int?
    public init(id: String, seconds: Double, duration: Double, completed: Bool, updated: Date = Date(), resumeAt: Double? = nil, seriesID: String? = nil, season: Int? = nil, episode: Int? = nil) {
        self.id = id; self.seconds = seconds; self.duration = duration; self.completed = completed; self.updated = updated; self.resumeAt = resumeAt
        self.seriesID = seriesID; self.season = season; self.episode = episode
    }
}
public struct PersonalAudioPreferences: Codable, Equatable, Sendable {
    public var audioLanguage = "auto"
    public var subtitleLanguage = "auto"
    public var subtitleMode = "auto"
    public init() {}
    public init(_ policy: PlaybackLanguagePolicy) {
        audioLanguage = policy.audioLanguages.first ?? "auto"
        subtitleLanguage = policy.subtitleLanguage ?? "auto"
        switch policy.subtitles {
        case .remembered: subtitleMode = "auto"
        case .off: subtitleMode = "off"
        case .preferred: subtitleMode = "always"
        case .forced: subtitleMode = "forced"
        }
    }
    public var policy: PlaybackLanguagePolicy {
        var result = PlaybackLanguagePolicy()
        result.audioLanguages = audioLanguage == "auto" ? [] : [audioLanguage]
        result.subtitleLanguage = subtitleLanguage == "auto" ? nil : subtitleLanguage
        switch subtitleMode {
        case "off": result.subtitles = .off
        case "always": result.subtitles = .preferred
        case "forced": result.subtitles = .forced
        default: result.subtitles = .remembered
        }
        return result
    }
}
public struct PersonalPortableState: Codable, Equatable, Sendable {
    public var favoriteLists: [PersonalFavoriteList] = []
    public var dockSections: [PersonalDockSection] = []
    public var history: [PersonalProgress] = []
    public var audioPreferences = PersonalAudioPreferences()
    public init() {}
}

public struct PersonalProfile: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var isChild: Bool
    public var allowedIDs: Set<String> = []
    public var hiddenIDs: Set<String> = []
    public var hiddenGroups: [PersonalHiddenGroup] = []
    public var collections: [PersonalCollection] = []
    public var followedSeries: [PersonalSeriesFollow] = []
    public var overrides: [PersonalMetadataOverride] = []
    public var smartShelves: [SmartShelfRule] = []
    public var preferences = PersonalPreferences()
    public var portableState = PersonalPortableState()
    public init(id: String = UUID().uuidString, name: String, isChild: Bool = false) { self.id = id; self.name = name; self.isChild = isChild }
    public func canPlay(itemID: String, group: String = "", sourceID: String = "", seriesID: String? = nil) -> Bool {
        guard !hiddenIDs.contains(itemID), !hiddenGroups.contains(PersonalHiddenGroup(sourceID: sourceID, name: group)),
              seriesID.map({ !hiddenIDs.contains($0) }) ?? true else { return false }
        return !isChild || allowedIDs.contains(itemID) || (seriesID.map { allowedIDs.contains($0) } ?? false)
    }
    public func allows(_ item: IPTVItem, seriesID: String? = nil) -> Bool {
        canPlay(itemID: item.id, group: item.group, sourceID: item.sourceID.uuidString, seriesID: seriesID)
    }
    public func corrected(_ item: IPTVItem) -> IPTVItem { overrides.first { $0.id == item.id }?.applying(to: item) ?? item }
    public func hidesSpoilers(for id: String) -> Bool { preferences.hideSpoilers && !portableState.history.contains { $0.id == id && $0.completed } }
    public mutating func setHidden(_ ids: Set<String>, hidden: Bool) { if hidden { hiddenIDs.formUnion(ids) } else { hiddenIDs.subtract(ids) } }

    public func validate() throws {
        try PersonalLibraryValidation.id(id); try PersonalLibraryValidation.text(name, limit: 60)
        try PersonalLibraryValidation.ids(Array(allowedIDs)); try PersonalLibraryValidation.ids(Array(hiddenIDs))
        guard hiddenGroups.count <= 5000, Set(hiddenGroups).count == hiddenGroups.count else { throw PersonalLibraryError.invalid("Catégories masquées invalides.") }
        for group in hiddenGroups { try PersonalLibraryValidation.id(group.sourceID); try PersonalLibraryValidation.text(group.name, limit: 256) }
        try PersonalLibraryValidation.unique(collections.map(\.id), limit: 500)
        for collection in collections { try PersonalLibraryValidation.text(collection.name, limit: 60); try PersonalLibraryValidation.ids(collection.itemIDs, limit: 10000) }
        try PersonalLibraryValidation.unique(followedSeries.map(\.id), limit: 2000)
        for series in followedSeries {
            try PersonalLibraryValidation.id(series.sourceID); try PersonalLibraryValidation.text(series.name, limit: 256)
            try PersonalLibraryValidation.ids(series.episodeIDs, limit: 10000); try PersonalLibraryValidation.ids(series.newEpisodeIDs, limit: 10000)
            guard Set(series.newEpisodeIDs).isSubset(of: Set(series.episodeIDs)) else { throw PersonalLibraryError.invalid("Nouveaux épisodes absents de la série.") }
        }
        try PersonalLibraryValidation.unique(overrides.map(\.id), limit: 10000)
        for override in overrides {
            if let title = override.title { try PersonalLibraryValidation.text(title, limit: 256) }
            if let synopsis = override.synopsis { try PersonalLibraryValidation.text(synopsis, limit: 10000, empty: true) }
            if let artwork = override.artworkURL { _ = try PersonalLibraryValidation.publicArtworkURL(artwork) }
            if let tmdb = override.tmdbID, tmdb.range(of: "^[1-9][0-9]{0,9}$", options: .regularExpression) == nil { throw PersonalLibraryError.invalid("Identifiant TMDB invalide.") }
        }
        try PersonalLibraryValidation.unique(smartShelves.map(\.id), limit: 100)
        for shelf in smartShelves {
            guard shelf.isValid else { throw PersonalLibraryError.invalid("Règle de dossier automatique invalide.") }
            try PersonalLibraryValidation.text(shelf.name, limit: 60); try PersonalLibraryValidation.text(shelf.query.text, limit: 256, empty: true)
            try PersonalLibraryValidation.text(shelf.query.genre, limit: 100, empty: true); try PersonalLibraryValidation.text(shelf.query.person, limit: 100, empty: true)
        }
        guard Set(preferences.homeSections).isSubset(of: Set(PersonalPreferences.sections)), Set(preferences.homeSections).count == preferences.homeSections.count,
              (0...1440).contains(preferences.availableMinutes), preferences.textScale.isFinite, (1...1.6).contains(preferences.textScale) else { throw PersonalLibraryError.invalid("Préférences invalides.") }
        try PersonalLibraryValidation.validatePortable(portableState)
    }
}

public struct PersonalCatalogueChanges: Codable, Equatable, Sendable {
    public var sourceID: String
    public var initialized: Bool
    public var addedIDs: [String]
    public var removedIDs: [String]
    public var observedAt: Date
    public static func compare(sourceID: String, previous: Set<String>?, current: Set<String>, now: Date = Date()) -> Self {
        Self(sourceID: sourceID, initialized: previous != nil, addedIDs: previous.map { current.subtracting($0).sorted() } ?? [],
             removedIDs: previous.map { $0.subtracting(current).sorted() } ?? [], observedAt: now)
    }
}

public enum PersonalLibraryValidation {
    public static func id(_ value: String) throws {
        guard value.range(of: "^[A-Za-z0-9._:-]{1,256}$", options: .regularExpression) != nil,
              !["__proto__", "constructor", "prototype"].contains(value) else { throw PersonalLibraryError.invalid("Identifiant opaque invalide.") }
    }
    static func text(_ value: String, limit: Int, empty: Bool = false) throws {
        guard value.utf16.count <= limit, empty || !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              value.range(of: "[\\x00-\\x08\\x0b\\x0c\\x0e-\\x1f]", options: .regularExpression) == nil,
              value.range(of: "(?i)\\b(?:https?|rtsp|rtmp|ftp)://|\\b(?:password|passwd|access_token|api_key)\\s*[=:]", options: .regularExpression) == nil else {
            throw PersonalLibraryError.invalid("Texte invalide, adresse ou secret interdit.")
        }
    }
    static func ids(_ values: [String], limit: Int = 100000) throws { try unique(values, limit: limit) }
    static func unique(_ values: [String], limit: Int) throws {
        guard values.count <= limit, Set(values).count == values.count else { throw PersonalLibraryError.invalid("Liste trop grande ou identifiants en double.") }
        for value in values { try id(value) }
    }
    public static func publicArtworkURL(_ value: String) throws -> URL {
        guard value.utf16.count <= 2048, let parts = URLComponents(string: value), let url = parts.url,
              ["http", "https"].contains(parts.scheme?.lowercased() ?? ""), let host = parts.host?.lowercased(), host.contains("."),
              parts.user == nil, parts.password == nil, parts.query == nil, parts.fragment == nil, parts.port == nil,
              !host.contains(":"), host.range(of: "^[0-9.]+$", options: .regularExpression) == nil,
              ![".local", ".localhost", ".internal", ".lan"].contains(where: host.hasSuffix),
              parts.path.range(of: "(?i)/(?:live|movie|series|player_api|xmltv|playlist|token|password)(?:[/.]|$)", options: .regularExpression) == nil,
              parts.path.range(of: "(?i)\\.(?:png|jpe?g|webp|avif|gif)$", options: .regularExpression) != nil else {
            throw PersonalLibraryError.invalid("Choisissez une image publique sans identifiant ni paramètre.")
        }
        return url
    }
    static func validatePortable(_ state: PersonalPortableState) throws {
        try unique(state.favoriteLists.map(\.id), limit: 500)
        for list in state.favoriteLists { try text(list.name, limit: 60); try ids(list.itemIDs) }
        try unique(state.dockSections.map(\.id), limit: 500)
        let sections = Dictionary(uniqueKeysWithValues: state.dockSections.map { ($0.id, $0) })
        for section in state.dockSections {
            try text(section.name, limit: 60); try ids(section.itemIDs); if let symbol = section.symbol { try text(symbol, limit: 80) }
            var parent = section.parentID, seen: Set<String> = [section.id]
            while let next = parent { guard seen.insert(next).inserted, let existing = sections[next] else { throw PersonalLibraryError.invalid("Parent de dossier absent ou cycle.") }; parent = existing.parentID }
        }
        try unique(state.history.map(\.id), limit: 10000)
        for entry in state.history {
            guard entry.seconds.isFinite, entry.duration.isFinite, (0...604800).contains(entry.seconds), (0...604800).contains(entry.duration),
                  entry.duration == 0 || entry.seconds <= entry.duration, entry.updated.timeIntervalSince1970.isFinite else { throw PersonalLibraryError.invalid("Progression invalide.") }
            if let seconds = entry.resumeAt, !seconds.isFinite || !(0...604800).contains(seconds) || (entry.duration > 0 && seconds > entry.duration) {
                throw PersonalLibraryError.invalid("Progression invalide.")
            }
            if let series = entry.seriesID { try id(series) }
            if let season = entry.season, !(0...10000).contains(season) { throw PersonalLibraryError.invalid("Saison invalide.") }
            if let episode = entry.episode, !(0...100000).contains(episode) { throw PersonalLibraryError.invalid("Épisode invalide.") }
        }
        for language in [state.audioPreferences.audioLanguage, state.audioPreferences.subtitleLanguage] {
            guard language.range(of: "^(?:auto|original|off|[a-z]{2,3}(?:-[A-Za-z0-9]{2,8}){0,2})$", options: .regularExpression) != nil else { throw PersonalLibraryError.invalid("Langue invalide.") }
        }
        guard ["auto", "off", "forced", "always"].contains(state.audioPreferences.subtitleMode) else { throw PersonalLibraryError.invalid("Mode de sous-titres invalide.") }
    }
}

public struct PersonalBackup: Codable, Equatable, Sendable {
    public static let maximumBytes = 2 * 1024 * 1024
    public var format = "dockiptv-personal-library"
    public var schemaVersion = 1
    public var exportedAt: Date
    public var profiles: [PersonalProfile]
    public init(profiles: [PersonalProfile], now: Date = Date()) { self.profiles = profiles; self.exportedAt = now }
    public var summary: PersonalBackupSummary { PersonalBackupSummary(profiles: profiles.count, children: profiles.filter(\.isChild).count,
        favorites: profiles.reduce(0) { $0 + $1.portableState.favoriteLists.reduce(0) { $0 + $1.itemIDs.count } },
        collections: profiles.reduce(0) { $0 + $1.collections.count }, history: profiles.reduce(0) { $0 + $1.portableState.history.count }, corrections: profiles.reduce(0) { $0 + $1.overrides.count }) }
    public func encoded() throws -> Data {
        let encoder = Self.encoder(); let data = try encoder.encode(self); _ = try Self.preview(data); return data
    }
    public static func encoder() -> JSONEncoder {
        let encoder = JSONEncoder()
        // Keep the 2 MiB budget for data, including the order of updates within a second.
        encoder.outputFormatting = [.sortedKeys]
        encoder.dateEncodingStrategy = .custom { date, encoder in
            var value = encoder.singleValueContainer()
            // The format style truncates fractions. Round to the nearest millisecond.
            try value.encode(fractionalSeconds.format(date.addingTimeInterval(0.0005)))
        }
        return encoder
    }

    // Foundation accepts a valid prefix and rolls impossible dates into the next month.
    // Check the whole web timestamp before parsing it with a reusable value type.
    private static let timestamp = try! NSRegularExpression(
        pattern: #"\A[0-9]{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12][0-9]|3[01])T(?:[01][0-9]|2[0-3]):[0-5][0-9](:[0-5][0-9](\.[0-9]+)?)?(?:Z|[+-](?:[01][0-9]|2[0-3]):[0-5][0-9])\z"#
    )
    private static let wholeSeconds = Date.ISO8601FormatStyle()
    private static let fractionalSeconds = Date.ISO8601FormatStyle(includingFractionalSeconds: true)

    private static func backupDate(_ value: String) throws -> Date {
        let invalid = PersonalLibraryError.invalid("Date de sauvegarde invalide.")
        guard value.utf8.count <= 40,
              let match = timestamp.firstMatch(in: value, range: NSRange(value.startIndex..., in: value)),
              let year = Int(value.prefix(4)), let month = Int(value.dropFirst(5).prefix(2)),
              let day = Int(value.dropFirst(8).prefix(2)) else { throw invalid }
        let leap = year.isMultiple(of: 4) && (!year.isMultiple(of: 100) || year.isMultiple(of: 400))
        let days = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        guard day <= days[month - 1] else { throw invalid }
        var stamp = value
        if match.range(at: 1).location == NSNotFound { stamp.insert(contentsOf: ":00", at: stamp.index(stamp.startIndex, offsetBy: 16)) }
        let style = match.range(at: 2).location == NSNotFound ? wholeSeconds : fractionalSeconds
        guard let date = try? style.parse(stamp) else { throw invalid }
        return date
    }

    public static func decoder() -> JSONDecoder {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .custom { try backupDate($0.singleValueContainer().decode(String.self)) }
        return decoder
    }
    public static func preview(_ data: Data) throws -> Self {
        guard data.count <= maximumBytes else { throw PersonalLibraryError.invalid("La sauvegarde dépasse 2 Mio.") }
        let json = try JSONSerialization.jsonObject(with: data)
        try strictKeys(json, shape: "backup", depth: 0)
        let backup = try decoder().decode(Self.self, from: data)
        guard backup.format == "dockiptv-personal-library", backup.schemaVersion == 1, let first = backup.profiles.first else { throw PersonalLibraryError.invalid("Format ou version de sauvegarde non pris en charge.") }
        _ = try PersonalLibraryDocument(profiles: backup.profiles, activeProfileID: first.id).validated()
        return backup
    }
    /// Codable ignores unknown keys by default. Import rejects them recursively before decoding,
    /// including web prototype keys and payloads disguised inside an optional field.
    private static func strictKeys(_ value: Any, shape: String, depth: Int) throws {
        guard depth <= 10, let object = value as? [String: Any] else { throw PersonalLibraryError.invalid("Structure de sauvegarde invalide.") }
        let shapes: [String: [String]] = [
            "backup": ["format", "schemaVersion", "exportedAt", "profiles"],
            "profile": ["id", "name", "isChild", "allowedIDs", "hiddenIDs", "hiddenGroups", "collections", "followedSeries", "overrides", "smartShelves", "preferences", "portableState"],
            "group": ["sourceID", "name"], "collection": ["id", "name", "itemIDs"],
            "follow": ["id", "sourceID", "name", "episodeIDs", "newEpisodeIDs", "initialized", "observedAt"],
            "override": ["id", "title", "synopsis", "artworkURL", "tmdbID"],
            "shelf": ["id", "name", "kind", "query", "order", "sourceID", "languageCodes", "enabled"],
            "query": ["text", "genre", "person", "minYear", "maxYear", "minMinutes", "maxMinutes", "watched"],
            "preferences": ["hideSpoilers", "homeSections", "availableMinutes", "textScale", "highContrast", "reduceMotion"],
            "portable": ["favoriteLists", "dockSections", "history", "audioPreferences"],
            "favorite": ["id", "name", "kind", "itemIDs", "isDefault"], "dock": ["id", "name", "itemIDs", "parentID", "symbol"],
            "progress": ["id", "seconds", "duration", "completed", "updated", "resumeAt", "seriesID", "season", "episode"],
            "audio": ["audioLanguage", "subtitleLanguage", "subtitleMode"]]
        guard let allowed = shapes[shape], Set(object.keys).isSubset(of: Set(allowed)) else { throw PersonalLibraryError.invalid("Un champ de sauvegarde n’est pas autorisé.") }
        let arrays = ["profiles": "profile", "hiddenGroups": "group", "collections": "collection", "followedSeries": "follow", "overrides": "override", "smartShelves": "shelf", "favoriteLists": "favorite", "dockSections": "dock", "history": "progress"]
        let children = ["query": "query", "preferences": "preferences", "portableState": "portable", "audioPreferences": "audio"]
        for (key, child) in object {
            if let childShape = arrays[key] { guard let values = child as? [Any] else { throw PersonalLibraryError.invalid("Liste de sauvegarde invalide.") }; for value in values { try strictKeys(value, shape: childShape, depth: depth + 1) } }
            else if let childShape = children[key] { try strictKeys(child, shape: childShape, depth: depth + 1) }
            else if ["allowedIDs", "hiddenIDs", "itemIDs", "episodeIDs", "newEpisodeIDs", "homeSections", "languageCodes"].contains(key) {
                guard let values = child as? [String], Set(values).count == values.count else { throw PersonalLibraryError.invalid("Liste invalide ou identifiants en double.") }
            }
            else if child is [String: Any] { throw PersonalLibraryError.invalid("Objet inattendu dans la sauvegarde.") }
        }
    }
}
public struct PersonalBackupSummary: Equatable, Sendable {
    public let profiles: Int
    public let children: Int
    public let favorites: Int
    public let collections: Int
    public let history: Int
    public let corrections: Int
}
