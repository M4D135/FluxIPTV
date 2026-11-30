import Foundation

enum InterfaceLanguage {
    static let preferenceKey = "fluxiptv.interface.language"
    static let options = [("fr", "Français"), ("en", "English"), ("es", "Español"),
                          ("pt", "Português"), ("ru", "Русский"), ("zh-Hans", "简体中文"),
                          ("ja", "日本語"), ("ar", "العربية")]

    static func resolve(_ preference: String, preferred: [String] = Locale.preferredLanguages) -> String {
        let choices = preference == "system" ? preferred : [preference] + preferred
        for choice in choices {
            let language = Locale(identifier: choice).language.languageCode?.identifier
            if language == "zh" { return "zh-Hans" }
            if let code = options.first(where: { $0.0 == language })?.0 { return code }
        }
        return "en"
    }

    static func format(_ key: String, _ values: CVarArg...) -> String {
        let code = resolve(UserDefaults.standard.string(forKey: preferenceKey) ?? "system")
        return String(format: text(key), locale: Locale(identifier: code), arguments: values)
    }

    static func text(_ key: String) -> String {
        let code = resolve(UserDefaults.standard.string(forKey: preferenceKey) ?? "system")
        guard code != "fr", let path = Bundle.main.path(forResource: code, ofType: "lproj"),
              let bundle = Bundle(path: path) else { return key }
        return bundle.localizedString(forKey: key, value: key, table: nil)
    }
}
