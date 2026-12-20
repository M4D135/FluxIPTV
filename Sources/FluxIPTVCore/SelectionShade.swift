import Foundation

/// How dark the picture of a selected film or series is made behind the
/// screen, where its banner, the head of the screen and the titles are
/// read. The 0.9.14 darkened it as `strong` does: "les images de fond sont
/// trop assombries, on doit pouvoir le régler ça parce que je trouve que c
/// trop là", then "tu fais dans le menu option le moyen de régler cette
/// option" (David, 28/11). At every level the darkening follows the
/// picture: a sky by day is darkened under the text more than a night.
public enum SelectionShade: String, CaseIterable, Identifiable, Sendable {
    case none, light, medium, strong

    public static let storageKey = "fluxiptv.selection.shade.v1"
    /// No extra shade. The composer still protects text on bright backgrounds.
    public static let defaultValue: Self = .none

    public var id: String { rawValue }
    public var title: String {
        switch self {
        case .none: "Automatique"
        case .light: "Léger"
        case .medium: "Moyen"
        case .strong: "Fort"
        }
    }

    /// The share of the darkening of the 0.9.14 kept, from 0 to 1.
    public var strength: Double {
        switch self {
        case .none: 0
        case .light: 0.4
        case .medium: 0.7
        case .strong: 1
        }
    }

    /// The share of the mean colour of the picture kept in the colour it
    /// fades into, at its left and at its foot: 0.34 in the 0.9.14, dark
    /// enough under white text, and brighter as the shade lightens.
    public var tint: Double { 0.34 + 0.36 * (1 - strength) }

    /// The black laid at the left, under the banner, by how bright the
    /// picture comes out there, from 0 to 1.
    public func side(brightness: Double) -> Double {
        floored(strength * min(0.62, max(0.16, 0.16 + 0.9 * (brightness - 0.3))),
                brightness: brightness, ceiling: bannerCeiling)
    }

    /// The black laid at the top, under the head of the screen, by how
    /// bright the picture comes out there.
    public func head(brightness: Double) -> Double {
        floored(strength * min(0.5, max(0.08, 0.08 + 0.8 * (brightness - 0.3))),
                brightness: brightness, ceiling: headCeiling)
    }

    /// The most of its brightness, as the composer measures it, that the
    /// picture keeps under the banner once darkened. A lighter level lays
    /// less black, but never so little that white text stops being read on
    /// a bright picture: on a sky, the end of the summary and the cast went
    /// pale at Léger before this floor. Automatic adds no extra veil,
    /// and Fort is the 0.9.15, darker than both floors.
    public var bannerCeiling: Double? {
        switch self {
        case .light: 0.5
        case .medium: 0.42
        case .none, .strong: nil
        }
    }

    /// The same under the head of the screen, which the 0.9.15 left up to
    /// half the brightness of a white picture.
    public var headCeiling: Double? {
        switch self {
        case .light: 0.6
        case .medium: 0.55
        case .none, .strong: nil
        }
    }

    /// Where the black under the banner starts to fade, as a share of its
    /// length, which ends at 86 % of the width of the screen. Fort fades it
    /// from half the width, as the 0.9.15 did, under the middle of the text;
    /// the lighter levels hold it to the end of the text, then fade it over
    /// the picture.
    public var sideHold: Double { self == .strong ? 0.58 : 0.79 }

    /// At least the black that brings `brightness` down to `ceiling`.
    private func floored(_ black: Double, brightness: Double, ceiling: Double?) -> Double {
        guard let ceiling, brightness > ceiling else { return black }
        return max(black, 1 - ceiling / brightness)
    }

    /// The black laid at the foot, under the titles.
    public var foot: Double { 0.58 * strength }

    /// The veil over a poster spread out, of which only the colours stay.
    public var spread: Double { 0.5 * strength }

    /// The shade the settings keep, or the default.
    public static func stored(_ defaults: UserDefaults = .standard) -> Self {
        defaults.string(forKey: storageKey).flatMap(Self.init(rawValue:)) ?? defaultValue
    }
}
