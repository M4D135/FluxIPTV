import Foundation

/// A bounded visual offset for the Mac pointer and synthetic screenshots.
/// Right and down are positive. tvOS remote motion uses the native hover effect.
public struct FocusLeanPosition: Equatable, Sendable {
    public let x: Double
    public let y: Double
    public static let zero = FocusLeanPosition(x: 0, y: 0)

    public init(x: Double, y: Double) {
        guard x.isFinite, y.isFinite else { self.x = 0; self.y = 0; return }
        self.x = min(1, max(-1, x))
        self.y = min(1, max(-1, y))
    }

    public static func pointer(x: Double, y: Double, width: Double, height: Double) -> Self {
        guard width.isFinite, height.isFinite, width > 0, height > 0 else { return .zero }
        return Self(x: x / width * 2 - 1, y: y / height * 2 - 1)
    }
}
