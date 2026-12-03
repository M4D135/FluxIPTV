import XCTest
@testable import FluxIPTVCore

final class TrailerSpeechTests: XCTestCase {
    func testTheNameOfAVideoTellsWhatItSpeaks() {
        let cases: [(String, TrailerSpeech)] = [
            ("DUNE : DEUXIÈME PARTIE - Bande-annonce officielle VF", .spoken("fr")),
            ("Oppenheimer - Bande annonce VOST [Au cinéma le 19 juillet]", .subtitled("fr")),
            ("Oppenheimer | Bande-Annonce VOSTFR", .subtitled("fr")),
            ("Parasite - Trailer sous-titré français", .subtitled("fr")),
            ("Intouchables - Bande-annonce", .spoken("fr")),
            ("Inception Bande-annonce VO", .original),
            ("BARBIE Trailer French (2023)", .spoken("fr")),
            // A word of the name of a film is not the language of its trailer.
            ("The French Dispatch | Official Trailer", .original),
            ("The English Patient - Official Trailer", .original),
            ("BARBIE Trailer 3 German Deutsch (2023)", .spoken("de")),
            ("Barbie | Tráiler oficial", .spoken("es")),
            ("Barbie - Trailer Español Latino", .spoken("es")),
            ("Barbie | Trailer subtitulado", .subtitled("es")),
            ("Barbie | Trailer Oficial Legendado", .subtitled("pt")),
            ("Barbie | Trailer Dublado", .spoken("pt")),
            ("Барби — Русский трейлер (2023)", .spoken("ru")),
            ("Барби — Трейлер (субтитры)", .subtitled("ru")),
            ("映画『バービー』本予告", .subtitled("ja")),
            ("映画『バービー』吹替版予告", .spoken("ja")),
            ("芭比 | 官方预告", .subtitled("zh")),
            ("الإعلان الرسمي لفيلم باربي مترجم", .subtitled("ar")),
            ("Barbie - Trailer Ufficiale Italiano", .spoken("it")),
            ("Jawan | Official Hindi Trailer", .spoken("hi")),
            ("Parasite - Official Trailer (English Subs)", .subtitled("en")),
            ("Barbie | Main Trailer", .original),
            ("Superman | Official Trailer | DC", .original)
        ]
        for (title, speech) in cases { XCTAssertEqual(TrailerSpeech.read(title), speech, title) }
    }

    func testTheNameOfAVideoTellsThatItIsATrailer() {
        for title in ["Dune | Official Trailer 3", "Dune - Teaser", "Dune : bande-annonce", "Дюна — трейлер", "映画『デューン』予告編", "Dune Trailers"] {
            XCTAssertTrue(TrailerSpeech.namesATrailer(title), title)
        }
        for title in ["Dune", "Just Ken Exclusive", "Dune - The Full Score", "La bande à Picsou"] { XCTAssertFalse(TrailerSpeech.namesATrailer(title), title) }
    }

    func testTheInterfaceThenItsSubtitlesThenTheFilmsOwnLanguage() {
        func rank(_ speech: TrailerSpeech, _ interface: String = "fr", _ original: String? = "en") -> Int { speech.rank(interface: interface, original: original) }
        XCTAssertLessThan(rank(.spoken("fr")), rank(.subtitled("fr")))
        XCTAssertLessThan(rank(.subtitled("fr")), rank(.original))
        XCTAssertEqual(rank(.original), rank(.spoken("en")))
        // The film's own version, subtitled for others, after its plain version.
        XCTAssertLessThan(rank(.original), rank(.subtitled("pt")))
        XCTAssertGreaterThan(rank(.spoken("de")), TrailerSpeech.farthestLookedUp)
        XCTAssertLessThanOrEqual(rank(.spoken("en"), "fr", "ko"), TrailerSpeech.farthestLookedUp)
        XCTAssertGreaterThan(rank(.spoken("en"), "fr", "ko"), rank(.original, "fr", "ko"))
        // A film made in the language of the interface.
        XCTAssertEqual(rank(.original, "fr", "fr"), 0)
        // Nothing known of the film: English is taken for its own language.
        XCTAssertEqual(rank(.spoken("en"), "fr", nil), rank(.original, "fr", nil))
    }
}
