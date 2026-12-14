import Foundation

/// Conservative work identities. A trailer's fuzzy title matching is deliberately
/// not used: sequels, remakes, editions, regional/+1 channels and episodes stay apart.
public struct CatalogVersions: Sendable {
    private let items: [IPTVItem]
    private let places: [String: Int32]
    private let members: [String: [Int32]]
    private let workKeys: [String: String]
    private let representativeByKey: [String: String]
    /// The work of each title that has several versions, as the place of the
    /// version that stands for it; -1 for a title alone. Empty without any.
    private let workOfPlace: [Int32]
    /// Includes removed IDs only when a current work has the same unambiguous identity.
    public let aliases: [String: String]
    public var hasGroups: Bool { !members.isEmpty }

    public init(_ items: [IPTVItem], previous: CatalogVersions? = nil) {
        var places: [String: Int32] = [:]
        var unique: [IPTVItem] = []
        unique.reserveCapacity(items.count)
        for item in items where places[item.id] == nil {
            places[item.id] = Int32(unique.count); unique.append(item)
        }
        self.init(unique, places: places, previous: previous)
    }

    init(_ items: [IPTVItem], places: [String: Int32], previous: CatalogVersions? = nil, sourceVersions: CatalogVersions? = nil) {
        self.items = items; self.places = places
        let partitions: [String: [Int32]]
        if let sourceVersions {
            var kept: [String: [Int32]] = [:]
            for (position, item) in items.enumerated() {
                if let key = sourceVersions.key(for: item.id) { kept[key, default: []].append(Int32(position)) }
            }
            partitions = kept
        } else { partitions = Self.partitions(items) }
        var members: [String: [Int32]] = [:], aliases: [String: String] = [:]
        var keys: [String: String] = [:], representatives: [String: String] = [:]
        var works: [Int32] = []
        for (key, positions) in partitions {
            guard let first = positions.min(by: { items[Int($0)].id < items[Int($1)].id }) else { continue }
            let representative = items[Int(first)].id
            representatives[key] = representative
            if positions.count > 1 {
                members[representative] = positions
                if works.isEmpty { works = [Int32](repeating: -1, count: items.count) }
                for position in positions { works[Int(position)] = first }
            }
            for position in positions {
                let id = items[Int(position)].id
                keys[id] = key
                if id != representative { aliases[id] = representative }
            }
        }
        if let previous {
            for (id, key) in previous.workKeys where places[id] == nil {
                guard let representative = representatives[key], let place = places[representative],
                      key.hasPrefix(items[Int(place)].sourceID.uuidString + "|") else { continue }
                aliases[id] = representative
                keys[id] = key
            }
        }
        self.members = members; self.aliases = aliases
        workOfPlace = works
        workKeys = keys; representativeByKey = representatives
    }

    private static func partitions(_ items: [IPTVItem]) -> [String: [Int32]] {
        struct Bucket {
            var positions: [Int32] = []
            var years: Set<Int> = []
            var directors: Set<String> = []
        }
        var buckets: [String: Bucket] = [:]
        var facts: [Int32: Identity] = [:]
        for (position, item) in items.enumerated() {
            guard let identity = Self.identity(item) else { continue }
            let place = Int32(position)
            facts[place] = identity
            buckets[identity.base, default: Bucket()].positions.append(place)
            if let year = identity.year { buckets[identity.base, default: Bucket()].years.insert(year) }
            if let director = identity.director { buckets[identity.base, default: Bucket()].directors.insert(director) }
        }
        var partitions: [String: [Int32]] = [:]
        for (base, bucket) in buckets {
            if bucket.years.count <= 1 && bucket.directors.count <= 1 {
                // Include known facts in the persistent key, so a later correction
                // cannot silently make a preference point at a different remake.
                let year = bucket.years.first.map(String.init) ?? "?"
                let director = bucket.directors.first ?? "?"
                partitions[base + "|y:" + year + "|d:" + director] = bucket.positions
            } else {
                for position in bucket.positions {
                    guard let info = facts[position] else { continue }
                    let item = items[Int(position)]
                    // Unknown facts never bridge two contradictory sets.
                    let year = info.year.map(String.init) ?? (bucket.years.count > 1 ? "id:" + item.id : "?")
                    let director = info.director ?? (bucket.directors.count > 1 ? "id:" + item.id : "?")
                    partitions[base + "|y:" + year + "|d:" + director, default: []].append(position)
                }
            }
        }
        return partitions
    }
    /// The work of the title at `place` when it has several versions here.
    func work(at place: Int32) -> Int32? {
        guard !workOfPlace.isEmpty, workOfPlace[Int(place)] >= 0 else { return nil }
        return workOfPlace[Int(place)]
    }
    /// Whether the title at `place` stands for its work in the whole kind.
    func stands(_ place: Int32) -> Bool { work(at: place).map { $0 == place } ?? true }
    /// The titles whose work another version already stands for in their own
    /// category, which `category` tells by its number.
    func hidden(category: (Int32) -> Int32?) -> Set<Int32> {
        var hidden: Set<Int32> = []
        for positions in members.values {
            guard let first = positions.first, let work = work(at: first) else { continue }
            var shown: Set<Int32> = []
            if let group = category(work) { shown.insert(group) }
            // Of another kind than the one asked for: none of these titles is.
            else { continue }
            for place in positions where place != work {
                guard let group = category(place) else { continue }
                if !shown.insert(group).inserted { hidden.insert(place) }
            }
        }
        return hidden
    }
    public func representativeID(for id: String) -> String { aliases[id] ?? id }
    public func rawItem(id: String) -> IPTVItem? { places[id].map { items[Int($0)] } }
    public func representative(for id: String) -> IPTVItem? { rawItem(id: representativeID(for: id)) }
    public func representativeID(forKey key: String) -> String? { representativeByKey[key] }
    public func key(for id: String) -> String? { workKeys[id] }

