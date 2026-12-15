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

    /// What came of the player of Apple on the HLS of a channel that VLC has
    /// shown after it. The other forms raise no doubt: the last one that
    /// worked is the one to begin with.
    public enum Setback: Sendable {
        /// Late, refused, or cut from the network: a bad moment, perhaps. A
        /// server refuses so while it still counts the channel before.
        case passing
        /// Not one byte, no picture in it, or a format it does not read.
        case lasting
        /// Its video is in a format that player never reads there. It says
        /// nothing of the other channels of the category: two of them in HEVC
        /// left all the others to VLC.
        case unreadable

        /// `silent`: nothing came in all the time it was given. `status`: the
        /// last answer of its server. `transient`: the network itself failed,
        /// or the stream arrived too slowly to start.
        public init(silent: Bool, status: Int?, transient: Bool) {
            if silent { self = .lasting }
            else if let status, (400...599).contains(status) { self = status == 404 || status == 410 ? .lasting : .passing }
            else { self = transient ? .passing : .lasting }
        }

        var weight: Int { self == .passing ? 1 : 2 }
    }

    private struct Entry: Codable, Equatable, Sendable {
        var choice: LiveStreamChoice
        var order: Int
        // Both absent of what was written before the 0.9.69.
        /// The setbacks of the player of Apple since it last showed a picture.
        var doubts: Int?
        /// When the last one was, in seconds since 1970.
        var doubted: Int?
    }
    private var channels: [String: Entry] = [:]
    private var groups: [String: Entry] = [:]
    private var counter = 0

    /// A channel is left to VLC after one lasting setback, its category after
    /// two, and neither for more than a week without another one.
    private static let channelDoubts = 2, groupDoubts = 4
    private static let doubtLasts = 7 * 24 * 3600

    public init() {}

    /// What to open a channel with. `offersHLS`: it also comes in the form
    /// the player of Apple reads. That player decodes in the chip and keeps a
    /// long reserve; VLC decodes an interlaced channel with the processor,
    /// beyond what an Apple TV HD can do (David, 13/12: « le flux est saccadé
    /// sur toutes les chaines »). One bad moment therefore no longer leaves a
    /// whole category to VLC for good.
    /// `chosen`: the engine of Réglages › Vidéo. The player of Apple chosen
    /// there begins everywhere but on a channel it has already failed to show.
    public func choice(for channel: IPTVItem, offersHLS: Bool = false, chosen: PlaybackEngine? = nil,
                       now: Date = Date()) -> LiveStreamChoice? {
        guard chosen != .vlc else { return nil }
        let own = channels[Self.key(channel)], shared = chosen == nil ? groups[Self.groupKey(channel)] : nil
        guard offersHLS else { return (own ?? shared)?.choice }
        if Self.holds(own, doubts: Self.channelDoubts, now: now) { return own?.choice }
        if chosen == nil, Self.namesHEVC(channel) { return LiveStreamChoice(form: .ts, engine: .vlc) }
        return Self.holds(shared, doubts: Self.groupDoubts, now: now) ? shared?.choice : nil
    }

    /// Whether a channel says that it comes in HEVC: « TF1 HEVC », « CANAL+
    /// UHD », « FR: H.265 ». The HLS an Xtream server makes is a transport
    /// stream, where the player of Apple reads no HEVC: it would play the
    /// sound alone.
    public static func namesHEVC(_ channel: IPTVItem) -> Bool {
        words(channel.name).contains { hevc.contains($0) || ["4K", "8K", "UHD"].contains($0) }
            || words(channel.group).contains { hevc.contains($0) }
    }
    private static let hevc: Set<String> = ["HEVC", "H265", "X265"]
    private static func words(_ text: String) -> [String] {
        var text = text.uppercased()
        for (cut, whole) in [("H.265", "H265"), ("H 265", "H265"), ("H-265", "H265"), ("X.265", "X265")] {
            text = text.replacingOccurrences(of: cut, with: whole)
        }
        return text.split { !$0.isLetter && !$0.isNumber }.map(String.init)
    }

    private static func holds(_ entry: Entry?, doubts: Int, now: Date) -> Bool {
        guard let entry else { return false }
        if entry.choice.engine == .native { return true }
        guard let doubted = entry.doubted, (entry.doubts ?? 0) >= doubts else { return false }
        return abs(now.timeIntervalSince1970.rounded(.towardZero) - Double(doubted)) < Double(doubtLasts)
    }

    /// True when something was learnt, that is when it has to be written.
    @discardableResult
    public mutating func remember(_ choice: LiveStreamChoice, for channel: IPTVItem, after setback: Setback? = nil,
                                  now: Date = Date()) -> Bool {
        let key = Self.key(channel), group = Self.groupKey(channel)
        let own = Self.learnt(choice, after: setback, over: channels[key], limit: Self.channelDoubts, now: now)
        // A channel left to VLC says nothing of those the player of Apple shows.
        let readsHLS = groups[group]?.choice == LiveStreamChoice(form: .hls, engine: .native)
        let shared = choice.engine == .vlc && (setback == nil && readsHLS || setback == .unreadable) ? nil
            : Self.learnt(choice, after: setback, over: groups[group], limit: Self.groupDoubts, now: now)
        guard own != nil || shared != nil else { return false }
        if counter == .max {
            // Recover from a damaged stored counter without forgetting working choices.
            for (rank, entry) in channels.sorted(by: { $0.value.order < $1.value.order }).enumerated() {
                channels[entry.key]?.order = rank
            }
            for (rank, entry) in groups.sorted(by: { $0.value.order < $1.value.order }).enumerated() {
                groups[entry.key]?.order = rank
            }
            counter = max(channels.count, groups.count)
        }
        counter += 1
        if var own { own.order = counter; channels[key] = own }
        if var shared { shared.order = counter; groups[group] = shared }
        Self.trim(&channels); Self.trim(&groups)
        return true
    }

    /// The new entry, or nil when the old one already says it.
    private static func learnt(_ choice: LiveStreamChoice, after setback: Setback?, over known: Entry?, limit: Int, now: Date) -> Entry? {
        guard choice.engine == .vlc else {
            return known?.choice != choice || known?.doubts != nil ? Entry(choice: choice, order: 0) : nil
        }
        guard let setback else {
            return known?.choice != choice ? Entry(choice: choice, order: 0, doubts: known?.doubts, doubted: known?.doubted) : nil
        }
        guard let seconds = Int(exactly: now.timeIntervalSince1970.rounded(.towardZero)) else { return nil }
        let previous = max(0, min(limit, known?.doubts ?? 0))
        let doubts = min(limit, previous + setback.weight)
        // Until then it keeps opening with what has worked.
        let held = doubts < limit && known?.choice.engine == .native ? known?.choice : nil
        let entry = Entry(choice: held ?? choice, order: 0, doubts: doubts, doubted: seconds)
        // Told again at each opening, it is written once a day.
        if let known, known.choice == entry.choice, known.doubts == doubts, let doubted = known.doubted,
           abs(Double(seconds) - Double(doubted)) < 24 * 3600 { return nil }
        return entry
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
    /// The player of Apple has that picture before its clock starts, on every
    /// stream it can show: one second of sound alone already says that it
    /// cannot (David, 14/12: « il sort que le son »).
    /// - Parameter announced: a video has been found in it, of a known size or
    ///   in a format this engine reads.
    public static func picture(announced: Bool, by engine: PlaybackEngine, anotherAttempt: Bool) -> TimeInterval {
        guard anotherAttempt else { return 12 }
        switch engine {
        case .native: return announced ? 5 : 1.2
        case .vlc: return announced ? 8 : 4
        }
    }

    /// The sound of the player of Apple waits for its picture, and no longer
    /// than this: a stream may have nothing else.
    public static let heldSound: TimeInterval = 3

    /// The preview of a tile, waiting for the player of Apple. VLC takes its
    /// place soon when nothing comes; a stream that has begun to arrive is
    /// late, not unreadable, and a modest machine is spared a second decoder
    /// that works with its processor.
    public static func tile(hears: Bool, anotherEngine: Bool, modest: Bool) -> TimeInterval {
        anotherEngine && !hears && !modest ? 3 : 8
    }

    /// The wait is told on screen from this long on.
    public static let told: TimeInterval = 6
}

