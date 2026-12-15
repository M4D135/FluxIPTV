import XCTest
@testable import FluxIPTVCore

final class RemoteKeyMappingTests: XCTestCase {
    private func defaults() -> UserDefaults { UserDefaults(suiteName: isolatedPreferences())! }
    func testTVPlayPauseShortAndHeldActionsRespectRemapping() {
        let physical = RemoteKeyStroke("remote.playPause")
        for profile in [RemoteKeyProfile.appleClickpad, .appleTouch, .multimedia] {
            var keys = RemoteKeyPreferences(profile: profile)
            XCTAssertTrue(keys.nativeTVPlayPause)
            XCTAssertEqual(keys.tvShortcut(for: .zones), physical)
            XCTAssertNil(keys.tvShortcut(for: .pointer))
            XCTAssertEqual(keys.assign(.init("key.f4"), to: .pointer, on: .tvOS), .assigned)
            XCTAssertTrue(keys.nativeTVPlayPause)
            XCTAssertEqual(keys.assign(.init("key.f5"), to: .zones, on: .tvOS), .assigned)
            XCTAssertEqual(keys.tvShortcut(for: .zones)?.code, "key.f5")
            XCTAssertEqual(keys.assign(physical, to: .select, on: .tvOS, replacingConflict: true), .assigned)
            XCTAssertFalse(keys.nativeTVPlayPause)
            XCTAssertNil(keys.tvShortcut(for: .playPause))
            XCTAssertEqual(keys.tvShortcut(for: .select), physical)
            keys.resetActiveProfile()
            XCTAssertTrue(keys.nativeTVPlayPause)
        }
    }

