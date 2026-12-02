import Foundation

/// The facts of a title as the screens write them: the year of a date,
/// "1 h 48" of a duration, "7,2" of a rating, its genres and the first
/// names of its cast. Each provider writes these fields its own way; the
/// fiche and the banner of the selection read them through here.
public enum TitleFacts {
    /// The text of a field worth showing: trimmed, not empty, not "0".
    public static func clean(_ value: String?) -> String? {
        guard let text = value?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty, text != "0" else { return nil }
        return text
    }

    /// A full date or a year becomes the year alone.
    public static func year(_ value: String?) -> String? {
        guard let text = clean(value) else { return nil }
        if let range = text.range(of: #"(18|19|20|21)[0-9]{2}"#, options: .regularExpression) { return String(text[range]) }
        return text
    }

    /// "01:48:00", "108" and "108 min" all read as "1 h 48"; a provider's
    /// own wording, such as "1 h 58 min", is kept as written.
    public static func duration(_ value: String?) -> String? {
        guard let text = clean(value) else { return nil }
        let fields = text.split(separator: ":", omittingEmptySubsequences: false)
        let parts = fields.compactMap { Int($0) }
        var minutes: Int?
        if fields.count == 3, parts.count == 3 { minutes = parts[0] * 60 + parts[1] }
        else if fields.count == 2, parts.count == 2 { minutes = parts[0] }
        else if let plain = Int(text), plain > 0, plain < 1000 { minutes = plain }
        else if let range = text.range(of: #"^[0-9]{1,3} ?(min|mn|mins|minutes)\.?$"#, options: [.regularExpression, .caseInsensitive]),
                range == text.startIndex..<text.endIndex {
            minutes = Int(text.prefix { $0.isNumber })
        }
        guard let minutes, minutes > 0 else { return text }
        return minutes >= 60 ? "\(minutes / 60) h \(String(format: "%02d", minutes % 60))" : "\(minutes) min"
    }

    /// A rating as the screens show it, "7,2"; none for a zero or a word.
    public static func rating(_ value: String?) -> String? {
        guard let text = clean(value),
              let number = Double(text.replacingOccurrences(of: ",", with: ".").prefix(while: { $0.isNumber || $0 == "." })),
              number > 0 else { return nil }
        return String(format: "%.1f", number).replacingOccurrences(of: ".", with: ",")
    }

    /// The genres, each once, in the order given.
    public static func genres(_ value: String?, limit: Int = 5) -> [String] {
        names(value, limit: limit, separators: [",", "/", "|", "·"])
    }

    /// The first names of a list of people.
    public static func people(_ value: String?, limit: Int = 3) -> [String] {
        names(value, limit: limit, separators: [",", "|", "/", "·", ";"])
    }

    private static func names(_ value: String?, limit: Int, separators: Set<Character>) -> [String] {
        guard let text = clean(value), limit > 0 else { return [] }
        // Each once: a provider may give the same name twice.
        var seen = Set<String>()
        return text.split(whereSeparator: { separators.contains($0) })
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && seen.insert($0).inserted }
            .prefix(limit).map { $0 }
    }

    /// What the sleeve of a title without a picture prints: its title,
    /// without the label of its language nor its year in brackets, and its
    /// year. No regular expression here: a catalogue whose titles have no
    /// picture prints dozens of sleeves at once.
    public static func printed(name: String, year: String?) -> (title: String, year: String?) {
        var title = MediaLanguage.bareTitle(of: name).trimmingCharacters(in: .whitespaces)
        var printedYear = clean(year).flatMap(yearDigits)
        if title.hasSuffix(")"), let open = title.lastIndex(of: "(") {
            let inside = String(title[title.index(after: open)..<title.index(before: title.endIndex)])
            if let found = yearDigits(inside), found == inside {
                printedYear = printedYear ?? found
                let bare = title[..<open].trimmingCharacters(in: .whitespaces)
                if !bare.isEmpty { title = bare }
            }
        }
        return (title, printedYear)
    }

    /// The first four digits standing alone that read as a year.
    private static func yearDigits(_ text: String) -> String? {
        var run = ""
        for character in text + " " {
            if character.isASCII, character.isNumber { run.append(character); continue }
            if run.count == 4, let number = Int(run), (1880...2100).contains(number) { return run }
            run = ""
        }
        return nil
    }

    /// The name of an episode as its provider writes it, without what the
    /// screen says already: the name of its series and its place in it.
    /// "FR - WandaVision (2021) (US) - S01E01 - Filmé devant public" is
    /// "Filmé devant public". On the list of David every name under the
    /// pictures of the episodes began the same way, and the end, which alone
    /// tells them apart, was cut (2/12). Nil when nothing is left that is the
    /// episode's own: "WandaVision - S01E02", "Épisode 3".
    public static func episodeTitle(_ raw: String, series: String) -> String? {
        let separators = CharacterSet(charactersIn: "-–—:|·.,;/_").union(.whitespacesAndNewlines)
        var text = raw.trimmingCharacters(in: separators)
        guard !text.isEmpty else { return nil }
        // The series as it is named, then without its language tag ("FR - ")
        // and without what follows its name in brackets ("(2021) (US)").
        var names = [series.trimmingCharacters(in: .whitespacesAndNewlines)]
        if let tag = names[0].range(of: #"^[A-Za-z]{2,4}\s*[-|:]\s*"#, options: .regularExpression) {
            names.append(String(names[0][tag.upperBound...]))
        }
        for name in names {
            if let bracket = name.range(of: #"\s*[(\[].*$"#, options: .regularExpression) { names.append(String(name[..<bracket.lowerBound])) }
        }
        names = names.filter { $0.count >= 2 }.sorted { $0.count > $1.count }
        let place = #"(s\s*\d{1,3}\s*[ex]\s*\d{1,4}|\d{1,2}\s*x\s*\d{1,3}|(saison|season|temporada|staffel)\s*\d{1,3}\W*(épisode|episode|episodio|folge|ep|e)\s*\.?\s*\d{1,4}|(épisode|episode|episodio|folge|ep|e)\s*\.?\s*\d{1,4})"#
        let leading = "(?i)^" + place + #"(?=$|[^\p{L}\p{N}])"#
        let trailing = #"(?i)(?<=^|[^\p{L}\p{N}])"# + place + #"[)\]]?$"#
        func dropSeries() -> Bool {
            for name in names {
                guard let found = text.range(of: name, options: [.anchored, .caseInsensitive, .diacriticInsensitive]) else { continue }
                let rest = text[found.upperBound...].trimmingCharacters(in: .whitespaces)
                // "Lost and Found" is not the series "Lost" and a name: what
                // follows the series must be a separator or a place.
                guard rest.isEmpty || rest.unicodeScalars.first.map({ CharacterSet(charactersIn: "-–—:|·.,;/_").contains($0) }) == true
                    || rest.range(of: leading, options: .regularExpression) != nil else { continue }
                text = rest.trimmingCharacters(in: separators)
                return true
            }
            return false
        }
        func dropPlace() -> Bool {
            if let found = text.range(of: leading, options: .regularExpression) {
                text = text[found.upperBound...].trimmingCharacters(in: separators)
                return true
            }
            if let found = text.range(of: trailing, options: .regularExpression) {
                text = text[..<found.lowerBound].trimmingCharacters(in: separators.union(CharacterSet(charactersIn: "([")))
                return true
            }
            return false
        }
        // In any order, and the series may come back after the place:
        // "S01E01 - WandaVision - Filmé devant public".
        for _ in 0..<3 where !text.isEmpty { if !dropSeries() && !dropPlace() { break } }
        if text.isEmpty || text.range(of: #"^\d{1,4}$"#, options: .regularExpression) != nil { return nil }
        return text
    }

    /// A number below `count` that a name always gives again, at every
    /// launch and on every device, whatever its capitals: the ink of the
    /// sleeve printed for a title without a picture.
    public static func ink(for name: String, among count: Int) -> Int {
        guard count > 1 else { return 0 }
        var hash: UInt32 = 2_166_136_261
        for scalar in name.lowercased().unicodeScalars { hash = (hash ^ scalar.value) &* 16_777_619 }
        return Int(hash % UInt32(count))
    }
}
