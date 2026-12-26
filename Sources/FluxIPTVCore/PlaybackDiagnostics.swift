import Foundation

/// AVFoundation's SDK symbols are classified by the native controller. This
/// formatter never copies an error's description, arbitrary domain, or URL.
public enum PlaybackDiagnostics {
    public enum NativeFailure: Sendable {
        case unrecognizedFormat, invalidMedia, missingDecoder, decodingFailed, network, other

        fileprivate var message: String {
            switch self {
            case .unrecognizedFormat: return "AVPlayer ne reconnaît pas le format des données reçues"
            case .invalidMedia: return "AVPlayer ne parvient pas à analyser les données reçues"
            case .missingDecoder: return "Le décodeur nécessaire n’est pas disponible dans AVPlayer"
            case .decodingFailed: return "AVPlayer ne parvient pas à décoder ce média"
            case .network: return "AVPlayer n’a pas pu charger le média via le réseau"
            case .other: return "AVPlayer n’a pas pu ouvrir ce média"
            }
        }
    }

    public static func native(_ kind: NativeFailure, error: Error?) -> String {
        var codes: [String] = []
        var visited = Set<ObjectIdentifier>()
        var current = error.map { $0 as NSError }
        // Error chains can contain URLs, credentials and even cycles. Only a
        // few numeric codes and our own fixed domain labels are retained.
        while let error = current, codes.count < 3, visited.insert(ObjectIdentifier(error)).inserted {
            let domain: String
            switch error.domain {
            case "AVFoundationErrorDomain": domain = "AVFoundation"
            case NSURLErrorDomain: domain = "Réseau"
            case NSOSStatusErrorDomain: domain = "OSStatus"
            case NSPOSIXErrorDomain: domain = "POSIX"
            default: domain = "Erreur"
            }
            codes.append("\(domain) \(error.code)")
            current = error.userInfo[NSUnderlyingErrorKey] as? NSError
        }
        return kind.message + (codes.isEmpty ? "." : " (\(codes.joined(separator: " ; "))).")
    }
}

/// A report built from an allow-list, not from redacting arbitrary logs. It
/// cannot contain a title, source identifier, URL, header, user or password.
public struct PlaybackReport: Codable, Equatable, Sendable {
    public enum Engine: String, Codable, Sendable { case apple, vlc, browser, unknown }
    public enum State: String, Codable, Sendable { case idle, opening, playing, paused, reconnecting, failed, ended }
    public var formatVersion = 2
    public var engine: Engine = .unknown
    public var state: State = .idle
    public var live = false
    /// When the stream was opened, and for how long.
    public var openedAt: Date?
    public var openSeconds: Int?
    public var firstPictureMS: Int?
    /// Times it was opened again under its viewer's eyes.
    public var reconnects = 0
    /// Cuts of its server taken up without its decoder noticing.
    public var joins: Int?
    /// The player of Apple had begun it, with its sound alone.
    public var appleSoundOnly: Bool?
    /// Times its picture stood still, and for how long in all.
    public var freezes: Int?
    public var frozenMS: Int?
    public var stalls: Int?
    public var width: Int?
    public var height: Int?
    public var observedBitrate: Int?
    public var displayedFrames: Int?
    public var droppedFrames: Int?
    public var videoResyncs: Int?
    public var videoEnhanced: Bool?
    /// Pictures a second of the stream, and refreshes a second of the screen.
    public var frameRate: Double?
    public var screenRate: Int?
    public var positionSeconds: Int?
    public var bufferMS: Int?
    public var hardwareRequested: Bool?
    public init() {}

    /// What a viewer can act upon.
    public enum Finding: String, Sendable {
        /// The picture stopped until the server or the connection went on.
        case waited
        /// The server cut, and nothing of it was seen.
        case cutUnseen
        /// The player of Apple had only the sound: VLC took its place.
        case soundOnly
        /// The device did not show every picture in time.
        case behind
        /// The screen does not refresh at the rate of the stream.
        case uneven

        /// Told for information: nothing was lost, and nothing is to be done.
        public var settled: Bool { self == .cutUnseen || self == .soundOnly }
    }
    public var findings: [Finding] {
        var found: [Finding] = []
        if reconnects > 0 || (freezes ?? 0) > 0 { found.append(.waited) }
        else if (joins ?? 0) > 0 { found.append(.cutUnseen) }
        if appleSoundOnly == true, engine == .vlc { found.append(.soundOnly) }
        // One picture in fifty: fewer are not seen.
        if let droppedFrames, droppedFrames > 0 {
            let lost = Double(droppedFrames)
            let sent = displayedFrames.map { Double($0) + lost }
                ?? (Double(openSeconds ?? 0) * (frameRate ?? 25)).rounded(.towardZero)
            if sent.isFinite, sent >= 500, lost * 50 >= sent { found.append(.behind) }
        }
        // A television takes a few seconds to change its rate.
        if (openSeconds ?? 0) >= 15, let frameRate, let screenRate,
           StreamPolicy.isEven(fps: frameRate, screen: screenRate) == false { found.append(.uneven) }
        return found
    }
    /// Watched for long enough to say something of it.
    public var tells: Bool { firstPictureMS != nil && (openSeconds ?? 0) >= 30 }

    public func json() -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        encoder.dateEncodingStrategy = .iso8601
        return (try? encoder.encode(self)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
    }
}

/// The last streams of this device, without a word on which they were. Once the
/// evening is over, it still tells a server that cuts from a device or a screen
/// that does not follow.
public struct PlaybackJournal: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.playback.journal.v1"
    public static let limit = 8
    /// The latest first.
    public private(set) var reports: [PlaybackReport] = []
    public init() {}

    /// False when there was nothing to keep: a channel passed by says nothing.
    /// A stream told twice, as when the application leaves the front, is kept once.
    @discardableResult public mutating func add(_ report: PlaybackReport) -> Bool {
        guard report.tells else { return false }
        if let opened = report.openedAt, reports.first?.openedAt == opened { reports.removeFirst() }
        reports.insert(report, at: 0)
        if reports.count > Self.limit { reports.removeLast(reports.count - Self.limit) }
        return true
    }
}
