/// The catalogue uses one persisted axis on every native screen. The item
/// order stays unchanged: only the direction in which strips are laid out changes.
public enum CatalogScrollAxis: String, Codable, CaseIterable, Identifiable, Sendable {
    case vertical, horizontal

    /// The axis chosen with the button of the catalogue. Absent, the axis is
    /// the standard one of the dock. A new key: the old one kept a vertical
    /// axis that nobody had chosen, and the standard now depends on the dock.
    public static let storageKey = "fluxiptv.catalog.scrollAxis.v2"
    public var id: String { rawValue }
    public var title: String { self == .vertical ? "Vertical" : "Horizontal" }

    /// On a television and on a Mac, with the dock on every screen, the
    /// catalogue goes from left to right: its strips stand in the height of
    /// the screen, and the remote, going down past the last one, reaches the
    /// dock. With the dock on the home screen alone, the catalogue takes the
    /// whole screen and goes from top to bottom (David, 13/12: « en mode dock
    /// affiché partout, on defile de gauche a droite par defaut, en mode dock
    /// only page accueil donc full screen, on defile haut en bas »). A touch
    /// screen keeps going from top to bottom. A choice made with the button
    /// of the catalogue holds until the dock is shown or hidden again.
    public static func standard(dockShown: Bool, touch: Bool = false) -> Self {
        dockShown && !touch ? .horizontal : .vertical
    }
}
