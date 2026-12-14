import Foundation

/// What a tile of the home screen stands for, above its bar.
public struct HomeTile: Identifiable, Hashable, Sendable {
    public enum Content: Hashable, Sendable {
        /// A channel, a film or a series of the catalogue.
        case title(IPTVItem)
        /// A search sent before.
        case query(String)
        /// A page of the settings, by the name it has there.
        case page(String)
    }

    public let content: Content
    /// What OK opens instead of the title: the film or the episode that was
    /// left unfinished, or the season or the episode that was kept or watched.
    public let resume: DockShortcut?
    /// How much of it was watched, where it was left unfinished.
    public let progress: Double?
    /// Its name where a shelf may hold several seasons or episodes of one series.
    public let key: String?

    public init(_ content: Content, resume: DockShortcut? = nil, progress: Double? = nil, key: String? = nil) {
        self.content = content; self.resume = resume; self.progress = progress; self.key = key
    }

    public var item: IPTVItem? { if case .title(let item) = content { item } else { nil } }
    /// Alone in its shelf.
    public var id: String {
        if let key { return key }
        return switch content {
        case .title(let item): item.id
        case .query(let text): "query-" + text
        case .page(let name): "page-" + name
        }
    }
}

/// What the home screen shows above its bar for the destination selected
/// there: what was left unfinished and what has just come for the films and
/// the series, the channels of the user, their lists, what they searched for
/// last, the pages of the settings.
public struct HomeShelf: Equatable, Sendable {
    /// What a part of the shelf holds.
    public enum Part: String, Sendable {
        case resume, channels, live, newest, discover, list, queries, pages
        /// What was watched last of a kind.
        case watched
        /// What a folder keeps itself, named by its kind.
        case kept
    }
    /// How its tiles are drawn: the cover of a title, the picture of a
    /// channel, or a name on a plate.
    public enum Shape: Sendable {
        case cover, screen, plate
        /// How many stand one above the other in the height of a cover: two
        /// plates, and as many channels as that height shows well.
        public func rows(screens: Int) -> Int {
            switch self {
            case .cover: 1
            case .screen: max(1, screens)
            case .plate: 2
            }
        }
    }

    public struct Group: Identifiable, Equatable, Sendable {
        public let part: Part
        public let shape: Shape
        /// The list or the category it shows; the other parts are named by what they are.
        public let name: String?
        /// Tells a list from the others: two may have the same name.
        public let key: String?
        /// The kind of its titles, where its heading says it.
        public let kind: IPTVMediaKind?
        public let tiles: [HomeTile]

        public init(_ part: Part, shape: Shape, name: String? = nil, key: String? = nil, kind: IPTVMediaKind? = nil, tiles: [HomeTile]) {
            self.part = part; self.shape = shape; self.name = name; self.key = key; self.kind = kind; self.tiles = tiles
        }

        public var id: String { part.rawValue + ((key ?? name).map { "-" + $0 } ?? "") }
        /// Its tiles from left to right, each column from top to bottom. The
        /// first row holds the first tiles.
        public func columns(screens: Int) -> [[HomeTile]] {
            let rows = shape.rows(screens: screens)
            let width = (tiles.count + rows - 1) / rows
            return (0..<width).map { column in
                stride(from: column, to: tiles.count, by: width).map { tiles[$0] }
            }
        }
    }

    public let groups: [Group]

    /// Every title once, in the first group that has it.
    public init(_ groups: [Group]) {
        var seen = Set<String>()
        self.groups = groups.compactMap { group in
            let tiles = group.tiles.filter { seen.insert($0.id).inserted }
            return tiles.isEmpty ? nil : Group(group.part, shape: group.shape, name: group.name, key: group.key, kind: group.kind, tiles: tiles)
        }
    }

    public var isEmpty: Bool { groups.isEmpty }
    public var first: HomeTile? { groups.first?.tiles.first }
    public func tile(id: String?) -> HomeTile? {
        guard let id else { return nil }
        for group in groups { if let tile = group.tiles.first(where: { $0.id == id }) { return tile } }
        return nil
    }

    // MARK: The remote and the keys

    public enum Step: Equatable, Sendable {
        case tile(String)
        /// Over the shelf, under it, or nowhere.
        case above, below, stay
    }

