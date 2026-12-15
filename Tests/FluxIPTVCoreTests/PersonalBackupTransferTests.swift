import XCTest
@testable import FluxIPTVCore

final class PersonalBackupTransferTests: XCTestCase {
    let source = UUID(uuidString: "00112233-4455-6677-8899-AABBCCDDEEFF")!
    let target = UUID(uuidString: "11111111-2222-3333-4444-555555555555")!

    func testColdSeriesTransfersHistoryAndFollowsWithoutGrantingPlayback() throws {
        let local = source.uuidString + ":series:7", remote = target.uuidString + ":series:7"
        let episode = local + ":episode:19", restored = remote + ":episode:19"
        var p = PersonalProfile(id: "principal", name: "Profil")
        p.allowedIDs = [episode]
        p.followedSeries = [PersonalSeriesFollow(id: local, sourceID: source.uuidString, name: "Série", episodeIDs: [episode])]
        p.followedSeries[0].newEpisodeIDs = [episode]
        p.portableState.history = [PersonalProgress(id: episode, seconds: 91, duration: 720, completed: false)]
        let data = try PersonalBackupTransfer.exporting([p])
        let exported = try PersonalBackup.preview(data)
        XCTAssertEqual(exported.profiles[0].portableState.history.first?.seriesID, source.uuidString.lowercased() + ":series-7")
        let mapping = [source.uuidString.lowercased(): target]
        let preview = try PersonalBackupTransfer.preview(data, pairing: mapping) { $0 == remote }
        let profile = preview.profiles[0]
        XCTAssertFalse(profile.allowedIDs.contains(restored))
        let history = ViewingHistory(portable: profile.portableState.history)
        XCTAssertEqual(history.resumeSeconds(for: restored), 91)
        var follow = try XCTUnwrap(profile.followedSeries.first)
        XCTAssertEqual(follow.newEpisodeIDs, [restored])
        XCTAssertEqual(follow.observe([restored, remote + ":episode:20"], successful: true), [remote + ":episode:20"])
        let missing = try PersonalBackupTransfer.preview(data, pairing: mapping) { _ in false }
        XCTAssertTrue(missing.profiles[0].portableState.history[0].id.hasPrefix("unresolved:"))
        let declined = try PersonalBackupTransfer.preview(data, pairing: [:]) { _ in true }
        XCTAssertTrue(declined.profiles[0].followedSeries[0].episodeIDs[0].hasPrefix("unresolved:"))
    }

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

    /// A season kept in the dock left as a mark that nothing could read again.
    func testASeasonOfTheDockComesBackWithItsSeries() throws {
        func series(_ source: UUID) -> IPTVItem {
            IPTVItem(id: source.uuidString + ":series:12", sourceID: source, name: "Série", group: "Séries", logoURL: nil, kind: .series,
                     directURL: nil, xtreamStreamID: "12", fileExtension: nil)
        }
        var dock = DockShelf()
        _ = dock.assign(DockShortcut(series: series(source), season: 3), to: [DockShelf.defaultSectionID])
        _ = dock.assign(DockShortcut(item: series(source)), to: [DockShelf.defaultSectionID])
        var profile = PersonalProfile(id: "principal", name: "Principal")
        profile.portableState.dockSections = dock.sections.map { PersonalDockSection(id: $0.id, name: $0.name, itemIDs: $0.shortcuts.map(\.id)) }
        var asked = Set<String>()
        let known = target.uuidString + ":series:12"
        let preview = try PersonalBackupTransfer.preview(try PersonalBackupTransfer.exporting([profile]),
                                                         pairing: [source.uuidString.lowercased(): target]) { asked.insert($0); return $0 == known }
        XCTAssertEqual(asked, [known])
        XCTAssertEqual(preview.missing, 0)
        _ = try PersonalLibraryDocument(profiles: preview.profiles, activeProfileID: "principal").validated()
        func shortcuts(_ profile: PersonalProfile) -> [DockShortcut] {
            DockShelf(portable: profile.portableState.dockSections, lookup: { $0 == known ? series(self.target) : nil }).sections[0].shortcuts
        }
        XCTAssertEqual(shortcuts(preview.profiles[0]), [DockShortcut(series: series(target), season: 3), DockShortcut(item: series(target))])
        // Not found yet, it waits under its own reference, and comes back later.
        let absent = try PersonalBackupTransfer.preview(try PersonalBackupTransfer.exporting([profile]), pairing: [source.uuidString.lowercased(): target]) { _ in false }
        let later = try PersonalBackupTransfer.preview(try PersonalBackupTransfer.exporting(absent.profiles), pairing: [target.uuidString.lowercased(): target]) { $0 == known }
        XCTAssertEqual(shortcuts(later.profiles[0]).map(\.season), [3, nil])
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
