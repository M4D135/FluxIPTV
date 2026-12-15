import XCTest
@testable import FluxIPTVCore
final class ViewingHistoryTests: XCTestCase {
    func testPortableResumeWithoutDurationSurvivesRewatchAndManualMarks() throws {
        var history = ViewingHistory(portable: [
            PersonalProgress(id: "film", seconds: 95, duration: 0, completed: true),
            PersonalProgress(id: "episode", seconds: 30, duration: 0, completed: false),
            PersonalProgress(id: "intro", seconds: 29, duration: 0, completed: false),
            PersonalProgress(id: "marked", seconds: 0, duration: 0, completed: true, resumeAt: 75)
        ])
        XCTAssertEqual(history.resumeSeconds(for: "film"), 95)
        XCTAssertEqual(history.entries["film"]?.completed, true)
        XCTAssertEqual(history.resumeSeconds(for: "episode"), 30)
        XCTAssertNil(history.resumeSeconds(for: "intro"))
        history.record(id: "film", seconds: 0, duration: 0)
        XCTAssertNil(history.resumeSeconds(for: "film"))
        XCTAssertEqual(history.entries["film"]?.completed, true)
        history.record(id: "new", seconds: 0, duration: 0)
        XCTAssertNil(history.entries["new"])
        history.markWatched(id: "episode")
        XCTAssertNil(history.resumeSeconds(for: "episode"))
        XCTAssertEqual(history.entries["episode"]?.duration, 0)
        history = try JSONDecoder().decode(ViewingHistory.self, from: JSONEncoder().encode(history))
        history.markUnwatched(id: "episode")
        history.markUnwatched(id: "marked")
        XCTAssertEqual(history.resumeSeconds(for: "episode"), 30)
        XCTAssertEqual(history.resumeSeconds(for: "marked"), 75)
        history.record(id: "episode", seconds: 60, duration: 75)
        XCTAssertNil(history.resumeSeconds(for: "episode"))
    }

    func testOverflowOnlyEvictsTheOldestBookmarkEvenForAnImportedHistory() {
        let start = Date(timeIntervalSince1970: 1_798_000_000)
        let rows = (0..<1050).map {
            PersonalProgress(id: "film-\($0)", seconds: 42, duration: 640, completed: false,
                             updated: start.addingTimeInterval(Double($0)))
        }
        var history = ViewingHistory(portable: rows)
        history.record(id: "film-0", seconds: 93, duration: 640, now: start.addingTimeInterval(1050))
        history.record(id: "new", seconds: 66, duration: 640, now: start.addingTimeInterval(1051))
        XCTAssertEqual(history.entries.count, 1050)
        XCTAssertEqual(history.resumeSeconds(for: "film-0"), 93)
        XCTAssertNil(history.entries["film-1"])
        XCTAssertEqual(history.resumeSeconds(for: "new"), 66)
        history.record(id: "older", seconds: 80, duration: 640, now: start)
        XCTAssertNil(history.entries["older"])
        XCTAssertEqual(history.entries.count, 1050)
    }

    func testATitleBelongsToTheSourceItsIdentityNames() {
        let one = UUID().uuidString, two = UUID().uuidString
        var history = ViewingHistory()
        for id in [one + ":movie:1", two + ":movie:1", two, "film", "a-film-of-a-fixture-with-a-rather-long-name"] {
            history.record(id: id, seconds: 60, duration: 600)
        }
        func belongs(_ id: String, _ source: String?) -> Bool { history.entries[id]?.mayBelong(to: source) == true }
        XCTAssertTrue(belongs(one + ":movie:1", one))
        XCTAssertFalse(belongs(two + ":movie:1", one))
        XCTAssertTrue(belongs(two + ":movie:1", nil))
        XCTAssertTrue(belongs("film", one))
        XCTAssertTrue(belongs("a-film-of-a-fixture-with-a-rather-long-name", one))
    }

