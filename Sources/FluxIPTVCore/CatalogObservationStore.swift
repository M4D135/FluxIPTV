import Foundation

/// What each list held at its last reading, and what came since, until it is
/// read. Two files: a launch needs the report alone, and the inventory weighs
/// megabytes. The report is written first: stopped between the two, the next
/// reading compares with the same inventory and finds the same titles.
public actor CatalogObservationStore {
    private struct Snapshot: Codable {
        var ids: Set<String>
        var date: Date
        /// Where the versions before 0.9.71 kept the report.
        var changes: PersonalCatalogueChanges?
    }
    private struct Report: Codable { var changes: PersonalCatalogueChanges? }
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
    private func file(_ source: UUID) -> URL { directory.appendingPathComponent(source.uuidString + ".json") }
    private func load(_ source: UUID) throws -> Snapshot? {
        do { return try JSONDecoder().decode(Snapshot.self, from: Data(contentsOf: file(source))) }
        catch let e as NSError where e.domain == NSCocoaErrorDomain && e.code == NSFileReadNoSuchFileError { return nil }
    }
    private func save(_ value: Snapshot, for source: UUID) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try JSONEncoder().encode(value).write(to: file(source), options: .atomic)
    }
    private func reportFile(_ source: UUID) -> URL { directory.appendingPathComponent(source.uuidString + ".report.json") }
    private func tell(_ changes: PersonalCatalogueChanges?, of source: UUID) throws {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try JSONEncoder().encode(Report(changes: changes)).write(to: reportFile(source), options: .atomic)
    }
    public func changes(for source: UUID) throws -> PersonalCatalogueChanges? {
        if let data = try? Data(contentsOf: reportFile(source)), let kept = try? JSONDecoder().decode(Report.self, from: data) { return kept.changes }
        guard let old = try load(source) else { return nil }
        try? tell(old.changes, of: source)
        return old.changes
    }
    public func record(index: CatalogIndex, source: UUID, at date: Date = Date()) throws -> PersonalCatalogueChanges? {
        let before = try changes(for: source), old = try load(source)
        guard !index.items.isEmpty, old.map({ $0.date < date }) ?? true else { return before }
        var ids = Set<String>()
        for item in index.items where item.sourceID == source {
            let id = index.versions.key(for: item.id).map { "work:" + StableID.hash($0) } ?? item.id
            ids.insert(id)
        }
        guard !ids.isEmpty else { return before }
        let report = PersonalCatalogueChanges.compare(sourceID: source.uuidString, previous: old?.ids, current: ids, now: date)
        let unread = !report.addedIDs.isEmpty || !report.removedIDs.isEmpty ? report : before
        if unread != before || old == nil { try tell(unread, of: source) }
        try save(Snapshot(ids: ids, date: date, changes: nil), for: source)
        return unread
    }
    public func acknowledge(_ source: UUID, observedAt: Date?) throws {
        guard let unread = try changes(for: source), unread.observedAt == observedAt else { return }
        try tell(nil, of: source)
    }
}