/// How long a player has played its sound alone, by its own clock: a stream
/// that stops and waits for its server is not one without a picture.
public struct SoundAlone: Sendable {
    /// What one reading can add. An application too busy to look for two
    /// seconds has not been told yet of a picture that has come meanwhile.
    public static let step: TimeInterval = 0.5
    private var last: Double?
    public private(set) var seconds: TimeInterval = 0

    public init() {}

    /// The clock of the player, read while it shows nothing.
    public mutating func read(_ clock: Double) -> TimeInterval {
        guard clock.isFinite else { return seconds }
        // Sought elsewhere, it has not played what lies in between.
        if let last, clock > last, clock - last < 2 { seconds += min(Self.step, clock - last) }
        last = clock
        return seconds
    }
}

/// Whether VLC shows the pictures of a channel in time. An interlaced channel
/// is decoded by the processor there: an Apple TV HD drops pictures without
/// end, and its picture jerks for as long as the channel is watched.
public struct PictureWatch: Sendable {
    private struct Reading { let at: TimeInterval; let shown: Int, lost: Int }
    private var readings: [Reading] = []
    private var firstAt: TimeInterval?

    /// The first seconds do not count: a decoder that starts drops what it
    /// receives late.
    static let grace: TimeInterval = 6
    static let window: TimeInterval = 10
    static let share = 0.08

