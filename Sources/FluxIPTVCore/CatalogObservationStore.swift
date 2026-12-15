import Foundation

/// What each list held at its last reading, and what came since, until it is
/// read. Two files: a launch needs the report alone, and the inventory weighs
/// megabytes. The report names the inventory that it goes with: a reading
/// counts once the report is written, and one stopped before that is as if it
/// had not been.
public actor CatalogObservationStore {
    private struct Snapshot: Codable {
        var ids: Set<String>
        var date: Date
        /// Where the versions before 0.9.71 kept the report.
        var changes: PersonalCatalogueChanges?
    }
    private struct Report: Codable {
        var changes: PersonalCatalogueChanges?
        var inventory: String
    }
    private let directory: URL
    public init(directory: URL? = nil) {
        self.directory = directory ?? Self.applicationDirectory
    }
    /// A Mac and an iPhone keep what they saw of each list with the personal
    /// library. A television refuses Application Support, and what it saw of
    /// a list is too large for its preferences: it stands with the lists, in
    /// Caches, where a purge only forgets what is new since the last reading
    /// (0.9.66 on an Apple TV, David, 13/12).
    public static var applicationDirectory: URL {
        #if os(tvOS)
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("FluxCatalogues", isDirectory: true)
            .appendingPathComponent("observations", isDirectory: true)
        #else
        PersonalLibraryStore.application.directory.appendingPathComponent("Catalogues")
        #endif
    }
    private func file(_ name: String) -> URL { directory.appendingPathComponent(name) }
    private func report(of source: UUID) -> Report? {
        (try? Data(contentsOf: file(Self.reportName(source)))).flatMap { try? JSONDecoder().decode(Report.self, from: $0) }
    }
    private static func reportName(_ source: UUID) -> String { source.uuidString + ".report.json" }
    private static func formerName(_ source: UUID) -> String { source.uuidString + ".json" }
    private static func inventoryNames(_ source: UUID) -> [String] { ["a", "b"].map { source.uuidString + ".\($0).json" } }
    /// The system may take the report and leave the inventory, which still
    /// says what the list held: the one that was written last.
    private func lastInventory(of source: UUID) -> String {
        let dates = (Self.inventoryNames(source) + [Self.formerName(source)]).compactMap { name in
            (try? file(name).resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate).map { (name: name, date: $0) }
        }
        return dates.max { $0.date < $1.date }?.name ?? Self.formerName(source)
    }
    private func inventory(_ name: String) throws -> Snapshot? {
        do { return try JSONDecoder().decode(Snapshot.self, from: Data(contentsOf: file(name))) }
        catch let e as NSError where e.domain == NSCocoaErrorDomain && e.code == NSFileReadNoSuchFileError { return nil }
    }
    private func write(_ value: some Encodable, as name: String) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try JSONEncoder().encode(value).write(to: file(name), options: .atomic)
    }
    /// The inventory first, beside the one it replaces, which goes once the
    /// report has named the other one.
    private func keep(_ ids: Set<String>, at date: Date, changes: PersonalCatalogueChanges?, of source: UUID, after former: String?) throws {
        let names = Self.inventoryNames(source)
        let name = names.first { $0 != former } ?? names[0]
        try write(Snapshot(ids: ids, date: date, changes: nil), as: name)
        try write(Report(changes: changes, inventory: name), as: Self.reportName(source))
        for other in names + [Self.formerName(source)] where other != name { try? FileManager.default.removeItem(at: file(other)) }
    }
    public func changes(for source: UUID) throws -> PersonalCatalogueChanges? {
        if let kept = report(of: source) {
            // Stopped before it let the former file go: that one told its own
            // report again the day the system took this one.
            if kept.inventory != Self.formerName(source) { try? FileManager.default.removeItem(at: file(Self.formerName(source))) }
            return kept.changes
        }
        guard let old = try inventory(Self.formerName(source)) else { return nil }
        try? keep(old.ids, at: old.date, changes: old.changes, of: source, after: Self.formerName(source))
        return old.changes
    }
    public func record(index: CatalogIndex, source: UUID, at date: Date = Date()) throws -> PersonalCatalogueChanges? {
        let kept = report(of: source), name = kept?.inventory ?? lastInventory(of: source)
        let old = try inventory(name), before = kept == nil ? old?.changes : kept?.changes
        guard !index.items.isEmpty, old.map({ $0.date < date }) ?? true else { return before }
        var ids = Set<String>()
        for item in index.items where item.sourceID == source {
            let id = index.versions.key(for: item.id).map { "work:" + StableID.hash($0) } ?? item.id
            ids.insert(id)
        }
        guard !ids.isEmpty else { return before }
        let report = PersonalCatalogueChanges.compare(sourceID: source.uuidString, previous: old?.ids, current: ids, now: date)
        let unread = !report.addedIDs.isEmpty || !report.removedIDs.isEmpty ? report : before
        try keep(ids, at: date, changes: unread, of: source, after: name)
        return unread
    }
    public func acknowledge(_ source: UUID, observedAt: Date?) throws {
        guard let unread = try changes(for: source), unread.observedAt == observedAt, var kept = report(of: source) else { return }
        kept.changes = nil
        try write(kept, as: Self.reportName(source))
    }
}
