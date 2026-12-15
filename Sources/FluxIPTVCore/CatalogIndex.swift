import Foundation

/// The items of a part of the catalogue, read from the catalogue itself: a
/// part keeps the places of its titles in the catalogue, not copies of them.
/// The index of a catalogue of 92 000 titles held three copies of each one,
/// of 320 bytes: 88 of its 116 MB, more than the titles themselves (bench of
/// the 0.9.10). Its places now take 4 bytes a title.
public struct CatalogItems: RandomAccessCollection, Equatable, ExpressibleByArrayLiteral, Sendable {
    /// The titles of the catalogue, or those a part was made from.
    private let storage: [IPTVItem]
    /// The places in `storage` of the items, ascending, from `lower`; nil
    /// when the items are `storage` itself, from `lower`.
    private let picks: [Int32]?
    private let lower: Int
    /// Whether the places keep the order of the part, not the order of the
    /// catalogue (lot C2, mission 0.9.64): the places of a sorted list do
    /// not ascend, and the binary search of the ascending places could not
    /// answer them.
    fileprivate let ordered: Bool
    /// The inverse of the places of an ordered part (lot C2): the place of
    /// the part of each place of the catalogue, -1 where the part does not
    /// hold it. An ordered part of the whole kind answers a place through
    /// it in constant time, and its categories through one inverse that they
    /// share: each place is in one of them only.
    private let sliceOf: [Int32]?
    public let count: Int

    public init(_ items: [IPTVItem] = []) {
        storage = items; picks = nil; lower = 0; ordered = false; sliceOf = nil; count = items.count
    }

    public init(arrayLiteral elements: IPTVItem...) { self.init(elements) }

    fileprivate init(storage: [IPTVItem], picks: [Int32]?, lower: Int = 0, count: Int,
                      ordered: Bool = false, sliceOf: [Int32]? = nil) {
        self.storage = storage; self.picks = picks; self.lower = lower
        self.ordered = ordered; self.sliceOf = sliceOf; self.count = count
    }

    public var startIndex: Int { 0 }
    public var endIndex: Int { count }

    public subscript(position: Int) -> IPTVItem {
        precondition(position >= 0 && position < count, "CatalogItems: index out of range")
        if let picks { return storage[Int(picks[lower + position])] }
        return storage[lower + position]
    }

    /// The place in the catalogue of the item at `position`.
    fileprivate func place(_ position: Int) -> Int32 {
        if let picks { return picks[lower + position] }
        return Int32(lower + position)
    }

    /// The position among these items of the title at `place`, if it is one of them.
    fileprivate func position(ofPlace place: Int32) -> Int? {
        guard let picks else {
            let position = Int(place) - lower
            return position >= 0 && position < count ? position : nil
        }
        if let sliceOf {
            // The categories of an ordered list share one inverse: the place
            // is read back, since it may belong to another one of them.
            let position = Int(sliceOf[Int(place)]) - lower
            return position >= 0 && position < count && picks[lower + position] == place ? position : nil
        }
        if !ordered {
            var low = lower, high = lower + count
            while low < high {
                let middle = (low + high) / 2
                if picks[middle] < place { low = middle + 1 } else { high = middle }
            }
            return low < lower + count && picks[low] == place ? low - lower : nil
        }
        // The places of an ordered part do not ascend (lot C2): a part
        // without an inverse of its places answers by walking them.
        for index in lower..<lower + count where picks[index] == place { return index - lower }
        return nil
    }

    /// The name of the item at `position`, read without copying the item.
    fileprivate func name(at position: Int) -> String { storage[Int(place(position))].name }

    /// The category of the item at `position`, read without copying the item.
    fileprivate func group(at position: Int) -> String { storage[Int(place(position))].group }

    /// The facts of the item at `position` that the groups of the column and
    /// the orders read (`CatalogGrouping`), without copying the item.
    fileprivate func releaseYear(at position: Int) -> Int? {
        let item = Int(place(position))
        return CatalogGrouping.year(of: storage[item].details.year, name: storage[item].name)
    }
    fileprivate func ratingTenths(at position: Int) -> Int? {
        CatalogGrouping.ratingTenths(storage[Int(place(position))].details.rating)
    }
    fileprivate func ratingThousandths(at position: Int) -> Int? {
        CatalogGrouping.ratingThousandths(storage[Int(place(position))].details.rating)
    }
    fileprivate func genre(at position: Int) -> String? { storage[Int(place(position))].details.genre }
    fileprivate func addedOn(at position: Int) -> UInt16? { storage[Int(place(position))].addedOn }

    /// The positions of the titles that say when they came, the last ones
    /// first, and those of one day in their order; with `undated`, the others
    /// too, as if they had come on the very first day. The titles are looked
    /// at where they stand, and put in order in one go: there are sixty
    /// thousand of them, at each launch.
    func latestFirst(undated: Bool = false) -> [Int32] {
        let none: Int32 = undated ? 0 : -1
        var days = [Int32](repeating: none, count: count), last = none
        for position in 0..<count {
            guard let day = storage[Int(place(position))].addedOn else { continue }
            days[position] = Int32(day)
            last = Swift.max(last, Int32(day))
        }
        guard last >= 0 else { return [] }
        // Where the titles of each day begin: the last day at 0, those
        // without a day at the end.
        var starts = [Int](repeating: 0, count: Int(last) + 3)
        for day in days { starts[Int(last - day) + 1] += 1 }
        for day in 1..<starts.count { starts[day] += starts[day - 1] }
        var order = [Int32](repeating: 0, count: count)
        for (position, day) in days.enumerated() {
            let turn = Int(last - day)
            order[starts[turn]] = Int32(position)
            starts[turn] += 1
        }
        if !undated { order.removeSubrange(starts[Int(last)]...) }
        return order
    }

    /// The items from `range`, without copying them.
    fileprivate func window(_ range: Range<Int>) -> CatalogItems {
        CatalogItems(storage: storage, picks: picks, lower: lower + range.lowerBound, count: range.count,
                     ordered: ordered, sliceOf: sliceOf)
    }

    /// The items at `positions`, which ascend.
    fileprivate func picking(_ positions: [Int]) -> CatalogItems {
        let places = positions.map { place($0) }
        return sharing(places)
    }

    /// The items at `positions`, to be sorted into categories: nothing looks
    /// for a title in them, and an ordered part is given no inverse.
    fileprivate func picking(_ positions: [Int], ordered: Bool) -> CatalogItems {
        ordered ? CatalogItems(storage: storage, picks: positions.map { place($0) }, count: positions.count, ordered: true) : picking(positions)
    }

    /// The items at `positions`, in the order they are given, which is the
    /// order of the part, not of the catalogue (lot C2): the inverse of the
    /// places answers a place in constant time, where the places do not
    /// ascend and the binary search could not.
    fileprivate func pickingInOrder(_ positions: [Int]) -> CatalogItems {
        let places = positions.map { place($0) }
        var inverse = [Int32](repeating: -1, count: storage.count)
        for (position, place) in places.enumerated() { inverse[Int(place)] = Int32(position) }
        return CatalogItems(storage: storage, picks: places, count: places.count, ordered: true, sliceOf: inverse)
    }

    /// How many places the catalogue has.
    fileprivate var placeCount: Int { storage.count }

    /// Other titles of the same catalogue, by their places, which ascend
    /// unless this part is ordered: `inverse` then answers them.
    fileprivate func sharing(_ places: [Int32], inverse: [Int32]? = nil) -> CatalogItems {
        // Provider catalogues often keep a media kind or a whole category together.
        // The places are strictly increasing, so the endpoints prove a contiguous run.
        // An ordered part never proves one: its places are kept in its own order.
        if !ordered, let first = places.first, let last = places.last, Int(last) - Int(first) == places.count - 1 {
            return CatalogItems(storage: storage, picks: nil, lower: Int(first), count: places.count)
        }
        return CatalogItems(storage: storage, picks: places, count: places.count, ordered: ordered, sliceOf: inverse)
    }

    /// The same titles of the same catalogue, told without reading one of
    /// them. The views hold their list as a value, and what draws a screen
    /// compares it at every press of the remote: read through title by title,
    /// a list of sixty thousand films cost more than the move itself.
    fileprivate func isWindow(of other: CatalogItems) -> Bool {
        func start<Element>(_ array: [Element]) -> UnsafePointer<Element>? { array.withUnsafeBufferPointer { $0.baseAddress } }
        guard count == other.count, lower == other.lower, start(storage) == start(other.storage) else { return false }
        switch (picks, other.picks) {
        case (nil, nil): return true
        case (let mine?, let theirs?): return start(mine) == start(theirs)
        default: return false
        }
    }

