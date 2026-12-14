import Foundation

/// A marker stores no media URL, account, password or provider information.
/// A crash of VLC while it starts can leave it behind, and so can an
/// application closed at that moment. The player of Apple then goes first;
/// VLC still takes what that player cannot show, or a film in MKV, a channel
/// in HEVC would have nobody left to read them.
public struct PlaybackRecovery: Equatable, Sendable {
    /// VLC has proved itself once it has shown a picture for this long.
    public static let proof: TimeInterval = 10

    public private(set) var active: Bool
    public init(uncleanVLCSession: Bool) { active = uncleanVLCSession }
    public mutating func resumeNormalMode() { active = false }
    public func firstEngine(_ chosen: PlaybackEngine?) -> PlaybackEngine? {
        active ? .native : chosen
    }
}