    /// Where an arrow leads from a tile, with `screens` rows of channels. At
    /// an end of the shelf a fresh press comes to its other end, as it does
    /// along the bar.
    public func step(from id: String, _ action: RemoteAction, screens: Int, fresh: Bool = false) -> Step {
        let columns = groups.flatMap { $0.columns(screens: screens) }
        for (x, column) in columns.enumerated() {
            guard let y = column.firstIndex(where: { $0.id == id }) else { continue }
            func reach(_ index: Int) -> Step {
                let target = columns[index]
                return .tile(target[min(y, target.count - 1)].id)
            }
            switch action {
            case .up: return y > 0 ? .tile(column[y - 1].id) : .above
            case .down: return y + 1 < column.count ? .tile(column[y + 1].id) : .below
            case .left: return x > 0 ? reach(x - 1) : fresh && columns.count > 1 ? reach(columns.count - 1) : .stay
            case .right: return x + 1 < columns.count ? reach(x + 1) : fresh && columns.count > 1 ? reach(0) : .stay
            default: return .stay
            }
        }
        return .stay
    }
}

// MARK: - What each destination shows

extension HomeShelf {
    /// The films or the series: what was left unfinished, then what has just
    /// come, or a choice of the day where nothing tells when a title came.
    public static func titles(resume: [HomeTile], newest: [IPTVItem], discover: [IPTVItem] = []) -> HomeShelf {
        HomeShelf([
            Group(.resume, shape: .cover, tiles: Array(resume.prefix(resumeLimit))),
            newest.isEmpty ? Group(.discover, shape: .cover, tiles: discover.prefix(newestLimit).map { HomeTile(.title($0)) })
                : Group(.newest, shape: .cover, tiles: newest.prefix(newestLimit).map { HomeTile(.title($0)) })
        ])
    }

    /// The channels: those watched last, the favourites, then those of the
    /// category seen last, or of several where they are small. A column of
    /// two is never left half empty.
    public static func channels(recent: [IPTVItem], favorites: [IPTVItem], category: [IPTVItem], name: String?) -> HomeShelf {
        var seen = Set<String>(), chosen: [IPTVItem] = []
        func add(_ items: [IPTVItem], upTo limit: Int) {
            for item in items where chosen.count < limit && seen.insert(item.id).inserted { chosen.append(item) }
        }
        add(recent, upTo: channelLimit / 2)
        add(favorites, upTo: channelLimit)
        let known = !chosen.isEmpty
        add(recent, upTo: channelLimit)
        add(category, upTo: channelLimit)
        return HomeShelf([Group(known ? .channels : .live, shape: .screen, name: known ? nil : name,
                                tiles: wholeColumns(chosen).map { HomeTile(.title($0)) })])
    }

    /// The lists of favourites, each with its first titles.
    public static func lists(_ lists: [(id: String, name: String, kind: IPTVMediaKind, items: [IPTVItem])]) -> HomeShelf {
        HomeShelf(lists.filter { !$0.items.isEmpty }.prefix(listLimit).map { list in
            Group(.list, shape: list.kind == .live ? .screen : .cover, name: list.name, key: list.id,
                  tiles: list.items.prefix(listTitles).map { HomeTile(.title($0)) })
        })
    }

    /// The last searches, then films to choose from.
    public static func searches(_ queries: [String], films: [IPTVItem], newest: Bool) -> HomeShelf {
        HomeShelf([
            Group(.queries, shape: .plate, tiles: queries.prefix(queryLimit).map { HomeTile(.query($0)) }),
            Group(newest ? .newest : .discover, shape: .cover, tiles: films.prefix(newestLimit).map { HomeTile(.title($0)) })
        ])
    }

    public static func pages(_ names: [String]) -> HomeShelf {
        HomeShelf([Group(.pages, shape: .plate, tiles: names.map { HomeTile(.page($0)) })])
    }

    /// What was watched last, each kind apart and the one asked for first;
    /// before it, what was left unfinished, which then stands there alone.
    public static func watched(_ seen: [IPTVMediaKind: [HomeTile]], first: IPTVMediaKind?, unfinished: [HomeTile] = []) -> HomeShelf {
        let ahead = first.map { [$0] } ?? []
        let begun = Array(unfinished.prefix(watchedLimit)), held = Set(begun.map(\.id))
        return HomeShelf([Group(.resume, shape: .cover, tiles: begun)] + (ahead + [.movie, .series, .live].filter { $0 != first }).map { kind in
            let tiles = (seen[kind] ?? []).filter { !held.contains($0.id) }.prefix(kind == first ? watchedLimit : watchedBeside)
            return Group(.watched, shape: shape(of: kind), key: kind.rawValue, kind: kind, tiles: kind == .live ? wholeColumns(Array(tiles)) : Array(tiles))
        })
    }

