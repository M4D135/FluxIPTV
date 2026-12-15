#if canImport(CryptoKit) && canImport(SQLite3) && canImport(Darwin)
import CryptoKit
import Foundation

/// The pictures of a library, kept on the disk: a sleeve seen once shows at
/// the next launch without asking the network, and without a network at all
/// (David, 14/12/2026). The oldest ones go when the room set for them is
/// full. Any thread may read: it is the one that decodes.
public final class ArtworkReserve: @unchecked Sendable {
    /// A light picture is kept as it came, and serves every size. A heavy one
    /// leaves a copy of the size it was drawn at.
    public enum Grain: Int, CaseIterable, Sendable {
        case small = 512, medium = 1024, large = 1536, whole = 0
        /// The copy that a drawing of so many pixels asks for.
        public static func copy(for pixels: Int) -> Grain { pixels <= 512 ? .small : pixels <= 1024 ? .medium : .large }
        /// Those that serve it, the likeliest first.
        fileprivate var serving: [Grain] {
            switch self {
            case .small: [.whole, .small, .medium, .large]
            case .medium: [.whole, .medium, .large]
            case .large: [.whole, .large]
            case .whole: [.whole]
            }
        }
    }

    /// A picture up to that size is kept as it came.
    public static let wholeLimit = 160 * 1024
    /// The rooms that are offered, in megabytes; 0 keeps none.
    public static let rooms = [0, 200, 500, 1_000, 2_000]
    public static let roomDefault = 500
    public static let roomKey = "fluxiptv.reserve.room.v1"
    public static func room(_ stored: Any?) -> Int { (stored as? Int).flatMap { rooms.contains($0) ? $0 : nil } ?? roomDefault }

    private let directory: URL
    private let lock = NSLock()
    // Keep a replacement and its size change together. Reads and scans stay independent.
    private let mutation = NSRecursiveLock()
    /// Where the files are counted and the oldest let go, apart from what draws.
    private let order = DispatchQueue(label: "flux.artwork.reserve", qos: .background)
    private var limit: Int64
    /// What the files take, and how many they are; as the last launch left
    /// it, else counted at the first need.
    private var total: (count: Int, bytes: Int64)?
    private var ordering = false
    /// When they were last gone through, and whether the tally of the folder
    /// says what `total` does.
    private var counted = Date.distantPast, tallied = false, tallyRead = false, tallying = false
    /// What is written while they are being gone through, by the name of its
    /// file, and what it weighs (-1 for a removal).
    private var meanwhile: [String: Int64]?
    private let today: @Sendable () -> Date
    private let old: @Sendable (URL, Date) -> Void

    /// - Parameter old: told of a picture that is read and came long ago, once a day at most.
    public init(directory: URL, megabytes: Int = roomDefault, today: @escaping @Sendable () -> Date = { Date() },
                old: @escaping @Sendable (_ url: URL, _ came: Date) -> Void = { _, _ in }) {
        self.directory = directory
        self.today = today
        self.old = old
        limit = Int64(max(0, megabytes)) * 1_000_000
    }

    /// Nothing is read nor written while no room is given.
    public var isOpen: Bool { lock.lock(); defer { lock.unlock() }; return limit > 0 }
    /// Nothing more is worth preparing: what came first would go.
    public var isFull: Bool { lock.lock(); defer { lock.unlock() }; return known().map { $0.bytes > limit / 10 * 9 } ?? false }
    /// The same, once the files have been gone through: the system may have
    /// taken some of them, and the tally that says it is full is older.
    public func isStillFull() -> Bool {
        guard isFull else { return false }
        _ = order.sync { arrange() }
        return isFull
    }
    public func give(megabytes: Int) {
        lock.lock(); limit = Int64(max(0, megabytes)) * 1_000_000; let none = limit == 0; lock.unlock()
        if none { removeAll() } else { putInOrder() }
    }

    static func name(of address: String) -> String {
        ReserveMark.hex(address, bytes: 20)
    }
    private func file(_ name: String, _ grain: Grain) -> URL {
        return directory.appendingPathComponent(String(name.prefix(2)), isDirectory: true).appendingPathComponent(name.dropFirst(2) + ".\(grain.rawValue)")
    }

    /// The picture kept of an address, large enough to be drawn over so many pixels.
    public func read(_ url: URL, pixels: Int, now: Date = Date()) -> Data? {
        guard isOpen else { return nil }
        let name = Self.name(of: url.absoluteString)
        for grain in Grain.copy(for: pixels).serving {
            let path = file(name, grain)
            guard let data = try? Data(contentsOf: path), !data.isEmpty else { continue }
            // What is looked at stays: its date says when, to the day. That of
            // its making says when it came.
            if let dates = try? path.resourceValues(forKeys: [.contentModificationDateKey, .creationDateKey]),
               let seen = dates.contentModificationDate, now.timeIntervalSince(seen) > 86_400 {
                try? FileManager.default.setAttributes([.modificationDate: now], ofItemAtPath: path.path)
                if let came = dates.creationDate, now.timeIntervalSince(came) > Self.freshness { old(url, came) }
            }
            return data
        }
        return nil
    }

