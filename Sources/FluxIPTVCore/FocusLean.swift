import Foundation

/// A visual offset, with right and down positive. It describes a resting
/// finger or pointer position; it never generates a navigation command.
public struct FocusLeanPosition: Equatable, Sendable {
    public let x: Double
    public let y: Double
    public static let zero = FocusLeanPosition(x: 0, y: 0)

    public init(x: Double, y: Double) {
        guard x.isFinite, y.isFinite else { self.x = 0; self.y = 0; return }
        self.x = min(1, max(-1, x))
        self.y = min(1, max(-1, y))
    }

    /// Game Controller's positive vertical axis points up. A digital D-pad
    /// has no resting finger position and must not lean a card on keypress.
    public static func remote(x: Double, y: Double, isAnalog: Bool) -> Self {
        isAnalog ? Self(x: x, y: -y) : .zero
    }

    public static func pointer(x: Double, y: Double, width: Double, height: Double) -> Self {
        guard width.isFinite, height.isFinite, width > 0, height > 0 else { return .zero }
        return Self(x: x / width * 2 - 1, y: y / height * 2 - 1)
    }
}

/// The last remote that moved owns the visual pose. A neutral update or a
/// disconnect from a different remote cannot erase the active finger.
public struct RemoteTouchLeanState: Sendable {
    public private(set) var position: FocusLeanPosition = .zero
    private var source: UUID?

    public init() {}

    public mutating func receive(source: UUID, x: Double, y: Double, isAnalog: Bool) {
        let next = FocusLeanPosition.remote(x: x, y: y, isAnalog: isAnalog)
        if next == .zero {
            disconnect(source: source)
        } else {
            self.source = source
            position = next
        }
    }

    public mutating func disconnect(source: UUID) {
        guard self.source == source else { return }
        reset()
    }

    public mutating func reset() {
        source = nil
        position = .zero
    }
}
