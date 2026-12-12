import XCTest

@MainActor final class TouchLibraryNavigationTests: XCTestCase {
    func testChooseMovieVersionAndReturnToCatalogue() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
        app.launch()
        defer { app.terminate() }
        func control(_ id: String) -> XCUIElement {
            app.descendants(matching: .any).matching(identifier: id).firstMatch
        }
        func capture(_ name: String) {
            let frame = XCTAttachment(screenshot: app.screenshot())
            frame.name = name
            frame.lifetime = .keepAlways
            add(frame)
        }
        let card = control("catalog-card-ios-1")
        XCTAssertTrue(card.waitForExistence(timeout: 15))
        card.tap()
        let personal = control("media-detail-personal")
        XCTAssertTrue(personal.waitForExistence(timeout: 8))
        personal.tap()
        let version = control("personal-version-ios-2")
        XCTAssertTrue(version.waitForExistence(timeout: 8))
        version.tap()
        let selected = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", "selected"), object: version)
        XCTAssertEqual(XCTWaiter.wait(for: [selected], timeout: 5), .completed)
        capture("iphone-bibliotheque-version-4k")
        let close = control("personal-library-close")
        while !close.isHittable && app.swipeUpThroughList() {}
        XCTAssertTrue(close.isHittable)
        close.tap()
        let back = control("media-detail-back")
        XCTAssertTrue(back.waitForExistence(timeout: 6))
        back.tap()
        XCTAssertTrue(card.waitForExistence(timeout: 6))
        capture("iphone-retour-catalogue")
    }
}

private extension XCUIApplication {
    /// A finite list can scroll to its last action through accessibility.
    func swipeUpThroughList() -> Bool {
        let list = collectionViews.firstMatch
        guard list.exists else { return false }
        let previous = list.cells.allElementsBoundByIndex.filter(\.isHittable).map(\.label)
        list.swipeUp()
        return previous != list.cells.allElementsBoundByIndex.filter(\.isHittable).map(\.label)
    }
}
