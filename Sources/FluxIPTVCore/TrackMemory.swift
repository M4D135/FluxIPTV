import Foundation

// "les reglages langue sous titres etc faut les garder une fois setté, ça
// evite d'avoir a les remettre ou reconfigurer a chaque episode de serie par
// exemple, pareil film" (David, 2/12). The sound and the subtitles a viewer
// chooses are kept as what names them, a language first, and the next title
// is given the track that answers best. A title that has no such track
// keeps what its stream chose: nothing is forced.

/// The language a track of sound or of subtitles says it is in, read in the
/// name an engine or a provider gives it: "Français", "English [eng]",
/// "AC3 5.1 FR", "Track 2 - [Spanish]".
public enum TrackLanguage {
    private static let names: [String: String] = [
        "francais": "fr", "french": "fr", "fre": "fr", "fra": "fr", "fr": "fr", "vf": "fr", "vff": "fr", "vfq": "fr", "truefrench": "fr",
        "english": "en", "anglais": "en", "ingles": "en", "eng": "en", "en": "en",
        "espanol": "es", "spanish": "es", "espagnol": "es", "castellano": "es", "spa": "es", "es": "es",
        "deutsch": "de", "german": "de", "allemand": "de", "ger": "de", "deu": "de", "de": "de",
        "italiano": "it", "italian": "it", "italien": "it", "ita": "it",
        "portugues": "pt", "portuguese": "pt", "portugais": "pt", "por": "pt", "pt": "pt",
        "russian": "ru", "russe": "ru", "rus": "ru", "ru": "ru", "русский": "ru",
        "japanese": "ja", "japonais": "ja", "jpn": "ja", "ja": "ja", "日本語": "ja",
        "chinese": "zh", "chinois": "zh", "chi": "zh", "zho": "zh", "zh": "zh", "中文": "zh",
        "arabic": "ar", "arabe": "ar", "ara": "ar", "ar": "ar", "العربية": "ar",
        "dutch": "nl", "nederlands": "nl", "neerlandais": "nl", "nld": "nl", "dut": "nl", "nl": "nl",
        "polish": "pl", "polski": "pl", "polonais": "pl", "pol": "pl", "pl": "pl",
        "turkish": "tr", "turkce": "tr", "turc": "tr", "tur": "tr", "tr": "tr",
        "korean": "ko", "coreen": "ko", "kor": "ko", "ko": "ko", "한국어": "ko"
    ]

    /// The whole names come first: "Sous-titres en français" is French, not
    /// the English of its "en".
    public static func code(in title: String) -> String? {
        let words = TrailerTitleMatch.words(title)
        return (words.filter { $0.count > 2 } + words.filter { $0.count <= 2 }).lazy.compactMap { names[$0] }.first
    }

    /// What a track is remembered by: its name, and the language its engine
    /// tells when the name says none ("Piste 2" is Japanese in one episode
    /// and English in the next).
    public static func remembered(title: String, language: String?) -> String {
        guard let language, !language.isEmpty, code(in: title) == nil else { return title }
        return title + " " + language
    }

    static func isLanguageWord(_ word: String) -> Bool { names[word] != nil }
}

/// One track as it was chosen: its language when its name says one, and the
/// words of its name, which tell a track for the hard of hearing or a
/// commentary from the plain one.
public struct TrackChoice: Codable, Equatable, Sendable {
    public let language: String?
    public let words: [String]

    public init(title: String) {
        words = TrailerTitleMatch.words(title)
        language = TrackLanguage.code(in: title)
    }

    /// Words that say what kind of track this is, apart from its language
    /// and from what only numbers it ("track", "piste", "2").
    private static func flavour(_ words: [String]) -> Set<String> {
        Set(words.filter { !TrackLanguage.isLanguageWord($0) && Int($0) == nil && !["track", "piste", "pista", "audio", "stereo", "sous", "titres", "subtitles", "subtitle"].contains($0) })
    }

    /// The track among `titles` that answers this choice best, or none: the
    /// same name first; else the same language, and among several the one of
    /// the same kind, the plain one before a commentary nobody asked for.
    public func bestIndex(among titles: [String]) -> Int? {
        let candidates = titles.map { TrailerTitleMatch.words($0) }
        if let same = candidates.firstIndex(of: words) { return same }
        guard let language else { return nil }
        let wanted = Self.flavour(words)
        var best: (index: Int, score: Int)?
        for (index, title) in titles.enumerated() where TrackLanguage.code(in: title) == language {
            let kind = Self.flavour(candidates[index])
            let score = 2 * kind.intersection(wanted).count - kind.subtracting(wanted).count - wanted.subtracting(kind).count
            if best == nil || score > best!.score { best = (index, score) }
        }
        return best?.index
    }
}

/// The subtitles as they were chosen: none, or a track.
public enum SubtitleChoice: Codable, Equatable, Sendable {
    case off
    case track(TrackChoice)
}

/// What is kept from a title to the next. The sound last chosen, and for a
/// series the sound last chosen in that series, which wins there: a series
/// watched in its original version does not change the films. The subtitles
/// are kept by the language of the sound that plays: subtitles turned on
/// under a foreign sound do not come back under one's own language.
public struct TrackMemory: Codable, Equatable, Sendable {
    public static let storageKey = "fluxiptv.playback.trackMemory.v1"
    private static let collections = 200

    public var audio: TrackChoice?
    public var audioByCollection: [String: TrackChoice] = [:]
    /// The collections in the order they were last written, oldest first.
    public var collectionOrder: [String] = []
    public var subtitles: SubtitleChoice?
    public var subtitlesByAudio: [String: SubtitleChoice] = [:]

    public init() {}

    public mutating func rememberAudio(title: String, collection: String?) {
        let choice = TrackChoice(title: title)
        audio = choice
        guard let collection else { return }
        audioByCollection[collection] = choice
        collectionOrder.removeAll { $0 == collection }
        collectionOrder.append(collection)
        while collectionOrder.count > Self.collections { audioByCollection[collectionOrder.removeFirst()] = nil }
    }

    /// `title`: nil when the subtitles are turned off.
    public mutating func rememberSubtitles(title: String?, underAudio audioTitle: String?) {
        let choice = title.map { SubtitleChoice.track(TrackChoice(title: $0)) } ?? .off
        subtitles = choice
        subtitlesByAudio[Self.key(audioTitle)] = choice
    }

    public func audioChoice(collection: String?) -> TrackChoice? {
        collection.flatMap { audioByCollection[$0] } ?? audio
    }

    /// What was chosen under a sound of this language; under a sound that
    /// names no language, what was chosen last. Nothing under a language
    /// never heard: the title keeps the subtitles its stream chose.
    public func subtitleChoice(underAudio audioTitle: String?) -> SubtitleChoice? {
        let key = Self.key(audioTitle)
        return subtitlesByAudio[key] ?? (key == "?" ? subtitles : nil)
    }

    private static func key(_ audioTitle: String?) -> String {
        audioTitle.flatMap { TrackLanguage.code(in: $0) } ?? "?"
    }
}
