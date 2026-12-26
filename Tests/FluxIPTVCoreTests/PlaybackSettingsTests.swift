import XCTest
@testable import FluxIPTVCore
final class PlaybackSettingsTests: XCTestCase {
    func testEnhancementIsOptionalAndLimitedToSmallSDRMovies() throws {
        var settings = PlaybackSettings()
        let legacy = try JSONEncoder().encode(settings)
        XCTAssertFalse(try JSONDecoder().decode(PlaybackSettings.self, from: legacy).enhanceVideo)
        settings.enhanceVideo = true
        let saved = try JSONEncoder().encode(settings)
        XCTAssertTrue(try JSONDecoder().decode(PlaybackSettings.self, from: saved).enhanceVideo)
        settings.enhanceVideo = false
        XCTAssertEqual(settings, PlaybackSettings())
        func scale(_ w: Double, _ h: Double, _ fps: Double = 25, sdr: Bool = true, device: FluxDeviceClass = .appleTVHD) -> Double? {
            StreamPolicy.enhancementScale(width: w, height: h, fps: fps, standardRange: sdr, device: device)
        }
        XCTAssertEqual(scale(768, 576), 1.25)
        XCTAssertEqual(scale(320, 180), 2)
        XCTAssertEqual(scale(1280, 720, device: .appleTV4KFirst), 1.5)
        XCTAssertNil(scale(1280, 720))
        XCTAssertNil(scale(1920, 1080, device: .appleTV4K))
        XCTAssertNil(scale(768, 576, 50))
        XCTAssertNil(scale(768, 576, 0))
        XCTAssertNil(scale(768, 576, sdr: false))
    }
    func testProfilesAndOptions() {
        XCTAssertEqual(PlaybackSettings.Profile.fast.settings.cacheMS, 700)
        XCTAssertEqual(PlaybackSettings.Profile.stable.settings.nativeBufferSeconds, 5)
        var s = PlaybackSettings(); s.hardware = false; s.bitrateMbps = 8
        XCTAssertTrue(s.vlcOptions.contains(":avcodec-hw=none")); XCTAssertEqual(s.nativePeakBitrate, 8_000_000)
    }
    func testClampingAndPersistence() throws {
        var s = PlaybackSettings(); s.cacheMS = -1; s.retries = 200; s.skipSeconds = 999
        XCTAssertEqual(s.normalized.cacheMS, 250); XCTAssertEqual(s.normalized.retries, 5); XCTAssertEqual(s.normalized.skipSeconds, 120)
        XCTAssertEqual(try JSONDecoder().decode(PlaybackSettings.self, from: JSONEncoder().encode(s)), s)
    }
    func testLiveBufferDefaultsOlderPreferencesAndOnlyPersistsUnlimitedOrFifteenMinutes() throws {
        var settings = PlaybackSettings()
        settings.skipSeconds = 60
        settings.hardware = false
        let decoder = JSONDecoder(), encoder = JSONEncoder()
        let oldData = try encoder.encode(settings)
        let oldObject = try XCTUnwrap(JSONSerialization.jsonObject(with: oldData) as? [String: Any])
        XCTAssertNil(oldObject["savedLiveBufferMinutes"])
        let restored = try decoder.decode(PlaybackSettings.self, from: oldData)
        XCTAssertEqual(restored.liveBufferMinutes, 15)
        XCTAssertEqual(restored.skipSeconds, 60)
        XCTAssertFalse(restored.hardware)
        for minutes in [0, 15] {
            settings.liveBufferMinutes = minutes
            XCTAssertEqual(try decoder.decode(PlaybackSettings.self, from: encoder.encode(settings)).liveBufferMinutes, minutes)
        }
        for value in [-1, 30, 60, 180] {
            var legacy = oldObject
            legacy["savedLiveBufferMinutes"] = value
            let data = try JSONSerialization.data(withJSONObject: legacy)
            XCTAssertEqual(try decoder.decode(PlaybackSettings.self, from: data).liveBufferMinutes, 15)
            settings.liveBufferMinutes = value
            XCTAssertEqual(settings.liveBufferMinutes, 15)
        }
    }
    func testReconnectOnlyLiveAndBounded() {
        var s = PlaybackSettings(); XCTAssertTrue(s.canReconnect(isLive: true, attempt: 0)); XCTAssertFalse(s.canReconnect(isLive: true, attempt: 2)); XCTAssertFalse(s.canReconnect(isLive: false, attempt: 0)); s.reconnectLive = false; XCTAssertFalse(s.canReconnect(isLive: true, attempt: 0))
    }
}
