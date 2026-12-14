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
    /// Where the files are counted and the oldest let go, apart from what draws.
    private let order = DispatchQueue(label: "flux.artwork.reserve", qos: .background)
    private var limit: Int64
    /// What the files take, and how many they are; counted at the first need.
    private var total: (count: Int, bytes: Int64)?
    private var ordering = false

    public init(directory: URL, megabytes: Int = roomDefault) {
        self.directory = directory
        limit = Int64(max(0, megabytes)) * 1_000_000
    }

    /// Nothing is read nor written while no room is given.
    public var isOpen: Bool { lock.lock(); defer { lock.unlock() }; return limit > 0 }
    /// Nothing more is worth preparing: what came first would go.
    public var isFull: Bool { lock.lock(); defer { lock.unlock() }; return total.map { $0.bytes > limit / 10 * 9 } ?? false }
    public func give(megabytes: Int) {
        lock.lock(); limit = Int64(max(0, megabytes)) * 1_000_000; let none = limit == 0; lock.unlock()
        if none { removeAll() } else { putInOrder() }
    }

    static func name(of address: String) -> String {
        SHA256.hash(data: Data(address.utf8)).prefix(20).map { String(format: "%02x", $0) }.joined()
    }
    private func file(_ url: URL, _ grain: Grain) -> URL {
        let name = Self.name(of: url.absoluteString)
        return directory.appendingPathComponent(String(name.prefix(2)), isDirectory: true).appendingPathComponent(name.dropFirst(2) + ".\(grain.rawValue)")
    }

    /// The picture kept of an address, large enough to be drawn over so many pixels.
    public func read(_ url: URL, pixels: Int, now: Date = Date()) -> Data? {
        guard isOpen else { return nil }
        for grain in Grain.copy(for: pixels).serving {
            let path = file(url, grain)
            guard let data = try? Data(contentsOf: path), !data.isEmpty else { continue }
            // What is looked at stays: its date says when, to the day.
            if let seen = try? path.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate,
               now.timeIntervalSince(seen) > 86_400 {
                try? FileManager.default.setAttributes([.modificationDate: now], ofItemAtPath: path.path)
            }
            return data
        }
        return nil
    }

    public func holds(_ url: URL, pixels: Int = 512) -> Bool {
        isOpen && Grain.copy(for: pixels).serving.contains { FileManager.default.fileExists(atPath: file(url, $0).path) }
    }

    @discardableResult
    public func write(_ data: Data, for url: URL, grain: Grain) -> Bool {
        guard isOpen, !data.isEmpty else { return false }
        let path = file(url, grain)
        try? FileManager.default.createDirectory(at: path.deletingLastPathComponent(), withIntermediateDirectories: true)
        let before = (try? path.resourceValues(forKeys: [.fileSizeKey]).fileSize).map { Int64($0 ?? 0) }
        guard (try? data.write(to: path, options: .atomic)) != nil else { return false }
        lock.lock()
        if let known = total { total = (known.count + (before == nil ? 1 : 0), known.bytes + Int64(data.count) - (before ?? 0)) }
        let due = total.map { $0.bytes > limit } ?? true
        lock.unlock()
        if due { putInOrder() }
        return true
    }

    /// An address whose picture cannot be read leaves nothing behind.
    public func remove(_ url: URL) {
        for grain in Grain.allCases { try? FileManager.default.removeItem(at: file(url, grain)) }
    }

    public func removeAll() {
        order.sync {
            try? FileManager.default.removeItem(at: directory)
            lock.lock(); total = (0, 0); lock.unlock()
        }
    }

    /// How many pictures, and the room they take. Goes through them all the first time.
    public func census() -> (count: Int, bytes: Int64) {
        lock.lock(); let known = total; lock.unlock()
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
        lock.lock(); let room = limit; lock.unlock()
        var found = files(), bytes = found.reduce(Int64(0)) { $0 + $1.size }, left = found.count
        if bytes > room {
            found.sort { $0.seen < $1.seen }
            for file in found {
                guard bytes > room / 10 * 9 else { break }
                if (try? FileManager.default.removeItem(at: file.url)) != nil { bytes -= file.size; left -= 1 }
            }
        }
        lock.lock(); total = (left, bytes); ordering = false; lock.unlock()
        return (left, bytes)
    }

    private func files() -> [(url: URL, size: Int64, seen: Date)] {
        let keys: [URLResourceKey] = [.fileSizeKey, .contentModificationDateKey, .isRegularFileKey]
        guard let all = FileManager.default.enumerator(at: directory, includingPropertiesForKeys: keys) else { return [] }
        return all.compactMap { entry in
            guard let url = entry as? URL, let values = try? url.resourceValues(forKeys: Set(keys)), values.isRegularFile == true else { return nil }
            return (url, Int64(values.fileSize ?? 0), values.contentModificationDate ?? .distantPast)
        }
    }
}