    /// How long a picture is believed: another one may stand at the same
    /// address since. It shows meanwhile.
    public static let freshness = TitleReserve.freshness
    /// The copies kept of an address.
    public func grains(of url: URL) -> [Grain] {
        let name = Self.name(of: url.absoluteString)
        return Grain.allCases.filter { FileManager.default.fileExists(atPath: file(name, $0).path) }
    }
    /// Its server has had nothing newer to give since the copy that came at
    /// `since`. One that came before that may be of another picture: it is
    /// asked about in its turn.
    public func confirm(_ url: URL, since: Date, now: Date = Date()) {
        let name = Self.name(of: url.absoluteString)
        for grain in Grain.allCases {
            let path = file(name, grain)
            guard let came = try? path.resourceValues(forKeys: [.creationDateKey]).creationDate, came >= since.addingTimeInterval(-1) else { continue }
            try? FileManager.default.setAttributes([.creationDate: now], ofItemAtPath: path.path)
        }
    }
    /// The picture that stands at this address now takes the place of every
    /// copy kept of it. Those stay when it cannot be written.
    /// - Returns: whether another picture than one that may show from memory is kept.
    public func renew(_ url: URL, with data: Data, grain: Grain, now: Date = Date()) -> Bool {
        mutation.lock(); defer { mutation.unlock() }
        let path = file(Self.name(of: url.absoluteString), grain), isSame = (try? Data(contentsOf: path)) == data
        guard isSame || write(data, for: url, grain: grain) else { return false }
        // The same bytes tell nothing of the copies made from others: one of those may show.
        let others = remove(url, except: grain)
        try? FileManager.default.setAttributes([.creationDate: now], ofItemAtPath: path.path)
        return !isSame || others
    }

    public func holds(_ url: URL, pixels: Int = 512) -> Bool {
        guard isOpen else { return false }
        let name = Self.name(of: url.absoluteString)
        return Grain.copy(for: pixels).serving.contains { FileManager.default.fileExists(atPath: file(name, $0).path) }
    }

