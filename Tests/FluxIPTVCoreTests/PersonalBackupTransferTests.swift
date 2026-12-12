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
