import Foundation

/// Browsing choices only: no source address, credential, or media URL is stored.
/// Each source and media section owns an independent instance.
public struct CatalogBrowsingState: Codable, Equatable, Sendable {
    public var countryCodes: Set<String>
    /// Compatibility with saved single-country selections and older callers.
    public var countryCode: String? {
        get { countryCodes.sorted().first }
        set { countryCodes = newValue.map { [$0] } ?? [] }
    }
    public var group: String?
    /// How the column gathered the titles when `group` was chosen: « ? »
    /// of the years is not « ? » of the ratings, nor a category « Action »
    /// the genre « Action ». A section saved before 0.9.72 had categories.
    public var gathering: CatalogGrouping
    public var search: String
    public var groupSearch: String
    public var presetID: String?
    public var continueOnly: Bool
    public var catalogPage: Int
    public var browseItemID: String?

    public init(countryCode: String? = nil, group: String? = nil, search: String = "",
                groupSearch: String = "", presetID: String? = nil, continueOnly: Bool = false,
                catalogPage: Int = 0, browseItemID: String? = nil, countryCodes: Set<String> = [],
                gathering: CatalogGrouping = .provider) {
        self.countryCodes = countryCode.map { countryCodes.union([$0]) } ?? countryCodes
        self.group = group
        self.gathering = gathering
        self.search = search
        self.groupSearch = groupSearch
        self.presetID = presetID
        self.continueOnly = continueOnly
        self.catalogPage = max(0, catalogPage)
        self.browseItemID = browseItemID
    }

    /// Call only with the completed source catalogue, never with a temporary
    /// empty/search result. A search with no matches must not forget a category.
    /// - Parameter lists: those that fill themselves, beside the lists of the user.
    /// - Parameter grouping: how the column gathers the titles (`CatalogGrouping`),
    ///   and `table`, its groups once they are read: a group gathered by a fact
    ///   is judged on them, and kept as it is until they are read.
    public func validated(kind: IPTVMediaKind, index: CatalogIndex, presets: FavoritePresets, lists: [FavoritePreset] = [],
                          grouping: CatalogGrouping = .provider, table: CatalogGroupingTable? = nil) -> Self {
        func list(_ id: String) -> FavoritePreset? { presets.list(id: id) ?? lists.first { $0.id == id } }
        var result = self
        result.catalogPage = max(0, result.catalogPage)
        let available = kind == .live ? index.liveCountries.map(\.code) : index.languages(for: kind).map(\.code)
        result.countryCodes.formIntersection(available)
        if let id = result.presetID, list(id)?.kind != kind { result.presetID = nil }
        if kind != .movie || result.presetID != nil { result.continueOnly = false }
        // Favourites and resume show all their titles, whatever the catalogue language.
        let codes: Set<String> = result.presetID != nil || result.continueOnly ? [] : result.countryCodes
        let gathered = grouping != .provider && kind != .live
        let table = table.flatMap { index.owns($0, kind: kind) && $0.grouping == grouping ? $0 : nil }
        // A group of another way of gathering is left, whatever its name.
        let way = gathered ? grouping : .provider
        if result.group != nil, result.gathering != way { result.group = nil }
        result.gathering = way
        if let group = result.group {
            if !gathered {
                if index.facetCount(kind, group: group, codes: codes) == 0 { result.group = nil }
            } else if let table, !table.names.contains(group) {
                result.group = nil
            }
        }
        /// Whether `item` stands in the group kept.
        func holds(_ item: IPTVItem, _ group: String) -> Bool {
            guard gathered else { return item.group == group }
            guard let table else { return true }
            return index.group(of: item.id, in: table) == group
        }
        if let id = result.browseItemID {
            // The category or filter may show a version hidden in the whole list.
            let term = result.search.trimmingCharacters(in: .whitespacesAndNewlines)
            let unfiltered = term.isEmpty && codes.isEmpty && result.presetID == nil
            let item = unfiltered ? index.unfiltered(kind).slice(group: gathered ? nil : result.group).item(id: id)
                                  : index.item(id: id)
            func belongs(_ preset: FavoritePreset) -> Bool {
                if preset.itemIDs.contains(id) { return true }
                let work = index.versions.representativeID(for: id)
                return preset.itemIDs.contains { index.versions.representativeID(for: $0) == work }
            }
            let matches = item.map { item in
                item.kind == kind && (result.group.map { group in holds(item, group) } ?? true)
                    && index.includes(item, codes: codes)
                    && (term.isEmpty || CatalogSearch.matches(item.name, term: term) || CatalogSearch.matches(item.group, term: term))
                    && (result.presetID.flatMap(list).map(belongs) ?? true)
            } ?? false
            if !matches { result.browseItemID = nil; result.catalogPage = 0 }
        }
        return result
    }

