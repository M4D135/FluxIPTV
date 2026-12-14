import Foundation

/// Only opaque catalogue IDs and timing metadata are persisted. Never store stream URLs.
public struct ViewingHistory: Codable, Sendable {
    public struct Entry: Codable, Equatable, Sendable {
        public let id: String
        public let seconds: Double
        public let duration: Double
        public let updated: Date
        private(set) public var previouslyCompleted: Bool? = nil
        /// Where a title marked seen by hand was being watched: « non vu » gives it back.
        private(set) public var resumeAt: Double? = nil
        public var completed: Bool {
            previouslyCompleted == true || (duration > 0 && fraction >= 0.95)
        }
        public var fraction: Double { duration > 0 ? min(1, max(0, seconds / duration)) : 0 }
        public var resumable: Bool { seconds >= 30 && duration - seconds >= 30 && fraction < 0.95 }
        /// Whether it can be a title of this source. The identity of a title
        /// begins with its source; one that names none belongs to any.
        public func mayBelong(to source: String?) -> Bool {
            guard let source, !id.hasPrefix(source) else { return true }
            let bytes = id.utf8
            guard bytes.count > 36 else { return true }
            return ![8, 13, 18, 23].allSatisfy { bytes[bytes.index(bytes.startIndex, offsetBy: $0)] == UInt8(ascii: "-") }
        }
    }
    public private(set) var entries: [String: Entry] = [:]
    public init() {}

    private final class LastRead: @unchecked Sendable {
        private let lock = NSLock()
        private var kept: (data: Data, history: ViewingHistory)?
        func history(_ data: Data) -> ViewingHistory? {
            lock.lock(); defer { lock.unlock() }
            if let kept, kept.data == data { return kept.history }
            kept = (try? JSONDecoder().decode(ViewingHistory.self, from: data)).map { (data, $0) }
            return kept?.history
        }
        func forget() { lock.lock(); kept = nil; lock.unlock() }
    }
    private static let lastRead = LastRead()
    /// The history that `data` tells. The library and the player ask for the
    /// same one as the application opens: a thousand titles are read once.
    public static func written(as data: Data) -> ViewingHistory? { lastRead.history(data) }
    /// It is open: each of them has its own.
    public static func forgetWritten() { lastRead.forget() }
    public init(portable progress: [PersonalProgress]) {
        for p in progress {
            entries[p.id] = Entry(id: p.id, seconds: p.seconds, duration: p.duration, updated: p.updated,
                                  previouslyCompleted: p.completed ? true : nil, resumeAt: p.resumeAt)
        }
    }

    public mutating func record(id: String, seconds: Double, duration: Double, now: Date = Date()) {
        guard !id.isEmpty, seconds.isFinite, duration.isFinite, duration > 0, seconds >= 0 else { return }
        let capacity = max(1000, entries.count)
        let completed = entries[id]?.completed == true
        entries[id] = Entry(id: id, seconds: min(seconds, duration), duration: duration, updated: now,
                            previouslyCompleted: completed ? true : nil)
        if entries.count > capacity {
            let keep = entries.values.sorted { $0.updated > $1.updated }.prefix(capacity)
            entries = Dictionary(uniqueKeysWithValues: keep.map { ($0.id, $0) })
        }
    }
    public func resumeSeconds(for id: String) -> Double? {
        guard let entry = entries[id], entry.resumable else { return nil }; return entry.seconds
    }
    /// The episode to offer first among those of a season, given in their
    /// order: the one watched last while it can still be gone on with or was
    /// only just started; the one after it when it was watched whole; the
    /// first when none was watched. A season watched to its last episode
    /// offers the first episode it still has to show, and its first one when
    /// it has none.
    public func episodeToResume(among ids: [String]) -> String? {
        guard let first = ids.first else { return nil }
        guard let last = ids.compactMap({ entries[$0] }).max(by: { $0.updated < $1.updated }),
              let index = ids.firstIndex(of: last.id) else { return first }
        // An episode being watched again goes on, even once seen to its end.
        guard last.completed, !last.resumable else { return last.id }
        if index + 1 < ids.count { return ids[index + 1] }
        return ids.first { entries[$0]?.completed != true } ?? first
    }
    /// Marked by hand (David, 9/12): seen to its end, nothing to resume. The place it was being
    /// watched at is kept, so that « non vu » gives it back: one mark made by mistake destroyed it
    /// (audit of 0.9.61, finding 4).
    public mutating func markWatched(id: String, now: Date = Date()) {
        guard !id.isEmpty else { return }
        let old = entries[id]
        let duration = old.map { $0.duration > 0 ? $0.duration : 1 } ?? 1
        let kept = old?.resumable == true ? old?.seconds : old?.resumeAt
        entries[id] = Entry(id: id, seconds: duration, duration: duration, updated: old?.updated ?? now,
                            previouslyCompleted: true, resumeAt: kept)
    }
    /// Neither seen nor to resume — unless it was being watched when it was marked seen: its place comes back.
    public mutating func markUnwatched(id: String) {
        guard let old = entries[id], let place = old.resumeAt, old.duration > 0 else { entries.removeValue(forKey: id); return }
        entries[id] = Entry(id: id, seconds: place, duration: old.duration, updated: old.updated)
    }
    public mutating func remove(id: String) { entries.removeValue(forKey: id) }
    /// Reconcile old variant IDs in one write. A completed work can still have a
    /// resumable rewatch, and a manual mark can carry an undo position.
    mutating func reconcile(_ entriesToMerge: [Entry], into id: String) {
        guard let latest = entriesToMerge.max(by: { a, b in
            a.updated == b.updated ? a.id > b.id : a.updated < b.updated
        }) else { return }
        let completed = entriesToMerge.contains { $0.completed }
        for old in entriesToMerge { entries.removeValue(forKey: old.id) }
        entries[id] = Entry(id: id, seconds: latest.seconds, duration: latest.duration, updated: latest.updated,
                            previouslyCompleted: completed ? true : nil, resumeAt: latest.resumeAt)
    }

    public mutating func restoreEntries(_ ids: Set<String>, from previous: Self) {
        for id in ids { entries[id] = previous.entries[id] }
    }
    public mutating func clear() { entries.removeAll() }
}
