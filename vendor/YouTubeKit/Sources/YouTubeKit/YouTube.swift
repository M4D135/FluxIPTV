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
    /// The height of a progressive mp4 in pixels; nil for an HLS manifest,
    /// the player adapting by itself.
    public let resolution: Int?
    public let isHLSManifest: Bool

    init(_ stream: Stream) {
        url = stream.url
        itag = stream.itag.itag
        resolution = stream.videoResolution
        isHLSManifest = false
    }

    init(hlsManifest url: URL) {
        self.url = url
        itag = nil
        resolution = nil
        isHLSManifest = true
    }
}

public final class YouTube {
    public let videoID: String

    public init(videoID: String) {
        self.videoID = videoID
    }

    /// No OAuth, browser cookies, remote server or age/login override exists in
    /// this subset. Each response must explicitly permit public playback.
    /// `maximumResolution` caps the height of a progressive mp4: the policy
    /// never goes past 1080, whatever is asked, and the Apple TV HD of the lot
    /// YT (12/12) asks 720. An HLS manifest is always given whole: its video
    /// variants carry no sound — the sound is an audio rendition the master
    /// names (#EXT-X-MEDIA) — so a variant read alone is silent and AVPlayer
    /// never starts it (measured by Claude on the Mac, 12/12: every segment
    /// downloaded, the clock held at zero); the master plays at once, and
    /// AVPlayer keeps only the variants the device decodes. The player still
    /// assembles nothing: one address, one AVPlayer.
    public func nativeStream(maximumResolution: Int = 1080) async throws -> NativeStream {
        guard PublicYouTubePolicy.isVideoID(videoID) else { throw PublicYouTubeError.invalidIdentifier }
        try Task.checkCancellation()
        let watchURL = URL(string: "https://www.youtube.com/watch?v=\(videoID)")!
        var request = URLRequest(url: watchURL)
        request.setValue("Mozilla/5.0", forHTTPHeaderField: "User-Agent")
        request.setValue("en-US,en", forHTTPHeaderField: "Accept-Language")
        let http = PublicYouTubeHTTP()
        defer { http.close() }
        let data = try await http.data(for: request)
        guard let html = String(data: data, encoding: .utf8) else { throw PublicYouTubeError.invalidResponse }
        let watchInfo = try Extraction.getVideoInfo(fromHTML: html)
        try PublicYouTubePolicy.requirePublic(watchInfo, videoID: videoID,
                                             ageRestricted: Extraction.isAgeRestricted(watchHTML: html))
        try Task.checkCancellation()
        if let direct = directURL(watchInfo, maximumResolution: maximumResolution) { return direct }

        let config = try Extraction.extractYtCfg(from: html)
        guard let scriptURL = URL(string: try Extraction.jsURL(html: html)),
              PublicYouTubePolicy.isRequestURL(scriptURL) else { throw PublicYouTubeError.invalidURL }
        func playerScript() async throws -> String {
            let data = try await http.data(for: URLRequest(url: scriptURL))
            guard let script = String(data: data, encoding: .utf8) else { throw PublicYouTubeError.invalidResponse }
            return script
        }
        // The page says the timestamp of its script. The script, over two
        // megabytes to fetch and to read, only serves the addresses that it
        // unlocks: an HLS source plays without it.
        var script: String?
        var timestamp = Extraction.extractSignatureTimestamp(fromHTML: html)
        if timestamp == nil {
            let fetched = try await playerScript()
            script = fetched
            timestamp = Extraction.extractSignatureTimestamp(fromJS: fetched)
        }
        var infos = [watchInfo]
        // These are normal upstream public clients, not embedded/creator
        // clients. A denied response terminates the attempt immediately.
        for client in [InnerTube.ClientType.visionOS, .tvSamsung, .web] {
            try Task.checkCancellation()
            let info = try await InnerTube(client: client, signatureTimestamp: timestamp, ytcfg: config, http: http).player(videoID: videoID)
            if let direct = directURL(info, maximumResolution: maximumResolution) { return direct }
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
            let unlocking = if let script { script } else { try await playerScript() }
            script = unlocking
            try Extraction.applySignature(streamManifest: &formats, videoInfo: info, js: unlocking)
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
}
