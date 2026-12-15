import Foundation

/// The machine the app runs on, as far as the drawing of the screens goes:
/// what an Apple TV HD keeps fluid is not what an Apple TV 4K of 2022 can
/// afford. "detecte le matos pour voir qualité graphique a appliquer"
/// (David, 26/11).
public enum FluxDeviceClass: String, CaseIterable, Sendable {
    /// Apple TV HD (A8, 2 GB, 2015): the oldest Apple TV that takes apps.
    case appleTVHD
    /// Apple TV 4K of the first generation (A10X, 3 GB, 2017).
    case appleTV4KFirst
    /// Apple TV 4K of 2021 and later (A12, A15…).
    case appleTV4K
    /// A Mac with an Apple chip.
    case macAppleSilicon
    /// A Mac with an Intel processor.
    case macIntel
    /// A machine this version does not know: drawn as the most demanding
    /// known one of its kind would be.
    case unknown

    /// `machine`: the model identifier, as `uname` gives it on a device
    /// (`AppleTV5,3`) or the simulator in `SIMULATOR_MODEL_IDENTIFIER`.
    /// `memory`: the bytes of memory. `appleSilicon`: a Mac on an Apple chip.
    public static func classify(machine: String, memory: UInt64, platform: Platform, appleSilicon: Bool = true) -> Self {
        switch platform {
        case .tvOS:
            guard machine.hasPrefix("AppleTV"), let major = Self.major(machine) else { return .unknown }
            // AppleTV5,3 is the Apple TV HD; AppleTV6,2 the first 4K; the
            // later ones are AppleTV11,1 (2021) and AppleTV14,1 (2022).
            if major <= 5 { return .appleTVHD }
            if major == 6 { return .appleTV4KFirst }
            return .appleTV4K
        case .macOS:
            return appleSilicon ? .macAppleSilicon : .macIntel
        }
    }

    public enum Platform: Sendable { case tvOS, macOS }

    /// The model identifier, `AppleTV5,3` or `Mac14,2`; a simulator names
    /// the one it stands for.
    public static let machine: String = {
        var system = utsname()
        uname(&system)
        let raw = withUnsafeBytes(of: &system.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        if let simulated = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"], !simulated.isEmpty {
            return simulated
        }
        return raw
    }()

    /// The machine the application runs on.
    public static let current: FluxDeviceClass = {
        #if os(tvOS) || os(macOS)
        #if os(tvOS)
        let platform = Platform.tvOS
        #else
        let platform = Platform.macOS
        #endif
        #if arch(arm64)
        let silicon = true
        #else
        let silicon = false
        #endif
        return classify(machine: machine, memory: ProcessInfo.processInfo.physicalMemory,
                        platform: platform, appleSilicon: silicon)
        #else
        // The core alone, on Linux for its tests: no screen to draw.
        return .unknown
        #endif
    }()

    /// The number before the comma of a model identifier.
    private static func major(_ machine: String) -> Int? {
        let digits = machine.drop { !$0.isNumber }.prefix { $0.isNumber }
        return Int(digits)
    }

    /// The preset that « Automatique » gives this machine. An Apple TV HD
    /// starts in Fluide again: « c tres lent en mode fluide sur appletv
    /// chambre et ça conseille pourtant qualité, nimp » (David, 10/12), as a
    /// box of an older generation does on the page (`web/device-quality.mjs`).
    /// From the 0.9.17 to the 0.9.64 it was given Qualité ("et en qualité on
    /// est pas mal sur l'apple tv chambre, bench moins severe", David,
    /// 28/11); until the 0.9.16 it got Fluide, and the first Apple TV 4K and
    /// an Intel Mac Équilibré. Every other Apple TV and every Mac starts in
    /// Qualité. Another preset stays one choice away, in Réglages › Graphismes.
    public var recommended: FluxQualityPreset {
        switch self {
        case .appleTVHD: .fluid
        case .appleTV4KFirst, .appleTV4K, .macAppleSilicon, .macIntel, .unknown: .quality
        }
    }

    /// Pixels across the picture of the selected title, by what the chip
    /// affords, whatever preset the viewer picks: 1280 on an Apple TV HD,
    /// 1600 on the first Apple TV 4K and an Intel Mac, 1920 elsewhere.
    public var pictureWidth: Int {
        switch self {
        case .appleTVHD: 1280
        case .appleTV4KFirst, .macIntel: 1600
        case .appleTV4K, .macAppleSilicon, .unknown: 1920
        }
    }

    /// The slowest machines that take the app: the selection rests a little
    /// longer on them before the picture of its title is composed, so that
    /// a run through a list does not decode pictures nobody stops on.
    public var modest: Bool { self == .appleTVHD }

    /// Full-screen HLS is independent of the catalogue's artwork and the
    /// output mode. A 4K box can downsample a better rendition for a 1080p TV.
    public var fullScreenVideoSize: CGSize {
        switch self {
        case .appleTVHD: CGSize(width: 1920, height: 1080)
        case .appleTV4KFirst, .appleTV4K: CGSize(width: 3840, height: 2160)
        case .macAppleSilicon, .macIntel, .unknown: .zero
        }
    }

    public var title: String {
        switch self {
        case .appleTVHD: "Apple TV HD"
        case .appleTV4KFirst: "Apple TV 4K (1ʳᵉ génération)"
        case .appleTV4K: "Apple TV 4K"
        case .macAppleSilicon: "Mac à puce Apple"
        case .macIntel: "Mac Intel"
        case .unknown: "Appareil récent"
        }
    }
}
