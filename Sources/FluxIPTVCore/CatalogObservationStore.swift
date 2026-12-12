import Foundation

/// A provider refresh commits the inventory and the unread report together.
public actor CatalogObservationStore {
    private struct Snapshot: Codable {
        var ids: Set<String>
        var date: Date
        var changes: PersonalCatalogueChanges?
    }
    private let directory: URL
    public init(directory: URL = PersonalLibraryStore.application.directory.appendingPathComponent("Catalogues")) {
        self.directory = directory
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
    public func changes(for source: UUID) throws -> PersonalCatalogueChanges? { try load(source)?.changes }
    public func record(index: CatalogIndex, source: UUID, at date: Date = Date()) throws -> PersonalCatalogueChanges? {
        let old = try load(source)
        guard !index.items.isEmpty, old.map({ $0.date < date }) ?? true else { return old?.changes }
        var ids = Set<String>()
        for item in index.items where item.sourceID == source {
            let id = index.versions.key(for: item.id).map { "work:" + StableID.hash($0) } ?? item.id
            ids.insert(id)
        }
        guard !ids.isEmpty else { return old?.changes }
        let report = PersonalCatalogueChanges.compare(sourceID: source.uuidString, previous: old?.ids, current: ids, now: date)
        let unread = !report.addedIDs.isEmpty || !report.removedIDs.isEmpty ? report : old?.changes
        try save(Snapshot(ids: ids, date: date, changes: unread), for: source)
        return unread
    }
    public func acknowledge(_ source: UUID, observedAt: Date?) throws {
        guard var value = try load(source), value.changes?.observedAt == observedAt else { return }
        value.changes = nil
        try save(value, for: source)
    }
}