    /// Whether the title that stands at `id` is still the work that the key
    /// `former` named. A list learns the year, the director or the number of
    /// a title, another version brings them, a channel changes category: the
    /// key changes, and what was kept of the title was no longer found. A
    /// place that the provider gave to another title has neither the number
    /// nor the name of the former one. `certain`: what cannot be told is a no,
    /// for what a child may open.
    public func continues(_ former: String, at id: String, certain: Bool = false) -> Bool {
        guard let item = rawItem(id: id), let before = Self.evidence(former) else { return false }
        if let now = key(for: id).flatMap(Self.evidence) {
            guard now.scope == before.scope else { return false }
            if let number = now.number, number == before.number { return true }
            if item.kind != .live, now.number != nil, before.number != nil { return false }
        }
        // A number says no name: its place is all that is left to go by.
        guard let name = before.name else { return !certain }
        let current = Self.title(of: item).name
        return current == name || current.hasPrefix(name + " ") || name.hasPrefix(current + " ")
    }
    /// What a key tells of its work: the number of a film or the guide of a
    /// channel, and the name it was read from.
    private static func evidence(_ key: String) -> (scope: String, number: String?, name: String?)? {
        let parts = key.split(separator: "|", omittingEmptySubsequences: false)
        guard parts.count > 3 else { return nil }
        let scope = String(parts[0]) + "|" + String(parts[1]), first = parts[2]
        if first.hasPrefix("tmdb:") { return (scope, String(first), nil) }
        // A name may hold the sign that parts a key.
        if first.hasPrefix("name:"), let end = parts.lastIndex(where: { $0.hasPrefix("edition:") }) {
            return (scope, nil, String(parts[2..<end].joined(separator: "|").dropFirst(5)))
        }
        if first.hasPrefix("guide:"),
           let end = parts.indices.dropFirst(4).first(where: { parts[$0] == LiveCountry.unknownCode || parts[$0].utf8.count == 2 && parts[$0].utf8.allSatisfy { (65...90).contains($0) } }) {
            return (scope, String(first), parts[3..<end].joined(separator: "|"))
        }
        return nil
    }
    public func variants(for id: String) -> [IPTVItem] {
        let representative = representativeID(for: id)
        if let positions = members[representative] { return positions.map { items[Int($0)] } }
        return rawItem(id: representative).map { [$0] } ?? []
    }
    public func equivalentIDs(to id: String) -> Set<String> {
        let representative = representativeID(for: id)
        var ids = Set(variants(for: id).map(\.id))
        ids.insert(id); ids.insert(representative)
        return ids
    }
    /// Membership is expanded before applying language/text filters, so an old
    /// favourite of a hidden version still finds its work in the current catalogue.
    public func expanding(_ ids: Set<String>) -> Set<String> {
        guard hasGroups || !aliases.isEmpty else { return ids }
        var result = ids
        for id in ids { result.formUnion(equivalentIDs(to: id)) }
        return result
    }
    public func choice(for item: IPTVItem, preferences: CatalogVersionPreferences, languages: Set<String> = []) -> IPTVItem {
        let options = variants(for: item.id)
        guard !options.isEmpty else { return item }
        if let key = key(for: item.id), let selected = preferences.choices[key], let kept = options.first(where: { $0.id == selected }) { return kept }
        if !languages.isEmpty, let same = options.first(where: {
            let language = MediaLanguage.detectCode(in: MediaLanguage.titleLabel(of: $0.name) ?? "")
                ?? MediaLanguage.detectCode(in: $0.group)
            return language.map(languages.contains) ?? false
        }) { return same }
        // Opened from a category that lists this very version.
        if let same = options.first(where: { $0.id == item.id }) { return same }
        return representative(for: item.id) ?? options[0]
    }

