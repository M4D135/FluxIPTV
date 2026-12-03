import Foundation

/// What a trailer speaks, as far as the name of its video tells: "bande
/// annonce dans la langue du logiciel si possible ou l'originale sinon"
/// (David, 3/12). Whoever puts a trailer on line writes its language in its
/// name ("VF", "VOSTFR", "Trailer German Deutsch", "Tráiler", "予告"), and
/// nothing else says it.
public enum TrailerSpeech: Equatable, Codable, Sendable {
    /// Spoken in this language.
    case spoken(String)
    /// Spoken in the language of the film, with subtitles in this one.
    case subtitled(String)
    /// Nothing says otherwise: the version of the film itself.
    case original

    /// What the name of a video says.
    public static func read(_ title: String) -> TrailerSpeech {
        let raw = title.lowercased()
        let words = TrailerTitleMatch.words(title)
        let set = Set(words)
        func has(_ any: String...) -> Bool { any.contains { set.contains($0) } }
        func says(_ any: String...) -> Bool { any.contains { raw.contains($0) } }
        /// The two words one after the other: the name of a film can hold one of them.
        func pair(_ first: String, _ second: String...) -> Bool {
            zip(words, words.dropFirst()).contains { $0 == first && second.contains($1) }
        }

        // French.
        if has("vostfr", "vostf", "vost") || (pair("vo", "st") && !has("vosta")) || words.contains(where: { $0.hasPrefix("titre") }) && has("sous") {
            return .subtitled("fr")
        }
        if has("vf", "vff", "vfq", "vfi", "truefrench") || pair("version", "francaise", "french") || pair("en", "francais")
            || pair("trailer", "francais", "french") || pair("french", "trailer", "dub", "dubbed", "version") {
            return .spoken("fr")
        }
        if pair("bande", "annonce", "annonces") { return has("vo") ? .original : .spoken("fr") }
        // Spanish, then Portuguese.
        if has("subtitulado", "subtitulada", "subtitulos", "vose") { return .subtitled("es") }
        if has("doblado", "doblada", "castellano") || pair("espanol", "latino") || pair("trailer", "espanol") || pair("en", "espanol") { return .spoken("es") }
        if has("legendado", "legendada") { return .subtitled("pt") }
        if has("dublado", "dublada") || pair("trailer", "portugues") || pair("em", "portugues") { return .spoken("pt") }
        if says("tráiler") || pair("avance", "oficial", "espanol") { return .spoken("es") }
        // German, Italian.
        if has("omu") { return .subtitled("de") }
        if pair("german", "deutsch", "trailer") || pair("deutsch", "german", "trailer") || pair("trailer", "german", "deutsch") { return .spoken("de") }
        if pair("sub", "ita") { return .subtitled("it") }
        if pair("trailer", "italiano", "ita") || pair("ufficiale", "italiano") { return .spoken("it") }
        // Russian.
        if says("субтитр") { return .subtitled("ru") }
        if says("трейлер", "тизер") { return .spoken("ru") }
        // Japanese, Chinese, Korean.
        if says("吹替", "吹き替え") { return .spoken("ja") }
        if says("予告", "特報") { return .subtitled("ja") }
        if says("国语", "國語", "配音") { return .spoken("zh") }
        if says("预告", "預告", "中文字幕", "中字") { return .subtitled("zh") }
        if says("예고") { return .subtitled("ko") }
        // Arabic.
        if says("مدبلج") { return .spoken("ar") }
        if says("مترجم", "إعلان", "اعلان", "تريلر", "برومو") { return .subtitled("ar") }
        // Turkish, Polish.
        if says("fragman") { return says("dublaj") ? .spoken("tr") : .subtitled("tr") }
        if has("zwiastun") { return has("dubbing") ? .spoken("pl") : .subtitled("pl") }
        // Languages of India, spoken or dubbed.
        for (name, code) in [("hindi", "hi"), ("tamil", "ta"), ("telugu", "te"), ("malayalam", "ml"), ("kannada", "kn"), ("bengali", "bn"), ("punjabi", "pa")]
        where has(name) { return .spoken(code) }
        // English.
        if pair("eng", "sub", "subs", "subtitles") || pair("english", "sub", "subs", "subtitles", "subtitled") || has("vosta") { return .subtitled("en") }
        if pair("english", "dub", "dubbed", "version", "trailer") { return .spoken("en") }
        return .original
    }

    /// Whether the name of a video says that it is a trailer.
    public static func namesATrailer(_ title: String) -> Bool {
        let raw = title.lowercased()
        let words = TrailerTitleMatch.words(title)
        if words.contains(where: { $0.hasPrefix("trailer") || $0.hasPrefix("teaser") || $0 == "zwiastun" || $0 == "anuncio" || $0 == "avance" }) { return true }
        if zip(words, words.dropFirst()).contains(where: { $0 == "bande" && $1.hasPrefix("annonce") }) { return true }
        return ["трейлер", "тизер", "予告", "特報", "预告", "預告", "예고", "إعلان", "اعلان", "تريلر", "fragman"].contains { raw.contains($0) }
    }

    /// How far it is from what a fiche asks for, the language of the
    /// interface, then that of the film: 0 is the best.
    public func rank(interface: String, original: String?) -> Int {
        switch self {
        case .spoken(let code):
            if code == interface { return 0 }
            if code == original { return 2 }
            if code == "en" { return original == nil ? 2 : 4 }
            return 6
        case .subtitled(let code): return code == interface ? 1 : 3
        case .original: return original == interface ? 0 : 2
        }
    }

    /// The last rank of a trailer that is looked up: beyond, it speaks
    /// neither the language of the interface, nor that of the film, nor English.
    public static let farthestLookedUp = 4
}
