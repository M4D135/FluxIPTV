import Foundation
import Observation

enum InterfaceLanguage {
    static let preferenceKey = "fluxiptv.interface.language"
    /// Told once the language of the screens has changed.
    static let changed = Notification.Name("fluxiptv.interface.language.changed")

    /// The language of the screens. A view that writes a text in it starts
    /// again when it changes, and for no other setting: the texts asked one by
    /// one read the preferences each time, and a screen followed its language
    /// only because any write of any preference built it again.
    static var current: String { InterfaceLanguageNow.shared.code }

    /// David, 10/12 : « les langues c ptet trop, on va rester sur français
    /// anglais, le reste garde de coté dans le github mais vire tout ». The
    /// other 31 languages are archived in archives/langues-33 (tag
    /// langues-33-20261210), out of every package.
    static let options = [("en", "English"), ("fr", "Français")]
    /// Written right to left. No interface language is any more; the mechanism
    /// stays for an archive language brought back.
    static let rightToLeft: Set<String> = []

    /// The system languages, read once (P4, mission 0.9.64): a row of a long
    /// list asks for the resolution of its language at every display, and
    /// reading the preferred languages of the system allocates them every time.
    private static let systemLanguages: [String] = Locale.preferredLanguages

    private static let resolvedLock = NSLock()
    nonisolated(unsafe) private static var resolvedCodes: [String: String] = [:]

    static func resolve(_ preference: String, preferred: [String] = systemLanguages) -> String {
        // The table is keyed by the preference alone: every caller leaves the
        // system languages at their default. A language change in Réglages
        // writes a new preference, which misses the table and resolves again.
        resolvedLock.lock()
        if let kept = resolvedCodes[preference] {
            resolvedLock.unlock()
            return kept
        }
        resolvedLock.unlock()
        let code = resolved(preference, preferred: preferred)
        resolvedLock.lock()
        resolvedCodes[preference] = code
        resolvedLock.unlock()
        return code
    }

    private static func resolved(_ preference: String, preferred: [String]) -> String {
        // A preference kept for a language now retired falls through to the
        // system languages: French when the system is French, English otherwise
        // (David, 10/12).
        let choices = preference == "system" ? preferred : [preference] + preferred
        for choice in choices {
            let parts = choice.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).map(String.init)
            guard let first = parts.first else { continue }
            if let code = options.first(where: { $0.0 == first })?.0 { return code }
        }
        return "en"
    }

    static func format(_ key: String, _ values: CVarArg...) -> String {
        String(format: text(key), locale: Locale(identifier: current), arguments: values)
    }

    /// The text of the interface `key` (its French, the key of the catalogue)
    /// in the language chosen in Réglages; the French itself when the
    /// catalogue has no such key. For a String that SwiftUI would show as it
    /// is: `Text(LocalizedStringKey(...))` follows the language on its own.
    static func text(_ key: String) -> String {
        let code = current
        guard code != "fr", let bundle = bundle(code) else { return key }
        return bundle.localizedString(forKey: key, value: key, table: nil)
    }

    private static let bundlesLock = NSLock()
    nonisolated(unsafe) private static var bundles: [String: Bundle] = [:]

    /// The table of a language, opened once: rows of a long list ask for it
    /// at every display.
    private static func bundle(_ code: String) -> Bundle? {
        bundlesLock.lock()
        defer { bundlesLock.unlock() }
        if let bundle = bundles[code] { return bundle }
        guard let path = Bundle.main.path(forResource: code, ofType: "lproj"), let bundle = Bundle(path: path) else { return nil }
        bundles[code] = bundle
        return bundle
    }
}

/// The language in force, read again when the preferences change. Texts are
/// asked from the screens and from the tasks behind them: the value is kept
/// under a lock, and told on the main thread.
private final class InterfaceLanguageNow: Observable, @unchecked Sendable {
    static let shared = InterfaceLanguageNow()
    private let registrar = ObservationRegistrar()
    private let lock = NSLock()
    private var kept: String
    private var watch: NSObjectProtocol?

    var code: String {
        registrar.access(self, keyPath: \.code)
        return value
    }
    private var value: String { lock.withLock { kept } }

    private static var chosen: String {
        InterfaceLanguage.resolve(UserDefaults.standard.string(forKey: InterfaceLanguage.preferenceKey) ?? "system")
    }

    private init() {
        kept = Self.chosen
        watch = NotificationCenter.default.addObserver(forName: UserDefaults.didChangeNotification, object: UserDefaults.standard, queue: nil) { [weak self] _ in
            guard let self, Self.chosen != self.value else { return }
            if Thread.isMainThread { self.tell() } else { DispatchQueue.main.async { self.tell() } }
        }
    }

    private func tell() {
        let next = Self.chosen
        guard next != value else { return }
        registrar.withMutation(of: self, keyPath: \.code) { lock.withLock { kept = next } }
        NotificationCenter.default.post(name: InterfaceLanguage.changed, object: nil)
    }
}
