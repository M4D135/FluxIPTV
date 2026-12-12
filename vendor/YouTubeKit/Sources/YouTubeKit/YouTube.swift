// Derived from YouTubeKit 0.4.10 (MIT); see UPSTREAM.json.
// Local extraction of an already-public video for a single native player.
import Foundation

/// The stream the single native player reads. Its address carries signed
/// parameters: nothing logs, stores or returns it beyond the player.
public struct NativeStream: Sendable, Equatable {
    /// The HLS manifest when there is one — AVPlayer reads it alone, sound and
    /// picture together — otherwise the progressive mp4 that carries both.
    public let url: URL
    /// The itag of a progressive mp4; nil for an HLS manifest.
    public let itag: Int?
    /// The height of a progressive mp4 in pixels; for a chosen HLS variant,
    /// its own height; nil otherwise, the player adapting by itself.
    public let resolution: Int?
    public let isHLSManifest: Bool

    init(_ stream: Stream) {
        url = stream.url
        itag = stream.itag.itag
        resolution = stream.videoResolution
        isHLSManifest = false
    }

    init(hlsManifest url: URL, resolution: Int? = nil) {
        self.url = url
        itag = nil
        self.resolution = resolution
        isHLSManifest = true
    }
}

/// The variants of an HLS master playlist, with their height. A media playlist
/// holds none: the player reads it as it is.
enum HLSMaster {
    struct Variant: Equatable {
        let url: URL
        let height: Int
    }

    /// Reads the #EXT-X-STREAM-INF pairs of a master playlist. Every variant
    /// URL must stay on a media host; one that leaves it is not kept.
    static func variants(in text: String, baseURL: URL) -> [Variant] {
        let lines = text.components(separatedBy: .newlines)
        var variants: [Variant] = []
        for (line, next) in zip(lines, lines.dropFirst()) {
            guard line.hasPrefix("#EXT-X-STREAM-INF"), let height = height(line),
                  let url = variantURL(next, against: baseURL) else { continue }
            variants.append(Variant(url: url, height: height))
        }
        return variants
    }

    /// The tallest variant under the cap; nil when none is under it.
    static func capped(_ variants: [Variant], maximumResolution: Int) -> Variant? {
        variants.filter { $0.height <= maximumResolution }.max { $0.height < $1.height }
    }

    private static func height(_ line: String) -> Int? {
        guard let range = line.range(of: "RESOLUTION=") else { return nil }
        var value = String(line[range.upperBound...])
        if value.hasPrefix("\"") {
            guard let end = value.dropFirst().firstIndex(of: "\"") else { return nil }
            value = String(value.dropFirst().prefix(upTo: end))
        } else {
            value = value.prefix { $0 != "," }.description
        }
        let parts = value.split(separator: "x")
        guard parts.count == 2, let height = Int(parts[1]) else { return nil }
        return height
    }

    private static func variantURL(_ line: String, against base: URL) -> URL? {
        let candidate = line.trimmingCharacters(in: .whitespaces)
        guard !candidate.isEmpty, !candidate.hasPrefix("#"),
              let url = NSURL(string: candidate, relativeTo: base) as URL?,
              PublicYouTubePolicy.isMediaURL(url) else { return nil }
        return url
    }
}

public final class YouTube {
    public let videoID: String

    public init(videoID: String) {
        self.videoID = videoID
    }

