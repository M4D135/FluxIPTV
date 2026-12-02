import XCTest

/// Runs against the ordinary tvOS entry point with a saved, local M3U in the
/// isolated application's container. No view or library fixture selects a page.
final class TVHomeStartupTests: XCTestCase {
    @MainActor
    func testColdLaunchAndReopenFromSystemHome() throws {
        continueAfterFailure = false
        let app = XCUIApplication(bundleIdentifier: "com.m4d135.FluxIPTV.TVHomeStartup")
        app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
        let remote = XCUIRemote.shared
        let home = app.descendants(matching: .any)["desk-home-screen"].firstMatch
        let progress = app.descendants(matching: .any)["home-playlist-progress"].firstMatch
        let movies = app.buttons["navigation-tab-movie"].firstMatch
        let poster = app.buttons.matching(NSPredicate(format: "identifier BEGINSWITH 'catalog-card-'")).firstMatch

        func capture(_ name: String) {
            let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            picture.name = name
            picture.lifetime = .keepAlways
            add(picture)
        }
        func expectLoadedHome(_ stage: String) {
            XCTAssertTrue(progress.waitForNonExistence(timeout: 60), "The progress bar should disappear when parsing ends.")
            XCTAssertTrue(home.waitForExistence(timeout: 10), "Expected the home screen after \(stage).")
            XCTAssertTrue(app.staticTexts["Source locale QA"].firstMatch.waitForExistence(timeout: 10),
                          "The saved source must have finished activating on the home screen.")
            let count = app.staticTexts.matching(NSPredicate(format: "label IN %@", ["1 film", "1 chaîne en direct"])).firstMatch
            XCTAssertTrue(count.waitForExistence(timeout: 10), "Totals must come from parsing the M3U; the fixture has no cached count.")
            XCTAssertFalse(poster.exists, "The movie catalogue opened without a request after \(stage).")
            capture(stage)
        }
        func openMovies() {
            if !movies.hasFocus {
                let live = app.buttons["navigation-tab-live"].firstMatch
                XCTAssertTrue(live.hasFocus, "The standard home dock should focus Live or Movies.")
                remote.press(.right)
            }
            XCTAssertTrue(movies.hasFocus)
            remote.press(.select)
            XCTAssertTrue(poster.waitForExistence(timeout: 10), "Films should open the locally saved movie.")
            XCTAssertTrue(app.staticTexts["Film local QA"].firstMatch.exists, "The catalogue should contain the M3U film.")
            XCTAssertFalse(home.exists)
        }

        app.launch()
        XCTAssertTrue(progress.waitForExistence(timeout: 10), "Restore should display progress on Home.")
        XCTAssertTrue(home.exists)
        let frame = progress.frame
        XCTAssertEqual(frame.midX, app.frame.midX, accuracy: 3)
        XCTAssertEqual(frame.midY, app.frame.midY, accuracy: 3)
        capture("00-chargement")
        expectLoadedHome("01-demarrage")
        openMovies()
        capture("02-films")
        remote.press(.home)
        let background = NSPredicate { _, _ in
            app.state == .runningBackground || app.state == .runningBackgroundSuspended
        }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: background, object: nil)], timeout: 8), .completed)
        capture("03-accueil-tvos")
        app.activate()
        expectLoadedHome("04-reouverture")
        openMovies()
        app.terminate()
        app.launch()
        expectLoadedHome("05-redemarrage")
        app.terminate()
    }
}