    /// Only known equivalent IDs are migrated. Unknown sources/episodes survive.
    /// The latest position wins, while having watched the work stays remembered.
    public func reconciledHistory(_ history: ViewingHistory) -> ViewingHistory {
        var result = history, grouped: [String: [ViewingHistory.Entry]] = [:]
        for entry in history.entries.values { grouped[representativeID(for: entry.id), default: []].append(entry) }
        for (id, entries) in grouped where entries.count > 1 || entries.first?.id != id {
            result.reconcile(entries, into: id)
        }
        return result
    }

    /// Labels are claims from the provider's title, not a probe of the stream.
    public static func label(for item: IPTVItem) -> String { item.name }

    private struct Identity { let base: String; let year: Int?; let director: String? }
    private static let marks: Set<String> = ["4k", "uhd", "fhd", "hd", "sd", "hdr", "hdr10", "dv", "2160p", "1080p", "720p", "480p", "hevc", "h264", "h265", "x264", "x265", "avc", "bluray", "bdrip", "webrip", "webdl", "vf", "vff", "vfq", "vo", "vost", "vostfr", "multi", "french", "english", "truefrench", "aac", "ac3", "dts", "atmos"]
    private static let languageLabels: Set<String> = ["fr", "en", "es", "it", "de", "pt", "nl", "pl", "tr", "ar", "uk", "ru", "ja", "ko", "zh", "vf", "vff", "vfq", "vo", "vost", "vostfr", "multi"]
    private static func folded(_ value: String) -> String {
        value.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
    private static func plainWords(_ value: String) -> [String] {
        folded(value).split(whereSeparator: { !$0.isLetter && !$0.isNumber }).map(String.init)
    }
    private static func identity(_ item: IPTVItem) -> Identity? {
        guard item.seasonNumber == nil, item.episodeNumber == nil,
              item.kind != .series || item.isSeriesCollection else { return nil }
        if item.kind == .live, item.epgChannelID?.isEmpty != false { return nil }
        let tmdb = item.details.tmdbID?.trimmingCharacters(in: .whitespacesAndNewlines)
        let validTMDB = tmdb.map { !$0.isEmpty && $0.count <= 9 && $0.first != "0" && $0.utf8.allSatisfy { (48...57).contains($0) } } ?? false
        var year = CatalogQuery.year(item.details.year)
        // Most lists/synthetic test catalogues have no identity evidence at all:
        // do not normalize every string just to find that out.
        if item.kind != .live && !validTMDB && year == nil && !item.name.contains("(") && !item.name.contains("[") { return nil }
        let written = Self.title(of: item), name = written.name
        year = year ?? written.year
        guard !name.isEmpty else { return nil }
        let prefix = item.sourceID.uuidString + "|" + item.kind.rawValue + "|"
        if item.kind == .live {
            guard let guide = item.epgChannelID?.trimmingCharacters(in: .whitespacesAndNewlines), !guide.isEmpty else { return nil }
            let country = LiveCountry.detectCode(in: item.group) ?? LiveCountry.unknownCode
            return Identity(base: prefix + "guide:" + guide + "|" + name + "|" + country + "|" + folded(item.group), year: nil, director: nil)
        }
        let list = plainWords(name), tokens = Set(list)
        // « La Longue Marche » is no edition: only « version longue » is.
        let long = zip(list, list.dropFirst()).contains { $0 == "version" && $1 == "longue" }
        let edition = ["extended", "remastered", "imax", "uncut", "director", "longue", "theatrical"]
            .filter { $0 == "longue" ? long : tokens.contains($0) }.joined(separator: ",")
        let director = item.details.director.map(folded).flatMap { $0.isEmpty ? nil : $0 }
        if validTMDB { return Identity(base: prefix + "tmdb:" + tmdb! + "|edition:" + edition, year: year, director: director) }
        guard let year else { return nil }
        return Identity(base: prefix + "name:" + name + "|edition:" + edition, year: year, director: director)
    }

    /// The name of a title without the labels of its file, and the year that
    /// it gives between brackets.
    private static func title(of item: IPTVItem) -> (name: String, year: Int?) {
        var year: Int?
        var title = item.name.trimmingCharacters(in: .whitespacesAndNewlines)
        // Remove one explicit language prefix, only from a known label vocabulary.
        if let label = MediaLanguage.titleLabel(of: title), Self.languageLabels.contains(folded(label)),
           let range = title.range(of: label) {
            let tail = title[range.upperBound...].drop(while: { $0.isWhitespace || "|:]-–—".contains($0) })
            if !tail.isEmpty { title = String(tail) }
        }
        var clean = "", bracket = "", closing: Character?
        for character in title {
            if closing == nil, character == "(" || character == "[" {
                closing = character == "(" ? ")" : "]"; bracket = ""; continue
            }
            if let expected = closing {
                if character == expected {
                    let inside = bracket.trimmingCharacters(in: .whitespacesAndNewlines)
                    if let bracketYear = CatalogQuery.year(inside), inside.count == 4 { year = year ?? bracketYear }
                    else {
                        // « (2021 VF) »: a year among the labels of the file.
                        let parts = plainWords(inside), years = parts.filter { $0.count == 4 && (1880...2100).contains(Int($0) ?? 0) }
                        if years.count <= 1, parts.allSatisfy({ marks.contains($0) || languageLabels.contains($0) || years.contains($0) }) {
                            year = year ?? years.first.flatMap { Int($0) }
                        } else { clean += " " + String(expected == ")" ? "(" : "[") + bracket + String(expected) }
                    }
                    closing = nil
                } else { bracket.append(character) }
            } else { clean.append(character) }
        }
        if closing != nil { clean += " " + bracket }
        let words = folded(clean).split(separator: " ").map(String.init)
        var low = 0, high = words.count
        func isMark(_ place: Int, besides neighbour: Int) -> Bool {
            let word = words[place], bare = word.trimmingCharacters(in: separators)
            // Nor the sign that parted a label from the name.
            guard !bare.isEmpty else { return true }
            guard marks.contains(bare) else { return false }
            // « Johnny English » is a name; « Dune ENGLISH » and
            // « Dune | English » say the language of a file.
            guard bare == "english" || bare == "french" else { return true }
            if word != bare || words[neighbour].unicodeScalars.allSatisfy(separators.contains) { return true }
            let written = clean.split(whereSeparator: \.isWhitespace)
            return written.count == words.count && written[place] == written[place].uppercased() && clean != clean.uppercased()
        }
        while high - low > 1, isMark(high - 1, besides: high - 2) { high -= 1 }
        while high - low > 1, isMark(low, besides: low + 1) { low += 1 }
        return (words[low..<high].joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines), year)
    }
    private static let separators = CharacterSet(charactersIn: "|_-–—")
}

