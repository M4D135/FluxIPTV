import Foundation

// "certaines sections, certaines chaines tv sont très longues a arriver,
// ecran noir pendant 1 min puis image. ou alors ecran noir infini" (David,
// 3/12). A channel comes in several forms (HLS, TS, the address its provider
// gives), and two engines read each of them. The opening waited 20 seconds
// for each engine on one silent form before it tried the next form: a channel
// its server only prepares when it is asked for, whose HLS is therefore late,
// stayed black for a minute while its TS was ready.

extension PlaybackEngine: Codable {}

/// One form of a channel and the engine that reads it. It holds no part of
/// an address: it is what a channel is remembered by.
public struct LiveStreamChoice: Codable, Hashable, Sendable {
    public enum Form: String, Codable, Sendable { case hls, ts, other }
    public let form: Form
    public let engine: PlaybackEngine

    public init(form: Form, engine: PlaybackEngine) { self.form = form; self.engine = engine }
    public init(url: URL, engine: PlaybackEngine) { self.init(form: Self.form(of: url), engine: engine) }

    public static func form(of url: URL) -> Form {
        switch url.pathExtension.lowercased() {
        case "m3u8": return .hls
        case "ts": return .ts
        default: return .other
        }
    }
}

/// What each channel was last seen with, and what the channels of its
/// category were last seen with: the next one opens with it at once. Channels
/// are kept under a digest, because the identity of a channel of a playlist
/// can be its address.
public struct LiveStreamMemory: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.live.choices.v1"
    static let limit = 500

    private struct Entry: Codable, Equatable, Sendable {
        var choice: LiveStreamChoice
        var order: Int
    }
    private var channels: [String: Entry] = [:]
    private var groups: [String: Entry] = [:]
    private var counter = 0

    public init() {}

    public func choice(for channel: IPTVItem) -> LiveStreamChoice? {
        (channels[Self.key(channel)] ?? groups[Self.groupKey(channel)])?.choice
    }

    /// True when something was learnt, that is when it has to be written.
    @discardableResult
    public mutating func remember(_ choice: LiveStreamChoice, for channel: IPTVItem) -> Bool {
        let key = Self.key(channel), group = Self.groupKey(channel)
        guard channels[key]?.choice != choice || groups[group]?.choice != choice else { return false }
        counter += 1
        channels[key] = Entry(choice: choice, order: counter)
        groups[group] = Entry(choice: choice, order: counter)
        Self.trim(&channels); Self.trim(&groups)
        return true
    }

    private static func trim(_ entries: inout [String: Entry]) {
        guard entries.count > limit else { return }
        let oldest = entries.sorted { $0.value.order < $1.value.order }.prefix(entries.count - limit)
        for entry in oldest { entries[entry.key] = nil }
    }

    private static func key(_ channel: IPTVItem) -> String { digest(channel.sourceID.uuidString + "\n" + channel.id) }
    private static func groupKey(_ channel: IPTVItem) -> String { digest(channel.sourceID.uuidString + "\n\n" + channel.group) }

    /// FNV-1a, the same from one launch to the next.
    static func digest(_ text: String) -> String {
        var hash: UInt64 = 0xcbf2_9ce4_8422_2325
        for byte in text.utf8 { hash = (hash ^ UInt64(byte)) &* 0x0000_0100_0000_01b3 }
        return String(hash, radix: 16)
    }
}

/// How long an attempt at a channel is waited for.
public enum LivePatience {
    /// Without one byte received. The last attempt has all its time.
    public static func silence(timeout: Int, form: LiveStreamChoice.Form, last: Bool) -> TimeInterval {
        let whole = Double(timeout)
        return last ? whole : min(whole, max(4, whole * (form == .ts ? 0.5 : 0.35)))
    }

    /// Receiving, but not playing yet. Some streams name a video they do not
    /// carry: AVPlayer waits for it without end.
    public static func start(timeout: Int, anotherAttempt: Bool) -> TimeInterval {
        anotherAttempt ? min(Double(timeout), max(6, Double(timeout) * 0.5)) : Double(timeout)
    }

    /// Playing, but with no picture yet. A stream that gives this engine its
    /// sound only is left for the next attempt sooner than one whose video is
    /// there and whose first whole picture is awaited.
    public static func picture(hasVideo: Bool, anotherAttempt: Bool) -> TimeInterval {
        guard anotherAttempt else { return 12 }
        return hasVideo ? 8 : 4
    }

    /// The wait is told on screen from this long on.
    public static let told: TimeInterval = 6
}

/// Why a channel shows nothing, in words its viewer can use. The numbers are
/// left to the line beneath, so that these sentences can be translated.
public enum LiveFailure: Equatable, Sendable {
    /// Not one byte came from any of its forms.
    case silent
    /// Its server answered, and refused.
    case refused(Int)
    /// Data came, with no picture in it.
    case pictureless
    case other

    public var message: String {
        switch self {
        case .silent: return "Cette chaîne n’envoie rien pour le moment."
        case .refused(let status) where status == 404 || status == 410:
            return "Cette chaîne n’existe plus chez le fournisseur."
        case .refused(let status) where (400..<500).contains(status):
            return "Le serveur refuse cette chaîne. L’abonnement est peut-être déjà utilisé ailleurs."
        case .refused: return "Le serveur de cette chaîne est en panne."
        case .pictureless: return "Cette chaîne n’envoie pas d’image pour le moment."
        case .other: return "Cette chaîne n’a pas pu être lue."
        }
    }
}

extension PlaybackPlan {
    /// The attempts at a channel. Each form is tried with its own engine
    /// before any is tried with its second one: a form the server does not
    /// deliver is not waited for twice. `remembered` is what this channel, or
    /// its category, was last seen with; `blind` the addresses the preview of
    /// its tile has just read without a picture.
    public static func liveAttempts(urls: [URL], preferred: PlaybackEngine? = nil,
                                    remembered: LiveStreamChoice? = nil, blind: Set<URL> = []) -> [PlaybackAttempt] {
        let candidates = candidateURLs(urls)
        guard let first = candidates.first else { return [] }
        let form = LiveStreamChoice.form(of: first)
        let others = candidates.dropFirst()
        let changesForm = others.filter { LiveStreamChoice.form(of: $0) != form && LiveStreamChoice.form(of: $0) != .other }
        let ordered = [first] + changesForm + others.filter { !changesForm.contains($0) }
        let perURL = ordered.map { attempts(urls: [$0], preferred: preferred) }
        var plan = perURL.compactMap { $0.first } + perURL.flatMap { $0.dropFirst() }
        // What the preview could not show comes after what may show it.
        let shown = plan.filter { !($0.engine == .native && blind.contains($0.url)) }
        plan = shown + plan.filter { !shown.contains($0) }
        guard let remembered else { return plan }
        let known = plan.filter { LiveStreamChoice(url: $0.url, engine: $0.engine) == remembered && !($0.engine == .native && blind.contains($0.url)) }
        return known + plan.filter { !known.contains($0) }
    }
}
