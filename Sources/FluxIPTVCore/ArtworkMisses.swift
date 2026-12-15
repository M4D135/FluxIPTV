#if canImport(CryptoKit)
import CryptoKit
import Foundation

/// The pictures that did not come, for a while. A list names thousands of
/// logos and posters that no longer exist, and a television draws a row again
/// each time it passes: each of them was asked for again at every passage. A
/// server that no longer answers held the six connections of the artwork
/// until they gave up, twelve seconds each, and the pictures that do exist
/// waited behind.
public final class ArtworkMisses: @unchecked Sendable {
    public enum Miss: Sendable {
        /// The server answered that it has no such picture.
        case gone
        /// It answered that it does not give it: for now, or to this device.
        case refused
        /// Its server did not answer at all.
        case unreachable
        /// Anything else: a fault of the server, an answer that is no picture.
        case failed
    }

    /// How long each one is remembered, in seconds.
    static let refusedFor: TimeInterval = 600
    static let failedFor: TimeInterval = 60
    /// After this many silences in a row, nothing is asked of a server.
    static let silences = 3
    static let limit = 4_000
    /// How long an address without a picture is left alone, the first time,
    /// the second one, and from then on. This is kept from one launch to the
    /// next: the same thousands were asked for again at each of them. A
    /// server that answers wrong for an evening hides its pictures for a day.
    static let goneFor: [TimeInterval] = [86_400, 7 * 86_400, 30 * 86_400]
    /// How many times an address had none is remembered for so long after.
    private static let goneMemory: TimeInterval = 60 * 86_400

    private let lock = NSLock()
    private var until: [String: TimeInterval] = [:]
    private var hosts: [String: (silences: Int, until: TimeInterval)] = [:]
    private let now: @Sendable () -> TimeInterval
    /// Those without a picture: until when, in seconds since 1970, and how
    /// many times. Nil until they are read from `file`.
    private var gone: [UInt64: (until: UInt32, times: UInt8)]?
    private let file: URL?
    private let today: @Sendable () -> Date
    private let order = DispatchQueue(label: "flux.artwork.misses", qos: .background)
    private var writing = false

