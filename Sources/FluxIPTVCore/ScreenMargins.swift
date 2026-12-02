import Foundation

// "ca mord encore en bord d'ecran, faudrait pouvoir choisir dans option les
// marges ou carrement la mire par exemple comme dans les jeux" (David, 2/12,
// on a photograph of his television: the picture was cut on its four sides).
// Many televisions show a little less than the picture they receive, and by
// how much is theirs to say: the margins of the desk are therefore set on
// each television, with a test card on which two corners are brought to the
// edges that it really shows.

/// What the desk keeps free on each side of the picture of a television, in
/// its points (1920 × 1080).
public struct ScreenMargins: Codable, Equatable, Sendable {
    public var top: Double
    public var leading: Double
    public var bottom: Double
    public var trailing: Double

    public static let storageKey = "fluxiptv.screen.margins.v1"
    /// The margins of the desk on a television that shows its whole picture.
    public static let standard = ScreenMargins(top: 48, leading: 36, bottom: 28, trailing: 36)
    /// How far a side can be brought in: a tenth of the picture and a little more.
    public static let widest = (horizontal: 200.0, vertical: 130.0)
    /// What one press of an arrow moves a corner by.
    public static let step = 4.0

    /// The two corners of the test card: each sets the two sides it joins.
    public enum Corner: Sendable { case topLeading, bottomTrailing }

    public init(top: Double, leading: Double, bottom: Double, trailing: Double) {
        self.top = top; self.leading = leading; self.bottom = bottom; self.trailing = trailing
        clamp()
    }

    public var isStandard: Bool { self == Self.standard }

    /// Moves a corner by `dx` to the right and `dy` down, in points: the top
    /// left one takes its sides further in as it goes right and down, the
    /// bottom right one as it goes left and up. A side stops at the edge of
    /// the picture and at `widest`.
    public mutating func move(_ corner: Corner, dx: Double, dy: Double) {
        switch corner {
        case .topLeading: leading += dx; top += dy
        case .bottomTrailing: trailing -= dx; bottom -= dy
        }
        clamp()
    }

    private mutating func clamp() {
        func kept(_ value: Double, _ limit: Double) -> Double { value.isFinite ? min(limit, max(0, value.rounded())) : 0 }
        top = kept(top, Self.widest.vertical); bottom = kept(bottom, Self.widest.vertical)
        leading = kept(leading, Self.widest.horizontal); trailing = kept(trailing, Self.widest.horizontal)
    }

    /// What was stored, or the standard margins when nothing readable was.
    public static func stored(_ data: Data?) -> ScreenMargins {
        guard let data, let read = try? JSONDecoder().decode(ScreenMargins.self, from: data) else { return standard }
        return ScreenMargins(top: read.top, leading: read.leading, bottom: read.bottom, trailing: read.trailing)
    }

    public var storedData: Data? { try? JSONEncoder().encode(self) }
}