    /// No OAuth, browser cookies, remote server or age/login override exists in
    /// this subset. Each response must explicitly permit public playback.
    /// `maximumResolution` caps the height read: the policy never goes past
    /// 1080, whatever is asked, and the Apple TV HD of the lot YT (12/12) asks
    /// 720. A master playlist taller than the cap gives way to its tallest
    /// variant under it — still one media playlist, read alone by the player.
    /// Separate sound and picture tracks are never assembled: one address, one
    /// decoder. A stream whose height cannot be kept under the cap is not
    /// played: the fiche falls to its next route.
    public func nativeStream(maximumResolution: Int = 1080) async throws -> NativeStream {
        guard PublicYouTubePolicy.isVideoID(videoID) else { throw PublicYouTubeError.invalidIdentifier }
        try Task.checkCancellation()
        let watchURL = URL(string: "https://www.youtube.com/watch?v=\(videoID)")!
        var request = URLRequest(url: watchURL)
        request.setValue("Mozilla/5.0", forHTTPHeaderField: "User-Agent")
        request.setValue("en-US,en", forHTTPHeaderField: "Accept-Language")
        let data = try await PublicYouTubeHTTP.data(for: request)
        guard let html = String(data: data, encoding: .utf8) else { throw PublicYouTubeError.invalidResponse }
        let watchInfo = try Extraction.getVideoInfo(fromHTML: html)
        try PublicYouTubePolicy.requirePublic(watchInfo, videoID: videoID,
                                             ageRestricted: Extraction.isAgeRestricted(watchHTML: html))
        try Task.checkCancellation()
        if let direct = directURL(watchInfo, maximumResolution: maximumResolution) {
            return try await capped(direct, maximumResolution: maximumResolution)
        }

        let config = try Extraction.extractYtCfg(from: html)
        guard let scriptURL = URL(string: try Extraction.jsURL(html: html)),
              PublicYouTubePolicy.isRequestURL(scriptURL) else { throw PublicYouTubeError.invalidURL }
        let scriptData = try await PublicYouTubeHTTP.data(for: URLRequest(url: scriptURL))
        guard let script = String(data: scriptData, encoding: .utf8) else { throw PublicYouTubeError.invalidResponse }
        let timestamp = Extraction.extractSignatureTimestamp(fromJS: script)
        var infos = [watchInfo]
        // These are normal upstream public clients, not embedded/creator
        // clients. A denied response terminates the attempt immediately.
        for client in [InnerTube.ClientType.visionOS, .tvSamsung, .web] {
            try Task.checkCancellation()
            let info = try await InnerTube(client: client, signatureTimestamp: timestamp, ytcfg: config).player(videoID: videoID)
            if let direct = directURL(info, maximumResolution: maximumResolution) {
                return try await capped(direct, maximumResolution: maximumResolution)
            }
            infos.append(info)
        }

        // Most supported HLS sources avoid this path entirely. The bounded
        // public player script is evaluated locally; no browser is created.
        try Task.checkCancellation()
        for info in infos {
            guard let data = info.streamingData else { continue }
            var formats = Extraction.applyDescrambler(streamData: data)
            // Decode only progressive H.264/AAC candidates, never DASH pairs.
            formats = formats.filter {
                $0.mimeType.hasPrefix("video/mp4") && $0.mimeType.contains("avc1") && $0.mimeType.contains("mp4a")
            }
            guard !formats.isEmpty else { continue }
            try Task.checkCancellation()
            try Extraction.applySignature(streamManifest: &formats, videoInfo: info, js: script)
            try Task.checkCancellation()
            if let native = PublicYouTubePolicy.supportedProgressive(formats, maximumResolution: maximumResolution).first {
                return NativeStream(native)
            }
        }
        throw PublicYouTubeError.unsupported
    }

    private func directURL(_ info: InnerTube.VideoInfo, maximumResolution: Int) -> NativeStream? {
        guard let data = info.streamingData else { return nil }
        // AVPlayer owns the adaptive HLS presentation (one player/decoder).
        if let text = data.hlsManifestUrl, let url = URL(string: text), PublicYouTubePolicy.isMediaURL(url) {
            return NativeStream(hlsManifest: url)
        }
        let formats = (data.formats ?? []).filter { format in
            guard format.signatureCipher == nil, let text = format.url,
                  let components = URLComponents(string: text) else { return false }
            return !(components.queryItems ?? []).contains(where: { $0.name == "n" })
        }
        return PublicYouTubePolicy.supportedProgressive(formats, maximumResolution: maximumResolution).first.map(NativeStream.init)
    }

    /// Keeps an HLS manifest under the height asked: read once, small, without
    /// cookies; when every variant is already under the cap the master itself
    /// is the choice, otherwise its tallest variant under the cap. A manifest
    /// that cannot be read, or that holds nothing under the cap, is not played.
    private func capped(_ stream: NativeStream, maximumResolution: Int) async throws -> NativeStream {
        guard stream.isHLSManifest else { return stream }
        let cap = min(maximumResolution, 1080)
        let text: String
        do {
            text = String(decoding: try await PublicYouTubeHTTP.mediaText(for: stream.url), as: UTF8.self)
        } catch {
            throw PublicYouTubeError.network
        }
        guard text.contains("#EXTM3U") else { throw PublicYouTubeError.invalidResponse }
        let variants = HLSMaster.variants(in: text, baseURL: stream.url)
        guard !variants.isEmpty else { return stream }
        // Every variant already under the cap: the master itself is the choice.
        guard !variants.allSatisfy({ $0.height <= cap }) else { return stream }
        guard let choice = HLSMaster.capped(variants, maximumResolution: cap) else { throw PublicYouTubeError.unsupported }
        return NativeStream(hlsManifest: choice.url, resolution: choice.height)
    }
}