    func testResumeAndCompletion() {
        var h = ViewingHistory()
        h.record(id: "a", seconds: 120, duration: 600)
        XCTAssertEqual(h.resumeSeconds(for: "a"), 120)
        h.record(id: "a", seconds: 590, duration: 600)
        XCTAssertNil(h.resumeSeconds(for: "a"))
        XCTAssertEqual(h.entries["a"]?.completed, true)
        h.record(id: "a", seconds: 70, duration: 600)
        XCTAssertEqual(h.entries["a"]?.completed, true)
        XCTAssertEqual(h.resumeSeconds(for: "a"), 70)
        h.record(id: "b", seconds: 7, duration: 600)
        XCTAssertEqual(h.entries["b"]?.completed, false)
    }
    func testInvalidAndPersistence() throws {
        var h = ViewingHistory()
        h.record(id: "a", seconds: .nan, duration: 600)
        XCTAssertTrue(h.entries.isEmpty)
        h.record(id: "a", seconds: 50, duration: 200)
        let copy = try JSONDecoder().decode(ViewingHistory.self, from: JSONEncoder().encode(h))
        XCTAssertEqual(copy.resumeSeconds(for: "a"), 50)
        h.clear(); XCTAssertTrue(h.entries.isEmpty)
    }
    /// "faut que ça soit pratique aussi a gerer a la telecommande" (David,
    /// 2/12): a season opens on the episode to go on with, and OK plays it.
    func testASeasonOpensOnTheEpisodeToGoOnWith() {
        let season = ["e1", "e2", "e3", "e4"]
        var h = ViewingHistory()
        let start = Date(timeIntervalSince1970: 1_000_000)
        XCTAssertNil(h.episodeToResume(among: []))
        // Nothing watched: the first one.
        XCTAssertEqual(h.episodeToResume(among: season), "e1")
        // Left on the way: that one.
        h.record(id: "e1", seconds: 900, duration: 2520, now: start)
        XCTAssertEqual(h.episodeToResume(among: season), "e1")
        // Watched whole: the one after it.
        h.record(id: "e1", seconds: 2510, duration: 2520, now: start.addingTimeInterval(10))
        XCTAssertEqual(h.episodeToResume(among: season), "e2")
        // The last one touched decides, not the furthest one.
        h.record(id: "e3", seconds: 2510, duration: 2520, now: start.addingTimeInterval(20))
        h.record(id: "e2", seconds: 600, duration: 2520, now: start.addingTimeInterval(30))
        XCTAssertEqual(h.episodeToResume(among: season), "e2")
        // Only just started: it is the one that was chosen.
        h.record(id: "e4", seconds: 5, duration: 2520, now: start.addingTimeInterval(40))
        XCTAssertEqual(h.episodeToResume(among: season), "e4")
        // Watched again from its middle: it goes on, though it was seen whole.
        h.record(id: "e1", seconds: 700, duration: 2520, now: start.addingTimeInterval(50))
        XCTAssertEqual(h.episodeToResume(among: season), "e1")
        // The last of the season watched whole: what the season still has to show…
        h.record(id: "e4", seconds: 2515, duration: 2520, now: start.addingTimeInterval(60))
        XCTAssertEqual(h.episodeToResume(among: season), "e2")
        // …and its first episode once all of it was seen.
        h.record(id: "e2", seconds: 2515, duration: 2520, now: start.addingTimeInterval(70))
        h.record(id: "e4", seconds: 2516, duration: 2520, now: start.addingTimeInterval(80))
        XCTAssertEqual(h.episodeToResume(among: season), "e1")
        // The episodes of another season say nothing here.
        XCTAssertEqual(h.episodeToResume(among: ["x1", "x2"]), "x1")
    }
    /// « Marquer comme vu » / « Marquer comme non vu » (David, 9/12).
    /// « vu » by mistake, then « non vu »: the place being watched comes back (audit of 0.9.61, finding 4).
    func testAMarkMadeByMistakeKeepsThePlace() throws {
        var h = ViewingHistory()
        h.record(id: "film", seconds: 1800, duration: 6000)
        h.markWatched(id: "film")
        XCTAssertNil(h.resumeSeconds(for: "film"))
        XCTAssertEqual(h.entries["film"]?.completed, true)
        h.markUnwatched(id: "film")
        XCTAssertEqual(h.resumeSeconds(for: "film"), 1800)
        XCTAssertEqual(h.entries["film"]?.completed, false)
        // Marked twice, the place survives, and through the storage of the device.
        h.markWatched(id: "film"); h.markWatched(id: "film")
        let kept = try JSONDecoder().decode(ViewingHistory.self, from: JSONEncoder().encode(h))
        var again = kept
        again.markUnwatched(id: "film")
        XCTAssertEqual(again.resumeSeconds(for: "film"), 1800)
        // A title never begun is simply forgotten.
        h.markWatched(id: "new"); h.markUnwatched(id: "new")
        XCTAssertNil(h.entries["new"])
    }

    func testMarkedByHand() {
        var h = ViewingHistory()
        h.markWatched(id: "never")
        XCTAssertEqual(h.entries["never"]?.completed, true)
        XCTAssertNil(h.resumeSeconds(for: "never"))
        h.record(id: "half", seconds: 300, duration: 600)
        XCTAssertEqual(h.resumeSeconds(for: "half"), 300)
        h.markWatched(id: "half")
        XCTAssertEqual(h.entries["half"]?.completed, true)
        XCTAssertNil(h.resumeSeconds(for: "half"), "a watched episode has nothing to resume")
        // Watched again from its start, it stays watched, as one seen to its end.
        h.record(id: "half", seconds: 40, duration: 600)
        XCTAssertEqual(h.entries["half"]?.completed, true)
        h.markUnwatched(id: "half")
        XCTAssertNil(h.entries["half"])
        XCTAssertNil(h.resumeSeconds(for: "half"))
        // The order of the season follows: the one after the last watched is offered.
        h.markWatched(id: "e1"); h.markWatched(id: "e2", now: Date().addingTimeInterval(1))
        XCTAssertEqual(h.episodeToResume(among: ["e1", "e2", "e3"]), "e3")
    }

