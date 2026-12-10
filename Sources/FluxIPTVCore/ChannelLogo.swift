import Foundation

/// The logo of a channel its provider gave no picture to: one image, computed
/// from the name of the channel and its country, in the public repository of
/// logos tv-logo/tv-logos (« trouve vraiment des sources fiables pour jaquettes
/// et bandes annonces … il faut faire du fiable », David, 10/12). Nothing is
/// asked for a whole list, and never for a country that is not known: in doubt,
/// no logo rather than a wrong one — « Canal+ Sport 2 » keeps its number and
/// gets nothing. The mirror of web/channel-logo.mjs; the probe of 10/12
/// (claude-qa/release-0.9.64/sources/sonde-module.mjs) gave the right answer or
/// nothing on 44 known titles, and never another answer. Pure, for the tests.
public enum ChannelLogo {
    /// The base was seen answering (probe of 10/12): a PNG per file, named
    /// <name>-<country>.png inside countries/<folder>/. An index of several MB
    /// on an old box is out; one image per visible tile without a logo is not.
    static let base = "https://raw.githubusercontent.com/tv-logo/tv-logos/main/countries/"

    /// The codes of the lists (the iptv-org ones, and the ISO ones the country
    /// filter reads) to the folder and to the file suffix of the repository. A
    /// code that is not here asks nothing: it would be a logo of another
    /// country. The nordic countries share one folder and one suffix.
    static let countries: [String: (folder: String, suffix: String)] = [
        "fr": ("france", "fr"), "uk": ("united-kingdom", "uk"), "gb": ("united-kingdom", "uk"),
        "us": ("united-states", "us"), "ca": ("canada", "ca"), "de": ("germany", "de"),
        "it": ("italy", "it"), "es": ("spain", "es"), "pt": ("portugal", "pt"),
        "nl": ("netherlands", "nl"), "be": ("belgium", "be"), "ch": ("switzerland", "ch"),
        "at": ("austria", "at"), "pl": ("poland", "pl"), "cz": ("czech-republic", "cz"),
        "sk": ("slovakia", "sk"), "hu": ("hungary", "hu"), "ro": ("romania", "ro"),
        "bg": ("bulgaria", "bg"), "gr": ("greece", "gr"), "tr": ("turkey", "tr"),
        "ru": ("russia", "ru"), "ua": ("ukraine", "ua"), "hr": ("croatia", "hr"),
        "rs": ("serbia", "rs"), "al": ("albania", "al"), "ie": ("ireland", "ie"),
        "no": ("nordic", "nordic"), "dk": ("nordic", "nordic"), "fi": ("nordic", "nordic"),
        "se": ("nordic", "nordic"), "is": ("nordic", "nordic"), "mx": ("mexico", "mx"),
        "br": ("brazil", "br"), "ar": ("argentina", "ar"), "cl": ("chile", "cl"),
        "au": ("australia", "au"), "nz": ("new-zealand", "nz"), "in": ("india", "in"),
        "id": ("indonesia", "id"), "my": ("malaysia", "my"), "sg": ("singapore", "sg"),
        "ph": ("philippines", "ph"), "hk": ("hong-kong", "hk"), "az": ("azerbaijan", "az"),
        "za": ("south-africa", "za"), "ae": ("united-arab-emirates", "ae"),
        "lb": ("lebanon", "lb"), "il": ("israel", "il"), "lt": ("lithuania", "lt"),
        "lu": ("luxembourg", "lu"), "mt": ("malta", "mt"), "cr": ("costa-rica", "cr"),
        "int": ("international", "int"),
    ]

    /// The words a list adds to a name for its picture or its format, never for
    /// its identity.
    static let format: Set<String> = ["hd", "fhd", "sd", "uhd", "2k", "4k", "8k", "qhd",
                                      "hevc", "h264", "h265", "avc", "x264", "x265", "mpeg"]

    /// The repository writes the « & » of a name in the language of its country:
    /// « chasse-et-peche » in France, « a-and-e » in the United States. Elsewhere
    /// it is dropped: a miss, not a wrong. Only the countries the probe saw.
    static let ampersand: [String: String] = ["fr": "et", "uk": "and", "gb": "and", "us": "and"]