    public static func == (left: CatalogItems, right: CatalogItems) -> Bool {
        left.count == right.count && (left.isWindow(of: right) || left.elementsEqual(right))
    }
}

/// Immutable, ordered catalogue window with constant-time navigation by opaque ID.
/// All expensive construction/filtering happens outside the UI actor.
public struct CatalogSlice: Sendable {
    public let items: CatalogItems
    /// The place of each title in the catalogue, by its identifier: one
    /// table for all the parts of a catalogue.
    fileprivate let places: [String: Int32]

    public init(_ items: [IPTVItem] = []) {
        var table: [String: Int32] = [:]
        table.reserveCapacity(items.count)
        for (i, item) in items.enumerated() where table[item.id] == nil { table[item.id] = Int32(i) }
        self.items = CatalogItems(items)
        places = table
    }

    fileprivate init(items: CatalogItems, places: [String: Int32]) {
        self.items = items
        self.places = places
    }

    public func index(of id: String?) -> Int? {
        guard let id, let place = places[id] else { return nil }
        return items.position(ofPlace: place)
    }
    public func item(id: String?) -> IPTVItem? { index(of: id).map { items[$0] } }
    /// Neighbors refer to the entire ordered result, not to its current grid page.
    public func adjacent(to id: String?, offset: Int) -> IPTVItem? {
        guard let i = index(of:id) else { return nil }
        let (target,overflow) = i.addingReportingOverflow(offset)
        guard !overflow, items.indices.contains(target) else { return nil }
        return items[target]
    }
    /// Keep the opened result order (copy-on-write). Playback may return to a
    /// series no longer in a filtered view; use its catalogue if possible.
    public func inspection(containing item: IPTVItem, fallback: CatalogSlice) -> CatalogSlice {
        if index(of:item.id) != nil { return self }
        if fallback.index(of:item.id) != nil { return fallback }
        return CatalogSlice([item])
    }
    public func pageCount(size: Int) -> Int { 1 + max(0, items.count - 1) / max(1, size) }
    public func page(for id: String, size: Int) -> Int? { index(of: id).map { $0 / max(1,size) } }
    public func window(page: Int, size: Int) -> CatalogItems {
        let n = max(1,size)
        let start = min(max(0,page),pageCount(size:n)-1) * n
        return items.window(start..<min(items.count,start+n))
    }
    /// History has at most 1000 IDs: look up these rather than rescanning 60k films.
    public func retaining(ids: Set<String>) -> CatalogSlice {
        let positions = ids.compactMap { index(of: $0) }.sorted()
        // The kept places follow the order of the part they come from (lot C2):
        // an ordered part keeps its places in its own order.
        let kept = items.ordered ? items.pickingInOrder(positions) : items.picking(positions)
        return CatalogSlice(items: kept, places: places)
    }
    /// A virtual grid: no allocation of tens of thousands of focus IDs/rows per click.
    public func move(from current: String?, action: RemoteAction, prefix: [[String]], columns: Int,
                     horizontalRows: Int? = nil) -> String? {
        guard !items.isEmpty else { return RemoteNavigation.move(from: current, action: action, rows: prefix) }
        let width = max(1,columns)
        let height = max(1, horizontalRows ?? 1)
        if let i = index(of: current) {
            let row = horizontalRows == nil ? i / width : i % height
            let column = horizontalRows == nil ? i % width : i / height
            if action == .up, row == 0, let last = prefix.last(where: { !$0.isEmpty }) {
                return last[min(column, last.count - 1)]
            }
            let target = RemoteNavigation.gridNeighbour(index: i, count: items.count, columns: width,
                                                        horizontalRows: horizontalRows, action: action) ?? i
            return items[target].id
        }
        let head = prefix.filter { !$0.isEmpty }
        guard let current, let r = head.firstIndex(where: { $0.contains(current) }), let c = head[r].firstIndex(of: current) else { return head.first?.first ?? items.first?.id }
        if action == .down && r == head.count-1 {
            let target = horizontalRows == nil
                ? min(min(c, width - 1), items.count - 1)
                : min(c, (items.count - 1) / height) * height
            return items[target].id
        }
        return RemoteNavigation.move(from: current,action:action,rows:head)
    }
}

/// The categories of the titles of a kind, each one numbered once: the
/// titles are sorted into them by number, without hashing their names again.
struct CatalogGroups: Sendable {
    let source = UUID()
    /// Each category once, as the provider writes it.
    let names: [String]
    /// The number of the category of each title, by its position in the kind.
    let ofTitle: [Int32]
    /// The rank of each category in the order of their names.
    let rank: [Int32]

    init(_ items: CatalogItems) {
        var numbers: [String: Int32] = [:]
        var names: [String] = []
        var ofTitle: [Int32] = []
        ofTitle.reserveCapacity(items.count)
        for position in 0..<items.count {
            let group = items.group(at: position)
            if let number = numbers[group] { ofTitle.append(number); continue }
            let number = Int32(names.count)
            numbers[group] = number
            names.append(group)
            ofTitle.append(number)
        }
        let order = names.indices.sorted { names[$0].localizedStandardCompare(names[$1]) == .orderedAscending }
        var rank = [Int32](repeating: 0, count: names.count)
        for (r, number) in order.enumerated() { rank[number] = Int32(r) }
        self.names = names
        self.ofTitle = ofTitle
        self.rank = rank
    }
}

public struct CatalogResults: Sendable {
    public let revision = UUID()
    /// Shared by every projection of the same kind in this index.
    fileprivate let source: UUID
    public let kind: IPTVMediaKind
    public let all: CatalogSlice
    public let groups: [String]
    private let sections: [String: CatalogSlice]

    public init(kind: IPTVMediaKind, items: [IPTVItem] = []) {
        let all = CatalogSlice(items)
        self.init(kind: kind, all: all, groups: CatalogGroups(all.items), positions: nil)
    }

    /// The titles of `listed`, those of `all` unless it is given, sorted into
    /// their categories. `positions` are their positions in the kind that
    /// `groups` numbers; nil when they are the kind itself.
    ///
    /// A work that the provider lists in several versions stands once in
    /// `all`, and once in each category that holds one of them (`listed`).
    /// Sorted from `all`, a category lost the titles whose other version is
    /// listed elsewhere, and one that held nothing else left the menu.
    fileprivate init(kind: IPTVMediaKind, all: CatalogSlice, groups: CatalogGroups, positions: [Int]?, listed: CatalogItems? = nil) {
        self.source = groups.source
        self.kind = kind
        self.all = all
        let items = listed ?? all.items
        var buckets = [[Int32]](repeating: [], count: groups.names.count)
        for local in 0..<items.count {
            let position = positions?[local] ?? local
            buckets[Int(groups.ofTitle[position])].append(items.place(local))
        }
        // In an order the user chose, the places of a category do not ascend:
        // without an inverse, each search of a title walked the category.
        var inverse: [Int32]?
        if items.ordered {
            var table = [Int32](repeating: -1, count: items.placeCount)
            for places in buckets {
                for (position, place) in places.enumerated() { table[Int(place)] = Int32(position) }
            }
            inverse = table
        }
        var sections: [String: CatalogSlice] = [:]
        sections.reserveCapacity(groups.names.count)
        var present: [Int] = []
        for (number, places) in buckets.enumerated() where !places.isEmpty {
            present.append(number)
            sections[groups.names[number]] = CatalogSlice(items: items.sharing(places, inverse: inverse), places: all.places)
        }
        self.groups = present.sorted { groups.rank[$0] < groups.rank[$1] }.map { groups.names[$0] }
        self.sections = sections
    }

    public func slice(group: String?) -> CatalogSlice { group.map { sections[$0] ?? CatalogSlice() } ?? all }
}

