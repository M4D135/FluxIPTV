import Foundation
import XCTest

extension XCTestCase {
    private static let preferenceLock = NSLock()
    private static var preferenceNames: Set<String> = []

    /// Preferences for this test alone, empty when it starts and when it ends:
    /// the name to open them with.
    /// macOS keeps a file for every name it was ever given, emptied or not. The
    /// name is the test's, the same at each run: a new one each time had left
    /// 3,990 files in the preferences of a Mac (14/12).
    func isolatedPreferences() -> String {
        let test = "DockIPTV.Tests." + name.filter { $0.isLetter || $0.isNumber }
        let suite: String = Self.preferenceLock.withLock {
            var candidate = test, count = 1
            while !Self.preferenceNames.insert(candidate).inserted { count += 1; candidate = "\(test).\(count)" }
            return candidate
        }
        func empty() { UserDefaults(suiteName: suite)?.removePersistentDomain(forName: suite) }
        empty()
        addTeardownBlock {
            empty()
            Self.preferenceLock.withLock { _ = Self.preferenceNames.remove(suite) }
        }
        return suite
    }
}