    @discardableResult
    public func write(_ data: Data, for url: URL, grain: Grain) -> Bool {
        mutation.lock(); defer { mutation.unlock() }
        guard isOpen, !data.isEmpty else { return false }
        let path = file(Self.name(of: url.absoluteString), grain)
        try? FileManager.default.createDirectory(at: path.deletingLastPathComponent(), withIntermediateDirectories: true)
        let name = path.lastPathComponent
        let before = (try? path.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { Int64($0) }
        guard (try? data.write(to: path, options: .atomic)) != nil else { return false }
        lock.lock()
        meanwhile?[name] = Int64(data.count)
        if let known = known() { total = (known.count + (before == nil ? 1 : 0), known.bytes + Int64(data.count) - (before ?? 0)) }
        let due = total.map { $0.bytes > limit } ?? true
        moved()
        lock.unlock()
        if due { putInOrder() }
        return true
    }

    /// An address whose picture cannot be read leaves nothing behind.
    /// - Returns: whether a copy went.
    @discardableResult
    public func remove(_ url: URL, except kept: Grain? = nil) -> Bool {
        mutation.lock(); defer { mutation.unlock() }
        var removed = false
        let name = Self.name(of: url.absoluteString)
        for grain in Grain.allCases where grain != kept {
            let path = file(name, grain)
            guard let size = try? path.resourceValues(forKeys: [.fileSizeKey]).fileSize, (try? FileManager.default.removeItem(at: path)) != nil else { continue }
            removed = true
            lock.lock()
            meanwhile?[path.lastPathComponent] = -1
            if let known = known() { total = (max(0, known.count - 1), max(0, known.bytes - Int64(size))) }
            moved()
            lock.unlock()
        }
        return removed
    }

    // MARK: The tally

    /// The folder tells how many files it holds and what they weigh: there
    /// may be thousands, and each launch went through them all to show one
    /// figure. The tally leaves as soon as a file comes or goes, and is
    /// written again when nothing more does: one that stands is true. It
    /// goes with the folder when the system empties it.
    private var tally: URL { directory.appendingPathComponent("compte") }
    /// The system may take some of the files and not the others.
    static let recount: TimeInterval = 7 * 86_400

    /// Under the lock.
    private func known() -> (count: Int, bytes: Int64)? {
        if total == nil, !tallyRead {
            tallyRead = true
            // Every picture has at least one byte. Leave room for the next write.
            if let text = try? String(contentsOf: tally, encoding: .utf8) {
                let fields = text.split(separator: " ", maxSplits: 2)
                guard fields.count == 3, let count = Int(fields[0]), count >= 0,
                      let bytes = Int64(fields[1]), bytes >= count, bytes <= Int64.max / 2,
                      let seconds = Int64(fields[2]) else { return nil }
                let date = Date(timeIntervalSince1970: TimeInterval(seconds)), age = today().timeIntervalSince(date)
                if age >= -60, age < Self.recount { total = (count, bytes); counted = date; tallied = true }
            }
        }
        return total
    }
    /// Under the lock.
    private func moved() {
        if tallied || !tallyRead { try? FileManager.default.removeItem(at: tally) }
        tallied = false; tallyRead = true
        guard !tallying else { return }
        tallying = true
        order.asyncAfter(deadline: .now() + 10) { [self] in
            lock.lock(); tallying = false; keepTally(); lock.unlock()
        }
    }
    /// Under the lock.
    private func keepTally() {
        guard !tallied, let total, meanwhile == nil else { return }
        tallied = (try? "\(total.count) \(total.bytes) \(Int64(counted.timeIntervalSince1970))".write(to: tally, atomically: true, encoding: .utf8)) != nil
    }

    public func removeAll() {
        order.sync {
            mutation.lock(); defer { mutation.unlock() }
            try? FileManager.default.removeItem(at: directory)
            lock.lock(); total = (0, 0); counted = today(); tallied = false; tallyRead = true; lock.unlock()
        }
    }

    /// How many pictures, and the room they take. Goes through them all the first time.
    public func census() -> (count: Int, bytes: Int64) {
        lock.lock(); let known = known(); keepTally(); lock.unlock()
        if let known { return known }
        return order.sync { arrange() }
    }

    /// The oldest pictures go until nine tenths of the room are used, apart
    /// from what draws: it goes through them all.
    private func putInOrder() {
        lock.lock()
        guard !ordering else { lock.unlock(); return }
        ordering = true
        lock.unlock()
        order.async { [self] in arrange() }
    }
    /// What was asked has been done: for the tests.
    func settle() { order.sync {} }

    @discardableResult private func arrange() -> (count: Int, bytes: Int64) {
        mutation.lock()
        lock.lock(); let room = limit; meanwhile = [:]; lock.unlock()
        mutation.unlock()
        var found = files(), bytes = found.reduce(Int64(0)) { $0 + $1.size }, left = found.count
        if bytes > room {
            found.sort { $0.seen < $1.seen }
            for file in found {
                guard bytes > room / 10 * 9 else { break }
                mutation.lock(); defer { mutation.unlock() }
                guard meanwhile?[file.url.lastPathComponent] == nil else { continue }
                if (try? FileManager.default.removeItem(at: file.url)) != nil {
                    lock.lock(); meanwhile?[file.url.lastPathComponent] = -1; lock.unlock()
                    bytes -= file.size
                }
            }
        }
        mutation.lock(); defer { mutation.unlock() }
        // The scan may have seen either version of a file changed along the way.
        if let late = meanwhile, !late.isEmpty {
            bytes = 0; left = 0
            for file in found where late[file.url.lastPathComponent] == nil {
                bytes += file.size; left += 1
            }
            for size in late.values where size >= 0 { bytes += size; left += 1 }
        }
        lock.lock(); defer { lock.unlock() }
        meanwhile = nil
        total = (left, bytes); counted = today(); ordering = false; tallied = false; tallyRead = true
        keepTally()
        return (left, bytes)
    }

    private func files() -> [(url: URL, size: Int64, seen: Date)] {
        let keys: [URLResourceKey] = [.fileSizeKey, .contentModificationDateKey, .isRegularFileKey]
        guard let all = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: keys) else { return [] }
        return all.compactMap { entry in
            guard let url = entry as? URL, let values = try? url.resourceValues(forKeys: Set(keys)), values.isRegularFile == true,
                  url.lastPathComponent != tally.lastPathComponent else { return nil }
            let date = values.contentModificationDate ?? .distantPast
            // A file being written has a longer name until it is whole; one
            // that was cut short keeps it for ever.
            guard Grain.allCases.contains(where: { url.pathExtension == String($0.rawValue) }) else {
                if today().timeIntervalSince(date) > 86_400 { try? FileManager.default.removeItem(at: url) }
                return nil
            }
            return (url, Int64(values.fileSize ?? 0), date)
        }
    }
}
#endif