    private enum CodingKeys: String, CodingKey {
        case countryCodes, group, gathering, search, groupSearch, presetID, continueOnly, catalogPage, browseItemID
    }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        if let codes = try values.decodeIfPresent(Set<String>.self, forKey: .countryCodes) {
            countryCodes = codes
        } else {
            enum Legacy: CodingKey { case countryCode }
            let old = try decoder.container(keyedBy: Legacy.self).decodeIfPresent(String.self, forKey: .countryCode)
            countryCodes = old.map { [$0] } ?? []
        }
        group = try values.decodeIfPresent(String.self, forKey: .group)
        // Read leniently: a way of gathering of a later version is none.
        let way: String? = (try? values.decodeIfPresent(String.self, forKey: .gathering)) ?? nil
        gathering = way.flatMap(CatalogGrouping.init(rawValue:)) ?? .provider
        search = try values.decodeIfPresent(String.self, forKey: .search) ?? ""
        groupSearch = try values.decodeIfPresent(String.self, forKey: .groupSearch) ?? ""
        presetID = try values.decodeIfPresent(String.self, forKey: .presetID)
        continueOnly = try values.decodeIfPresent(Bool.self, forKey: .continueOnly) ?? false
        catalogPage = max(0, try values.decodeIfPresent(Int.self, forKey: .catalogPage) ?? 0)
        browseItemID = try values.decodeIfPresent(String.self, forKey: .browseItemID)
    }
}

/// Versioned, source-scoped storage. Refreshing one source cannot overwrite the
/// filters of another source or of an inactive media section.
public struct CatalogBrowsingPreferences: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.catalogBrowsing.v1"
    public private(set) var lastSourceID: UUID?
    private var version = 1
    private var contexts: [String: [String: CatalogBrowsingState]] = [:]
    private var preferredKinds: [String: IPTVMediaKind] = [:]

    public init() {}

    public static func decoded(_ data: Data?) -> Self {
        guard let data, let saved = try? JSONDecoder().decode(Self.self, from: data), saved.version == 1 else {
            return Self()
        }
        return saved
    }

    public func state(for sourceID: UUID, kind: IPTVMediaKind) -> CatalogBrowsingState {
        contexts[sourceID.uuidString]?[kind.rawValue] ?? CatalogBrowsingState()
    }

    public func preferredKind(for sourceID: UUID) -> IPTVMediaKind? { preferredKinds[sourceID.uuidString] }

    public mutating func select(sourceID: UUID, kind: IPTVMediaKind) {
        lastSourceID = sourceID
        preferredKinds[sourceID.uuidString] = kind
    }

    public mutating func remember(_ state: CatalogBrowsingState, sourceID: UUID, kind: IPTVMediaKind) {
        contexts[sourceID.uuidString, default: [:]][kind.rawValue] = state
        select(sourceID: sourceID, kind: kind)
    }

    public mutating func removeSource(_ sourceID: UUID) {
        contexts.removeValue(forKey: sourceID.uuidString)
        preferredKinds.removeValue(forKey: sourceID.uuidString)
        if lastSourceID == sourceID { lastSourceID = nil }
    }

    public mutating func retainSources(_ sourceIDs: Set<UUID>) {
        let keys = Set(sourceIDs.map(\.uuidString))
        contexts = contexts.filter { keys.contains($0.key) }
        preferredKinds = preferredKinds.filter { keys.contains($0.key) }
        if let lastSourceID, !sourceIDs.contains(lastSourceID) { self.lastSourceID = nil }
    }
}
