import Foundation

public struct PlaybackSettings: Codable, Equatable, Sendable {
    public enum Engine: String, Codable, CaseIterable, Sendable {
        case automatic, native, vlc
        public var title: String { switch self { case .automatic: "Automatique"; case .native: "Apple AVPlayer"; case .vlc: "VLC" } }
        public var preferred: PlaybackEngine? { switch self { case .automatic: nil; case .native: .native; case .vlc: .vlc } }
    }
    public enum Profile: String, CaseIterable, Sendable {
        case fast, balanced, stable
        public var title: String { switch self { case .fast: "Zapping rapide"; case .balanced: "Équilibré"; case .stable: "Connexion instable" } }
        public var settings: PlaybackSettings {
            switch self {
            case .fast: PlaybackSettings(cacheMS: 700, timeout: 12, stallTimeout: 12, retries: 1)
            case .balanced: PlaybackSettings()
            case .stable: PlaybackSettings(cacheMS: 5000, timeout: 40, stallTimeout: 30, retries: 3)
            }
        }
    }
    public var engine: Engine = .automatic
    public var cacheMS = 1500
    public var timeout = 20
    public var stallTimeout = 20
    public var retries = 2
    public var hardware = true
    public var nativeWait = true
    // Older preferences and new installations keep the original picture.
    private var savedEnhanceVideo: Bool?
    public var enhanceVideo: Bool {
        get { savedEnhanceVideo == true }
        set { savedEnhanceVideo = newValue ? true : nil }
    }
    public var skipSeconds = 15
    /// Older installations have no saved limit. Zero keeps history while storage is available.
    private var savedLiveBufferMinutes: Int?
    public var liveBufferMinutes: Int {
        get { savedLiveBufferMinutes == 0 ? 0 : 15 }
        set { savedLiveBufferMinutes = newValue == 0 ? 0 : nil }
    }
    public var bitrateMbps = 0
    public var reconnectLive = true
    // Optional backing fields keep settings written before this version decodable.
    private var savedReconnectOnDemand: Bool?
    public var reconnectOnDemand: Bool {
        get { savedReconnectOnDemand ?? true }
        set { savedReconnectOnDemand = newValue ? nil : false }
    }
    private var savedLanguagePolicy: PlaybackLanguagePolicy?
    public var languagePolicy: PlaybackLanguagePolicy {
        get { savedLanguagePolicy ?? PlaybackLanguagePolicy() }
        set { savedLanguagePolicy = newValue == PlaybackLanguagePolicy() ? nil : newValue }
    }
    /// Older installations have no saved choice. An Apple TV follows what its
    /// owner asked of tvOS (« Adapter au contenu ») until this is turned off.
    private var savedDisplayMatching: Bool?
    public var displayMatching: Bool {
        get { savedDisplayMatching ?? true }
        set { savedDisplayMatching = newValue ? nil : false }
    }
    public init(cacheMS: Int = 1500, timeout: Int = 20, stallTimeout: Int = 20, retries: Int = 2) {
        self.cacheMS = cacheMS; self.timeout = timeout; self.stallTimeout = stallTimeout; self.retries = retries
    }
    public var normalized: Self {
        var s = self
        s.cacheMS = min(15000, max(250, cacheMS)); s.timeout = min(90, max(5, timeout)); s.stallTimeout = min(90, max(5, stallTimeout)); s.retries = min(5, max(0, retries)); s.skipSeconds = min(120, max(5, skipSeconds)); s.bitrateMbps = min(100, max(0, bitrateMbps)); return s
    }
    public var vlcOptions: [String] { let s = normalized; return [":network-caching=\(s.cacheMS)", ":avcodec-hw=\(s.hardware ? "any" : "none")"] }
    public var nativeBufferSeconds: Double { Double(normalized.cacheMS) / 1000 }
    public var nativePeakBitrate: Double { Double(normalized.bitrateMbps) * 1_000_000 }
    public func canReconnect(isLive: Bool, attempt: Int) -> Bool { isLive && reconnectLive && attempt < normalized.retries }
}

/// How the players hold on to a stream that falters, as the page does
/// (`web/stream-policy.mjs`): « gère bien le buffering … pallier à certains
/// defauts du flux ou bug temporaires » (David, 10/12). Pure: the player of
/// Apple and its tests share these choices.
public enum StreamPolicy {
    /// Only small SDR films leave room for extra processing. Keep the aspect
    /// ratio, never more than double the dimensions, and leave HD masters alone.
    public static func enhancementScale(width: Double, height: Double, fps: Double,
                                        standardRange: Bool, device: FluxDeviceClass) -> Double? {
        guard standardRange, width > 0, height > 0, width <= 1280, height <= 720,
              fps > 0, fps <= 30.1 else { return nil }
        let limit = device.modest ? (1280.0, 720.0) : (1920.0, 1080.0)
        let scale = min(2, limit.0 / width, limit.1 / height)
        return scale > 1 ? scale : nil
    }

