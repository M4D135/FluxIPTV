import XCTest
@testable import FluxIPTVCore

final class PlaybackPlanTests: XCTestCase {
    private func url(_ path: String) -> URL { URL(string: "https://example.invalid/\(path)")! }
    func testHLSAndMKVUseDifferentPreferredEngines() {
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("live.m3u8")]).map(\.engine), [.native, .vlc])
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("episode.mkv")]).map(\.engine), [.vlc, .native])
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("movie.mp4")], preferred: .vlc).map(\.engine), [.vlc])
    }
    /// « plus de serie, marche plus » (David, 10/12) : with « Apple AVPlayer »
    /// chosen in Réglages › Vidéo, an episode in MKV was tried with that
    /// player alone and never opened. The chosen engine opens first and the
    /// other one takes over; an engine ordered for one playback stays alone.
    func testTheChosenEngineOpensFirstAndTheOtherTakesOver() {
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("episode.mkv")], chosen: .native).map(\.engine), [.native, .vlc])
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("movie.mp4")], chosen: .vlc).map(\.engine), [.vlc, .native])
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("a.mkv"), url("b.mp4")], chosen: .native),
                       [PlaybackAttempt(url: url("a.mkv"), engine: .native), PlaybackAttempt(url: url("a.mkv"), engine: .vlc),
                        PlaybackAttempt(url: url("b.mp4"), engine: .native), PlaybackAttempt(url: url("b.mp4"), engine: .vlc)])
        // A retry asked with one engine, the recovery after an unclean VLC session: that engine alone.
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("episode.mkv")], preferred: .native, chosen: .vlc).map(\.engine), [.native])
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("episode.mkv")], preferred: .vlc, chosen: .native).map(\.engine), [.vlc])
        // Nothing chosen: the container decides, as before.
        XCTAssertEqual(PlaybackPlan.attempts(urls: [url("episode.mkv")]).map(\.engine), [.vlc, .native])
        // A channel ordered with one engine keeps it; its opening has its own plan (`LiveOpeningTests`).
        XCTAssertEqual(Set(PlaybackPlan.liveAttempts(urls: [url("7.m3u8"), url("7.ts")], preferred: .native).map(\.engine)), [.native])
    }
    func testDeduplicationAndNoUnsupportedURLs() {
        let stream = url("episode.mkv")
        XCTAssertEqual(PlaybackPlan.attempts(urls: [stream, stream, URL(fileURLWithPath: "/tmp/movie.mkv")]).count, 2)
    }
    func testLiveXtreamTriesBothFormatsAfterTheProviderAddress() {
        let direct = url("provider/custom")
        let channel = IPTVItem(id: "ch", sourceID: UUID(), name: "TV", group: "Test",
                               logoURL: nil, kind: .live, directURL: direct, xtreamStreamID: "18", fileExtension: nil)
        for (first, second) in [("m3u8", "ts"), ("ts", "m3u8")] {
            let urls = PlaybackPlan.urls(server: url("api"), username: "u", password: "p", item: channel, liveExtension: first)
            XCTAssertEqual(urls, [url("api/live/u/p/18." + first), direct, url("api/live/u/p/18." + second)])
        }
    }

    func testXtreamEpisodeFallbackAndDirectSource() {
        let direct = url("provider/episode.mkv")
        let episode = IPTVItem(id: "e", sourceID: UUID(), name: "Episode", group: "S1", logoURL: nil, kind: .series, directURL: direct, xtreamStreamID: "456", fileExtension: nil)
        let urls = PlaybackPlan.urls(server: url(""), username: "u", password: "p", item: episode, liveExtension: "m3u8")
        XCTAssertEqual(urls.map(\.path), ["/series/u/p/456.mp4", "/provider/episode.mkv", "/series/u/p/456.mkv"])
    }

    func testExternalVariantsUseTheSameValidatedCandidatesAsNativePlayback() {
        let primary = url("episode.mp4"), direct = url("direct.mkv"), fallback = url("fallback.mkv")
        let supplied = [URL(fileURLWithPath: "/tmp/movie.mkv"), primary, primary,
                        URL(string: "https://user:password@example.invalid/movie.mp4")!,
                        direct, fallback, url("unused.mov")]
        let candidates = PlaybackPlan.candidateURLs(supplied)
        let variants = PlaybackPlan.variants(urls: supplied)
        XCTAssertEqual(candidates, [primary, direct, fallback])
        XCTAssertEqual(PlaybackPlan.attempts(urls: supplied, preferred: .native).map(\.url), candidates)
        XCTAssertEqual(variants.map(\.id), [0, 1, 2])
        XCTAssertEqual(variants.map(\.title), ["Adresse 1 · MP4", "Adresse 2 · MKV", "Adresse 3 · MKV"])
        XCTAssertEqual(candidates[variants[1].id], direct)
    }

    func testVariantLabelsNeverExposeArbitraryURLComponents() {
        let sensitive = URL(string: "https://private-token.example/username/password/video.secret?token=private-token")!
        XCTAssertEqual(PlaybackPlan.variantTitle(url: sensitive, index: 0), "Adresse 1 · format non indiqué")
        let known = URL(string: "https://private-token.example/username/password/video.MKV?token=private-token")!
        XCTAssertEqual(PlaybackPlan.variantTitle(url: known, index: 1), "Adresse 2 · MKV")
        XCTAssertEqual(PlaybackPlan.variantTitle(url: url("live.m3u8"), index: 2), "Adresse 3 · HLS")
    }
}
