import XCTest

@MainActor final class TVRemoteNavigationTests: XCTestCase {
    func testCreateReopenAndUpdateSmartFolder() {
        continueAfterFailure = false
        let app = XCUIApplication()
        let remote = XCUIRemote.shared
        app.launchEnvironment["FLUX_SMART_FIXTURE"] = UUID().uuidString
        app.launchArguments = ["-AppleLanguages", "(fr)", "-AppleLocale", "fr_FR"]
        app.launch()
        defer { app.terminate() }
        func trace(_ name: String) {
            let frame = XCTAttachment(screenshot: app.screenshot())
            frame.lifetime = .keepAlways; frame.name = name; add(frame)
            let tree = XCTAttachment(string: app.debugDescription)
            tree.lifetime = .keepAlways; tree.name = name + "-arbre"; add(tree)
        }
        let focused = app.descendants(matching: .any).matching(NSPredicate(format: "hasFocus == YES")).firstMatch
        func focusRow(_ text: String, limit: Int = 24) {
            let row = app.cells.matching(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
            for _ in 0..<limit {
                let current = try? focused.snapshot()
                if let current { print("TV_SMART focus " + current.label + " / " + (current.placeholderValue ?? "")) }
                if row.exists, let current {
                    let center = CGPoint(x: current.frame.midX, y: current.frame.midY)
                    if row.frame.contains(center) { return }
                    remote.press(row.frame.midY < center.y ? .up : .down)
                } else { remote.press(.down) }
            }
            trace("focus-" + text); XCTFail(text)
        }
        func select(_ text: String, limit: Int = 24) {
            focusRow(text, limit: limit); remote.press(.select)
        }
        let count = app.descendants(matching: .any).matching(identifier: "fixture-smart-result").firstMatch
        func expectCount(_ expected: Int) {
            let predicate = NSPredicate(format: "label == %@", "Dossier · Test · " + String(expected))
            let expectation = XCTNSPredicateExpectation(predicate: predicate, object: count)
            if XCTWaiter.wait(for: [expectation], timeout: 8) != .completed {
                trace("contenu-" + String(expected))
                XCTFail("Le résultat du dossier doit contenir " + String(expected) + " titre(s)")
            }
        }
        XCTAssertTrue(count.waitForExistence(timeout: 12))
        focusRow("Non vus")
        remote.press(.left); remote.press(.left); remote.press(.left)
        remote.press(.right); remote.press(.right); remote.press(.select)
        select("Nom du dossier")
        app.typeText("Test")
        remote.press(.menu)
        select("Créer le dossier", limit: 7)
        expectCount(1)
        trace("formation-dossier-intelligent")
        app.terminate()
        app.launch()
        expectCount(1)
        select("Sélectionner cette page", limit: 40)
        select("Marquer vus", limit: 12)
        expectCount(0)
        trace("dossier-intelligent-apres-vu")
    }
}
