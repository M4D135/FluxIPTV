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
        var current = error as NSError?
        var visited = Set<ObjectIdentifier>()
        while let cause = current, visited.count < 6, visited.insert(ObjectIdentifier(cause)).inserted {
            if cause.domain == NSURLErrorDomain {
                return [NSURLErrorTimedOut, NSURLErrorNetworkConnectionLost, NSURLErrorNotConnectedToInternet,
                        NSURLErrorCannotConnectToHost, NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed].contains(cause.code)
            }
            current = cause.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return false
    }

    public static func delay(attempt: Int, position: Double, duration: Double, paused: Bool,
                             enabled: Bool = true, limit: Int = 3) -> TimeInterval? {
        guard enabled, !paused, attempt >= 0, attempt < min(5, max(0, limit)),
              position.isFinite, position > 0, duration.isFinite, duration > position + 3 else { return nil }
        return [1.5, 3, 6, 12, 20][attempt]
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
