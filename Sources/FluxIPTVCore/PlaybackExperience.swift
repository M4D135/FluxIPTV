import Foundation

/// A bounded recovery policy for a VOD which actually played. Initial opening
/// still uses PlaybackPlan; pause, the end of a programme and Stop never retry.
public enum OnDemandRecovery {
    public static func compatibleDuration(_ original: Double, _ candidate: Double) -> Bool {
        guard original.isFinite, candidate.isFinite, original > 0, candidate > 0 else { return false }
        return abs(original - candidate) <= min(10, max(2, original * 0.001))
    }

    /// Only known temporary transport failures justify opening a played VOD again.
    public static func isTransient(_ error: Error?, httpStatus: Int? = nil) -> Bool {
        if let status = httpStatus, (400...599).contains(status) {
            return [408, 429, 500, 502, 503, 504].contains(status)
        }
        guard let code = networkCode(error) else { return false }
        return [NSURLErrorTimedOut, NSURLErrorNetworkConnectionLost, NSURLErrorNotConnectedToInternet,
                NSURLErrorCannotConnectToHost, NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed].contains(code)
    }

    /// The server has answered, and does not give this film: it is not there,
    /// or not for this account.
    public static func isRefusal(_ error: Error?) -> Bool {
        guard let code = networkCode(error) else { return false }
        return [NSURLErrorFileDoesNotExist, NSURLErrorNoPermissionsToReadFile,
                NSURLErrorUserAuthenticationRequired, NSURLErrorBadServerResponse].contains(code)
    }

    /// What the network said, under the errors of the player.
    private static func networkCode(_ error: Error?) -> Int? {
        var current = error as NSError?
        var visited = Set<ObjectIdentifier>()
        while let cause = current, visited.count < 6, visited.insert(ObjectIdentifier(cause)).inserted {
            if cause.domain == NSURLErrorDomain { return cause.code }
            current = cause.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return nil
    }

    public static func delay(attempt: Int, position: Double, duration: Double, paused: Bool,
                             enabled: Bool = true, limit: Int = 3) -> TimeInterval? {
        guard enabled, !paused, attempt >= 0, attempt < min(5, max(0, limit)),
              position.isFinite, position > 0, duration.isFinite, duration > position + 3 else { return nil }
        return [1.5, 3, 6, 12, 20][attempt]
    }

    /// A decoder that stops here has read the film to its end: it was not cut.
    /// Many files say that they last a little longer than their last picture.
    public static func ends(at position: Double, of duration: Double) -> Bool {
        guard position.isFinite, duration.isFinite, position > 0, duration > 5 else { return false }
        return position >= duration - min(30, max(2.5, duration * 0.005))
    }
}

/// The time of a film that VLC plays. VLC 4 often leaves its own where an
/// advance made during a pause has put it: the pictures go on, the bar stands
/// still, and the place kept for the next evening is wrong. The pictures then
/// tell that time goes by.
public struct DecoderClock: Sendable {
    /// VLC 4 tells its time once a second.
    static let patience: TimeInterval = 1.5
    private var told = Double.nan
    private var pictures = 0
    private var readAt: TimeInterval = 0
    private var unsaid: TimeInterval = 0

    public init() {}

    /// `seconds`: the time VLC tells at `now`; `pictures`: those it has shown.
    public mutating func read(_ seconds: Double, pictures shown: Int, rate: Double = 1, playing: Bool, at now: TimeInterval) -> Double {
        defer { pictures = shown; readAt = now }
        guard seconds == told else { told = seconds; unsaid = 0; return seconds }
        if playing, shown > pictures { unsaid += min(1, max(0, now - readAt)) * max(0, rate) }
        return unsaid > Self.patience ? seconds + unsaid : seconds
    }
}

/// VLC exposes output counters, not a timestamp for the last displayed image.
/// A movie can keep playing sound while the picture freezes or falls behind.
public struct OnDemandPictureWatch: Sendable {
    public static func applies(to device: FluxDeviceClass, kind: IPTVMediaKind) -> Bool {
        device == .appleTVHD && kind != .live
    }

    private struct Sample: Sendable {
        let at, position: Double
        let audio, shown, late, lost: Int
    }
    private var samples: [Sample] = []
    private var wrongFrames = 0
    private var retryAfter = -Double.infinity
    private var corrections = 0

    public init() {}

    /// Pause, seek, background or loss of the video surface breaks the observation.
    public mutating func interrupt() {
        samples.removeAll(keepingCapacity: true)
        wrongFrames = 0
    }

    /// AVPlayer supplies the presentation time itself. A wrong scene can be
    /// ahead of the sound as well as behind it, even with no dropped frames.
    public mutating func needsSeek(position: Double, displayed: Double, at now: TimeInterval) -> Bool {
        guard corrections < 2, now >= retryAfter, position.isFinite, displayed.isFinite,
              abs(position - displayed) > 1.5 else { wrongFrames = 0; return false }
        wrongFrames += 1
        return wrongFrames >= 3 && correct(at: now)
    }

    public mutating func needsSeek(position: Double, audio: Int, shown: Int, late: Int, lost: Int,
                                   at now: TimeInterval) -> Bool {
        guard corrections < 2, now >= retryAfter, position.isFinite, position > 0, shown > 0, audio > 0 else {
            interrupt()
            return false
        }
        if let last = samples.last, now <= last.at || now - last.at > 1.5 || position < last.position
            || position - last.position > 2 || audio < last.audio || shown < last.shown || late < last.late || lost < last.lost {
            interrupt()
        }
        samples.append(Sample(at: now, position: position, audio: audio, shown: shown, late: late, lost: lost))
        // Require two seconds of both real time and playback. A short frame drop,
        // a slow network or a player reporting the same position is not a desync.
        guard let start = samples.last(where: { now - $0.at >= 2 }) else { return false }
        samples.removeAll { $0.at < start.at }
        guard position - start.position >= 2, audio > start.audio else { return false }
        let pictures = shown - start.shown, delayed = late - start.late, dropped = lost - start.lost
        let struggling = pictures < 20 && (delayed >= 6 || dropped >= 6)
        let continuallyLate = delayed >= 20 && delayed * 2 >= pictures && dropped >= 4
        guard pictures == 0 || struggling || continuallyLate else { return false }
        return correct(at: now)
    }