    /// The buffer of a stream grows after repeated cuts and comes back once
    /// it holds: two cuts in ten minutes raise it one step, each two more
    /// another; a cut older than ten minutes is forgotten.
    public static let liveSteps = [1500, 3000, 5000, 8000]
    public static let filmSteps = [3000, 5000, 8000, 12000]
    public static let cutMemory: TimeInterval = 10 * 60

    /// The buffer of the page, in milliseconds, for a stream whose cuts
    /// happened at `cuts`.
    public static func buffer(cuts: [Date], now: Date, live: Bool) -> Int {
        let ladder = live ? liveSteps : filmSteps
        return ladder[step(cuts: cuts, now: now, steps: ladder.count)]
    }

    /// The cache a stream opens with on Apple: the one of Réglages › Lecture
    /// as long as the stream holds, raised by the ladder once it has
    /// faltered, never lowered. Nothing changes for a stream that plays.
    public static func cacheMS(settings: Int, cuts: [Date], now: Date, live: Bool) -> Int {
        let ladder = live ? liveSteps : filmSteps
        let step = step(cuts: cuts, now: now, steps: ladder.count)
        // A television already opens a channel on the second one.
        let first = ladder.firstIndex(of: settings) ?? 0
        return step == 0 ? settings : max(settings, ladder[min(ladder.count - 1, first + step)])
    }

    /// The cache a channel opens with on a television. The standard one is
    /// doubled there: a picture that holds is worth a later start (David,
    /// 13/12: « pallier aux defaut du flux et du debit »). Any other value
    /// is a choice of Réglages › Lecture, and stays.
    public static func televisionLiveCache(settings: Int) -> Int {
        settings == PlaybackSettings().cacheMS ? liveSteps[1] : settings
    }

    /// The usual rate that this one is, nil when it is none of them. AVPlayer
    /// measures a channel up to two pictures above its rate.
    public static func usualRate(_ fps: Double) -> Double? {
        switch fps {
        case 23.5..<23.99: 23.976
        case 23.99..<24.5: 24
        case 24.5...27: 25
        case 29...32: 29.97
        case 49...52: 50
        case 58.5...62.5: 59.94
        default: nil
        }
    }

    /// The refresh rate that shows `fps` pictures a second evenly: 50 Hz for
    /// 25 and 50, 59.94 Hz for 30 and 60, and its own for a film of 24. Nil
    /// when the rate is none of these, as while a channel starts or falters.
    /// A channel of 25 that falters is measured at 24: that rate is taken
    /// from a stream that declares it only.
    public static func refreshRate(fps: Double, declared: Bool) -> Double? {
        switch usualRate(fps) {
        case 25, 50: 50
        case 29.97, 59.94: 59.94
        case let rate: declared ? rate : nil
        }
    }

    /// False when a screen refreshing `screen` times a second keeps some
    /// pictures longer than others. Nil when the rate is no usual one.
    public static func isEven(fps: Double, screen: Int) -> Bool? {
        guard let rate = usualRate(fps) else { return nil }
        let times = Double(screen) / rate
        return times > 0.9 && abs(times - times.rounded()) < 0.01
    }

    /// Whether a picture in this format can only be in standard range: H.264,
    /// MPEG-2, MPEG-4, and HEVC of eight bits. VLC does not say the range.
    /// - Parameter codec: the four letters of it, the first in the low byte.
    public static func isStandardRange(codec: UInt32, profile: Int) -> Bool {
        switch letters(codec) {
        case "h264", "mpgv", "mp4v": true
        case "hevc": profile == 1
        default: false
        }
    }

    /// The format of a video, from the four letters VLC gives it.
    public static func codec(_ letters: UInt32) -> TransportTables.Codec {
        switch Self.letters(letters) {
        case "h264", "avc1": .h264
        case "hevc", "hvc1", "hev1": .hevc
        case "mpgv", "mp2v", "mp1v": .mpeg2
        default: .other
        }
    }
    private static func letters(_ codec: UInt32) -> String {
        withUnsafeBytes(of: codec.littleEndian) { String(decoding: $0, as: UTF8.self) }.lowercased()
    }

    /// The cuts worth keeping of a stream: the recent ones, a few at most.
    public static func kept(_ cuts: [Date], now: Date) -> [Date] {
        Array(cuts.filter { now.timeIntervalSince($0) < cutMemory }.suffix(8))
    }

    private static func step(cuts: [Date], now: Date, steps: Int) -> Int {
        let recent = cuts.filter { let age = now.timeIntervalSince($0); return age >= 0 && age < cutMemory }.count
        return min(steps - 1, recent / 2)
    }
}