/// The titles of a kind gathered by one of their facts (`CatalogGrouping`):
/// the number of the group of each place of the catalogue, and the groups in
/// the order of the column. It is built once for a list and a way of
/// gathering, away from the screen, then each result is sorted into it in a
/// single pass: no text of a title is read again.
public struct CatalogGroupingTable: Sendable {
    public let grouping: CatalogGrouping
    public let kind: IPTVMediaKind
    /// Each group once, in the order of the column.
    public let names: [String]
    /// The titles of the kind it was built from.
    fileprivate let source: UUID
    /// The number in `names` of the group of each place of the catalogue;
    /// `none` for a place of another kind. Two bytes a title.
    fileprivate let ofPlace: [UInt16]
    fileprivate static let none = UInt16.max
    /// More groups than that are not told apart: their titles join the unknown group.
    static let most = 60_000
}

extension CatalogResults {
    /// The titles of `all`, in their order, gathered by `table` instead of
    /// the categories of the provider; each one once, in the group of the
    /// version that stands for its work.
    fileprivate init(kind: IPTVMediaKind, all: CatalogSlice, table: CatalogGroupingTable) throws {
        self.source = table.source
        self.kind = kind
        self.all = all
        let items = all.items
        var buckets = [[Int32]](repeating: [], count: table.names.count)
        for local in 0..<items.count {
            if local.isMultiple(of: 4096) { try Task.checkCancellation() }
            let place = items.place(local)
            let number = table.ofPlace[Int(place)]
            if number != CatalogGroupingTable.none { buckets[Int(number)].append(place) }
        }
        var inverse: [Int32]?
        if items.ordered {
            var places = [Int32](repeating: -1, count: items.placeCount)
            for bucket in buckets {
                for (position, place) in bucket.enumerated() { places[Int(place)] = Int32(position) }
            }
            inverse = places
        }
        var sections: [String: CatalogSlice] = [:]
        var present: [String] = []
        for (number, places) in buckets.enumerated() where !places.isEmpty {
            present.append(table.names[number])
            sections[table.names[number]] = CatalogSlice(items: items.sharing(places, inverse: inverse), places: all.places)
        }
        self.groups = present
        self.sections = sections
    }
}

/// The search of the catalogue: a title and its category are compared
/// without case or accents, as bytes, and the search finds what
/// `localizedStandardContains` found (widths are kept, as it kept them).
/// That call on each title and each category took 70 to 140 ms per search
/// over 60 000 films on a Mac, and the counts of the three kinds 110 to
/// 220 ms more (bench of the 0.9.10); an Apple TV HD is about ten times
/// slower. The folded bytes take 1 to 3 ms.
public enum CatalogSearch {
    /// A text as the search compares it.
    public static func fold(_ text: String) -> [UInt8] {
        var bytes: [UInt8] = []
        append(text, to: &bytes)
        return bytes
    }

    /// Whether `text` holds the query `term`, as the search of the catalogue finds it.
    public static func matches(_ text: String, term: String) -> Bool {
        let needle = fold(term.trimmingCharacters(in: .whitespacesAndNewlines))
        return needle.isEmpty || contains(fold(text), needle)
    }

    static func append(_ text: String, to bytes: inout [UInt8]) {
        var plain = text
        if plain.withUTF8({ PlainText.append(searched: $0, to: &bytes) }) { return }
        bytes.append(contentsOf: systemFold(text).utf8)
    }
    static func systemFold(_ text: String) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil).precomposedStringWithCanonicalMapping
    }

    static func contains(_ haystack: [UInt8], _ needle: [UInt8]) -> Bool {
        haystack.withUnsafeBufferPointer { text in
            needle.withUnsafeBufferPointer { term in ByteSearch.contains(text, term) }
        }
    }
}

/// The names and the categories of the titles of a kind, folded once for
/// the search, one name after the other in a single run of bytes.
struct CatalogSearchKeys: Sendable {
    private let names: [UInt8]
    /// Where the name of the title at each position ends in `names`.
    private let ends: [Int32]
    /// The folded name of each category, by its number.
    let groups: [[UInt8]]
    /// The positions of the titles whose name holds each pair of bytes, by
    /// `(first << 8) | second`, each position once.
    private let pairs: [[Int32]]
    /// The positions of the titles of each category, in the order of the kind.
    private let byGroup: [[Int32]]

    init(_ items: CatalogItems, groups: CatalogGroups) {
        var names: [UInt8] = []
        names.reserveCapacity(items.count * 32)
        var ends: [Int32] = []
        ends.reserveCapacity(items.count)
        for position in 0..<items.count {
            CatalogSearch.append(items.name(at: position), to: &names)
            ends.append(Int32(names.count))
        }
        var orderBytes: [UInt8] = [], boundaries: [Int32] = []
        orderBytes.reserveCapacity(names.count)
        boundaries.reserveCapacity(ends.count)
        var start = 0
        for end in ends {
            Self.appendOrderKey(names[start..<Int(end)], to: &orderBytes)
            boundaries.append(Int32(orderBytes.count))
            start = Int(end)
        }
        self.orderKeys = orderBytes
        self.orderEnds = boundaries
        self.names = names
        self.ends = ends
        self.groups = groups.names.map(CatalogSearch.fold)
        // The positions of every pair of bytes of the names, built once here
        // (lot P2, mission 0.9.64): a search of two bytes and more then tests
        // what can hold its query instead of the whole catalogue, and a press
        // of the remote costs its results, not the list. David: the Apple TV
        // HD jolts above 5 ms per press, and its heart is fifteen to twenty
        // times slower than this Mac. Each position is kept once per pair of
        // its name: a name holds a query when it holds those, and the search
        // then walks positions, not occurrences. A query of one byte answers
        // the whole scan, which is cheaper than any index of single bytes: it
        // finds nearly the whole catalogue, and its results are the cost.
        var pairs = [[Int32]](repeating: [], count: 65_536)
        var heldPairs = [Bool](repeating: false, count: 65_536)
        var touchedPairs: [Int] = []
        names.withUnsafeBufferPointer { text in
            var start = 0
            for (position, end) in ends.enumerated() {
                var previous: UInt16?
                for offset in start..<Int(end) {
                    let pair = UInt16(text[offset])
                    if let previous {
                        let pairIndex = Int(previous << 8 | pair)
                        if !heldPairs[pairIndex] {
                            heldPairs[pairIndex] = true
                            touchedPairs.append(pairIndex)
                            pairs[pairIndex].append(Int32(position))
                        }
                    }
                    previous = pair
                }
                start = Int(end)
                for index in touchedPairs { heldPairs[index] = false }
                touchedPairs.removeAll(keepingCapacity: true)
            }
        }
        self.pairs = pairs
        var byGroup = [[Int32]](repeating: [], count: groups.names.count)
        for (position, number) in groups.ofTitle.enumerated() { byGroup[Int(number)].append(Int32(position)) }
        self.byGroup = byGroup
    }

    /// Calls `body` with a test of whether the name at a position holds `needle`.
    func withNames<Result>(_ needle: [UInt8], _ body: ((Int) -> Bool) throws -> Result) rethrows -> Result {
        try names.withUnsafeBufferPointer { text in
            try needle.withUnsafeBufferPointer { term in
                try ends.withUnsafeBufferPointer { ends in
                    try body { position in
                        let start = position == 0 ? 0 : Int(ends[position - 1]), end = Int(ends[position])
                        guard term.count <= end - start, let base = text.baseAddress, let wanted = term.baseAddress else { return false }
                        return ByteSearch.contains(base + start, end - start, wanted, term.count)
                    }
                }
            }
        }
    }

    /// Each decimal run is encoded as its significant length and digits at build time.
    /// Comparing keys costs one byte comparison, even for an integer too large for Int.
    /// A zero terminates a text run, so a shared text prefix sorts first.
    private let orderKeys: [UInt8]
    private let orderEnds: [Int32]

    private static func appendOrderKey(_ name: ArraySlice<UInt8>, to bytes: inout [UInt8]) {
        var i = name.startIndex
        while i < name.endIndex {
            let digit = name[i] &- 48 < 10
            if !digit {
                while i < name.endIndex, name[i] &- 48 >= 10 {
                    // Escape low bytes, reserving zero for the end of a text run.
                    let byte = name[i]
                    if byte < 2 { bytes.append(1); bytes.append(byte + 1) } else { bytes.append(byte) }
                    i += 1
                }
                bytes.append(0)
            } else {
                let start = i
                while i < name.endIndex, name[i] &- 48 < 10 { i += 1 }
                var significant = start
                while significant + 1 < i, name[significant] == 48 { significant += 1 }
                bytes.append(48)
                let length = UInt32(i - significant)
                // Variable length prefix keeps short numbers compact.
                let width = max(1, (32 - length.leadingZeroBitCount + 7) / 8)
                bytes.append(UInt8(width))
                for n in (0..<width).reversed() { bytes.append(UInt8(truncatingIfNeeded: length >> (n * 8))) }
                bytes.append(contentsOf: name[significant..<i])
            }
        }
    }

