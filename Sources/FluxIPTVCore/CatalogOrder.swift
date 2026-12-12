/// The order of the titles of a catalogue, as the page offers it («liste du
/// fournisseur», «A à Z», «les plus récents», web/app.mjs — lot C, mission
/// 0.9.64): the list of the provider, the names from A to Z, then the latest
/// added first when the provider dates its titles.
public enum CatalogOrder: String, Codable, CaseIterable, Identifiable, Sendable {
    case provider, name, recent

    public static let storageKey = "fluxiptv.catalog.order.v1"
    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .provider: return "Liste du fournisseur"
        case .name: return "A à Z"
        case .recent: return "Les plus récents"
        }
    }
}