    func testStableProfilesHaveUniqueBindingsAndBasicRemoteRequiresNoPlayKey() {
        XCTAssertEqual(RemoteKeyProfile.allCases.map(\.rawValue), ["apple-touch", "apple-clickpad", "android-basic", "multimedia", "keyboard"])
        for profile in RemoteKeyProfile.allCases {
            let map = RemoteKeyPreferences.preset(profile)
            XCTAssertEqual(Set(map.values).count, map.count)
            XCTAssertTrue([RemoteKeyAction.up, .down, .left, .right, .select, .back].allSatisfy { map[$0] != nil })
        }
        XCTAssertNil(RemoteKeyPreferences.preset(.androidBasic)[.playPause])
        XCTAssertEqual(RemoteKeyPreferences(profile: .keyboard).resolution(for: .init("key.f3"), on: .macOS), .action(.movies))
    }
    func testLearnedMoviesKeyRunsAndRoundTripsAcrossRestartWithoutReadingSourceData() throws {
        let storage = defaults()
        storage.set("unchanged-fixture", forKey: "playlist-fixture")
        var first = RemoteKeyPreferences(profile: .keyboard)
        let movies = RemoteKeyStroke.keyboard(character: "m")
        XCTAssertEqual(first.assign(movies, to: .movies, on: .macOS), .assigned)
        XCTAssertEqual(first.resolution(for: movies, on: .macOS), .action(.movies))
        XCTAssertEqual(first.resolution(for: .init("key.f3"), on: .macOS), .suppressed)
        try first.save(to: storage)
        let reopened = RemoteKeyPreferences.load(from: storage, fallback: .appleClickpad)
        XCTAssertEqual(reopened, first)
        XCTAssertEqual(reopened.resolution(for: movies, on: .macOS), .action(.movies))
        XCTAssertEqual(storage.string(forKey: "playlist-fixture"), "unchanged-fixture")
    }
    func testConflictRequiresExplicitConsentThenSwapsInsteadOfDoubleDispatch() {
        var keys = RemoteKeyPreferences(profile: .keyboard)
        let old = keys
        XCTAssertEqual(keys.assign(.init("key.arrowRight"), to: .left, on: .macOS), .conflict(.right))
        XCTAssertEqual(keys, old, "Conflict detection never mutates the live mapping")
        XCTAssertEqual(keys.assign(.init("key.arrowRight"), to: .left, on: .macOS, swappingConflict: true), .assigned)
        XCTAssertEqual(keys.resolution(for: .init("key.arrowRight"), on: .macOS), .action(.left))
        XCTAssertEqual(keys.resolution(for: .init("key.arrowLeft"), on: .macOS), .action(.right))
        XCTAssertEqual(Set(keys.bindings().values).count, keys.bindings().count)
    }
    func testReplaceConflictUnbindsPreviousActionAndResetOnlyTouchesSelectedProfile() throws {
        var keys = RemoteKeyPreferences(profile: .appleTouch)
        let extra = RemoteKeyStroke("remote.pageUp")
        XCTAssertEqual(keys.assign(extra, to: .movies, on: .tvOS), .assigned)
        keys.activeProfile = .appleClickpad
        XCTAssertEqual(keys.assign(.init("remote.right"), to: .movies, on: .tvOS, replacingConflict: true), .assigned)
        XCTAssertNil(keys.bindings()[.right])
        XCTAssertEqual(keys.resolution(for: .init("remote.right"), on: .tvOS), .action(.movies))
        keys.resetActiveProfile()
        XCTAssertEqual(keys.resolution(for: .init("remote.right"), on: .tvOS), .native)
        keys.activeProfile = .appleTouch
        XCTAssertEqual(keys.resolution(for: extra, on: .tvOS), .action(.movies))
        let storage = defaults(); try keys.save(to: storage)
        XCTAssertEqual(RemoteKeyPreferences.load(from: storage, fallback: .keyboard).activeProfile, .appleTouch)
    }
    func testTextSystemShortcutsAndUnassignedKeysKeepTheirNativeMeaning() {
        var keys = RemoteKeyPreferences(profile: .keyboard)
        let letter = RemoteKeyStroke.keyboard(character: "m")
        _ = keys.assign(letter, to: .movies, on: .macOS)
        XCTAssertEqual(keys.resolution(for: letter, on: .macOS, editingText: true), .native)
        XCTAssertEqual(keys.resolution(for: .keyboard(character: "q", systemModifier: true), on: .macOS), .native)
        XCTAssertEqual(keys.resolution(for: .keyboard(character: "x"), on: .macOS), .native)
        XCTAssertEqual(keys.resolution(for: .init("key.arrowDown"), on: .macOS), .native)
        XCTAssertEqual(keys.resolution(for: .init("remote.select"), on: .tvOS), .native)
        XCTAssertEqual(keys.assign(.keyboard(character: "q", systemModifier: true), to: .movies, on: .macOS), .reserved)
    }
    func testBackAndEscapeCannotBeLostEvenWhenRebindingTheBackAction() {
        for profile in RemoteKeyProfile.allCases {
            var keys = RemoteKeyPreferences(profile: profile)
            XCTAssertEqual(keys.assign(.init("remote.menu"), to: .movies, on: .tvOS), .reserved)
            XCTAssertEqual(keys.assign(.init("key.escape"), to: .left, on: .macOS), .reserved)
            _ = keys.assign(.keyboard(character: "b"), to: .back, on: .macOS)
            XCTAssertEqual(keys.resolution(for: .init("remote.menu"), on: .tvOS), .native)
            XCTAssertEqual(keys.resolution(for: .init("key.escape"), on: .macOS), .native)
        }
    }
    func testOnlySupportedFunctionsCanBeOfferedOrAssigned() {
        XCTAssertTrue(RemoteKeyAction.available(on: .tvOS).contains(.pointer))
        XCTAssertFalse(RemoteKeyAction.available(on: .macOS).contains(.pointer))
        var keys = RemoteKeyPreferences()
        XCTAssertEqual(keys.assign(.init("key.f9"), to: .pointer, on: .macOS), .unavailable)
        XCTAssertEqual(keys.assign(.init("key.f9"), to: .pointer, on: .tvOS), .assigned)
        XCTAssertEqual(keys.resolution(for: .init("key.f9"), on: .macOS), .native)
    }
    func testCaptureReceivesRealCanonicalKeyAndStopsAfterOnePress() {
        var capture = RemoteKeyCapture()
        capture.begin(.movies, at: 100)
        XCTAssertTrue(capture.receive(.init("remote.pageUp"), at: 101))
        XCTAssertEqual(capture.action, .movies)
        XCTAssertEqual(capture.detected, .init("remote.pageUp"))
        XCTAssertFalse(capture.waiting)
        XCTAssertFalse(capture.receive(.init("remote.pageDown"), at: 102))
    }
    func testCaptureEscapeCancelAndExactTimeoutNeverSaveLateKeys() {
        var capture = RemoteKeyCapture()
        capture.begin(.left, at: 100)
        XCTAssertFalse(capture.receive(.init("remote.menu"), at: 101))
        XCTAssertNil(capture.action)
        capture.begin(.left, at: 200)
        XCTAssertFalse(capture.expire(at: 211.9))
        XCTAssertFalse(capture.receive(.init("remote.right"), at: 212))
        XCTAssertNil(capture.detected)
        capture.begin(nil, at: 300)
        XCTAssertTrue(capture.expire(at: 312))
        XCTAssertFalse(capture.waiting)
    }
    func testInvalidPersistedDataFallsBackWithoutDeletingTheSavedValue() {
        let storage = defaults()
        let bad = Data("not-json".utf8)
        storage.set(bad, forKey: RemoteKeyPreferences.storageKey)
        XCTAssertEqual(RemoteKeyPreferences.load(from: storage, fallback: .appleTouch).activeProfile, .appleTouch)
        XCTAssertEqual(storage.data(forKey: RemoteKeyPreferences.storageKey), bad)
    }
    func testLogicalKeyboardNormalizationHandlesArrowReturnShiftAndFunctionKeys() {
        XCTAssertEqual(RemoteKeyStroke.keyboard(character: "\u{f703}"), .init("key.arrowRight"))
        XCTAssertEqual(RemoteKeyStroke.keyboard(character: "\r"), .init("key.enter"))
        XCTAssertEqual(RemoteKeyStroke.keyboard(character: "\u{f706}"), .init("key.f3"))
        XCTAssertEqual(RemoteKeyStroke.keyboard(character: "M", shift: true), .init("key.character.m", shift: true))
        XCTAssertEqual(RemoteKeyStroke.keyboard(character: "\u{1b}").isCancellation, true)
        XCTAssertFalse(RemoteKeyStroke.keyboard(character: "").isValid)
    }
    func testMediaConsumerEventsDecodeOnlyDeliveredTransportKeys() {
        let down = RemoteMediaKeyEvent(subtype: 8, data: (16 << 16) | (0x0a << 8))
        XCTAssertEqual(down?.stroke, .init("key.playPause"))
        XCTAssertEqual(down?.isDown, true)
        XCTAssertEqual(down?.isRepeat, false)
        let up = RemoteMediaKeyEvent(subtype: 8, data: (17 << 16) | (0x0b << 8))
        XCTAssertEqual(up?.stroke, .init("key.mediaNext"))
        XCTAssertEqual(up?.isDown, false)
        XCTAssertEqual(RemoteMediaKeyEvent(subtype: 8, data: (20 << 16) | (0x0a << 8) | 1)?.isRepeat, true)
        // Volume, brightness, power and invalid packets always pass to macOS.
        for reserved in [0, 1, 2, 3, 7, 8, 10, 21, 22] {
            XCTAssertNil(RemoteMediaKeyEvent(subtype: 8, data: (reserved << 16) | (0x0a << 8)))
        }
        XCTAssertNil(RemoteMediaKeyEvent(subtype: 7, data: (16 << 16) | (0x0a << 8)))
        XCTAssertNil(RemoteMediaKeyEvent(subtype: 8, data: 16 << 16))
    }

    func testUnavailableSystemCombinationDoesNotEndCaptureEarly() {
        var capture = RemoteKeyCapture()
        capture.begin(.movies, at: 10)
        XCTAssertFalse(capture.receive(.keyboard(character: "q", systemModifier: true), at: 11))
        XCTAssertTrue(capture.waiting)
        XCTAssertTrue(capture.receive(.keyboard(character: "m"), at: 12))
        XCTAssertEqual(capture.action, .movies)
        XCTAssertFalse(capture.receive(.keyboard(character: "m"), at: 13))
        XCTAssertEqual(capture.detected, .keyboard(character: "m"), "An extra event cannot erase the detected key")
    }

}
