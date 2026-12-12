import Foundation
@preconcurrency import AVFoundation
import YouTubeKit

/// Compiles the production TV resolver on macOS. Public trailer IDs are
/// nonsensitive fixtures; signed media URLs and raw service errors are omitted.
@main struct NativeYouTubeSmoke {
    private enum ProbeError: Error { case fixture, timeout, assetNotPlayable, protectedAsset, missingTracks }
    private struct Readiness: Sendable { let videoTracks: Int; let audioTracks: Int; let height: Int }

    static func main() async throws {
        try fixtures()
        emit(["stage": "fixtures", "result": "passed"])
        guard CommandLine.arguments.contains("--live") else {
            emit(["stage": "live", "result": "not_requested", "playback_verified": false])
            return
        }
        // Marvel Entertainment: Avengers Endgame official trailer (2019).
        // Warner Bros. Pictures: Interstellar official trailer (2014).
        let publicTrailers = [("TcMBFSGVi1c", "Avengers Endgame"), ("zSWdZVtXT7E", "Interstellar")]
        var successes = 0
        for (id, title) in publicTrailers {
            guard let trailer = YouTubeTrailer(videoID: id) else { throw ProbeError.fixture }
            do {
                let url = try await NativeYouTubeTrailerResolver.resolve(trailer)
                let readiness = try await play(url)
                successes += 1
                emit(["stage": "live", "video_id": id, "title": title, "result": "played",
                      "video_tracks": readiness.videoTracks, "audio_tracks": readiness.audioTracks,
                      "height": readiness.height, "playback_verified": true])
            } catch let error as NativeYouTubeTrailerResolver.Failure {
                emit(["stage": "live", "video_id": id, "title": title, "result": "unavailable",
                      "category": error.rawValue, "playback_verified": false])
            } catch {
                emit(["stage": "live", "video_id": id, "title": title, "result": "asset_not_ready",
                      "category": error is ProbeError ? String(describing: error) : "native_asset_error", "playback_verified": false])
            }
        }
        // Service availability is evidence, not a deterministic CI gate.
        emit(["stage": "live_summary", "played": successes, "attempted": publicTrailers.count,
              "playback_verified": successes == publicTrailers.count])
    }

    private static func fixtures() throws {
        let id = "TcMBFSGVi1c"
        guard PublicYouTubePolicy.isMediaURL(URL(string: "https://r1.googlevideo.com/videoplayback")!),
              !PublicYouTubePolicy.isMediaURL(URL(string: "https://googlevideo.com.evil.test/video")!),
              !PublicYouTubePolicy.isMediaURL(URL(string: "https://user:pass@r1.googlevideo.com/video")!) else { throw ProbeError.fixture }
        for status in ["LOGIN_REQUIRED", "UNPLAYABLE", "AGE_CHECK_REQUIRED", "ERROR"] {
            let data = try JSONSerialization.data(withJSONObject: ["playabilityStatus": ["status": status]])
            do { try PublicYouTubePolicy.validatePlayerResponse(data, videoID: id); throw ProbeError.fixture }
            catch is PublicYouTubeError {}
        }
        let protected: [String: Any] = ["playabilityStatus": ["status": "OK"],
            "videoDetails": ["videoId": id, "thumbnail": ["thumbnails": []]],
            "streamingData": ["licenseInfos": [["drmFamily": "WIDEVINE"]]]]
        let protectedData = try JSONSerialization.data(withJSONObject: protected)
        do { try PublicYouTubePolicy.validatePlayerResponse(protectedData, videoID: id); throw ProbeError.fixture }
        catch PublicYouTubeError.protectedContent {}
    }

    /// Plays the address for real, muted (Claude, 12/12). An AVURLAsset of HLS
    /// lists no track, and the HLS manifest of YouTube carries its sound in a
    /// rendition apart: only a player whose clock advances, with a picture and
    /// a sound among its tracks, proves the trailer.
    @MainActor private static func play(_ url: URL) async throws -> Readiness {
        let item = AVPlayerItem(url: url)
        let player = AVPlayer(playerItem: item)
        player.volume = 0
        player.play()
        defer { player.pause(); player.replaceCurrentItem(with: nil) }
        let started = Date()
        while Date().timeIntervalSince(started) < 12 {
            try await Task.sleep(nanoseconds: 250_000_000)
            if item.status == .failed { throw ProbeError.assetNotPlayable }
            guard item.currentTime().seconds > 1 else { continue }
            let kinds = item.tracks.compactMap { $0.assetTrack?.mediaType }
            let video = kinds.filter { $0 == .video }.count, audio = kinds.filter { $0 == .audio }.count
            guard video > 0, audio > 0 else { throw ProbeError.missingTracks }
            return Readiness(videoTracks: video, audioTracks: audio, height: Int(item.presentationSize.height))
        }
        throw ProbeError.timeout
    }

    private static func emit(_ object: [String: Any]) {
        if let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]),
           let text = String(data: data, encoding: .utf8) { print(text) }
    }
}
