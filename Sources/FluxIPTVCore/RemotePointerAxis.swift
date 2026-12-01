import Foundation

/// Maps either catalogue orientation to the existing, tested vertical rail.
/// Transposing once keeps gestures, exit thresholds and inertia consistent;
/// the native scroll view changes only its chosen coordinate.
public struct FluxPointerRailAxis: Equatable, Sendable {
    public let horizontal: Bool
    public init(horizontal: Bool = false) { self.horizontal = horizontal }
    public func component(_ point: CGPoint) -> Double { Double(horizontal ? point.x : point.y) }
    public func normalized(_ point: CGPoint) -> CGPoint { horizontal ? CGPoint(x: point.y, y: point.x) : point }
    public func normalized(_ rect: CGRect) -> CGRect {
        horizontal ? CGRect(x: rect.minY, y: rect.minX, width: rect.height, height: rect.width) : rect
    }
    public func split(dx: Double, dy: Double) -> (across: Double, along: Double) {
        FluxPointerRail.split(dx: horizontal ? dy : dx, dy: horizontal ? dx : dy)
    }
    public func approach(from position: CGPoint, along: Double, list: CGRect) -> Double {
        FluxPointerRail.approach(from: normalized(position), along: along, list: normalized(list))
    }
    public func move(_ rail: inout FluxPointerRail, from position: CGPoint, across: Double, along: Double,
                     scrolled: Bool, list: CGRect) -> (point: CGPoint, leaves: Bool) {
        let step = rail.move(from: normalized(position), dx: across, dy: along, scrolled: scrolled, list: normalized(list))
        return (normalized(step.point), step.leaves)
    }
    public func isDominant(_ velocity: CGPoint) -> Bool {
        let point = normalized(velocity)
        return abs(point.y) >= abs(point.x) * CGFloat(FluxPointerRail.dominance)
    }
    /// Insets are passed in leading/trailing order for the chosen axis.
    /// An exhausted scroll returns the remaining pull so the pointer can
    /// leave the rail; arriving at an edge stops this stroke at that edge.
    public static func scroll(offset: Double, content: Double, viewport: Double,
                              leading: Double, trailing: Double, by way: Double) -> (offset: Double, moved: Double, rest: Double) {
        guard [offset, content, viewport, leading, trailing, way].allSatisfy(\.isFinite), way != 0 else { return (offset, 0, 0) }
        let lower = -leading
        let upper = max(lower, content + trailing - viewport)
        let origin = min(upper, max(lower, offset))
        let room = way > 0 ? upper - origin : origin - lower
        guard room > 0.5 else { return (origin, 0, way) }
        let moved = way > 0 ? min(way, room) : -min(-way, room)
        return (origin + moved, moved, 0)
    }
}