    private mutating func correct(at now: TimeInterval) -> Bool {
        interrupt()
        corrections += 1
        retryAfter = now + 60
        return true
    }
}

/// A picture that stands still with its sound stopped: the stream no longer
/// comes in time. Its viewer is told, rather than left before a fixed picture.
public struct Standstill: Sendable {
    /// From this long on.
    public static let told: TimeInterval = 1.5
    private let least: TimeInterval
    private var signs: [Int] = []
    private var readAt: TimeInterval = 0
    private var still: TimeInterval = 0
    /// Times it stood for `least` since the start, and for how long in all.
    public private(set) var count = 0
    public private(set) var total: TimeInterval = 0

    public init(least: TimeInterval = Standstill.told) { self.least = least }

    /// `now`: what the engine has shown and played so far, as it counts it.
    /// How long none of it has moved, while it should have.
    public mutating func read(_ now: [Int], expected: Bool, at time: TimeInterval) -> TimeInterval {
        defer { readAt = time }
        guard expected, now == signs else { signs = now; still = 0; return 0 }
        // An application asleep does not count the time it slept.
        let step = min(0.75, max(0, time - readAt)), brief = still < least
        still += step
        if still >= least {
            if brief { count += 1; total += still } else { total += step }
        }
        return still
    }
}

/// Session-only sleep timer. It survives the automatic next episode, never an
/// explicit Stop. Only an observed natural end consumes an episode.
public struct PlaybackSleepTimer: Equatable, Sendable {
    public private(set) var deadline: Date?
    public private(set) var episodesRemaining: Int?
    public private(set) var stopped = false
    private var counted = Set<String>()
    public init() {}
    public var isActive: Bool { deadline != nil || episodesRemaining != nil }
    public mutating func setMinutes(_ minutes: Int, now: Date = Date()) {
        self = Self()
        if minutes > 0 { deadline = now.addingTimeInterval(Double(min(480, minutes)) * 60) }
    }
    public mutating func setEpisodes(_ count: Int) {
        self = Self()
        if count > 0 { episodesRemaining = min(20, count) }
    }
    @discardableResult public mutating func tick(now: Date = Date()) -> Bool {
        guard let deadline, now >= deadline else { return false }
        self.deadline = nil; episodesRemaining = nil; stopped = true
        return true
    }
    @discardableResult public mutating func didFinish(_ id: String) -> Bool {
        guard let count = episodesRemaining, counted.insert(id).inserted else { return false }
        if count <= 1 { deadline = nil; episodesRemaining = nil; stopped = true; return true }
        episodesRemaining = count - 1
        return false
    }
    public mutating func cancel() { self = Self() }
}

public struct PlaybackLanguagePolicy: Codable, Equatable, Sendable {
    public enum Subtitles: String, Codable, CaseIterable, Sendable { case remembered, off, preferred, forced }
    public var audioLanguages: [String] = []
    public var subtitleLanguage: String? = nil
    public var subtitles: Subtitles = .remembered
    public init() {}

    /// Track names come from the decoder. A manual or remembered selection has
    /// priority. Unknown formats remain selectable and are not claimed as Atmos.
    public func audioIndex(titles: [String]) -> Int? {
        guard !titles.isEmpty, !audioLanguages.isEmpty else { return nil }
        let languages = audioLanguages.prefix(8).map { String($0.lowercased().prefix(2)) }
        func score(_ title: String) -> (Int, Int, Int) {
            let lower = title.lowercased()
            let place = TrackLanguage.code(in: title).flatMap { languages.firstIndex(of: $0) } ?? languages.count
            let words = TrailerTitleMatch.words(title)
            let description = words.contains("ad") || words.contains("commentary") || words.contains("commentaire")
                || words.contains("audiodescription") || lower.contains("audio description") || lower.contains("description audio")
                || lower.contains("descriptive audio") || lower.contains("visually impaired")
            let channels = lower.contains("7.1") ? 8 : lower.contains("5.1") ? 6 : 2
            let format = lower.contains("atmos") ? 6 : lower.contains("truehd") ? 5 : lower.contains("eac3") || lower.contains("e-ac-3") ? 4 : lower.contains("dts") ? 3 : lower.contains("ac3") || lower.contains("ac-3") ? 2 : 1
            return (place, description ? 1 : 0, -(channels * 10 + format))
        }
        let candidates = titles.indices.filter {
            let scored = score(titles[$0])
            return scored.0 < languages.count && scored.1 == 0
        }
        return candidates.min { score(titles[$0]) < score(titles[$1]) }
    }

    public func subtitleIndex(titles: [String]) -> Int? {
        guard subtitles == .preferred || subtitles == .forced else { return nil }
        let language = subtitleLanguage.map { String($0.lowercased().prefix(2)) }
        return titles.indices.first { index in
            let rightLanguage = language == nil || TrackLanguage.code(in: titles[index]) == language
            guard rightLanguage else { return false }
            if subtitles != .forced { return true }
            let words = TrailerTitleMatch.words(titles[index])
            return words.contains { ["forced", "force", "forces"].contains($0) }
        }
    }
}
