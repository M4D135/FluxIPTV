import Foundation

/// What a thumb that slides on the remote does over the bare picture of a
/// channel. "zapper en glissant c danger aussi je trouve, faut un glissage
/// plus long un mouvement plus engagé" (David, 14/12/2026). The arrows of the
/// remote, pressed, change channel at once whatever is chosen here.
public enum ZapSlide: String, CaseIterable, Identifiable, Sendable {
    /// Only the arrows change channel.
    case off
    /// A long slide, straight up or down (`ZapSlideMeter`).
    case long
    /// The least slide, as tvOS tells it.
    case short

    public static let storageKey = "fluxiptv.remote.zapSlide.v1"
    public static let defaultValue: Self = .long
    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .off: "Jamais"
        case .long: "Long glissement"
        case .short: "Petit glissement"
        }
    }
}

/// Follows a thumb from its touch to its release, and says once that its
/// slide is meant to change channel: half of the surface of the remote,
/// straight up or down, in one go. A thumb that rests, drifts, goes across or
/// comes back changes nothing, and one slide changes one channel at most.
public struct ZapSlideMeter: Equatable, Sendable {
    public enum Verdict: Equatable, Sendable {
        case up, down
        /// Released before the end of a slide that had begun well.
        case short
    }

    /// The height of the surface, in the points that the system gives for it:
    /// those of the screen of a television.
    public static let surface = 1080.0
    /// How far the thumb goes to change channel.
    public static let length = surface / 2
    /// Within this time, whatever it did before.
    public static let window = 0.7
    /// How much more up or down than across.
    public static let straightness = 2.0
    /// What a slide released too soon had covered to count as one.
    static let attempt = surface / 5

    private struct Sample: Equatable, Sendable { let x, y, time: Double }
    private var samples: [Sample] = []
    private var told = false
    private var attempted = false

    public init() {}

    /// The thumb is `x`, `y` points from where it touched the surface; down is positive.
    public mutating func moved(x: Double, y: Double, at time: Double) -> Verdict? {
        guard x.isFinite, y.isFinite, time.isFinite, !told else { return nil }
        samples.removeAll { time - $0.time > Self.window || $0.time > time }
        samples.append(Sample(x: x, y: y, time: time))
        // From wherever the thumb was within the window, the farthest the other way.
        for origin in samples {
            let across = abs(x - origin.x), along = y - origin.y
            guard abs(along) >= Self.straightness * across else { continue }
            if abs(along) >= Self.attempt { attempted = true }
            guard abs(along) >= Self.length else { continue }
            told = true
            return along < 0 ? .up : .down
        }
        return nil
    }

    /// The thumb has left the surface.
    public mutating func released() -> Verdict? {
        defer { self = ZapSlideMeter() }
        return !told && attempted ? .short : nil
    }
}