    /// What a folder holds: the titles it keeps itself, by kind and in their
    /// order, then those of each folder inside it, under its name.
    public static func folder(_ own: [HomeTile], inside: [(id: String, name: String, tiles: [HomeTile])] = []) -> HomeShelf {
        func kinds(_ tiles: [HomeTile]) -> [(kind: IPTVMediaKind, tiles: [HomeTile])] {
            var order: [IPTVMediaKind] = [], held: [IPTVMediaKind: [HomeTile]] = [:]
            for tile in tiles {
                guard let kind = tile.item?.kind else { continue }
                if held[kind] == nil { order.append(kind) }
                held[kind, default: []].append(tile)
            }
            return order.map { ($0, held[$0] ?? []) }
        }
        let first = kinds(Array(own.prefix(folderLimit))).map { part in
            Group(.kept, shape: shape(of: part.kind), key: part.kind.rawValue, kind: part.kind, tiles: part.tiles)
        }
        return HomeShelf(first + inside.prefix(listLimit).flatMap { folder in
            let parts = kinds(Array(folder.tiles.prefix(listTitles)))
            return parts.map { part in
                Group(.list, shape: shape(of: part.kind), name: folder.name, key: folder.id + ":" + part.kind.rawValue,
                      kind: parts.count > 1 ? part.kind : nil, tiles: part.tiles)
            }
        })
    }

    /// A list alone, in its own order.
    public static func list(id: String, name: String, kind: IPTVMediaKind, tiles: [HomeTile]) -> HomeShelf {
        HomeShelf([Group(.list, shape: shape(of: kind), name: name, key: id, tiles: Array(tiles.prefix(folderLimit)))])
    }

    private static func shape(of kind: IPTVMediaKind) -> Shape { kind == .live ? .screen : .cover }

    public static let resumeLimit = 5, newestLimit = 16, channelLimit = 12, listLimit = 8, listTitles = 8, queryLimit = 8
    /// What was watched last of the kind asked for, and of each other kind beside it.
    public static let watchedLimit = 12, watchedBeside = 6
    /// The titles of one folder or of one list: the rest is on its own screen.
    public static let folderLimit = 24

    /// Two rows without a hole: an odd number loses its last one, unless it is alone.
    private static func wholeColumns<Tile>(_ items: [Tile]) -> [Tile] {
        items.count > 1 && !items.count.isMultiple(of: 2) ? Array(items.dropLast()) : items
    }
}

// MARK: - Choosing among a whole catalogue

public enum HomePicks {
    /// What the films or the series of a list have to offer: the last that
    /// came, or titles of the day where nothing tells when they came. Those
    /// with a picture, unless the list gives none; those `accepts` wants,
    /// unless there are hardly any. `newest`: as many of the last that came.
    public static func titles<Titles: RandomAccessCollection>(of titles: Titles, day: Int, limit: Int = HomeShelf.newestLimit, newest most: Int? = nil,
                                                              accepts: ((IPTVItem) -> Bool)? = nil) -> (items: [IPTVItem], newest: Bool) where Titles.Element == IPTVItem, Titles.Index == Int {
        let enough = min(6, limit)
        var best: (items: [IPTVItem], newest: Bool) = ([], false)
        for wanted in accepts.map({ [$0, { _ in true }] }) ?? [{ _ in true }] {
            for pictures in [true, false] {
                let latest = (titles as? CatalogItems).map { newest(ofCatalogue: $0, limit: most ?? limit, pictures: pictures, accepts: wanted) }
                    ?? newest(of: titles, limit: most ?? limit, pictures: pictures, accepts: wanted)
                if latest.count >= enough { return (latest, true) }
                if latest.count > best.items.count { best = (latest, true) }
                let today = ofTheDay(titles, day: day, limit: limit, pictures: pictures, accepts: wanted)
                if today.count >= enough { return (today, false) }
                if today.count > best.items.count { best = (today, false) }
            }
        }
        return best
    }

    /// The channels of a category, without the lines that a provider writes
    /// between two groups of them ("##### SPORT #####").
    public static func channels<Titles: Sequence>(of titles: Titles, limit: Int = HomeShelf.channelLimit) -> [IPTVItem] where Titles.Element == IPTVItem {
        var found: [IPTVItem] = []
        for item in titles where !isSeparator(item.name) {
            found.append(item)
            if found.count == limit { break }
        }
        return found
    }
    static func isSeparator(_ name: String) -> Bool {
        let marks = name.trimmingCharacters(in: .whitespaces).prefix(2)
        return marks.count == 2 && Set(marks).count == 1 && marks.allSatisfy { !$0.isLetter && !$0.isNumber }
    }

