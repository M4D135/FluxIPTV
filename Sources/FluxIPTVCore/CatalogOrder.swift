/// The order of the titles of a catalogue, as the page offers it («liste du
/// fournisseur», «A à Z», «les plus récents», web/app.mjs — lot C, mission
/// 0.9.64): the list of the provider, the names from A to Z, then the latest
/// added first when the provider dates its titles. The applications add the
/// latest years and the best ratings first (David, 15/12/2026), the titles
/// without them last.
public enum CatalogOrder: String, Codable, CaseIterable, Identifiable, Sendable {
    case provider, name, recent, year, rating

    public static let storageKey = "fluxiptv.catalog.order.v1"
    /// The orders a list that fills itself keeps (`SmartShelf`): those of
    /// the page, which reads the same library, and the versions before.
    public static let shelfOrders: [CatalogOrder] = [.provider, .name, .recent]
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .provider: return "Liste du fournisseur"
        case .name: return "A à Z"
        case .recent: return "Les plus récents"
        case .year: return "Année de sortie"
        case .rating: return "Mieux notés"
        }
    }
}