    func compare(_ left: Int, _ right: Int) -> ComparisonResult {
        let a = left == 0 ? 0 : Int(orderEnds[left - 1]), b = right == 0 ? 0 : Int(orderEnds[right - 1])
        let aCount = Int(orderEnds[left]) - a, bCount = Int(orderEnds[right]) - b
        let shared = min(aCount, bCount)
        if shared > 0 {
            let difference = orderKeys.withUnsafeBufferPointer {
                memcmp($0.baseAddress! + a, $0.baseAddress! + b, shared)
            }
            if difference != 0 { return difference < 0 ? .orderedAscending : .orderedDescending }
        }
        if aCount == bCount { return .orderedSame }
        return aCount < bCount ? .orderedAscending : .orderedDescending
    }

    /// Without filters or versions, the pair index already answers the
    /// search. A category match may include titles absent from that index.
    func plainSearch(_ needle: [UInt8], groupOfTitle: [Int32], countOnly: Bool) throws -> (count: Int, positions: [Int]) {
        try Task.checkCancellation()
        let holds = groups.map { CatalogSearch.contains($0, needle) }
        if !holds.contains(false) { return (groupOfTitle.count, []) }
        if countOnly && needle.count == 2 && !holds.contains(true) {
            let pair = Int(needle[0]) << 8 | Int(needle[1])
            return (pairs[pair].count, [])
        }
        let matches = try candidates(needle, groupHolds: holds, groupOfTitle: groupOfTitle)
        try Task.checkCancellation()
        return (matches.count, matches)
    }

    /// The positions whose titles can hold `needle` of two bytes and more, in
    /// the order of the kind: the titles whose name holds it, found through
    /// the rarest pair of the query and tested against the name — and the
    /// titles of the categories that hold it. Every title a search keeps is
    /// among them, so a search over them finds exactly what a search over the
    /// whole catalogue finds, and each of them already answers the name and
    /// the categories.
    func candidates(_ needle: [UInt8], groupHolds: [Bool], groupOfTitle: [Int32]) throws -> [Int] {
        var names: [Int] = []
        if needle.count == 2 {
            // The query is one pair: its positions are the answer, and testing
            // them again would cost twice for nothing (lot P2).
            let places = pairs[Int((UInt16(needle[0]) << 8) | UInt16(needle[1]))]
            names.reserveCapacity(places.count)
            for place in places { names.append(Int(place)) }
        } else if needle.count > 2 {
            var rarest: [Int32]?
            for index in 0..<(needle.count - 1) {
                let pair = (UInt16(needle[index]) << 8) | UInt16(needle[index + 1])
                let places = pairs[Int(pair)]
                if let current = rarest {
                    if places.count < current.count { rarest = places }
                } else { rarest = places }
            }
            // A pair of the query that no name holds answers the query alone:
            // no title can hold it, and the categories are all that is.
            if let rarest, !rarest.isEmpty {
                names.reserveCapacity(rarest.count)
                self.names.withUnsafeBufferPointer { text in
                    needle.withUnsafeBufferPointer { term in
                        rarest.withUnsafeBufferPointer { places in
                            guard let base = text.baseAddress, let wanted = term.baseAddress else { return }
                            for place in places {
                                let position = Int(place)
                                let start = position == 0 ? 0 : Int(self.ends[position - 1])
                                if ByteSearch.contains(base + start, Int(self.ends[position]) - start, wanted, term.count) {
                                    names.append(position)
                                }
                            }
                        }
                    }
                }
            }
        }
        try Task.checkCancellation()
        var matches: [Int] = [], count = 0
        for (number, holds) in groupHolds.enumerated() where holds {
            matches.append(number)
            count += byGroup[number].count
        }
        guard !matches.isEmpty else { return names }
        // For broad matches, walk the category numbers in provider order
        // instead of sorting thousands of interleaved positions.
        if matches.count > 1, count > groupOfTitle.count / 8 {
            var found: [Int] = [], next = 0
            found.reserveCapacity(min(groupOfTitle.count, count + names.count))
            for position in groupOfTitle.indices {
                if position.isMultiple(of: 4096) { try Task.checkCancellation() }
                if next < names.count && names[next] == position { next += 1 }
                else if !groupHolds[Int(groupOfTitle[position])] { continue }
                found.append(position)
            }
            return found
        }
        var groups: [Int] = []
        groups.reserveCapacity(count)
        for number in matches {
            for position in byGroup[number] { groups.append(Int(position)) }
        }
        if matches.count > 1 { groups.sort() }
        if names.isEmpty { return groups }
        var found: [Int] = []
        found.reserveCapacity(names.count + groups.count)
        var i = 0, j = 0
        while i < names.count || j < groups.count {
            let next: Int
            if j >= groups.count || (i < names.count && names[i] <= groups[j]) { next = names[i]; i += 1 }
            else { next = groups[j]; j += 1 }
            if found.last != next { found.append(next) }
        }
        return found
    }
}

public struct CatalogIndex: Sendable {
    /// A label in front of titles counts as a language tag once it is shared
    /// by this many titles; a lone "It - Chapter Two" is a title, not Italian.
    /// A language found on fewer titles of a kind is not offered either: a
    /// real catalogue yields such strays from ordinary words ("LA …" as Lao).
    public static let titleLabelThreshold = 3

    public let items: [IPTVItem]
    public let versions: CatalogVersions
    private var displayed: [IPTVMediaKind: CatalogResults] = [:]
    /// The positions in their kind of the titles that the categories list,
    /// where versions are brought together, and whether each one also stands
    /// for its work in the whole kind.
    private var listed: [IPTVMediaKind: (positions: [Int], stands: [Bool])] = [:]
    public let liveCountries: [LiveCountry]
    private let all: CatalogSlice
    private let kinds: [IPTVMediaKind: CatalogResults]
    /// The kinds the provider dates with «added» or «last_modified»: the
    /// order «les plus récents» is offered for them only, as on the page.
    private let datedKinds: Set<IPTVMediaKind>
    private let groups: [IPTVMediaKind: CatalogGroups]
    private let keys: [IPTVMediaKind: CatalogSearchKeys]
    private let liveCountryByGroup: [String: String]
    /// The language of each title, by its place: a number among
    /// `languageCodes`, whose first one, "", is no language (a channel).
    private let languageOfPlace: [UInt16]
    private let languageCodes: [String]
    private let mediaLanguages: [IPTVMediaKind: [MediaLanguage]]
    private let mediaLanguagesByGroup: [IPTVMediaKind: [String: [String: Int]]]
    /// The labels in front of titles that name their language, « FR », « 4K-FR »:
    /// shared by enough titles (`titleLabelThreshold`). The first letter of a
    /// title is read past them, not past a lone « It - ».
    private let titleLanguageLabels: Set<String>