public struct CatalogVersionPreferences: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.catalog.versions.v1"
    private var version = 1
    public private(set) var choices: [String: String] = [:]
    public init() {}
    public static func decoded(_ data: Data?) -> Self {
        guard let data, data.count <= 2_000_000, let value = try? JSONDecoder().decode(Self.self, from: data), value.version == 1,
              value.choices.count <= 10_000,
              value.choices.allSatisfy({ !$0.key.isEmpty && $0.key.count <= 2000 && !$0.value.isEmpty && $0.value.count <= 500 }) else { return Self() }
        return value
    }
    @discardableResult public mutating func choose(_ id: String?, for item: IPTVItem, in versions: CatalogVersions) -> Bool {
        guard let key = versions.key(for: item.id), key.count <= 2000 else { return false }
        if let id {
            guard versions.variants(for: item.id).contains(where: { $0.id == id }), choices.count < 10_000 || choices[key] != nil else { return false }
            choices[key] = id
        } else { choices.removeValue(forKey: key) }
        return true
    }
    public mutating func removeSource(_ id: UUID) { choices = choices.filter { !$0.key.hasPrefix(id.uuidString + "|") } }
    /// The versions chosen for works that the list names otherwise now.
    @discardableResult public mutating func follow(_ renamed: [String: String]) -> Bool {
        var changed = false
        for (former, key) in renamed where key.count <= 2000 {
            guard let id = choices.removeValue(forKey: former) else { continue }
            if choices[key] == nil { choices[key] = id }
            changed = true
        }
        return changed
    }
}
