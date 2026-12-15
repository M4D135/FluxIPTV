import Foundation

/// Only HTTP(S) media URLs supplied by the user's playlist or Xtream service.
/// No URLs or credentials are persisted by the player.
public enum PlaybackEngine: String, CaseIterable, Sendable {
    case native, vlc
    public var title: String { self == .native ? "Apple AVPlayer" : "VLC" }
}

public struct PlaybackAttempt: Equatable, Sendable {
    public let url: URL
    public let engine: PlaybackEngine
}

/// Labels deliberately contain no part of an authenticated address.
public struct PlaybackVariant: Identifiable, Equatable, Sendable {
    public let id: Int
    public let title: String
}

public enum PlaybackPlan {
    /// Share one bounded candidate list between playback and an explicit hand-off.
    /// Four: a film may have two files and two addresses, those of its list
    /// and those of its detail, and the last of them be the one that opens.
    public static func candidateURLs(_ urls: [URL]) -> [URL] {
        var seen = Set<URL>()
        return Array(urls.filter { url in
            (try? IPTVURL.validated(url.absoluteString)) != nil && seen.insert(url).inserted
        }.prefix(4))
    }

    public static func variants(urls: [URL]) -> [PlaybackVariant] {
        candidateURLs(urls).enumerated().map { index, url in
            PlaybackVariant(id: index, title: variantTitle(url: url, index: index))
        }
    }

    public static func variantTitle(url: URL, index: Int) -> String {
        // Never echo arbitrary extensions: a provider can put credentials or
        // tokens in any URL component, including the last path component.
        let format: String
        let fileExtension = url.pathExtension.lowercased()
        switch fileExtension {
        case "m3u8": format = "HLS"
        case "mp4", "m4v", "mov", "mkv", "avi", "ts", "m2ts", "webm",
             "flv", "wmv", "mpg", "mpeg", "vob", "ac3", "mp3", "aac",
             "m4a", "ogg", "wav", "flac":
            format = fileExtension.uppercased()
        default: format = "format non indiqué"
        }
        return "Adresse \(index + 1) · \(format)"
    }

    /// Keep native HLS for live TV; prefer VLC for known non-native containers.
    /// `preferred` is an order for this playback — a retry asked with one
    /// engine, the recovery after an unclean VLC session: that engine alone.
    /// `chosen` is the engine of Réglages › Vidéo: it opens each address
    /// first, and the other one takes over when it fails. A choice of player
    /// never leaves a title closed: « Apple AVPlayer », tried alone, read no
    /// MKV at all (« plus de serie, marche plus », David, 10/12).
    public static func attempts(urls: [URL], preferred: PlaybackEngine? = nil, chosen: PlaybackEngine? = nil) -> [PlaybackAttempt] {
        candidateURLs(urls).flatMap { url -> [PlaybackAttempt] in
            let ext = url.pathExtension.lowercased()
            let engines: [PlaybackEngine]
            if let preferred { engines = [preferred] }
            else if let chosen { engines = [chosen, chosen == .native ? .vlc : .native] }
            else if ["mkv", "avi", "ts", "m2ts", "webm", "flv", "wmv", "mpg", "mpeg", "vob", "ac3"].contains(ext) { engines = [.vlc, .native] }
            else { engines = [.native, .vlc] }
            return engines.map { PlaybackAttempt(url: url, engine: $0) }
        }
    }

    /// Prefer the latest movie detail, then the catalogue entry and its supplied alternatives.
    /// `older`: the list was read after that detail, which the device may have kept for weeks. It
    /// then goes first, where it names the file.
    public static func urls(server: URL, username: String, password: String, item: IPTVItem, liveExtension: String, titleInfo: IPTVTitleInfo? = nil,
                            older: Bool = false) -> [URL] {
        guard !item.isSeriesCollection else { return [] }
        var candidates: [URL] = [], told: [URL] = []
        if item.kind == .movie, let info = titleInfo {
            if let ext = info.playbackExtension, let updated = XtreamClient.streamURL(
                server: server, username: username, password: password, item: item, movieExtension: ext
            ) { told.append(updated) }
            if let direct = info.directMediaURL { told.append(direct) }
        }
        let listGoesFirst = older && (item.fileExtension != nil || item.directURL != nil)
        if !listGoesFirst { candidates = told }
        let standard = XtreamClient.streamURL(server: server, username: username, password: password, item: item, liveExtension: liveExtension)
        let direct = item.directURL.flatMap { (try? IPTVURL.validated($0.absoluteString)) != nil ? $0 : nil }
        // A list that gives an address and names no file: that of its number is a guess.
        let own = listGoesFirst && item.fileExtension == nil ? [direct, standard] : [standard, direct]
        candidates += own.compactMap { $0 }
        if listGoesFirst { candidates += told }
        if item.kind == .live, let alternate = XtreamClient.streamURL(
            server: server, username: username, password: password, item: item,
            liveExtension: liveExtension == "ts" ? "m3u8" : "ts"
        ) {
            candidates.append(alternate)
        }
        if item.kind != .live, item.fileExtension == nil, titleInfo?.playbackExtension == nil, let standard,
           standard.pathExtension.lowercased() == "mp4", item.xtreamStreamID != nil {
            candidates.append(standard.deletingPathExtension().appendingPathExtension("mkv"))
        }
        var seen = Set<URL>()
        return candidates.filter { seen.insert($0).inserted }
    }
}