    public init(_ items: [IPTVItem] = [], sourceVersions: CatalogVersions? = nil) {
        // Provider duplicates would otherwise violate SwiftUI's stable identity contract.
        var places: [String: Int32] = [:]
        places.reserveCapacity(items.count)
        var duplicates = false
        items.withUnsafeBufferPointer { items in
            for place in items.indices {
                let id = items[place].id
                // The first of them keeps the place.
                if let first = places.updateValue(Int32(place), forKey: id) { places[id] = first; duplicates = true }
            }
        }
        // Without duplicates, as a provider gives most of them, the titles
        // are kept as they came: a copy of 92 000 of them is 29 MB more
        // while the catalogue is indexed.
        let unique: [IPTVItem]
        if duplicates {
            places.removeAll(keepingCapacity: true)
            var kept: [IPTVItem] = []
            kept.reserveCapacity(items.count)
            for item in items where places[item.id] == nil {
                places[item.id] = Int32(kept.count)
                kept.append(item)
            }
            unique = kept
        } else { unique = items }
        var picksOfKind: [IPTVMediaKind: [Int32]] = [:]
        unique.withUnsafeBufferPointer { items in
            // A list gives its channels, then its films, then its series.
            var start = 0
            while start < items.count {
                let kind = items[start].kind
                var end = start + 1
                while end < items.count, items[end].kind == kind { end += 1 }
                picksOfKind[kind, default: []].append(contentsOf: Int32(start)..<Int32(end))
                start = end
            }
        }
        versions = CatalogVersions(unique, places: places, sourceVersions: sourceVersions)
        self.items = unique
        let all = CatalogSlice(items: CatalogItems(unique), places: places)
        self.all = all

        var kinds: [IPTVMediaKind: CatalogResults] = [:]
        var groups: [IPTVMediaKind: CatalogGroups] = [:]
        var keys: [IPTVMediaKind: CatalogSearchKeys] = [:]
        var slices: [IPTVMediaKind: CatalogItems] = [:]
        for kind in IPTVMediaKind.allCases {
            let picks = picksOfKind[kind] ?? []
            let titles = all.items.sharing(picks)
            let numbered = CatalogGroups(titles)
            slices[kind] = titles
            groups[kind] = numbered
            // An absent kind has nothing to search. In particular an empty
            // library needs none of the three 65,536-entry pair tables.
            if !titles.isEmpty { keys[kind] = CatalogSearchKeys(titles, groups: numbered) }
            kinds[kind] = CatalogResults(kind: kind, all: CatalogSlice(items: titles, places: places),
                                         groups: numbered, positions: nil)
        }
        self.kinds = kinds
        self.groups = groups
        self.keys = keys
        var dated: Set<IPTVMediaKind> = []
        for (kind, titles) in slices where titles.contains(where: { $0.addedOn != nil }) { dated.insert(kind) }
        self.datedKinds = dated

        // Parse each distinct provider category once while building the index,
        // never while the user moves the focus or redraws a channel card.
        var codes: [String: String] = [:]
        var counts: [String: Int] = [:]
        if let live = groups[.live] {
            var titles = [Int](repeating: 0, count: live.names.count)
            for number in live.ofTitle { titles[Int(number)] += 1 }
            for (number, name) in live.names.enumerated() {
                let code = LiveCountry.detectCode(in: name) ?? LiveCountry.unknownCode
                codes[name] = code
                counts[code, default: 0] += titles[number]
            }
        }
        liveCountryByGroup = codes
        liveCountries = counts.map { LiveCountry(code: $0.key, channelCount: $0.value) }.sorted {
            if $0.code == LiveCountry.unknownCode { return false }
            if $1.code == LiveCountry.unknownCode { return true }
            return $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }

        // Films and series: the label in front of the title, then the label
        // of its category. Each distinct label is parsed once.
        let mediaKinds = IPTVMediaKind.allCases.filter { $0 != .live }
        var labels: [IPTVMediaKind: [String?]] = [:]
        var labelUse: [String: Int] = [:]
        for kind in mediaKinds {
            let titles = slices[kind] ?? []
            let found = (0..<titles.count).map { MediaLanguage.titleLabel(of: titles.name(at: $0)) }
            for label in found { if let label { labelUse[label, default: 0] += 1 } }
            labels[kind] = found
        }
        var labelCodes: [String: String] = [:]
        for (label, use) in labelUse where use >= Self.titleLabelThreshold {
            if let code = MediaLanguage.detectCode(in: label) { labelCodes[label] = code }
        }
        titleLanguageLabels = Set(labelCodes.keys)
        var groupCodes: [String: String] = [:]
        var detected: [IPTVMediaKind: [String]] = [:]
        var found: [IPTVMediaKind: [String: Int]] = [:]
        for kind in mediaKinds {
            let titles = slices[kind] ?? []
            var codesOfKind: [String] = []
            codesOfKind.reserveCapacity(titles.count)
            for (position, label) in (labels[kind] ?? []).enumerated() {
                var code = label.flatMap { labelCodes[$0] }
                if code == nil {
                    let group = titles.group(at: position)
                    if let known = groupCodes[group] { code = known }
                    else {
                        let fromGroup = MediaLanguage.detectCode(in: group) ?? MediaLanguage.unknownCode
                        groupCodes[group] = fromGroup
                        code = fromGroup
                    }
                }
                let language = code ?? MediaLanguage.unknownCode
                codesOfKind.append(language)
                found[kind, default: [:]][language, default: 0] += 1
            }
            detected[kind] = codesOfKind
        }
        var languageCodes = [""]
        var numbers: [String: UInt16] = [:]
        var languageOfPlace = [UInt16](repeating: 0, count: unique.count)
        var totals: [IPTVMediaKind: [String: Int]] = [:]
        var byGroup: [IPTVMediaKind: [String: [String: Int]]] = [:]
        struct CountedWork: Hashable { let work: Int32; let language: UInt16; let group: String? }
        var counted: Set<CountedWork> = []
        for kind in mediaKinds {
            let titles = slices[kind] ?? []
            for (position, code) in (detected[kind] ?? []).enumerated() {
                let stray = code != MediaLanguage.unknownCode && (found[kind]?[code] ?? 0) < Self.titleLabelThreshold
                let language = stray ? MediaLanguage.unknownCode : code
                let number: UInt16
                if let known = numbers[language] { number = known }
                else {
                    number = UInt16(languageCodes.count)
                    numbers[language] = number
                    languageCodes.append(language)
                }
                let place = titles.place(position)
                languageOfPlace[Int(place)] = number
                // Works, as the lists show them, not their versions.
                guard let work = versions.work(at: place) else {
                    totals[kind, default: [:]][language, default: 0] += 1
                    byGroup[kind, default: [:]][titles.group(at: position), default: [:]][language, default: 0] += 1
                    continue
                }
                if counted.insert(CountedWork(work: work, language: number, group: nil)).inserted {
                    totals[kind, default: [:]][language, default: 0] += 1
                }
                let group = titles.group(at: position)
                if counted.insert(CountedWork(work: work, language: number, group: group)).inserted {
                    byGroup[kind, default: [:]][group, default: [:]][language, default: 0] += 1
                }
            }
        }
        self.languageOfPlace = languageOfPlace
        self.languageCodes = languageCodes
        mediaLanguagesByGroup = byGroup
        mediaLanguages = totals.mapValues { counts in
            counts.map { MediaLanguage(code: $0.key, titleCount: $0.value) }.sorted {
                let special = [MediaLanguage.originalCode: 1, MediaLanguage.multipleCode: 2, MediaLanguage.unknownCode: 3]
                let left = special[$0.code] ?? 0, right = special[$1.code] ?? 0
                if left != right { return left < right }
                return $0.name.localizedStandardCompare($1.name) == .orderedAscending
            }
        }
        if versions.hasGroups {
            for (kind, base) in kinds {
                guard let numbered = groups[kind] else { continue }
                let items = base.all.items
                // One version of each work in the whole kind, and one in each
                // category: there the one that stands for it everywhere when
                // the category holds it, else the first that it holds.
                let hidden = versions.hidden { place in
                    items.position(ofPlace: place).map { numbered.ofTitle[$0] }
                }
                var positions: [Int] = [], stands: [Bool] = []
                var works = 0
                positions.reserveCapacity(items.count); stands.reserveCapacity(items.count)
                for position in 0..<items.count {
                    let place = items.place(position)
                    if hidden.contains(place) { continue }
                    let first = versions.stands(place)
                    positions.append(position); stands.append(first)
                    if first { works += 1 }
                }
                if works < items.count {
                    listed[kind] = (positions, stands)
                    displayed[kind] = results(kind, base: items, positions: positions, stands: stands, ordered: false, groups: numbered, places: places)
                }
            }
        }
    }

    /// The works among `positions` (`stands`) make the whole list, and all of
    /// them its categories (`CatalogResults`).
    private func results(_ kind: IPTVMediaKind, base: CatalogItems, positions: [Int], stands: [Bool], ordered: Bool,
                         groups: CatalogGroups, places: [String: Int32]) -> CatalogResults {
        let works = positions.indices.lazy.filter { stands[$0] }.map { positions[$0] }
        let all = Array(works)
        let whole = CatalogSlice(items: ordered ? base.pickingInOrder(all) : base.picking(all), places: places)
        guard all.count < positions.count else { return CatalogResults(kind: kind, all: whole, groups: groups, positions: all) }
        return CatalogResults(kind: kind, all: whole, groups: groups, positions: positions,
                              listed: base.picking(positions, ordered: ordered))
    }
    /// Languages found in the films or in the series; empty for channels.
    public func languages(for kind: IPTVMediaKind) -> [MediaLanguage] { mediaLanguages[kind] ?? [] }
    /// Language of a film, a series or one of its listed entries; nil for a channel.
    public func language(of item: IPTVItem) -> String? {
        guard let place = all.places[item.id] else { return nil }
        let number = Int(languageOfPlace[Int(place)])
        return number == 0 ? nil : languageCodes[number]
    }
    public func category(_ group: String, of kind: IPTVMediaKind, has language: String) -> Bool {
        mediaLanguagesByGroup[kind]?[group]?[language] != nil
    }
    public func totals(excluding unavailable: Set<IPTVMediaKind> = []) -> [String: Int] {
        var counts: [String: Int] = [:]
        for kind in IPTVMediaKind.allCases where !unavailable.contains(kind) {
            counts[kind.rawValue] = unfiltered(kind).all.items.count
        }
        return counts
    }

