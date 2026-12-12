import XCTest

@MainActor final class TouchLibraryNavigationTests: XCTestCase {
    func testNavigationPresentsSourcesAfterClosingItsGlassMenu() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
        app.launch()
        defer { app.terminate() }
        let menu = app.buttons["navigation-navigation-more"]
        XCTAssertTrue(menu.waitForExistence(timeout: 12))
        menu.tap()
        let sources = app.buttons["decision-navigation-sources"]
        XCTAssertTrue(sources.waitForExistence(timeout: 8))
        let actions = ["sources", "lists", "remote", "settings", "cancel"].map { app.buttons["decision-navigation-" + $0] }
        var previousBottom = CGFloat.zero
        for row in actions {
            XCTAssertTrue(row.isHittable, row.label)
            XCTAssertGreaterThanOrEqual(row.frame.height, 44, row.label)
            XCTAssertGreaterThanOrEqual(row.frame.width, 200, row.label)
            XCTAssertGreaterThanOrEqual(row.frame.minY, previousBottom, row.label)
            previousBottom = row.frame.maxY
        }
        print("NAVIGATION_TOUCH_HEIGHTS", actions.map { $0.frame.height })
        let menuImage = XCTAttachment(screenshot: app.screenshot())
        menuImage.name = "iphone-menu-navigation"
        menuImage.lifetime = .keepAlways
        add(menuImage)
        sources.tap()
        let list = app.buttons["Bibliothèque locale"]
        XCTAssertTrue(list.waitForExistence(timeout: 8))
        XCTAssertFalse(sources.exists)
        let listImage = XCTAttachment(screenshot: app.screenshot())
        listImage.name = "iphone-sources-apres-navigation"
        listImage.lifetime = .keepAlways
        add(listImage)
        app.buttons["Fermer"].tap()
        let restored = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == YES AND hittable == YES"), object: menu)
        XCTAssertEqual(XCTWaiter.wait(for: [restored], timeout: 8), .completed)
        menu.tap()
        let cancel = app.buttons["decision-navigation-cancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 6))
        cancel.tap()
        XCTAssertTrue(menu.waitForExistence(timeout: 6))
    }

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