    /// The address of the logo of a channel, or nil: the item is a channel, the
    /// provider gave it no picture, and its country is known — from its guide
    /// identifier (« TF1.fr »), from its name (« FR: TF1 FHD »), or from its
    /// category, read as the country filter reads it. Only the name of the
    /// channel goes to the repository, never an address of the provider.
    public static func address(for item: IPTVItem) -> URL? {
        guard item.kind == .live, !item.hasPicture else { return nil }
        var code: String?
        var name = item.name
        if let said = guide(item.epgChannelID ?? "") { code = said.code; name = said.name }
        if code == nil, let said = countryInName(item.name) { code = said.code; name = said.rest }
        if code == nil, let category = LiveCountry.detectCode(in: item.group) { code = category.lowercased() }
        guard let code, let place = countries[code] else { return nil }
        guard let slug = channelSlug(name, amp: ampersand[code] ?? "") else { return nil }
        return URL(string: base + place.folder + "/" + slug + "-" + place.suffix + ".png")
    }

    /// The guide identifier of a channel, « TF1.fr », to its country and its
    /// name. A code the repository does not know is kept: the caller then asks
    /// for nothing, rather than falling back to another country.
    static func guide(_ guide: String) -> (code: String, name: String)? {
        let text = guide.trimmingCharacters(in: .whitespaces)
        guard let dot = text.lastIndex(of: ".") else { return nil }
        let name = text[text.startIndex..<dot]
        let country = text[text.index(after: dot)...]
        guard !name.isEmpty, name.count <= 40,
              !name.contains(where: { $0.isWhitespace || $0 == "." }),
              country.count == 2, country.allSatisfy(isLetter) else { return nil }
        return (country.lowercased(), String(name))
    }

    /// The country a name says of itself at its head or in its tail — « FR: TF1
    /// FHD », « |FR| TF1 HEVC », « TF1 (FR) », « 🇫🇷 TF1 » — and the name
    /// without it. Only a whole two-letter code at a boundary: « France 2 » is
    /// a name, not a country and a « 2 ».
    static func countryInName(_ name: String) -> (code: String, rest: String)? {
        let text = String(name)
        var start = text.startIndex
        while start < text.endIndex {
            let character = text[start]
            if character.isLetter || character.isNumber || isFlag(character) { break }
            start = text.index(after: start)
        }
        if start < text.endIndex {
            let first = text[start]
            if isFlag(first) {
                // One flag is one Character of two regional indicators: the
                // pair the repository's readers split, as the web module does.
                let scalars = Array(first.unicodeScalars)
                guard scalars.count == 2, scalars.allSatisfy({ (0x1F1E6...0x1F1FF).contains($0.value) }) else {
                    return tailCountry(text)
                }
                let code = flagCode(scalars).lowercased()
                if countries[code] != nil { return (code, String(text[text.index(after: start)...])) }
            } else if isLetter(first) {
                let second = text.index(after: start)
                if second < text.endIndex, isLetter(text[second]) {
                    let after = text.index(after: second)
                    if after == text.endIndex || !(text[after].isLetter || text[after].isNumber) {
                        let code = String([first, text[second]]).lowercased()
                        if countries[code] != nil { return (code, String(text[after...])) }
                    }
                }
            }
        }
        return tailCountry(text)
    }

    /// « TF1 (FR) », « TF1 |FR| », « TF1|FR » or « TF1:FR » at the tail,
    /// trailing whitespace ignored: the code, and the name without the tail.
    private static func tailCountry(_ text: String) -> (code: String, rest: String)? {
        let characters = Array(text)
        var end = characters.count
        while end > 0, characters[end - 1].isWhitespace { end -= 1 }
        guard end > 0 else { return nil }
        if characters[end - 1] == ")" {
            var i = end - 1
            while i > 0, characters[i - 1].isWhitespace { i -= 1 }
            guard i >= 2, isLetter(characters[i - 1]), isLetter(characters[i - 2]) else { return nil }
            let first = i - 2
            var open = first
            while open > 0, characters[open - 1].isWhitespace { open -= 1 }
            guard open >= 1, characters[open - 1] == "(" else { return nil }
            return country(characters[first], characters[first + 1], characters, before: open - 1)
        }
        if characters[end - 1] == "|" {
            var i = end - 1
            while i > 0, characters[i - 1].isWhitespace { i -= 1 }
            guard i >= 2, isLetter(characters[i - 1]), isLetter(characters[i - 2]) else { return nil }
            let first = i - 2
            var open = first
            while open > 0, characters[open - 1].isWhitespace { open -= 1 }
            guard open >= 1, characters[open - 1] == "|" else { return nil }
            return country(characters[first], characters[first + 1], characters, before: open - 1)
        }
        var i = end
        while i > 0, characters[i - 1].isWhitespace { i -= 1 }
        guard i >= 2, isLetter(characters[i - 1]), isLetter(characters[i - 2]) else { return nil }
        let first = i - 2
        var open = first
        while open > 0, characters[open - 1].isWhitespace { open -= 1 }
        guard open >= 1, characters[open - 1] == "|" || characters[open - 1] == ":" else { return nil }
        return country(characters[first], characters[first + 1], characters, before: open - 1)
    }

