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

    /// What the provider says of the picture and the sound of a stream (the
    /// `video` and `audio` of `get_vod_info` and of each episode): its
    /// definition, its dynamic range, its codec, its sound and its channels,
    /// in the words of the page (`streamTechnical` of `web/metadata.mjs`).
    /// Nothing is guessed: a field the provider leaves out gives nothing.
    public static func technical(video rawVideo: Any?, audio rawAudio: Any?) -> [String] {
        let video = rawVideo as? [String: Any] ?? [:], audio = rawAudio as? [String: Any] ?? [:]
        func number(_ value: Any?) -> Double {
            if let value = value as? NSNumber { return value.doubleValue }
            if let value = value as? String { return Double(value.trimmingCharacters(in: .whitespaces)) ?? 0 }
            return 0
        }
        func word(_ value: Any?) -> String { (value as? String ?? "").lowercased() }
        var facts: [String] = []
        let width = number(video["width"]), height = number(video["height"])
        if height >= 1600 || width >= 3200 { facts.append("4K") }
        else if height >= 1000 || width >= 1800 { facts.append("1080p") }
        else if height >= 700 || width >= 1200 { facts.append("720p") }
        else if height > 0 { facts.append("SD") }
        switch word(video["color_transfer"]) {
        case "smpte2084":
            let side = video["side_data_list"].map { String(describing: $0) } ?? ""
            let vision = side.range(of: "dovi|dolby vision", options: [.regularExpression, .caseInsensitive]) != nil
            facts.append(vision ? "Dolby Vision" : "HDR10")
        case "arib-std-b67": facts.append("HLG")
        default: break
        }
        let pictures = ["hevc": "HEVC", "h265": "HEVC", "h264": "H.264", "avc": "H.264", "av1": "AV1", "vp9": "VP9", "mpeg2video": "MPEG-2"]
        if let codec = pictures[word(video["codec_name"])] { facts.append(codec) }
        let sounds = ["eac3": "Dolby Digital Plus", "ac3": "Dolby Digital", "truehd": "Dolby TrueHD", "dts": "DTS",
                      "aac": "AAC", "flac": "FLAC", "opus": "Opus", "mp3": "MP3"]
        let named = word(audio["codec_name"])
        if let sound = sounds[named] {
            let said = (audio["profile"] as? String ?? "") + " " + ((audio["tags"] as? [String: Any])?["title"] as? String ?? "")
            let atmos = (named == "eac3" || named == "truehd")
                && said.range(of: "atmos|joc", options: [.regularExpression, .caseInsensitive]) != nil
            facts.append(atmos ? sound + " Atmos" : sound)
        }
        let channels = number(audio["channels"])
        if channels >= 8 { facts.append("7.1") }
        else if channels >= 6 { facts.append("5.1") }
        else if channels == 2 { facts.append("2.0") }
        else if channels == 1 { facts.append("1.0") }
        return facts
    }

    /// The day a title came out, "2011-11-02", when its provider writes a
    /// full date; nothing for a year alone or another wording.
    public static func day(_ value: Any?) -> String? {
        guard let text = (value as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
              text.range(of: #"^[0-9]{4}-[0-9]{2}-[0-9]{2}"#, options: .regularExpression) != nil else { return nil }
        return String(text.prefix(10))
    }

    /// "2011-11-02" as the interface writes a day: "2 nov. 2011" in French,
    /// "Nov 2, 2011" in English. Nothing for a day that is not one.
    public static func printedDay(_ value: String?, language: String) -> String? {
        guard let day = day(value) else { return nil }
        let parts = day.split(separator: "-").compactMap { Int($0) }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(secondsFromGMT: 0) ?? calendar.timeZone
        guard parts.count == 3, let date = calendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2])),
              calendar.component(.month, from: date) == parts[1] else { return nil }
        let writer = DateFormatter()
        writer.calendar = calendar
        writer.timeZone = calendar.timeZone
        writer.locale = Locale(identifier: language)
        writer.dateStyle = .medium
        writer.timeStyle = .none
        return writer.string(from: date)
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
