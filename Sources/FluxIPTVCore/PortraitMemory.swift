#if canImport(CryptoKit)
import CryptoKit
import Foundation

/// Where the portraits of the actors are, kept from one launch to the next.
/// A provider often gives the cast of a film as one line of names: each name
/// shown was looked for again after every launch, and at each passage when
/// its question had failed. A name is kept as a mark that says nothing of it.
public final class PortraitMemory: @unchecked Sendable {
    /// How long an answer is believed: an address, and no portrait at all.
    static let foundFor: TimeInterval = 60 * 86_400
    static let noneFor: TimeInterval = 14 * 86_400
    static let limit = 2_000

    private struct Entry: Codable {
        /// Empty for a name without a portrait.
        let address: String
        let asked: Date
    }
    private let file: URL?
    private let today: @Sendable () -> Date
    private let lock = NSLock()
    /// Nil until they are read from `file`.
    private var entries: [String: Entry]?
    private let order = DispatchQueue(label: "flux.portraits", qos: .background)
    private var writing = false

    public init(file: URL?, today: @escaping @Sendable () -> Date = { Date() }) {
        self.file = file
        self.today = today
    }

    /// What is known of a name: nil when it has to be asked for, `.some(nil)`
    /// when it has no portrait.
    public func address(of name: String) -> URL?? {
        lock.lock(); defer { lock.unlock() }
        guard let entry = known()[Self.mark(of: name)], isBelieved(entry, at: today()) else { return nil }
        return .some(entry.address.isEmpty ? nil : URL(string: entry.address))
    }
    private func isBelieved(_ entry: Entry, at now: Date) -> Bool {
        let age = now.timeIntervalSince(entry.asked)
        // Asked in the future: the clock was set back since.
        return age >= 0 && age < (entry.address.isEmpty ? Self.noneFor : Self.foundFor)
    }

    /// Only what was answered: a question without an answer is asked again.
    public func keep(_ address: URL?, of name: String) {
        lock.lock(); defer { lock.unlock() }
        let now = today(), key = Self.mark(of: name)
        if known().count >= Self.limit, entries?[key] == nil {
            entries = entries?.filter { isBelieved($0.value, at: now) }
            if known().count >= Self.limit {
                // Keep half even when a batch arrived at the same time.
                let newest = known().sorted { $0.value.asked > $1.value.asked }.prefix(Self.limit / 2)
                entries = Dictionary(uniqueKeysWithValues: newest.map { ($0.key, $0.value) })
            }
        }
        entries?[key] = Entry(address: address?.absoluteString ?? "", asked: now)
        guard file != nil, !writing else { return }
        writing = true
        // Once for all those of a page.
        order.asyncAfter(deadline: .now() + 10) { [self] in write() }
    }

    /// Asked for by the user: nothing is known any more.
    public func forget() {
        lock.lock()
        entries = [:]
        lock.unlock()
        // After the writing that may be under way, which would bring them back.
        order.sync { if let file { try? FileManager.default.removeItem(at: file) } }
    }

    private static func mark(of name: String) -> String {
        ReserveMark.hex(name, bytes: 12)
    }
    private func known() -> [String: Entry] {
        if let entries { return entries }
        let read = file.flatMap { try? Data(contentsOf: $0) }.flatMap { try? JSONDecoder().decode([String: Entry].self, from: $0) } ?? [:]
        entries = read
        return read
    }
    private func write() {
        lock.lock()
        // Prune once per batch instead of copying the table for each portrait.
        let now = today()
        entries = entries?.filter { isBelieved($0.value, at: now) }
        let all = entries ?? [:]
        writing = false
        lock.unlock()
        guard let file, !all.isEmpty, let data = try? JSONEncoder().encode(all) else { return }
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