    /// - Parameter file: where the addresses without a picture are kept, as
    ///   marks that say nothing of them.
    public init(file: URL? = nil, today: @escaping @Sendable () -> Date = { Date() },
                now: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }) {
        self.file = file; self.today = today; self.now = now
    }

    /// Whether `url` is not worth asking for yet.
    public func holds(_ url: URL) -> Bool {
        lock.lock(); defer { lock.unlock() }
        let time = now()
        if let host = url.host, let entry = hosts[host], entry.silences >= Self.silences, time < entry.until { return true }
        if isLeft(url) { return true }
        guard let end = until[url.absoluteString] else { return false }
        if time < end { return true }
        until.removeValue(forKey: url.absoluteString)
        return false
    }

    /// Whether its server said that it has no such picture.
    public func isGone(_ url: URL) -> Bool { lock.lock(); defer { lock.unlock() }; return isLeft(url) }

    public func record(_ miss: Miss, for url: URL) {
        lock.lock(); defer { lock.unlock() }
        let time = now()
        if miss == .gone { leave(url) } else {
            if until.count >= Self.limit {
                until = until.filter { time < $0.value }
                // A list without a single picture: begin again rather than grow.
                if until.count >= Self.limit { until.removeAll(keepingCapacity: true) }
            }
            until[url.absoluteString] = time + (miss == .refused ? Self.refusedFor : Self.failedFor)
        }
        guard let host = url.host else { return }
        if case .unreachable = miss {
            if hosts.count >= 500, hosts[host] == nil {
                hosts = hosts.filter { time < $0.value.until }
                // A burst of distinct hosts can fill the table before any expire.
                if hosts.count >= 500 {
                    for entry in hosts.sorted(by: { $0.value.until < $1.value.until }).prefix(250) {
                        hosts.removeValue(forKey: entry.key)
                    }
                }
            }
            hosts[host] = ((hosts[host]?.silences ?? 0) + 1, time + Self.failedFor)
        } else { hosts.removeValue(forKey: host) }
    }

    /// The server of `url` answered.
    public func answered(_ url: URL) {
        lock.lock(); defer { lock.unlock() }
        if let host = url.host { hosts.removeValue(forKey: host) }
        until.removeValue(forKey: url.absoluteString)
        if !known().isEmpty, gone?.removeValue(forKey: Self.mark(of: url)) != nil { keep() }
    }

    /// Asked for by the user: everything may be tried again.
    public func forget() {
        // Wait for a write already in progress, without reading the file to discard it.
        order.sync {
            lock.lock()
            until.removeAll(); hosts.removeAll(); gone = [:]
            writing = false
            lock.unlock()
            if let file, (try? file.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile) == true { try? FileManager.default.removeItem(at: file) }
        }
    }

    // MARK: Those without a picture, under the lock

    private static func mark(of url: URL) -> UInt64 {
        SHA256.hash(data: Data(url.absoluteString.utf8)).prefix(8).reduce(0) { $0 << 8 | UInt64($1) }
    }

    private func isLeft(_ url: URL) -> Bool {
        guard !known().isEmpty, let entry = gone?[Self.mark(of: url)] else { return false }
        let left = TimeInterval(entry.until) - today().timeIntervalSince1970
        // Further than any of them goes: the clock was set back since.
        return left > 0 && left <= Self.goneFor[Self.goneFor.count - 1]
    }
    private func leave(_ url: URL) {
        // Asked for by two frames at once: its server said it once.
        guard !isLeft(url) else { return }
        let mark = Self.mark(of: url), day = today().timeIntervalSince1970
        if known().count >= Self.limit {
            gone = known().filter { day < TimeInterval($0.value.until) }
            // Full of addresses that still count: the half that is asked for
            // again last stays.
            if known().count >= Self.limit {
                let last = known().sorted { $0.value.until > $1.value.until }.prefix(Self.limit / 2)
                gone = Dictionary(uniqueKeysWithValues: last.map { ($0.key, $0.value) })
            }
        }
        let times = known()[mark]?.times ?? 0
        gone?[mark] = (UInt32(max(0, day + Self.goneFor[min(Int(times), Self.goneFor.count - 1)])), min(times, 250) + 1)
        keep()
    }

    /// Four letters, then for each of them its mark, its end and its count.
    private static let heading = Data("FLA1".utf8)
    private static let entrySize = 13

    private func known() -> [UInt64: (until: UInt32, times: UInt8)] {
        if let gone { return gone }
        var read: [UInt64: (until: UInt32, times: UInt8)] = [:]
        if let file, let data = try? Data(contentsOf: file), data.prefix(4) == Self.heading, (data.count - 4) % Self.entrySize == 0,
           data.count <= 4 + Self.limit * Self.entrySize {
            let day = today().timeIntervalSince1970, bytes = [UInt8](data.dropFirst(4))
            for start in stride(from: 0, to: bytes.count, by: Self.entrySize) {
                let mark = bytes[start..<start + 8].reduce(UInt64(0)) { $0 << 8 | UInt64($1) }
                let end = bytes[start + 8..<start + 12].reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
                if day < TimeInterval(end) + Self.goneMemory { read[mark] = (end, bytes[start + 12]) }
            }
        }
        gone = read
        return read
    }

    /// Writes them apart, once for all those of a screen that passes.
    private func keep() {
        guard file != nil, !writing else { return }
        writing = true
        order.asyncAfter(deadline: .now() + 10) { [self] in write() }
    }
    private func write() {
        guard let file else { return }
        lock.lock()
        guard writing else { lock.unlock(); return }
        // Those that no longer count for anything go with what is written.
        let day = today().timeIntervalSince1970
        gone = gone?.filter { day < TimeInterval($0.value.until) + Self.goneMemory }
        let all = gone ?? [:]
        writing = false
        lock.unlock()
        guard !all.isEmpty else { try? FileManager.default.removeItem(at: file); return }
        var data = Self.heading
        data.reserveCapacity(4 + all.count * Self.entrySize)
        for (mark, entry) in all {
            for shift in stride(from: 56, through: 0, by: -8) { data.append(UInt8(truncatingIfNeeded: mark >> UInt64(shift))) }
            for shift in stride(from: 24, through: 0, by: -8) { data.append(UInt8(truncatingIfNeeded: entry.until >> UInt32(shift))) }
            data.append(entry.times)
        }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        guard (try? data.write(to: file, options: .atomic)) != nil else { return }
        #if !os(tvOS)
        try? (file as NSURL).setResourceValue(true, forKey: .isExcludedFromBackupKey)
        #endif
    }
    /// What is to be written is on the disk: for the tests.
    func settle() { order.sync { write() } }
}
#endif
