import Foundation

/// A folder stores a rule, never the transient results of a catalogue.
/// `sourceID == nil` means the current source, not a scan of all accounts.
public struct SmartShelfRule: Codable, Equatable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var kind: IPTVMediaKind
    public var query: CatalogQuery
    public var order: CatalogOrder
    public var enabled: Bool?
    public var languageCodes: [String]?
    public var sourceID: UUID?

    public init(id: String = UUID().uuidString, name: String, kind: IPTVMediaKind,
                query: CatalogQuery = CatalogQuery(), order: CatalogOrder = .provider, sourceID: UUID? = nil) {
        self.id = id; self.name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        self.kind = kind; self.query = query; self.order = order; self.sourceID = sourceID
    }
    public var isValid: Bool {
        !id.isEmpty && id.count <= 100 && !name.isEmpty && name.count <= 80 && query.isValid && (languageCodes.map { $0.count <= 64 && $0.allSatisfy { !$0.isEmpty && $0.count <= 16 } } ?? true)
    }
    public func matches(_ item: IPTVItem, history: ViewingHistory.Entry? = nil) -> Bool {
        isValid && item.kind == kind && (sourceID == nil || sourceID == item.sourceID) && query.matches(item, history: history)
    }
}
