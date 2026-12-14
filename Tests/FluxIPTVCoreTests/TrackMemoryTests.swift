import XCTest
@testable import FluxIPTVCore

final class TrackMemoryTests: XCTestCase {
    func testALanguageIsReadInTheNameOfATrack() {
        XCTAssertEqual(TrackLanguage.code(in: "Français"), "fr")
        XCTAssertEqual(TrackLanguage.code(in: "Anglais (version originale)"), "en")
        XCTAssertEqual(TrackLanguage.code(in: "Track 2 - [Spanish]"), "es")
        XCTAssertEqual(TrackLanguage.code(in: "AC3 5.1 FR"), "fr")
        XCTAssertEqual(TrackLanguage.code(in: "eng"), "en")
        XCTAssertEqual(TrackLanguage.code(in: "日本語"), "ja")
        XCTAssertNil(TrackLanguage.code(in: "Piste 1"))
        // "it" is a word of English before it is a code of Italian.
        XCTAssertNil(TrackLanguage.code(in: "Making of it"))
        XCTAssertEqual(TrackLanguage.code(in: "Italiano"), "it")
        // A whole name before a code of two letters, which may be a word of the sentence.
        XCTAssertEqual(TrackLanguage.code(in: "Sous-titres en français"), "fr")
        XCTAssertEqual(TrackLanguage.code(in: "Audio en español"), "es")
    }

    func testATrackWithoutANameIsRememberedByItsLanguage() {
        XCTAssertEqual(TrackLanguage.remembered(title: "Français", language: "fra"), "Français")
        XCTAssertEqual(TrackLanguage.remembered(title: "Piste 2", language: nil), "Piste 2")
        let japanese = TrackChoice(title: TrackLanguage.remembered(title: "Piste 2", language: "jpn"))
        let next = [("Piste 1", "jpn"), ("Piste 2", "eng")].map { TrackLanguage.remembered(title: $0.0, language: $0.1) }
        XCTAssertEqual(japanese.bestIndex(among: next), 0)
    }

    func testTheNextTitleGetsTheTrackOfTheSameLanguageAndKind() {
        let french = TrackChoice(title: "Français")
        XCTAssertEqual(french.bestIndex(among: ["English", "French", "Spanish"]), 1)
        XCTAssertEqual(french.bestIndex(among: ["eng", "fre"]), 1)
        XCTAssertNil(french.bestIndex(among: ["English", "Deutsch"]))
        // The plain track before the one for the hard of hearing, and the reverse when that one was chosen.
        XCTAssertEqual(french.bestIndex(among: ["Français (malentendants)", "Français", "Anglais"]), 1)
        let hardOfHearing = TrackChoice(title: "Français (malentendants)")
        XCTAssertEqual(hardOfHearing.bestIndex(among: ["Français", "Français (malentendants)", "Anglais"]), 1)
        XCTAssertEqual(hardOfHearing.bestIndex(among: ["Anglais", "Français"]), 1)
        // The same name wins over everything, language or not.
        let unnamed = TrackChoice(title: "Piste 2")
        XCTAssertEqual(unnamed.bestIndex(among: ["Piste 1", "Piste 2"]), 1)
        XCTAssertNil(unnamed.bestIndex(among: ["Piste 1", "Piste 3"]))
        XCTAssertNil(french.bestIndex(among: []))
    }

    func testASeriesKeepsItsOwnSoundAndTheFilmsKeepTheirs() {
        var memory = TrackMemory()
        XCTAssertNil(memory.audioChoice(collection: nil))
        memory.rememberAudio(title: "Français", collection: nil)
        memory.rememberAudio(title: "Japonais", collection: "series-anime")
        // The last sound chosen anywhere is that of the series; another series and the films follow it…
        XCTAssertEqual(memory.audioChoice(collection: "series-other")?.language, "ja")
        memory.rememberAudio(title: "Français", collection: nil)
        // …until a film is set again: the series keeps its own.
        XCTAssertEqual(memory.audioChoice(collection: nil)?.language, "fr")
        XCTAssertEqual(memory.audioChoice(collection: "series-anime")?.language, "ja")
        XCTAssertEqual(memory.audioChoice(collection: "series-other")?.language, "fr")
    }

    func testSubtitlesAreKeptByTheLanguageOfTheSound() {
        var memory = TrackMemory()
        XCTAssertNil(memory.subtitleChoice(underAudio: "Français"))
        memory.rememberSubtitles(title: "Français", underAudio: "Japonais")
        memory.rememberSubtitles(title: nil, underAudio: "Français")
        XCTAssertEqual(memory.subtitleChoice(underAudio: "Japanese"), .track(TrackChoice(title: "Français")))
        XCTAssertEqual(memory.subtitleChoice(underAudio: "French 5.1"), .off)
        // A language never heard keeps what the stream chose.
        XCTAssertNil(memory.subtitleChoice(underAudio: "English"))
        // A sound that names no language takes what was chosen last.
        XCTAssertEqual(memory.subtitleChoice(underAudio: "Piste 1"), .off)
        XCTAssertEqual(memory.subtitleChoice(underAudio: nil), .off)
    }

    func testTheMemoryIsStoredAndBounded() throws {
        var memory = TrackMemory()
        for index in 0..<230 { memory.rememberAudio(title: index.isMultiple(of: 2) ? "English" : "Français", collection: "series-\(index)") }
        XCTAssertEqual(memory.audioByCollection.count, 200)
        XCTAssertNil(memory.audioByCollection["series-0"])
        XCTAssertEqual(memory.audioByCollection["series-229"]?.language, "fr")
        memory.rememberSubtitles(title: "English [SDH]", underAudio: "English")
        let stored = try JSONEncoder().encode(memory)
        XCTAssertEqual(try JSONDecoder().decode(TrackMemory.self, from: stored), memory)
    }
}