    // MARK: Where a film that plays stands

    /// The place of a film goes beside the history while it plays, and into it
    /// at a pause: nothing of it may be lost on the way.
    func testWhereAFilmStandsIsTakenOnce() {
        let start = Date(timeIntervalSince1970: 1_000_000)
        var h = ViewingHistory(), standing = ViewingHistory.Standing()
        h.record(id: "film", seconds: 60, duration: 6000, now: start)
        for minute in 2...9 { standing.record(id: "film", seconds: Double(minute) * 60, duration: 6000, over: h, now: start.addingTimeInterval(Double(minute) * 60)) }
        XCTAssertEqual(h.resumeSeconds(for: "film"), 60, "The history is not told of each minute.")
        // What is written down on the way has it, without the history being told.
        XCTAssertEqual(h.taking(standing).resumeSeconds(for: "film"), 540)
        XCTAssertTrue(h.take(&standing))
        XCTAssertEqual(h.resumeSeconds(for: "film"), 540); XCTAssertEqual(h.entries["film"]?.updated, start.addingTimeInterval(540))
        XCTAssertNil(standing.entry); XCTAssertFalse(h.take(&standing), "Once.")
    }

    /// A clock set back while a film plays: where it stands now is still the latest.
    func testWhereAFilmStandsIsTheLatestAfterAClockSetBack() {
        let noon = Date(timeIntervalSince1970: 1_000_000)
        var h = ViewingHistory(), standing = ViewingHistory.Standing()
        h.record(id: "film", seconds: 1200, duration: 6000, now: noon)
        standing.record(id: "film", seconds: 1800, duration: 6000, over: h, now: noon.addingTimeInterval(-3000))
        XCTAssertEqual(h.taking(standing).resumeSeconds(for: "film"), 1800)
        XCTAssertTrue(h.take(&standing)); XCTAssertEqual(h.resumeSeconds(for: "film"), 1800)
    }

    /// Watched to its end, then wound back: the film stays seen.
    func testAFilmSeenToItsEndAndWoundBackStaysSeen() {
        let start = Date(timeIntervalSince1970: 1_000_000)
        var h = ViewingHistory(), standing = ViewingHistory.Standing()
        standing.record(id: "film", seconds: 5900, duration: 6000, over: h, now: start)
        XCTAssertEqual(standing.entry?.completed, true)
        standing.record(id: "film", seconds: 1200, duration: 6000, over: h, now: start.addingTimeInterval(60))
        h.take(&standing)
        XCTAssertEqual(h.entries["film"]?.completed, true); XCTAssertEqual(h.resumeSeconds(for: "film"), 1200)
        // One that was seen before its film played again stays seen too.
        h.markWatched(id: "autre", now: start)
        standing.record(id: "autre", seconds: 300, duration: 6000, over: h, now: start.addingTimeInterval(120))
        h.take(&standing)
        XCTAssertEqual(h.entries["autre"]?.completed, true); XCTAssertEqual(h.resumeSeconds(for: "autre"), 300)
    }

    /// What was told of the title meanwhile — by hand, or by another device —
    /// and is later stays.
    func testWhatWasToldSinceStays() {
        let start = Date(timeIntervalSince1970: 1_000_000)
        var h = ViewingHistory(), standing = ViewingHistory.Standing()
        standing.record(id: "film", seconds: 1800, duration: 6000, over: h, now: start)
        h.record(id: "film", seconds: 3000, duration: 6000, now: start.addingTimeInterval(600))
        XCTAssertFalse(h.take(&standing)); XCTAssertEqual(h.resumeSeconds(for: "film"), 3000)
        // Only that it was seen to its end is added.
        standing.record(id: "film", seconds: 5990, duration: 6000, over: ViewingHistory(), now: start)
        XCTAssertTrue(h.take(&standing))
        XCTAssertEqual(h.entries["film"]?.completed, true); XCTAssertEqual(h.resumeSeconds(for: "film"), 3000)
        // Told « non vu », a film leaves both.
        standing.record(id: "film", seconds: 4000, duration: 6000, over: h, now: start.addingTimeInterval(700))
        standing.drop("autre"); XCTAssertNotNil(standing.entry)
        standing.drop("film"); h.markUnwatched(id: "film")
        XCTAssertFalse(h.take(&standing)); XCTAssertNil(h.entries["film"])
    }
}
