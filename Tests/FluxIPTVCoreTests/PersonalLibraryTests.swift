import Foundation
import XCTest
@testable import FluxIPTVCore

final class PersonalLibraryTests: XCTestCase {
    func testChildProfileDeniesUnknownContentsAndInheritsOnlyItsAllowedSeries() {
        var profile = PersonalProfile(id: "child", name: "Enfant", isChild: true)
        profile.allowedIDs = ["source:series:allowed"]
        XCTAssertFalse(profile.canPlay(itemID: "source:film:unknown"))
        XCTAssertTrue(profile.canPlay(itemID: "source:episode:one", seriesID: "source:series:allowed"))
        XCTAssertFalse(profile.canPlay(itemID: "source:episode:one", seriesID: "source:series:unknown"))
        profile.hiddenIDs = ["source:episode:one"]
        XCTAssertFalse(profile.canPlay(itemID: "source:episode:one", seriesID: "source:series:allowed"))
    }

    func testHiddenCategoriesAreScopedToTheirSource() {
        var profile = PersonalProfile(name: "Principal")
        profile.hiddenGroups = [PersonalHiddenGroup(sourceID: "sourceA", name: "Films")]
        XCTAssertFalse(profile.canPlay(itemID: "one", group: "Films", sourceID: "sourceA"))
        XCTAssertTrue(profile.canPlay(itemID: "one", group: "Films", sourceID: "sourceB"))
    }

    func testFirstSeriesObservationIsBaselineAndFailedFetchDoesNotDeleteEpisodes() {
        var follow = PersonalSeriesFollow(id: "series", sourceID: "source", name: "La série")
        XCTAssertEqual(follow.observe(["one", "two"], successful: true), [])
        XCTAssertEqual(follow.observe([], successful: false), [])
        XCTAssertEqual(follow.episodeIDs, ["one", "two"])
        XCTAssertEqual(follow.observe(["one", "two", "three"], successful: true), ["three"])
        XCTAssertEqual(follow.newEpisodeIDs, ["three"])
    }

    func testBackupDatesAcceptWebTimeZonesAndRejectNormalizedOrTrailingInput() throws {
        func decoded(_ stamp: String) throws -> Date {
            try PersonalBackup.decoder().decode(Date.self, from: JSONEncoder().encode(stamp))
        }
        let base = try decoded("2024-02-29T22:30:15Z")
        XCTAssertEqual(try decoded("2024-03-01T00:30:15.625+02:00"), base.addingTimeInterval(0.625))
        XCTAssertEqual(try decoded("2024-02-29T17:30:15-05:00"), base)
        XCTAssertEqual(try decoded("2024-02-29T22:30Z"), base.addingTimeInterval(-15))
        for value in ["2025-02-29T00:00:00Z", "2024-04-31T12:00:00Z", "2026-03-01T24:00:00Z",
                      "2026-03-01T02:03:04+00:60", "2026-03-01T02:03:04Zabc", "2026-03-01T02:03:04Z\n"] {
            XCTAssertThrowsError(try decoded(value), value)
        }
    }

    func testTenThousandBookmarksFitAndRetainTheOrderOfNearbyUpdates() throws {
        var profile = PersonalProfile(id: "principal", name: "Profil")
        let start = Date(timeIntervalSince1970: 1_798_000_000)
        let prefix = "11111111-2222-4333-8444-555555555555:movie-"
        profile.portableState.history = (0..<10000).map {
            PersonalProgress(id: prefix + String($0), seconds: 123, duration: 5400, completed: false,
                             updated: start.addingTimeInterval(Double($0) / 1000))
        }
        let data = try PersonalBackup(profiles: [profile], now: start).encoded()
        XCTAssertLessThanOrEqual(data.count, PersonalBackup.maximumBytes)
        let history = try PersonalBackup.preview(data).profiles[0].portableState.history
        XCTAssertEqual(history.count, 10000)
        XCTAssertEqual(history[1].updated.timeIntervalSince(start), 0.001, accuracy: 0.00001)
        XCTAssertTrue(zip(history, history.dropFirst()).allSatisfy { $0.updated < $1.updated })
        XCTAssertThrowsError(try PersonalBackup.preview(Data(repeating: 32, count: PersonalBackup.maximumBytes + 1)))
    }