    /// Counts a sidebar destination over the catalogue, independently of the visible list.
    public func facetCount(_ kind: IPTVMediaKind, group: String? = nil, codes: Set<String>) -> Int {
        let base = unfiltered(kind)
        guard !codes.isEmpty else { return base.slice(group: group).items.count }
        if let group {
            if kind == .live {
                guard let country = liveCountryByGroup[group], codes.contains(country) else { return 0 }
                return base.slice(group: group).items.count
            }
            guard let counts = mediaLanguagesByGroup[kind]?[group] else { return 0 }
            return codes.reduce(0) { $0 + (counts[$1] ?? 0) }
        }
        if kind == .live {
            return liveCountries.reduce(0) { $0 + (codes.contains($1.code) ? $1.channelCount : 0) }
        }
        return languages(for: kind).reduce(0) { $0 + (codes.contains($1.code) ? $1.titleCount : 0) }
    }

    public func includes(_ item: IPTVItem, codes: Set<String>) -> Bool {
        guard !codes.isEmpty else { return true }
        let code = item.kind == .live ? liveCountryByGroup[item.group] : language(of: item)
        return code.map(codes.contains) ?? false
    }

    public func item(id: String?) -> IPTVItem? { all.item(id:id) }
    public func unfiltered(_ kind: IPTVMediaKind) -> CatalogResults { displayed[kind] ?? kinds[kind] ?? CatalogResults(kind:kind) }
    /// Whether the provider dates the titles of a kind with «added» or
    /// «last_modified»: the order «les plus récents» is offered for them
    /// only, as the page offers it (lot C, mission 0.9.64).
    public func isDated(_ kind: IPTVMediaKind) -> Bool { datedKinds.contains(kind) }
    /// The titles of a kind in the order the user chose (lot C): the list of
    /// the provider keeps its places; «A à Z» sorts the names as the folded
    /// bytes of the search sort them (lot C2); «les plus récents» puts the
    /// latest added first and keeps the titles the provider does not date
    /// last, in their place of the list. Ties keep the list of the provider
    /// between them. The sort yields to cancellation between tranches (lot
    /// C2): a cancelled sort throws, and its half-done work is never kept.
    public func unfiltered(_ kind: IPTVMediaKind, order: CatalogOrder) throws -> CatalogResults {
        guard order != .provider, let base = kinds[kind], let numbered = groups[kind] else { return unfiltered(kind) }
        // The sorted list keeps the places of its titles, not copies of them
        // (lot C2): a copy of 120 000 titles weighed 47 MB beside the index,
        // what the order costs now is the sort and a table of places.
        guard let listed = listed[kind] else {
            let positions = try orderedPositions(Array(base.all.items.indices), of: kind, by: order)
            return CatalogResults(kind: kind, all: CatalogSlice(items: base.all.items.pickingInOrder(positions), places: all.places),
                                  groups: numbered, positions: positions)
        }
        let positions = try orderedPositions(listed.positions, of: kind, by: order)
        let items = base.all.items
        return results(kind, base: items, positions: positions, stands: positions.map { versions.stands(items.place($0)) },
                       ordered: true, groups: numbered, places: all.places)
    }
    fileprivate func orderedPositions(_ positions: [Int], of kind: IPTVMediaKind, by order: CatalogOrder) throws -> [Int] {
        guard order != .provider, let base = kinds[kind] else { return positions }
        let items = base.all.items
        switch order {
        case .name:
            guard let keys = keys[kind] else { return positions }
            return try sortedPositions(positions) { a, b in
                let verdict = keys.compare(a, b)
                return verdict == .orderedAscending || (verdict == .orderedSame && a < b)
            }
        case .recent, .year, .rating:
            // Read only the selected titles. Day zero is distinct from a missing date.
            var facts = [Int32]()
            facts.reserveCapacity(positions.count)
            var highest: Int32 = -1
            for (n, position) in positions.enumerated() {
                if n.isMultiple(of: 4096) { try Task.checkCancellation() }
                let fact: Int32
                if order == .recent { fact = items.addedOn(at: position).map(Int32.init) ?? -1 }
                else if order == .year { fact = Int32(items.releaseYear(at: position) ?? -1) }
                else { fact = Int32(items.ratingThousandths(at: position) ?? -1) }
                highest = max(highest, fact)
                facts.append(fact)
            }
            guard highest >= 0 else { return positions }
            if positions.count < 4096 {
                return try sortedPositions(Array(positions.indices)) { a, b in
                    facts[a] != facts[b] ? facts[a] > facts[b] : a < b
                }.map { positions[$0] }
            }
            // At most 65,536 days, 10,000 ratings or four-digit years.
            // Scatter in provider order so ties stay together without another sort.
            var starts = [Int](repeating: 0, count: Int(highest) + 3)
            for fact in facts { starts[Int(highest - fact) + 1] += 1 }
            for i in 1..<starts.count { starts[i] += starts[i - 1] }
            var ordered = [Int](repeating: 0, count: positions.count)
            for (n, position) in positions.enumerated() {
                if n.isMultiple(of: 4096) { try Task.checkCancellation() }
                let key = Int(highest - facts[n])
                ordered[starts[key]] = position
                starts[key] += 1
            }
            try Task.checkCancellation()
            return ordered
        case .provider:
            return positions
        }
    }

    /// The categories of `kind` in the order its list first gives them.
    public func listedGroups(_ kind: IPTVMediaKind) -> [String] { groups[kind]?.names ?? [] }

    /// The titles of `kind` gathered by `grouping`, read once (`regrouped`);
    /// nil for the categories of the provider and for the channels, which
    /// keep theirs. The reading yields to cancellation, as the sorts do.
    public func groupingTable(_ grouping: CatalogGrouping, kind: IPTVMediaKind) throws -> CatalogGroupingTable? {
        guard grouping != .provider, kind != .live, let base = kinds[kind] else { return nil }
        let items = base.all.items
        var numbers: [String: UInt16] = [:]
        var names: [String] = []
        var ofPlace = [UInt16](repeating: CatalogGroupingTable.none, count: items.placeCount)
        func number(_ key: String) -> UInt16 {
            if let known = numbers[key] { return known }
            if names.count >= CatalogGroupingTable.most, key != CatalogGrouping.unknownKey { return number(CatalogGrouping.unknownKey) }
            let fresh = UInt16(names.count)
            numbers[key] = fresh
            names.append(key)
            return fresh
        }
        // A text that many titles share is read once: the genres of a list
        // are few, and so are the labels of their languages.
        var genres: [String: UInt16] = [:]
        var spellings: [[UInt8]: UInt16] = [:]
        let languageLabels = titleLanguageLabels
        func isLanguage(_ label: String) -> Bool { languageLabels.contains(label) }
        for position in 0..<items.count {
            if position.isMultiple(of: 2048) { try Task.checkCancellation() }
            let group: UInt16
            switch grouping {
            case .provider:
                return nil
            case .letter:
                var name = items.name(at: position)
                group = number(name.withUTF8 { bytes in
                    CatalogGrouping.letter(in: bytes, from: CatalogGrouping.afterArticle(
                        in: bytes, from: CatalogGrouping.bareStart(of: bytes, isLanguage: isLanguage) ?? 0))
                })
            case .year:
                group = number(items.releaseYear(at: position).map { String($0) } ?? CatalogGrouping.unknownKey)
            case .rating:
                group = number(items.ratingTenths(at: position).map(CatalogGrouping.ratingKey) ?? CatalogGrouping.unknownKey)
            case .added:
                group = number(items.addedOn(at: position).map { CatalogGrouping.monthKey(ofDay: Int($0)) } ?? CatalogGrouping.unknownKey)
            case .genre:
                let raw = items.genre(at: position) ?? ""
                if let known = genres[raw] {
                    group = known
                } else {
                    // « Action », « ACTION » and « action » are one genre,
                    // named the same way whatever the order of the list.
                    let found: UInt16
                    if let first = CatalogGrouping.firstGenre(raw) {
                        let folded = CatalogSearch.fold(first)
                        if let same = spellings[folded] {
                            found = same
                            let named = names[Int(same)]
                            // Past the most groups, a genre waits among the unknown: that group keeps its name.
                            if named != CatalogGrouping.unknownKey, named != first, CatalogGrouping.prefers(first, over: named) {
                                numbers[named] = nil; numbers[first] = same; names[Int(same)] = first
                            }
                        } else { found = number(first); spellings[folded] = found }
                    } else {
                        found = number(CatalogGrouping.unknownKey)
                    }
                    genres[raw] = found
                    group = found
                }
            }
            ofPlace[Int(items.place(position))] = group
        }
        // The groups in the order of the column, numbered in it.
        let order = names.indices.sorted { grouping.precedes(names[$0], names[$1]) }
        var rank = [UInt16](repeating: 0, count: names.count)
        for (place, number) in order.enumerated() { rank[number] = UInt16(place) }
        for place in ofPlace.indices where ofPlace[place] != CatalogGroupingTable.none {
            ofPlace[place] = rank[Int(ofPlace[place])]
        }
        return CatalogGroupingTable(grouping: grouping, kind: kind, names: order.map { names[$0] },
                                    source: base.source, ofPlace: ofPlace)
    }

