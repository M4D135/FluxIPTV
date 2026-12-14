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

    private let lock = NSLock()
    private var until: [String: TimeInterval] = [:]
    private var hosts: [String: (silences: Int, until: TimeInterval)] = [:]
    private let now: @Sendable () -> TimeInterval

    public init(now: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }) { self.now = now }

    /// Whether `url` is not worth asking for yet.
    public func holds(_ url: URL) -> Bool {
        lock.lock(); defer { lock.unlock() }
        let time = now()
        if let host = url.host, let entry = hosts[host], entry.silences >= Self.silences, time < entry.until { return true }
        guard let end = until[url.absoluteString] else { return false }
        if time < end { return true }
        until.removeValue(forKey: url.absoluteString)
        return false
    }

    public func record(_ miss: Miss, for url: URL) {
        lock.lock(); defer { lock.unlock() }
        let time = now()
        if until.count >= Self.limit {
            until = until.filter { time < $0.value }
            // A list without a single picture: begin again rather than grow.
            if until.count >= Self.limit { until.removeAll(keepingCapacity: true) }
        }
        until[url.absoluteString] = time + (miss == .refused ? Self.refusedFor : Self.failedFor)
        guard let host = url.host else { return }
        if case .unreachable = miss {
            if hosts.count >= 500 { hosts = hosts.filter { time < $0.value.until } }
            hosts[host] = ((hosts[host]?.silences ?? 0) + 1, time + Self.failedFor)
        } else { hosts.removeValue(forKey: host) }
    }

    /// The server of `url` answered.
    public func answered(_ url: URL) {
        lock.lock(); defer { lock.unlock() }
        if let host = url.host { hosts.removeValue(forKey: host) }
        until.removeValue(forKey: url.absoluteString)
    }

    /// Asked for by the user: everything may be tried again.
    public func forget() {
        lock.lock(); defer { lock.unlock() }
        until.removeAll(); hosts.removeAll()
    }
}
