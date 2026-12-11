import XCTest
@testable import FluxIPTVCore

/// The rules of the background work (lot P3, mission 0.9.64): what is owed,
/// what waits, on which machine. The Apple TV HD serves the remote first.
final class BackgroundWorkTests: XCTestCase {
    func testThePriorityOfTheWorkBehindTheScreen() {
        XCTAssertEqual(BackgroundWork.priority(modest: true), .utility, "une machine modeste sert la télécommande d'abord")
        XCTAssertEqual(BackgroundWork.priority(modest: false), .userInitiated, "une machine rapide lit la liste sans attendre")
    }

    func testTheWarmingRadiusOfEachMachine() {
        XCTAssertEqual(BackgroundWork.warmRadius(modest: true), 1, "±1 sur une machine modeste")
        XCTAssertEqual(BackgroundWork.warmRadius(modest: false), 3, "±3 ailleurs, comme le chantier 3 de David")
    }

    func testTheWarmingRestIsLongerOnAModestMachine() {
        XCTAssertEqual(BackgroundWork.warmRest(modest: false), .zero, "ailleurs, le réchauffe attend avec l'image")
        XCTAssertGreaterThan(BackgroundWork.warmRest(modest: true), .zero, "sur une machine modeste, un repos plus long")
        XCTAssertGreaterThanOrEqual(BackgroundWork.warmRest(modest: true), .seconds(1))
    }

    func testTheBackgroundRefreshWaitsForARealRestOnAModestMachine() {
        XCTAssertFalse(BackgroundWork.refreshOwed(modest: true, remoteRested: .seconds(0)), "la télécommande sert : rien n'est dû")
        XCTAssertFalse(BackgroundWork.refreshOwed(modest: true, remoteRested: .seconds(19)), "un repos de dix-neuf secondes n'est pas un vrai repos")
        XCTAssertTrue(BackgroundWork.refreshOwed(modest: true, remoteRested: BackgroundWork.refreshRest), "vingt secondes sans touche : c'est dû")
        XCTAssertTrue(BackgroundWork.refreshOwed(modest: true, remoteRested: .seconds(120)), "au-delà du repos, c'est dû")
        XCTAssertTrue(BackgroundWork.refreshOwed(modest: false, remoteRested: .seconds(0)), "une machine rapide ne patiente pas")
    }
}
