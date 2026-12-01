/// The catalogue uses one persisted axis on every native screen. The item
/// order stays unchanged: only the direction in which strips are laid out changes.
public enum CatalogScrollAxis: String, Codable, CaseIterable, Identifiable, Sendable {
    case vertical, horizontal

    public static let storageKey = "fluxiptv.catalog.scrollAxis.v1"
    public var id: String { rawValue }
    public var title: String { self == .vertical ? "Vertical" : "Horizontal" }
}