    func owns(_ table: CatalogGroupingTable, kind: IPTVMediaKind) -> Bool {
        table.kind == kind && groups[kind]?.source == table.source
    }

    /// The titles of `results`, in their order, gathered by `table`: one
    /// pass over them. A table of another list leaves them as they are.
    public func regrouped(_ results: CatalogResults, by table: CatalogGroupingTable) throws -> CatalogResults {
        guard results.source == table.source, owns(table, kind: results.kind) else { return results }
        return try CatalogResults(kind: results.kind, all: results.all, table: table)
    }

    /// The group of `table` that holds the title `id`.
    public func group(of id: String, in table: CatalogGroupingTable) -> String? {
        guard owns(table, kind: table.kind), let place = all.places[id] else { return nil }
        let number = table.ofPlace[Int(place)]
        return number == CatalogGroupingTable.none ? nil : table.names[Int(number)]
    }
    /// The positions of a list in the order it names its titles: each version
    /// of a work at the place of the one it names, what it does not name last.
    private func sequencedPositions(_ positions: [Int], of kind: IPTVMediaKind, as sequence: [String]) throws -> [Int] {
        guard let items = kinds[kind]?.all.items else { return positions }
        var titles: [String: Int] = [:], works: [Int32: Int] = [:]
        for (rank, id) in sequence.enumerated() {
            if titles[id] == nil { titles[id] = rank }
            if let place = all.places[id], let work = versions.work(at: place), works[work] == nil { works[work] = rank }
        }
        let ranks = positions.map { position in
            titles[items[position].id] ?? versions.work(at: items.place(position)).flatMap { works[$0] } ?? sequence.count
        }
        return try sortedPositions(Array(positions.indices)) { ranks[$0] != ranks[$1] ? ranks[$0] < ranks[$1] : $0 < $1 }.map { positions[$0] }
    }
    /// A sort that yields to cancellation between tranches, as the sweep of
    /// the search yields (lot C2, mission 0.9.64): a press of the remote
    /// cancels the sort behind the screen, and an A8 core owes no seconds of
    /// work it will not use. The positions are sorted in chunks, then the
    /// sorted runs are merged, a cancellation test between every tranche.
    private func sortedPositions(_ positions: [Int], by less: (Int, Int) -> Bool) throws -> [Int] {
        var items = positions
        guard items.count > 1 else { return items }
        let chunk = 512
        var start = 0
        while start < items.count {
            try Task.checkCancellation()
            let end = min(start + chunk, items.count)
            items[start..<end].sort(by: less)
            start = end
        }
        var width = chunk
        while width < items.count {
            var merged = [Int](repeating: 0, count: items.count)
            start = 0
            while start < items.count {
                try Task.checkCancellation()
                let mid = min(start + width, items.count)
                let end = min(mid + width, items.count)
                var i = start, j = mid, k = start
                while i < mid && j < end {
                    if less(items[j], items[i]) { merged[k] = items[j]; j += 1 } else { merged[k] = items[i]; i += 1 }
                    k += 1
                }
                while i < mid { merged[k] = items[i]; i += 1; k += 1 }
                while j < end { merged[k] = items[j]; j += 1; k += 1 }
                start = end
            }
            items = merged
            width *= 2
        }
        try Task.checkCancellation()
        return items
    }
    /// `countryCode` is the country of a channel's category, or the language
    /// of a film or series: each kind has one such filter.
    public func matching(kind: IPTVMediaKind, search: String, membership: Set<String>? = nil, countryCode: String? = nil, order: CatalogOrder = .provider) throws -> CatalogResults {
        try matching(kind: kind, search: search, membership: membership, countryCodes: countryCode.map { [$0] } ?? [], order: order)
    }

    /// - Parameter sequence: the titles of a list that keeps an order of its
    ///   own, as what was watched last: it comes before `order`.
    public func matching(kind: IPTVMediaKind, search: String, membership: Set<String>? = nil, countryCodes: Set<String>, order: CatalogOrder = .provider,
                         query: CatalogQuery? = nil, history: ViewingHistory = ViewingHistory(), historyAnchors: [String: String] = [:],
                         sequence: [String]? = nil) throws -> CatalogResults {
        guard let base = kinds[kind] else { return CatalogResults(kind: kind) }
        let needle = CatalogSearch.fold(search.trimmingCharacters(in: .whitespacesAndNewlines))
        if needle.isEmpty && membership == nil && countryCodes.isEmpty && query == nil { return try unfiltered(kind, order: order) }
        guard let numbered = groups[kind] else { return CatalogResults(kind: kind) }
        // A text-only result needs no second collection pass, per-title
        // metadata or flags to select a representative of each work.
        if needle.count > 1, membership == nil, countryCodes.isEmpty, query == nil,
           sequence == nil, displayed[kind] == nil, let keys = keys[kind] {
            let result = try keys.plainSearch(needle, groupOfTitle: numbered.ofTitle, countOnly: false)
            if result.count == base.all.items.count { return try unfiltered(kind, order: order) }
            let kept = try orderedPositions(result.positions, of: kind, by: order)
            let titles = order == .provider ? base.all.items.picking(kept) : base.all.items.pickingInOrder(kept)
            return CatalogResults(kind: kind, all: CatalogSlice(items: titles, places: all.places), groups: numbered, positions: kept)
        }
        var found: [Int] = [], stands: [Bool] = []
        let expanded = membership.map(versions.expanding)
        // One version of each work in what is found, and one in each category.
        struct Seen: Hashable { let work: Int32; let group: Int32 }
        var seen = Set<Seen>()
        var repeated = false
        try scan(kind: kind, needle: needle, membership: expanded, codes: countryCodes) { position in
            if let query {
                let item = base.all.items[position]
                var progress: ViewingHistory.Entry?
                if query.watched != .any {
                    let anchor = versions.key(for: item.id).flatMap { historyAnchors[$0] } ?? versions.representativeID(for: item.id)
                    progress = history.entries[anchor]
                }
                if !query.matches(item, history: progress, checkText: false) { return }
            }
            var first = true
            if let work = versions.work(at: base.all.items.place(position)) {
                first = seen.insert(Seen(work: work, group: -1)).inserted
                guard seen.insert(Seen(work: work, group: numbered.ofTitle[position])).inserted else { return }
                if !first && !repeated {
                    repeated = true
                    stands = [Bool](repeating: true, count: found.count)
                }
            }
            found.append(position)
            if repeated { stands.append(first) }
        }
        // The order chosen sorts what the search and the filters keep, as
        // the page sorts its rows (web/app.mjs); the list of the provider
        // keeps the places it was built with, without a new table. The
        // sorted list keeps places, not copies of its titles (lot C2).
        let ordered = sequence != nil || order != .provider
        let kept = try sequence.map { try sequencedPositions(found, of: kind, as: $0) }
            ?? (ordered ? orderedPositions(found, of: kind, by: order) : found)
        if !ordered && !repeated && found.count == base.all.items.count { return base }
        if repeated {
            if ordered {
                let works = Set(zip(found, stands).lazy.filter { $0.1 }.map { $0.0 })
                stands = kept.map { works.contains($0) }
            }
            return results(kind, base: base.all.items, positions: kept, stands: stands, ordered: ordered,
                           groups: numbered, places: all.places)
        }
        return CatalogResults(kind: kind,
                              all: CatalogSlice(items: ordered ? base.all.items.pickingInOrder(kept) : base.all.items.picking(found),
                                                places: all.places),
                              groups: numbered, positions: kept)
    }

