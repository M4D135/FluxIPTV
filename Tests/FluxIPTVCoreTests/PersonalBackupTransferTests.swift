import XCTest
@testable import FluxIPTVCore

final class PersonalBackupTransferTests: XCTestCase {
    let source = UUID(uuidString: "00112233-4455-6677-8899-AABBCCDDEEFF")!
    let target = UUID(uuidString: "11111111-2222-3333-4444-555555555555")!

    func testLibraryIsPairedExplicitlyAndKindAndSeriesArePreserved() throws {
        let local = source.uuidString
        var p = PersonalProfile(id: "principal", name: "Principal")
        let ids = [local + ":movie:3", local + ":live:3", local + ":series:7:episode:3", local + ":movie:5"]
        p.collections = [PersonalCollection(id: "saga", name: "Saga", itemIDs: ids)]
        p.allowedIDs = Set(ids)
        let data = try PersonalBackupTransfer.exporting([p])
        let preview = try PersonalBackupTransfer.preview(data, pairing: [:], contains: { _ in true })
        XCTAssertEqual(preview.matched, 0)
        XCTAssertEqual(preview.missing, 4)
        XCTAssertTrue(preview.profiles[0].allowedIDs.allSatisfy { $0.hasPrefix("unresolved:") })
        let route = try PersonalBackupTransfer.preview(data, pairing: [local.lowercased(): target], contains: { !$0.hasSuffix(":5") })
        let found = route.profiles[0].collections[0].itemIDs
        XCTAssertEqual(Array(found.prefix(3)), [target.uuidString + ":movie:3", target.uuidString + ":live:3", target.uuidString + ":series:7:episode:3"])
        XCTAssertTrue(found[3].hasPrefix("unresolved:"))
        XCTAssertEqual(route.matched, 3)
        XCTAssertEqual(route.missing, 1)
    }

    func testMissingTitleCanBePairedLaterAndVariantRewatchKeepsItsOwnPosition() throws {
        let local = source.uuidString + ":movie:17"
        let targetID = target.uuidString + ":movie:17"
        var profile = PersonalProfile(id: "principal", name: "Profil")
        profile.allowedIDs = [local]
        profile.portableState.history = [
            PersonalProgress(id: "version:" + local, seconds: 53, duration: 7200, completed: true),
            PersonalProgress(id: local, seconds: 7300, duration: 7300, completed: true, resumeAt: 65)
        ]
        let data = try PersonalBackupTransfer.exporting([profile])
        let unavailable = try PersonalBackupTransfer.preview(data, pairing: [source.uuidString.lowercased(): target], contains: { _ in false })
        XCTAssertFalse(unavailable.profiles[0].allowedIDs.contains(targetID))
        let retry = try PersonalBackupTransfer.exporting(unavailable.profiles)
        let restored = try PersonalBackupTransfer.preview(retry, pairing: [target.uuidString.lowercased(): target], contains: { $0 == targetID })
        XCTAssertEqual(restored.missing, 0)
        XCTAssertEqual(restored.profiles[0].allowedIDs, [targetID])
        var history = ViewingHistory(portable: restored.profiles[0].portableState.history)
        XCTAssertEqual(history.resumeSeconds(for: "version:" + targetID), 53)
        XCTAssertEqual(history.entries["version:" + targetID]?.completed, true)
        history.markUnwatched(id: targetID)
        XCTAssertEqual(history.resumeSeconds(for: targetID), 65)
    }

    func testImportedHistoryBeyondLegacyLimitSurvivesFirstPlaybackUpdate() {
        let rows = (0..<1050).map { PersonalProgress(id: String($0), seconds: 70, duration: 200, completed: false) }
        var restored = ViewingHistory(portable: rows)
        restored.record(id: "1049", seconds: 75, duration: 200)
        XCTAssertEqual(restored.entries.count, 1050)
        XCTAssertEqual(restored.resumeSeconds(for: "1049"), 75)
    }

    func testDuplicatePairingsStayInertAndExportOmitsUntrustedArtworkPaths() throws {
        var p = PersonalProfile(id: "principal", name: "Principal")
        let a = source.uuidString + ":movie:123"
        let b = target.uuidString + ":movie:123"
        p.hiddenIDs = [a,b]
        p.overrides = [PersonalMetadataOverride(id: a, title: "Film", artworkURL: "https://art.example.test/account/fixture-private/poster.jpg")]
        let data = try PersonalBackupTransfer.exporting([p])
        XCTAssertFalse(String(decoding: data, as: UTF8.self).contains("fixture-private"))
        let preview = try PersonalBackupTransfer.preview(data, pairing: [source.uuidString.lowercased(): target, target.uuidString.lowercased(): target], contains: { _ in true })
        XCTAssertEqual(preview.ambiguous, 2)
        XCTAssertEqual(preview.matched, 0)
        XCTAssertEqual(preview.profiles[0].hiddenIDs.count, 2)
    }
}
