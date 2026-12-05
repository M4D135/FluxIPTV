import Foundation

enum InterfaceLanguage {
    static let preferenceKey = "fluxiptv.interface.language"
    /// The languages of the App Store, each under its own name, in the order
    /// of those names: no language comes first (David, 4/12: « ajoute des
    /// langues pour ne pas discriminer »).
    static let options = [("id", "Bahasa Indonesia"), ("ms", "Bahasa Melayu"), ("ca", "Català"),
                          ("cs", "Čeština"), ("da", "Dansk"), ("de", "Deutsch"), ("en", "English"),
                          ("es", "Español"), ("fr", "Français"), ("hr", "Hrvatski"), ("it", "Italiano"),
                          ("hu", "Magyar"), ("nl", "Nederlands"), ("nb", "Norsk"), ("pl", "Polski"),
                          ("pt", "Português"), ("ro", "Română"), ("sk", "Slovenčina"), ("fi", "Suomi"),
                          ("sv", "Svenska"), ("vi", "Tiếng Việt"), ("tr", "Türkçe"), ("el", "Ελληνικά"),
                          ("ru", "Русский"), ("uk", "Українська"), ("he", "עברית"), ("ar", "العربية"),
                          ("hi", "हिन्दी"), ("th", "ไทย"), ("ko", "한국어"), ("zh-Hans", "简体中文"),
                          ("zh-Hant", "繁體中文"), ("ja", "日本語")]
    /// Written from right to left.
    static let rightToLeft: Set<String> = ["ar", "he"]
    /// Older and sister codes of a language of the list.
    private static let aliases = ["no": "nb", "nn": "nb", "iw": "he", "in": "id"]

    static func resolve(_ preference: String, preferred: [String] = Locale.preferredLanguages) -> String {
        let choices = preference == "system" ? preferred : [preference] + preferred
        for choice in choices {
            let parts = choice.lowercased().split(whereSeparator: { $0 == "-" || $0 == "_" }).map(String.init)
            guard let first = parts.first else { continue }
            let language = aliases[first] ?? first
            if language == "zh" {
                return parts.contains(where: { ["hant", "tw", "hk", "mo"].contains($0) }) ? "zh-Hant" : "zh-Hans"
            }
            if let code = options.first(where: { $0.0 == language })?.0 { return code }
        }
        return "en"
    }

    static func format(_ key: String, _ values: CVarArg...) -> String {
        let code = resolve(UserDefaults.standard.string(forKey: preferenceKey) ?? "system")
        return String(format: text(key), locale: Locale(identifier: code), arguments: values)
    }

    /// The text of the interface `key` (its French, the key of the catalogue)
    /// in the language chosen in Réglages; the French itself when the
    /// catalogue has no such key. For a String that SwiftUI would show as it
    /// is: `Text(LocalizedStringKey(...))` follows the language on its own.
    static func text(_ key: String) -> String {
        let code = resolve(UserDefaults.standard.string(forKey: preferenceKey) ?? "system")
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