    /// How many titles of `kind` the search finds, without gathering them.
    public func count(kind: IPTVMediaKind, search: String) throws -> Int {
        let needle = CatalogSearch.fold(search.trimmingCharacters(in: .whitespacesAndNewlines))
        if needle.isEmpty { return unfiltered(kind).all.items.count }
        var count = 0
        guard displayed[kind] != nil, let items = kinds[kind]?.all.items else {
            if needle.count > 1, let keys = keys[kind], let numbered = groups[kind] {
                return try keys.plainSearch(needle, groupOfTitle: numbered.ofTitle, countOnly: true).count
            }
            try scan(kind: kind, needle: needle, membership: nil, codes: []) { _ in count += 1 }
            return count
        }
        var seen = Set<Int32>()
        try scan(kind: kind, needle: needle, membership: nil, codes: []) { position in
            if let work = versions.work(at: items.place(position)), !seen.insert(work).inserted { return }
            count += 1
        }
        return count
    }

    /// Calls `hit` with the position in its kind of each title that the
    /// search and the filters keep, in the order of the kind.
    private func scan(kind: IPTVMediaKind, needle: [UInt8], membership: Set<String>?, codes: Set<String>,
                      hit: (Int) -> Void) throws {
        guard let base = kinds[kind]?.all else { return }
        guard let numbered = groups[kind], let keys = keys[kind] else { return }
        // What depends on the category alone is decided once per category.
        let groupHolds: [Bool]? = needle.isEmpty ? nil : keys.groups.map { CatalogSearch.contains($0, needle) }
        let groupAllowed: [Bool]? = kind == .live && !codes.isEmpty
            ? numbered.names.map { name in liveCountryByGroup[name].map(codes.contains) ?? false } : nil
        let languagesAllowed: [Bool]? = kind != .live && !codes.isEmpty ? languageCodes.map(codes.contains) : nil
        let positions: [Int]? = membership.map { ids in ids.compactMap { base.index(of: $0) }.sorted() }
        try keys.withNames(needle) { nameHolds in
            func keeps(_ position: Int) -> Bool {
                let group = Int(numbered.ofTitle[position])
                if let groupAllowed, !groupAllowed[group] { return false }
                if let languagesAllowed, !languagesAllowed[Int(languageOfPlace[Int(base.items.place(position))])] { return false }
                guard let groupHolds else { return true }
                return groupHolds[group] || nameHolds(position)
            }
            if let positions {
                for (n, position) in positions.enumerated() {
                    if n.isMultiple(of: 256) { try Task.checkCancellation() }
                    if keeps(position) { hit(position) }
                }
            } else if needle.count > 1 {
                // What can hold the query, not what the catalogue holds (lot P2,
                // mission 0.9.64): from two bytes on, the pairs answer the
                // positions and the filters alone test them here, and the found
                // set is the one the whole scan found. A query of one byte goes
                // to the whole scan below: it finds nearly the whole catalogue,
                // and the scan is the cheapest way to say so.
                let candidates = try keys.candidates(needle, groupHolds: groupHolds ?? [], groupOfTitle: numbered.ofTitle)
                for (n, position) in candidates.enumerated() {
                    if n.isMultiple(of: 256) { try Task.checkCancellation() }
                    let group = Int(numbered.ofTitle[position])
                    if let groupAllowed, !groupAllowed[group] { continue }
                    if let languagesAllowed, !languagesAllowed[Int(languageOfPlace[Int(base.items.place(position))])] { continue }
                    hit(position)
                }
            } else {
                for position in 0..<base.items.count {
                    if position.isMultiple(of: 256) { try Task.checkCancellation() }
                    if keeps(position) { hit(position) }
                }
            }
        }
        try Task.checkCancellation()
    }
}

/// The all-content filter is active only when *every* restriction is clear.
public enum CatalogScope {
    public static func isAll(group: String?, search: String, presetID: String?, resumeOnly: Bool, countryCode: String? = nil) -> Bool {
        group == nil && search.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty && presetID == nil && !resumeOnly && countryCode == nil
    }
}

/// How much of a library is kept on the device before it is looked at.
public enum ReserveDepth: String, CaseIterable, Identifiable, Sendable {
    /// Only what was looked at.
    case seen
    /// The titles of the user, and the last ones that came.
    case mine
    /// The whole library, the newest titles first.
    case all

    public static let storageKey = "fluxiptv.reserve.depth.v1"
    public static let defaultValue = Self.mine
    /// How many of the last titles that came, of each kind, go with those of the user.
    public static let newest = 150
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .seen: "Non"
        case .mine: "Mes titres"
        case .all: "Toute la bibliothèque"
        }
    }
}

extension CatalogIndex {
    /// The titles worth keeping before they are looked at, as their places
    /// among `items`: those of the user (`ids`), then the last ones that came;
    /// with `everything`, the channels and all the others after them, the
    /// newest first. `codes` are the languages or the countries that the user
    /// keeps of a kind. What a category of adults holds is never prepared.
    public func preparation(first ids: [String], codes: [IPTVMediaKind: Set<String>], newest: Int, everything: Bool) -> [Int32] {
        var taken = [Bool](repeating: false, count: items.count), order: [Int32] = []
        func take(_ place: Int32) {
            guard !taken[Int(place)] else { return }
            taken[Int(place)] = true
            order.append(place)
        }
        for id in ids { if let place = all.places[id] { take(place) } }
        var adult: [String: Bool] = [:]
        /// The titles of `kind` that the catalogue shows: of a work in several
        /// languages, the version in the one that its user keeps.
        func shown(_ kind: IPTVMediaKind) -> CatalogItems {
            guard let wanted = codes[kind], !wanted.isEmpty else { return unfiltered(kind).all.items }
            return ((try? matching(kind: kind, search: "", countryCodes: wanted)) ?? CatalogResults(kind: kind)).all.items
        }
        /// The first `limit` of those that are worth it, among `titles` at `positions`.
        func places(_ titles: CatalogItems, _ positions: some Sequence<Int32>, limit: Int = .max) -> [Int32] {
            var found: [Int32] = []
            for (n, position) in positions.enumerated() {
                guard found.count < limit else { break }
                // A preparation given up goes no further.
                if n & 1023 == 1023, Task.isCancelled { break }
                let place = titles.place(Int(position)), group = items[Int(place)].group
                let hidden = adult[group] ?? AdultCategory.matches(group)
                adult[group] = hidden
                if !hidden { found.append(place) }
            }
            return found
        }
        func latest(_ kind: IPTVMediaKind) -> [Int32] {
            guard everything || isDated(kind) else { return [] }
            let titles = shown(kind)
            return places(titles, titles.latestFirst(undated: true), limit: everything ? .max : newest)
        }
        let films = latest(.movie)
        guard !Task.isCancelled else { return [] }
        let series = latest(.series)
        guard !Task.isCancelled else { return [] }
        if isDated(.movie) { films.prefix(newest).forEach(take) }
        if isDated(.series) { series.prefix(newest).forEach(take) }
        guard everything else { return order }
        let channels = shown(.live)
        places(channels, 0..<Int32(channels.count)).forEach(take)
        guard !Task.isCancelled else { return [] }
        // Both are in order already: the last day first, the series before
        // the films of the same day.
        func day(_ place: Int32) -> UInt16 { items[Int(place)].addedOn ?? 0 }
        var film = 0
        for place in series {
            while film < films.count, day(films[film]) > day(place) { take(films[film]); film += 1 }
            take(place)
        }
        films[film...].forEach(take)
        return order
    }
}