    public init() {}

    /// The counters of the decoder since its start, read every second or so.
    /// True once it has lost a twelfth of its pictures for ten seconds.
    public mutating func falters(shown: Int, lost: Int, at now: TimeInterval) -> Bool {
        guard shown > 0 else { return false }
        let first = firstAt ?? now
        firstAt = first
        guard now - first >= Self.grace else { return false }
        // A new decoder counts from zero.
        if let last = readings.last, shown < last.shown || lost < last.lost { readings.removeAll() }
        readings.append(Reading(at: now, shown: shown, lost: lost))
        guard let start = readings.last(where: { now - $0.at >= Self.window }) else { return false }
        readings.removeAll { $0.at < start.at }
        let gone = Double(lost - start.lost), all = gone + Double(shown - start.shown)
        return gone >= 20 && gone / max(1, all) >= Self.share
    }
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
    /// The HLS form of a channel given by its raw address. An Xtream server
    /// makes both of the same channel: `/user/password/123`, with or without
    /// `/live` and `.ts`, is also `/live/user/password/123.m3u8`.
    public static func hlsTwin(of url: URL) -> URL? {
        guard var address = URLComponents(url: url, resolvingAgainstBaseURL: false), address.query == nil, address.fragment == nil else { return nil }
        var path = address.percentEncodedPath.split(separator: "/").map(String.init)
        if path.count == 4, path.first == "live" { path.removeFirst() }
        guard path.count == 3 else { return nil }
        let number = path[2].hasSuffix(".ts") ? String(path[2].dropLast(3)) : path[2]
        guard !number.isEmpty, number.allSatisfy({ ("0"..."9").contains($0) }) else { return nil }
        address.percentEncodedPath = "/live/\(path[0])/\(path[1])/\(number).m3u8"
        return address.url
    }

    /// The attempts at a channel. Each form is tried with its own engine
    /// before any is tried with its second one: a form the server does not
    /// deliver is not waited for twice. `remembered` is what this channel, or
    /// its category, was last seen with; `blind` the addresses the preview of
    /// its tile has just read without a picture.
    /// A channel given by its raw address alone, last seen through the HLS
    /// its server also makes of it (`hlsTwin`), opens there at once.
    /// `preferred` is an order: that engine alone. `chosen` is the engine of
    /// Réglages › Vidéo: it begins, and the other one takes over when it fails
    /// or plays the sound alone. Tried alone, « Apple AVPlayer » left its
    /// viewer with the sound (David, 14/12). It never reads a raw transport
    /// stream: VLC goes before it there.
    public static func liveAttempts(urls: [URL], preferred: PlaybackEngine? = nil, chosen: PlaybackEngine? = nil,
                                    remembered: LiveStreamChoice? = nil, blind: Set<URL> = []) -> [PlaybackAttempt] {
        let candidates = candidateURLs(urls)
        guard let first = candidates.first else { return [] }
        let form = LiveStreamChoice.form(of: first)
        let others = candidates.dropFirst()
        let changesForm = others.filter { LiveStreamChoice.form(of: $0) != form && LiveStreamChoice.form(of: $0) != .other }
        let ordered = [first] + changesForm + others.filter { !changesForm.contains($0) }
        let perURL = ordered.map { attempts(urls: [$0], preferred: preferred) }
        var plan = perURL.compactMap { $0.first } + perURL.flatMap { $0.dropFirst() }
        if preferred == nil, let chosen {
            let leading = plan.filter { $0.engine == chosen && (chosen == .vlc || LiveStreamChoice.form(of: $0.url) != .ts) }
            plan = leading + plan.filter { !leading.contains($0) }
        }
        // What the preview could not show comes after what may show it.
        let shown = plan.filter { !($0.engine == .native && blind.contains($0.url)) }
        plan = shown + plan.filter { !shown.contains($0) }
        guard let remembered else { return plan }
        if remembered == LiveStreamChoice(form: .hls, engine: .native), preferred != .vlc,
           !candidates.contains(where: { LiveStreamChoice.form(of: $0) == .hls }), let twin = hlsTwin(of: first), !blind.contains(twin) {
            return [PlaybackAttempt(url: twin, engine: .native)] + plan.filter { $0.engine == .vlc } + plan.filter { $0.engine == .native }
        }
        let known = plan.filter { LiveStreamChoice(url: $0.url, engine: $0.engine) == remembered && !($0.engine == .native && blind.contains($0.url)) }
        return known + plan.filter { !known.contains($0) }
    }
}