    func testBackupRoundTripsOrderedCollectionsAndProgress() throws {
        var profile = PersonalProfile(id: "principal", name: "Principal")
        profile.collections = [PersonalCollection(id: "saga", name: "Saga", itemIDs: ["two", "one"])]
        profile.portableState.favoriteLists = [PersonalFavoriteList(id: "favorites", name: "Favoris", kind: .movie, itemIDs: ["one"], isDefault: true)]
        profile.portableState.history = [PersonalProgress(id: "one", seconds: 42, duration: 3600, completed: false, updated: Date(timeIntervalSince1970: 1_798_000_000))]
        let backup = PersonalBackup(profiles: [profile], now: Date(timeIntervalSince1970: 1_798_000_000))
        let decoded = try PersonalBackup.preview(backup.encoded())
        XCTAssertEqual(decoded, backup)
        XCTAssertEqual(decoded.summary.history, 1)
        XCTAssertEqual(decoded.profiles[0].collections[0].itemIDs, ["two", "one"])
    }

    func testBackupRejectsUnknownNestedKeysAndProviderAddresses() throws {
        let valid = try PersonalBackup(profiles: [PersonalProfile(id: "principal", name: "Principal")]).encoded()
        var root = try XCTUnwrap(JSONSerialization.jsonObject(with: valid) as? [String: Any])
        var profiles = try XCTUnwrap(root["profiles"] as? [[String: Any]])
        var portable = try XCTUnwrap(profiles[0]["portableState"] as? [String: Any])
        portable["__proto__"] = ["polluted": true]; profiles[0]["portableState"] = portable; root["profiles"] = profiles
        XCTAssertThrowsError(try PersonalBackup.preview(JSONSerialization.data(withJSONObject: root)))
        root = try XCTUnwrap(JSONSerialization.jsonObject(with: valid) as? [String: Any])
        profiles = try XCTUnwrap(root["profiles"] as? [[String: Any]])
        profiles[0]["allowedIDs"] = ["duplicate", "duplicate"]; root["profiles"] = profiles
        XCTAssertThrowsError(try PersonalBackup.preview(JSONSerialization.data(withJSONObject: root)))
        var profile = PersonalProfile(id: "principal", name: "Principal")
        profile.allowedIDs = ["https://provider.example/live/name/password/1.ts"]
        XCTAssertThrowsError(try PersonalBackup(profiles: [profile]).encoded())
    }

    func testBackupRejectsDockCyclesAndImpossiblePlaybackPosition() {
        var profile = PersonalProfile(id: "principal", name: "Principal")
        profile.portableState.dockSections = [PersonalDockSection(id: "a", name: "A", itemIDs: [], parentID: "b"), PersonalDockSection(id: "b", name: "B", itemIDs: [], parentID: "a")]
        XCTAssertThrowsError(try profile.validate())
        profile.portableState.dockSections = []
        profile.portableState.history = [PersonalProgress(id: "movie", seconds: 120, duration: 60, completed: false)]
        XCTAssertThrowsError(try profile.validate())
    }

    func testPublicArtworkRejectsLocalAuthenticatedAndPlaybackURLs() throws {
        XCTAssertNoThrow(try PersonalLibraryValidation.publicArtworkURL("https://image.tmdb.org/t/p/w500/poster.jpg"))
        for address in ["http://127.0.0.1/poster.jpg", "http://machine.local/poster.jpg", "https://user:pass@image.example/poster.jpg", "https://image.example/poster.jpg?token=secret", "https://provider.example/live/name/password/1.jpg"] {
            XCTAssertThrowsError(try PersonalLibraryValidation.publicArtworkURL(address))
        }
    }

    func testFirstCatalogueObservationDoesNotAnnounceAllTitlesAsNew() {
        let first = PersonalCatalogueChanges.compare(sourceID: "source", previous: nil, current: ["one", "two"])
        XCTAssertFalse(first.initialized); XCTAssertEqual(first.addedIDs, [])
        let next = PersonalCatalogueChanges.compare(sourceID: "source", previous: ["one", "two"], current: ["two", "three"])
        XCTAssertEqual(next.addedIDs, ["three"]); XCTAssertEqual(next.removedIDs, ["one"])
    }
}