    /// The titles that came last: a panel numbers them as they come. Each
    /// film once, whatever the versions of it; of the languages of the user,
    /// and fit for the first screen of a home.
    public static func newest<Titles: Sequence>(of titles: Titles, limit: Int = HomeShelf.newestLimit, pictures: Bool = true,
                                                accepts: (IPTVItem) -> Bool = { _ in true }) -> [IPTVItem] where Titles.Element == IPTVItem {
        var refused: [String: Bool] = [:]
        func isFit(_ item: IPTVItem) -> Bool {
            if let known = refused[item.group] { return !known }
            let adult = AdultCategory.matches(item.group)
            refused[item.group] = adult
            return !adult
        }
        let numbered = titles.lazy.compactMap { item -> (number: Int, item: IPTVItem)? in
            guard item.hasPicture || !pictures, let number = item.addedOn.map(Int.init) else { return nil }
            return (number, item)
        }
        // Several versions of a film come together: enough are kept to find
        // as many films among them. A panel gives the last ones at the end of
        // its list, where each candidate goes before all the others: only
        // their numbers are moved, and the titles stay in their slots.
        let capacity = limit * spare
        guard capacity > 0 else { return [] }
        var kept: [(number: Int, slot: Int)] = [], pool: [IPTVItem] = []
        kept.reserveCapacity(capacity); pool.reserveCapacity(capacity)
        for candidate in numbered {
            if kept.count == capacity, candidate.number <= kept[capacity - 1].number { continue }
            guard isFit(candidate.item), accepts(candidate.item) else { continue }
            var low = 0, high = kept.count
            while low < high {
                let middle = (low + high) / 2
                if candidate.number > kept[middle].number { high = middle } else { low = middle + 1 }
            }
            let slot: Int
            if kept.count == capacity { slot = kept.removeLast().slot; pool[slot] = candidate.item }
            else { slot = pool.count; pool.append(candidate.item) }
            kept.insert((candidate.number, slot), at: low)
        }
        return distinct(kept.map { pool[$0.slot] }, limit: limit)
    }

    /// The same of a whole catalogue, which tells its titles from the last
    /// one that came: those that are not shown are not looked at.
    static func newest(ofCatalogue titles: CatalogItems, limit: Int, pictures: Bool, accepts: (IPTVItem) -> Bool) -> [IPTVItem] {
        let capacity = limit * spare
        guard capacity > 0 else { return [] }
        var adult: [String: Bool] = [:], pool: [IPTVItem] = []
        for position in titles.latestFirst() {
            let item = titles[Int(position)]
            guard item.hasPicture || !pictures else { continue }
            let hidden = adult[item.group] ?? AdultCategory.matches(item.group)
            adult[item.group] = hidden
            guard !hidden, accepts(item) else { continue }
            pool.append(item)
            if pool.count == capacity { break }
        }
        return distinct(pool, limit: limit)
    }

    /// Titles of the day, spread over a catalogue that does not say when they
    /// came: the same ones until tomorrow.
    public static func ofTheDay<Titles: RandomAccessCollection>(_ titles: Titles, day: Int, limit: Int = HomeShelf.newestLimit, pictures: Bool = true,
                                                                accepts: (IPTVItem) -> Bool = { _ in true }) -> [IPTVItem] where Titles.Element == IPTVItem, Titles.Index == Int {
        guard !titles.isEmpty, limit > 0 else { return [] }
        let count = titles.count, step = max(1, count / (limit * spare))
        let offset = ((day % count) + count) % count * 7 % count
        var picked: [IPTVItem] = []
        // One reading of the catalogue at most, in strides that meet every part of it.
        for turn in 0..<min(count, limit * spare) {
            let item = titles[titles.startIndex + (offset + turn * step) % count]
            guard item.hasPicture || !pictures, !AdultCategory.matches(item.group), accepts(item) else { continue }
            picked.append(item)
        }
        return distinct(picked, limit: limit)
    }

    private static let spare = 6

    private static func distinct(_ items: [IPTVItem], limit: Int) -> [IPTVItem] {
        var seen = Set<String>(), result: [IPTVItem] = []
        for item in items {
            let name = TrailerTitleMatch.comparable(TrailerTitleMatch.readableName(ofCatalogueName: item.name))
            guard seen.insert(name.isEmpty ? item.id : name).inserted else { continue }
            result.append(item)
            if result.count == limit { break }
        }
        return result
    }
}

/// The categories that the home screen of a family does not show of itself:
/// they stay in the catalogue, where they are opened on purpose.
public enum AdultCategory {
    private static let words: Set<String> = [
        "xxx", "adult", "adults", "adulte", "adultes", "adulto", "adultos", "adulti", "porn", "porno", "hentai",
        "erotic", "erotica", "erotico", "erotik", "erotique", "erotiques", "onlyfans", "18plus", "xrated"
    ]
    public static func matches(_ category: String) -> Bool {
        let folded = category.folding(options: [.diacriticInsensitive, .caseInsensitive, .widthInsensitive], locale: nil)
        if folded.contains("18+") || folded.contains("+18") || folded.contains("+ 18") || folded.contains("x-rated") { return true }
        return folded.split(whereSeparator: { !$0.isLetter && !$0.isNumber }).contains { words.contains(String($0)) }
    }
}
