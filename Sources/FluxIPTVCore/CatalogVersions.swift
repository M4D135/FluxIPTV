import Foundation

/// Conservative work identities. A trailer's fuzzy title matching is deliberately
/// not used: sequels, remakes, editions, regional/+1 channels and episodes stay apart.
public struct CatalogVersions: Sendable {
    private let items: [IPTVItem]
    private let places: [String: Int32]
    private let members: [String: [Int32]]
    /// The key of the work of each title, by its place; empty without any.
    private let keyOfPlace: [String?]
    /// Those of titles that are no longer in the list, by their number.
    private let formerKeys: [String: String]
    private let representativeByKey: [String: Int32]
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
        // A corrected title keeps the work assigned by its provider. If
        // every ID is still at its own place, all the reverse tables remain
        // valid. Never expose a hidden or reordered title through these maps.
        if let sourceVersions, previous == nil, sourceVersions.formerKeys.isEmpty,
           items.count == sourceVersions.items.count,
           items.indices.allSatisfy({ items[$0].id == sourceVersions.items[$0].id }) {
            members = sourceVersions.members
            aliases = sourceVersions.aliases
            workOfPlace = sourceVersions.workOfPlace
            keyOfPlace = sourceVersions.keyOfPlace
            formerKeys = [:]
            representativeByKey = sourceVersions.representativeByKey
            return
        }
        let partitions: [Partition]
        if let sourceVersions {
            var kept: [String: [Int32]] = [:]
            for (position, item) in items.enumerated() {
                if let key = sourceVersions.key(for: item.id) { kept[key, default: []].append(Int32(position)) }
            }
            partitions = kept.map { ($0.key, $0.value) }
        } else { partitions = Self.partitions(items) }
        var members: [String: [Int32]] = [:], aliases: [String: String] = [:]
        var keys = [String?](repeating: nil, count: partitions.isEmpty ? 0 : items.count), former: [String: String] = [:]
        var representatives: [String: Int32] = [:]
        representatives.reserveCapacity(partitions.count)
        var works: [Int32] = []
        for (key, positions) in partitions {
            guard let first = positions.min(by: { items[Int($0)].id < items[Int($1)].id }) else { continue }
            representatives[key] = first
            for position in positions { keys[Int(position)] = key }
            guard positions.count > 1 else { continue }
            let representative = items[Int(first)].id
            members[representative] = positions
            if works.isEmpty { works = [Int32](repeating: -1, count: items.count) }
            for position in positions {
                works[Int(position)] = first
                if position != first { aliases[items[Int(position)].id] = representative }
            }
        }
        if let previous {
            let known = zip(previous.items, previous.keyOfPlace).compactMap { item, key in key.map { (item.id, $0) } }
            for (id, key) in known + previous.formerKeys.map({ ($0.key, $0.value) }) where places[id] == nil {
                guard let place = representatives[key], key.hasPrefix(items[Int(place)].sourceID.uuidString + "|") else { continue }
                aliases[id] = items[Int(place)].id
                former[id] = key
            }
        }
        self.members = members; self.aliases = aliases
        workOfPlace = works
        keyOfPlace = keys; formerKeys = former; representativeByKey = representatives
    }

    private typealias Partition = (key: String, positions: [Int32])
    private static func partitions(_ items: [IPTVItem]) -> [Partition] {
        struct Bucket {
            var positions: [Int32] = []
            /// The year and the director that its titles give, and whether
            /// two of them contradict each other.
            var year: Int?, years = false
            var director: String?, directors = false
            mutating func add(_ place: Int32, _ identity: Identity) {
                positions.append(place)
                if let found = identity.year { if let year { if year != found { years = true } } else { year = found } }
                if let found = identity.director { if let director { if director != found { directors = true } } else { director = found } }
            }
        }
        var buckets: [String: Bucket] = [:]
        buckets.reserveCapacity(items.count)
        var facts: [(year: Int?, director: String?)] = []
        facts.reserveCapacity(items.count)
        var reader = Reader()
        // Looked at where they stand: copied out of the list, each of them
        // is twenty texts held and let go.
        items.withUnsafeBufferPointer { items in
            for position in items.indices {
                guard let identity = reader.identity(items[position]) else { facts.append((nil, nil)); continue }
                facts.append((identity.year, identity.director))
                buckets[identity.base, default: Bucket()].add(Int32(position), identity)
            }
        }
        var partitions: [Partition] = []
        partitions.reserveCapacity(buckets.count)
        for (base, bucket) in buckets {
            if !bucket.years && !bucket.directors {
                // Include known facts in the persistent key, so a later correction
                // cannot silently make a preference point at a different remake.
                let year = bucket.year.map(String.init) ?? "?"
                let director = bucket.director ?? "?"
                partitions.append((base + "|y:" + year + "|d:" + director, bucket.positions))
            } else {
                var apart: [String: [Int32]] = [:]
                for position in bucket.positions {
                    let info = facts[Int(position)], item = items[Int(position)]
                    // Unknown facts never bridge two contradictory sets.
                    let year = info.year.map(String.init) ?? (bucket.years ? "id:" + item.id : "?")
                    let director = info.director ?? (bucket.directors ? "id:" + item.id : "?")
                    apart[base + "|y:" + year + "|d:" + director, default: []].append(position)
                }
                for (key, positions) in apart { partitions.append((key, positions)) }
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
    public func representativeID(forKey key: String) -> String? { representativeByKey[key].map { items[Int($0)].id } }
    public func key(for id: String) -> String? {
        guard let place = places[id] else { return formerKeys[id] }
        return keyOfPlace.isEmpty ? nil : keyOfPlace[Int(place)]
    }

    /// Whether the title that stands at `id` is still the work that the key
    /// `former` named. A list learns the year, the director or the number of
    /// a title, another version brings them, a channel changes category: the
    /// key changes, and what was kept of the title was no longer found. A
    /// place that the provider gave to another title has neither the number
    /// nor the name of the former one. `certain`: what cannot be told is a no,
    /// for what a child may open.
    public func continues(_ former: String, at id: String, certain: Bool = false) -> Bool {
        guard let item = rawItem(id: id), let before = Self.evidence(former) else { return false }
        let now = key(for: id).flatMap(Self.evidence)
        if let now {
            guard now.scope == before.scope else { return false }
            // The same guide is not enough for a child, nor at all where it says nothing: the « 0 »
            // that some providers give every channel without one.
            if let number = now.number, number == before.number,
               item.kind != .live || !certain && !Self.isPlaceholderGuide(number) {
                // Two years under one number: for a child, the one is not the other.
                if certain, let year = before.year,
                   let other = now.year ?? CatalogQuery.year(item.details.year) ?? Self.title(of: item).year, year != other { return false }
                return true
            }
            if item.kind != .live, now.number != nil, before.number != nil { return false }
        }
        // A number says no name: its place is all that is left to go by.
        guard let name = before.name else { return !certain }
        let written = Self.title(of: item), current = written.name
        // Two years that differ: another film, « Dune (1984) » and « Dune (2021) ».
        if let year = before.year, let other = CatalogQuery.year(item.details.year) ?? written.year, year != other { return false }
        // For a child, also the year that another version of its work gives it.
        if certain, let year = before.year, let other = now?.year, year != other { return false }
        if current == name { return true }
        // A name that only begins as the former one may be another title as well: « Cars » and
        // « Cars 2 », « Canal+ » and « Canal+ X ». Never for a child, nor under another guide.
        guard !certain, before.number == nil || now?.number == nil else { return false }
        return current.hasPrefix(name + " ") || name.hasPrefix(current + " ")
    }
    /// The year of a film or of a series: its own, or that of its work, which
    /// another version of it may give.
    static func year(of item: IPTVItem, key: String?) -> Int? {
        CatalogQuery.year(item.details.year) ?? title(of: item).year ?? key.flatMap(evidence).flatMap { $0.year }
    }
    /// The number of TMDB of a title, where its provider gives one that can be.
    static func tmdb(of item: IPTVItem) -> String? {
        guard let tmdb = item.details.tmdbID?.trimmingCharacters(in: .whitespacesAndNewlines), !tmdb.isEmpty, tmdb.utf8.count <= 9,
              tmdb.utf8.first != 48, tmdb.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return tmdb
    }
    /// Whether two names that a provider gave the same number are those of one
    /// title: what they say of its file, its picture and its language comes
    /// and goes. For the titles that nothing else tells apart: one whose name
    /// is only near, « Canal+ » and « Canal+ X », is another one.
    public static func isSameTitle(_ former: String, _ now: String) -> Bool {
        // « FR - », « 4K-FR - »: the label of its language, with the marks of its file.
        let before = title(of: withoutLabel(former)), after = title(of: withoutLabel(now))
        if let one = before.year, let other = after.year, one != other { return false }
        // « |FR| TF1 », « FR| TF1 »: a label of language before its sign, which `title(of:)` leaves.
        // A name whose first word is only like one, « En corps », keeps it.
        func words(_ name: String) -> [String] {
            let words = signedWords(name)
            var rest: Substring = name[...]
            rest = rest.drop(while: { $0.isWhitespace || $0 == "|" })
            rest = rest.drop(while: { $0.isLetter })
            rest = rest.drop(while: { $0.isWhitespace })
            return rest.first == "|" && words.count > 1 && (languageLabels.contains(words[0]) || MediaLanguage.saysLanguage(words[0]))
                ? Array(words.dropFirst()) : words
        }
        let one = words(before.name), other = words(after.name)
        return one.isEmpty || other.isEmpty ? before.name == after.name : one == other
    }
    /// A name without the label before it, when that label only says its language and the marks
    /// of its file: « 4K-FR - Dune » is « Dune »; « FR Gulli - HD » keeps its whole name.
    private static func withoutLabel(_ name: String) -> String {
        let bare = MediaLanguage.bareTitle(of: name)
        guard bare != name, name.hasSuffix(bare),
              plainWords(String(name.dropLast(bare.count))).allSatisfy({
                  languageLabels.contains($0) || marks.contains($0) || MediaLanguage.saysLanguage($0)
              }) else { return name }
        return bare
    }
    /// The words of a name, and each « + » that it holds apart: « Canal+ » and « Canal + » alike,
    /// « Ciné +1 » not « Ciné 1 ».
    private static func signedWords(_ value: String) -> [String] {
        var words: [String] = [], word = ""
        for character in folded(value) {
            if character.isLetter || character.isNumber { word.append(character); continue }
            if !word.isEmpty { words.append(word); word = "" }
            if character == "+" { words.append("+") }
        }
        if !word.isEmpty { words.append(word) }
        return words
    }
    /// What a key says of its work: its year, its number of TMDB, the name that it was read from.
    static func told(by key: String) -> (year: Int?, tmdb: String?, name: String?) {
        guard let evidence = evidence(key) else { return (nil, nil, nil) }
        return (evidence.year, evidence.number.flatMap { $0.hasPrefix("tmdb:") ? String($0.dropFirst(5)) : nil }, evidence.name)
    }
    /// What some providers write where a channel has no guide: it tells nothing of the channel.
    static func isPlaceholderGuide(_ number: String) -> Bool {
        guard number.hasPrefix("guide:") else { return false }
        let guide = number.dropFirst(6).lowercased()
        return guide.allSatisfy { $0 == "0" } || ["-", "null", "none", "nil", "n/a", "undefined"].contains(guide)
    }
    /// What a key tells of its work: the number of a film or the guide of a
    /// channel, the name it was read from, and the year of a film.
    private static func evidence(_ key: String) -> (scope: String, number: String?, name: String?, year: Int?)? {
        let parts = key.split(separator: "|", omittingEmptySubsequences: false)
        guard parts.count > 3 else { return nil }
        let scope = String(parts[0]) + "|" + String(parts[1]), first = parts[2]
        if first.hasPrefix("tmdb:") { return (scope, String(first), nil, parts.dropFirst(3).first { $0.hasPrefix("y:") }.flatMap { Int($0.dropFirst(2)) }) }
        // A name may hold the sign that parts a key.
        if first.hasPrefix("name:"), let end = parts.lastIndex(where: { $0.hasPrefix("edition:") }) {
            let year = parts[(end + 1)...].first { $0.hasPrefix("y:") }.flatMap { Int($0.dropFirst(2)) }
            return (scope, nil, String(parts[2..<end].joined(separator: "|").dropFirst(5)), year)
        }
        if first.hasPrefix("guide:"),
           let end = parts.indices.dropFirst(4).first(where: { parts[$0] == LiveCountry.unknownCode || parts[$0].utf8.count == 2 && parts[$0].utf8.allSatisfy { (65...90).contains($0) } }) {
            return (scope, String(first), parts[3..<end].joined(separator: "|"), nil)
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
        var ids: Set<String> = [id, representative]
        if let positions = members[representative] {
            for position in positions { ids.insert(items[Int(position)].id) }
        }
        return ids
    }
    /// Membership is expanded before applying language/text filters, so an old
    /// favourite of a hidden version still finds its work in the current catalogue.
    public func expanding(_ ids: Set<String>) -> Set<String> {
        guard hasGroups || !aliases.isEmpty else { return ids }
        var result = ids
        var expanded = Set<String>()
        for id in ids {
            let representative = representativeID(for: id)
            guard let positions = members[representative] else {
                if id != representative { result.insert(representative) }
                continue
            }
            guard expanded.insert(representative).inserted else { continue }
            for position in positions { result.insert(items[Int(position)].id) }
        }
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
    private static func folded(_ value: String) -> String { PlainText.folded(value) }
    private static func plainWords(_ value: String) -> [String] {
        folded(value).split(whereSeparator: { !$0.isLetter && !$0.isNumber }).map(String.init)
    }
    private static let editions: [(name: [UInt8], text: String)] =
        ["extended", "remastered", "imax", "uncut", "director", "longue", "theatrical"].map { (Array($0.utf8), $0) }
    /// Which edition the name of a title says it is: "", "extended", "extended,uncut".
    private static func edition(of name: String) -> String {
        var name = name
        // Once folded, nearly every name is made of ASCII: its words are then
        // compared as they stand.
        let quick: String?? = name.withUTF8 { bytes -> String?? in
            var found = 0, start = -1, version = false
            func close(_ end: Int) {
                let length = end - start
                let word = UnsafeBufferPointer(rebasing: bytes[start..<end])
                if length >= 4, length <= 10 {
                    for (place, edition) in editions.enumerated() where edition.name.count == length && word.elementsEqual(edition.name) {
                        // « La Longue Marche » is no edition: only « version longue » is.
                        if place != 5 || version { found |= 1 << place }
                    }
                }
                version = length == 7 && word.elementsEqual("version".utf8)
            }
            for (place, byte) in bytes.enumerated() {
                guard byte < 0x80, byte < 65 || byte > 90 else { return .none }
                if PlainText.isWord(byte) { if start < 0 { start = place } } else if start >= 0 { close(place); start = -1 }
            }
            if start >= 0 { close(bytes.count) }
            guard found != 0 else { return .some(nil) }
            return .some(editions.enumerated().filter { found & 1 << $0.offset != 0 }.map(\.element.text).joined(separator: ","))
        }
        if let quick { return quick ?? "" }
        let list = plainWords(name), tokens = Set(list)
        // « La Longue Marche » is no edition: only « version longue » is.
        let long = zip(list, list.dropFirst()).contains { $0 == "version" && $1 == "longue" }
        return editions.map(\.text).filter { $0 == "longue" ? long : tokens.contains($0) }.joined(separator: ",")
    }
    /// Reads the titles of a list one after the other: what they share, their
    /// source and their categories, is written and read once.
    private struct Reader {
        private var prefix = "", source: UUID?, kind: IPTVMediaKind?
        private var groups: [String: String] = [:]

        private mutating func prefix(of item: IPTVItem) -> String {
            if source != item.sourceID || kind != item.kind {
                source = item.sourceID; kind = item.kind
                prefix = item.sourceID.uuidString + "|" + item.kind.rawValue + "|"
            }
            return prefix
        }
        /// The country and the name of the category of a channel.
        private mutating func place(of group: String) -> String {
            if let known = groups[group] { return known }
            let place = "|" + (LiveCountry.detectCode(in: group) ?? LiveCountry.unknownCode) + "|" + folded(group)
            groups[group] = place
            return place
        }
        mutating func identity(_ item: IPTVItem) -> Identity? {
            guard item.seasonNumber == nil, item.episodeNumber == nil,
                  item.kind != .series || item.isSeriesCollection else { return nil }
            if item.kind == .live {
                guard let guide = item.epgChannelID?.trimmingCharacters(in: .whitespacesAndNewlines), !guide.isEmpty else { return nil }
                let name = title(of: item).name
                guard !name.isEmpty else { return nil }
                return Identity(base: prefix(of: item) + "guide:" + guide + "|" + name + place(of: item.group), year: nil, director: nil)
            }
            let tmdb = CatalogVersions.tmdb(of: item)
            var year = CatalogQuery.year(item.details.year)
            // Most lists/synthetic test catalogues have no identity evidence at all:
            // do not normalize every string just to find that out.
            if tmdb == nil && year == nil && !item.name.utf8.contains(where: { $0 == 40 || $0 == 91 }) { return nil }
            let written = title(of: item), name = written.name
            year = year ?? written.year
            guard !name.isEmpty else { return nil }
            let director = item.details.director.map(folded).flatMap { $0.isEmpty ? nil : $0 }
            if let tmdb { return Identity(base: prefix(of: item) + "tmdb:" + tmdb + "|edition:" + edition(of: name), year: year, director: director) }
            guard let year else { return nil }
            return Identity(base: prefix(of: item) + "name:" + name + "|edition:" + edition(of: name), year: year, director: director)
        }
    }

    /// The name of a title without the labels of its file, and the year that
    /// it gives between brackets.
    static func title(of item: IPTVItem) -> (name: String, year: Int?) { plainTitle(item.name) ?? title(of: item.name) }
    /// The same for a title made of plain letters, as nearly all are, read
    /// byte by byte; nil for any other, and where its words may tell two things.
    static func plainTitle(_ written: String) -> (name: String, year: Int?)? {
        var written = written
        return written.withUTF8 { bytes -> (name: String, year: Int?)? in
            var low = 0, high = bytes.count
            while low < high, PlainText.isSpace(bytes[low]) { low += 1 }
            while high > low, PlainText.isSpace(bytes[high - 1]) { high -= 1 }
            switch MediaLanguage.titleLabel(in: bytes, low..<high) {
            case .unsure: return nil
            case .none: break
            case .some(let label):
                // Remove one explicit language prefix, only from a known label vocabulary.
                if languageLabels.contains(folded(String(decoding: UnsafeBufferPointer(rebasing: bytes[label]), as: UTF8.self))) {
                    var tail = label.upperBound
                    while tail < high {
                        if PlainText.isSpace(bytes[tail]) || [124, 58, 93, 45].contains(bytes[tail]) { tail += 1 }
                        else if bytes[tail] == 0xE2, tail + 2 < high, bytes[tail + 1] == 0x80, bytes[tail + 2] == 0x93 || bytes[tail + 2] == 0x94 { tail += 3 }
                        else { break }
                    }
                    if tail < high { low = tail }
                }
            }
            var year: Int?
            var out: [UInt8] = []
            out.reserveCapacity(high - low + 8)
            func add(_ range: Range<Int>) -> Bool {
                guard !range.isEmpty else { return true }
                let before = out.count
                var part: [UInt8] = []
                part.reserveCapacity(range.count)
                guard PlainText.fold(bytes, range, to: &part) else { return false }
                // A bracket taken away leaves its neighbours as they stood:
                // « Dune(2021)VF » is one word, « Dune (2021) VF » two.
                let spaced = PlainText.isSpace(bytes[range.lowerBound]) || before > 0 && gap
                if !part.isEmpty {
                    if before > 0, spaced { out.append(0x20) }
                    out.append(contentsOf: part)
                    gap = PlainText.isSpace(bytes[range.upperBound - 1])
                } else { gap = true }
                return true
            }
            var gap = false, start = low, place = low
            while place < high {
                let byte = bytes[place]
                guard byte == 40 || byte == 91 else { place += 1; continue }
                guard add(start..<place) else { return nil }
                let closing: UInt8 = byte == 40 ? 41 : 93
                var end = place + 1
                while end < high, bytes[end] != closing { end += 1 }
                // Left open, it is the affair of the long way.
                guard end < high else { return nil }
                var first = place + 1, last = end
                while first < last, PlainText.isSpace(bytes[first]) { first += 1 }
                while last > first, PlainText.isSpace(bytes[last - 1]) { last -= 1 }
                if last - first == 4, let value = number(bytes, first..<last), (1800...2199).contains(value) { year = year ?? value }
                else {
                    var part: [UInt8] = []
                    guard PlainText.fold(bytes, first..<last, to: &part), part.allSatisfy({ $0 < 0x80 }) else { return nil }
                    let parts = part.split(whereSeparator: { !PlainText.isWord($0) }).map { String(decoding: $0, as: UTF8.self) }
                    let years = parts.filter { $0.utf8.count == 4 && (1880...2100).contains(Int($0) ?? 0) }
                    // What is kept of a bracket keeps its place: the long way.
                    guard years.count <= 1, parts.allSatisfy({ marks.contains($0) || languageLabels.contains($0) || years.contains($0) }) else { return nil }
                    // « (2021 VF) »: a year among the labels of the file.
                    year = year ?? years.first.flatMap { Int($0) }
                }
                place = end + 1; start = place
            }
            guard add(start..<high) else { return nil }
            // The labels of its file, at both ends, as whole words.
            var from = 0, to = out.count
            func mark(_ word: Range<Int>) -> Bool? {
                var first = word.lowerBound, last = word.upperBound
                func dash(_ place: Int) -> Bool { out[place] == 0xE2 && out[place + 1] == 0x80 && (out[place + 2] == 0x93 || out[place + 2] == 0x94) }
                while first < last {
                    if [124, 95, 45].contains(out[first]) { first += 1 } else if first + 2 < last, dash(first) { first += 3 } else { break }
                }
                while last > first {
                    if [124, 95, 45].contains(out[last - 1]) { last -= 1 } else if last - 3 >= first, dash(last - 3) { last -= 3 } else { break }
                }
                // Nor the sign that parted a label from the name.
                guard first < last else { return true }
                guard last - first <= 10 else { return false }
                let bare = String(decoding: out[first..<last], as: UTF8.self)
                // « Johnny English » is a name, « Dune ENGLISH » is not: the
                // long way looks at how it is written.
                if bare == "english" || bare == "french" { return nil }
                return marks.contains(bare)
            }
            while let space = out[from..<to].lastIndex(of: 0x20) {
                guard let is_mark = mark(space + 1..<to) else { return nil }
                guard is_mark else { break }
                to = space
            }
            while let space = out[from..<to].firstIndex(of: 0x20) {
                guard let is_mark = mark(from..<space) else { return nil }
                guard is_mark else { break }
                from = space + 1
            }
            return (String(decoding: out[from..<to], as: UTF8.self), year)
        }
    }
    private static func number(_ bytes: UnsafeBufferPointer<UInt8>, _ range: Range<Int>) -> Int? {
        var value = 0
        for place in range {
            guard bytes[place] >= 48, bytes[place] <= 57 else { return nil }
            value = value * 10 + Int(bytes[place] - 48)
        }
        return value
    }
    /// The long way, for what the tables of plain letters do not hold.
    static func title(of written: String) -> (name: String, year: Int?) {
        var year: Int?
        var title = written.trimmingCharacters(in: .whitespacesAndNewlines)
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
    /// The versions chosen for works that the list names otherwise now. With
    /// `versions`, a version chosen that the list still gives goes where it
    /// stands: under its own key, it stays.
    @discardableResult public mutating func follow(_ renamed: [String: String], in versions: CatalogVersions? = nil) -> Bool {
        var changed = false
        for (former, key) in renamed {
            guard let id = choices[former] else { continue }
            var target = key
            if let versions, versions.rawItem(id: id) != nil, let now = versions.key(for: id) {
                if now == former { continue }
                target = now
            }
            guard target.count <= 2000 else { continue }
            choices.removeValue(forKey: former)
            if choices[target] == nil { choices[target] = id }
            changed = true
        }
        return changed
    }
}