    private static func country(_ first: Character, _ second: Character, _ characters: [Character], before: Int) -> (code: String, rest: String)? {
        let code = String([first, second]).lowercased()
        guard countries[code] != nil else { return nil }
        return (code, String(characters[0..<before]))
    }

    /// The name of a channel in the form the repository names its files:
    /// without its accents, without the marks of its format, its « + » in
    /// « plus », and « TF1 +1 » in « tf1-plus » as the repository does
    /// (« tf1-plus-fr.png », « itv-1-plus-uk.png »). The « & » goes to `amp`
    /// when the country writes it (« chasse-et-peche », « a-and-e »), else it is
    /// dropped. Null when nothing safe comes of it.
    static func channelSlug(_ name: String, amp: String = "") -> String? {
        let text = unaccent(name)
            .replacingOccurrences(of: "+", with: " plus ")
            .replacingOccurrences(of: "&", with: amp.isEmpty ? " " : " " + amp + " ")
        var words: [String] = []
        for token in text.split(whereSeparator: { !isLetter($0) && !isDigit($0) }) {
            for part in glued(String(token)) where !part.isEmpty && !format.contains(part.lowercased()) {
                words.append(part.lowercased())
            }
        }
        // The number of a « +1 » time shift goes with the shift; any other
        // number stays: it is of the name (« Canal+ Sport 2 » is not « Canal+
        // Sport », and gets no logo of either).
        var kept: [String] = []
        for (index, word) in words.enumerated() {
            if word == "1", index > 0, words[index - 1] == "plus" { continue }
            kept.append(word)
        }
        guard !kept.isEmpty, kept.count <= 8 else { return nil }
        let slug = kept.joined(separator: "-")
        return slug.count <= 64 ? slug : nil
    }

    /// The words of a glued identifier, as the repository reads them: « SerieClub »
    /// in two words, « CNews » in « C » and « News », « TF1SeriesFilms » in
    /// three, « France2 » and « ITV3 » with their number apart, and « TF1 »,
    /// « M6 », « 6ter » kept as they are — the run of letters before a number is
    /// split only from three letters on, so a number of a name never vanishes.
    /// Read on the name as it was written, before it goes down.
    static func glued(_ word: String) -> [String] {
        var parts: [String] = []
        var current = ""
        let letters = Array(word)
        for (index, character) in letters.enumerated() {
            let before = index > 0 ? letters[index - 1] : nil
            let after = index + 1 < letters.count ? letters[index + 1] : nil
            var apart = false
            if character.isUppercase, !current.isEmpty {
                // A word starts at an upper case that follows a lower case, or
                // an upper case of a word that ends in a lower case (« CNews »,
                // « TMCPlus »), or one that follows a number.
                apart = (before?.isLowercase ?? false)
                    || ((before?.isUppercase ?? false) && (after?.isLowercase ?? false))
                    || ((before?.isNumber ?? false) && (after?.isLowercase ?? false))
            } else if character.isNumber, !current.isEmpty, !(before?.isNumber ?? false) {
                var run = 0
                for scalar in current.unicodeScalars.reversed() {
                    if (65...90).contains(scalar.value) || (97...122).contains(scalar.value) { run += 1 } else { break }
                }
                apart = run >= 3
            }
            if apart { parts.append(current); current = "" }
            current.append(character)
        }
        if !current.isEmpty { parts.append(current) }
        return parts
    }

    static func unaccent(_ text: String) -> String {
        text.folding(options: .diacriticInsensitive, locale: Locale(identifier: "en_US_POSIX"))
    }

    static func isLetter(_ character: Character) -> Bool {
        character.isASCII && character.isLetter
    }

    static func isDigit(_ character: Character) -> Bool {
        character.isASCII && character.isNumber
    }

    static func isFlag(_ character: Character) -> Bool {
        character.unicodeScalars.contains { (0x1F1E6...0x1F1FF).contains($0.value) }
    }

    static func flagCode(_ scalars: some Collection<Unicode.Scalar>) -> String {
        let letters = scalars.prefix(2).compactMap { UnicodeScalar($0.value - 0x1F1E6 + 65) }
        guard letters.count == 2 else { return "" }
        return String(String.UnicodeScalarView(letters))
    }
}