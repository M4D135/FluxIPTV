#if canImport(CryptoKit) && canImport(SQLite3) && canImport(Darwin)
import SQLite3
#endif
import XCTest
@testable import FluxIPTVCore

/// What the device keeps of a library: its fiches, its seasons, its pictures.
final class ReserveTests: XCTestCase {
    #if canImport(CryptoKit) && canImport(SQLite3) && canImport(Darwin)
    private var directory: URL!
    private let source = UUID(), other = UUID()

    override func setUpWithError() throws {
        directory = FileManager.default.temporaryDirectory.appendingPathComponent("flux-reserve-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }
    override func tearDownWithError() throws { try? FileManager.default.removeItem(at: directory) }

    private func fiche(_ story: String) -> IPTVTitleInfo {
        IPTVTitleInfo(details: IPTVDetails(synopsis: story, year: "1974", genre: "Policier", cast: "Romy Lenoir, Jean Passage"),
                      backdropURL: URL(string: "https://images.invalid/large.jpg"))
    }
    private func key(_ n: Int, _ name: String? = nil, of source: UUID? = nil) -> TitleReserve.Key {
        TitleReserve.Key(source: source ?? self.source, title: "movie-\(n)", name: name ?? "Film \(n)")
    }
    private func story(_ reserve: TitleReserve, _ key: TitleReserve.Key, _ secret: String = "clé") async -> String? {
        await reserve.read(.info, as: IPTVTitleInfo.self, of: key, secret: secret)?.value.details.synopsis
    }

    // MARK: The fiches

    func testAFicheIsFoundAgainAtTheNextLaunch() async throws {
        let when = Date(timeIntervalSince1970: 1_700_000_000)
        let first = TitleReserve(directory: directory)
        let written = await first.write(fiche("Une nuit de pluie."), .info, of: key(1), secret: "clé", at: when)
        XCTAssertTrue(written)
        let next = TitleReserve(directory: directory)
        let kept = await next.read(.info, as: IPTVTitleInfo.self, of: key(1), secret: "clé")
        XCTAssertEqual(kept?.value, fiche("Une nuit de pluie."))
        XCTAssertEqual(kept?.kept, when)
        // Of another account, under another name, of another source: it is not that title's.
        let locked = await story(next, key(1), "autre"), renamed = await story(next, key(1, "Un autre film")), elsewhere = await story(next, key(1, of: other))
        XCTAssertNil(locked); XCTAssertNil(renamed); XCTAssertNil(elsewhere)
        // Asked again, the newer one takes its place.
        await next.write(fiche("Une nuit d’orage."), .info, of: key(1), secret: "clé")
        let replaced = await story(next, key(1)), count = await next.count()
        XCTAssertEqual(replaced, "Une nuit d’orage."); XCTAssertEqual(count, 1)
    }

    func testTheSeasonsOfASeriesAreKeptBesideItsFiche() async {
        let episode = IPTVItem(id: "episode-7", sourceID: source, name: "Le phare", group: "Séries", logoURL: URL(string: "https://images.invalid/7.jpg"), kind: .series,
                               directURL: URL(string: "https://flux.invalid/compte/secret/7.mkv"), xtreamStreamID: "7", fileExtension: "mkv", seasonNumber: 2, episodeNumber: 3)
        var season = IPTVSeason(number: 2, episodes: [episode])
        season.name = "Le retour"; season.technical = ["episode-7": ["4K", "5.1"]]
        let reserve = TitleReserve(directory: directory)
        await reserve.write([season], .seasons, of: key(1), secret: "clé")
        await reserve.write(fiche("Une île."), .info, of: key(1), secret: "clé")
        let seasons = await reserve.read(.seasons, as: [IPTVSeason].self, of: key(1), secret: "clé")?.value, told = await story(reserve, key(1)), count = await reserve.count()
        XCTAssertEqual(seasons, [season]); XCTAssertEqual(told, "Une île."); XCTAssertEqual(count, 1)
    }

    func testTheFileSaysNothingOfWhatItKeeps() async throws {
        let reserve = TitleReserve(directory: directory)
        await reserve.write(fiche("Le secret du phare"), .info, of: key(1, "Phare perdu"), secret: "utilisateur:motdepasse")
        for file in try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil) {
            let bytes = try Data(contentsOf: file)
            for word in ["secret du phare", "Phare perdu", "motdepasse", "images.invalid", "Romy"] {
                XCTAssertNil(bytes.range(of: Data(word.utf8)), word + " dans " + file.lastPathComponent)
            }
        }
        XCTAssertGreaterThan(reserve.bytes, 0)
    }

    func testTheProgrammesOfAChannelLastADay() async {
        let reserve = TitleReserve(directory: directory), now = Date()
        func programmes(_ n: Int) -> [EPGProgramme] {
            (0..<n).map { EPGProgramme(channelID: "c", title: "Journal \($0)", start: now.addingTimeInterval(Double($0) * 1800), end: now.addingTimeInterval(Double($0 + 1) * 1800), summary: "Les titres.") }
        }
        await reserve.write(programmes(40), .programmes, of: key(1), secret: "clé", at: now.addingTimeInterval(-3600))
        await reserve.write(programmes(3), .programmes, of: key(2), secret: "clé", at: now.addingTimeInterval(-90_000))
        // A channel without any is known as such.
        await reserve.write([EPGProgramme](), .programmes, of: key(3), secret: "clé", at: now)
        await reserve.write(fiche("Reste"), .info, of: key(2), secret: "clé", at: now.addingTimeInterval(-90_000))
        await reserve.forget(.programmes, before: now.addingTimeInterval(-86_400))
        let one = await reserve.read(.programmes, as: [EPGProgramme].self, of: key(1), secret: "clé"), two = await reserve.read(.programmes, as: [EPGProgramme].self, of: key(2), secret: "clé")
        let three = await reserve.read(.programmes, as: [EPGProgramme].self, of: key(3), secret: "clé"), told = await story(reserve, key(2)), count = await reserve.count()
        XCTAssertEqual(one?.value, programmes(40)); XCTAssertEqual(one?.kept.timeIntervalSince(now) ?? 0, -3600, accuracy: 0.01)
        XCTAssertNil(two); XCTAssertEqual(three?.value, []); XCTAssertEqual(told, "Reste"); XCTAssertEqual(count, 1)
        // Gone with its channel.
        let gone = await reserve.reconcile(source: source) { $0 == "movie-1" ? "Film 1" : nil }
        XCTAssertEqual(gone, 2)
    }

    /// A preparation given up stops reading what the device keeps.
    func testWhatIsKeptIsNotReadForAPreparationGivenUp() async {
        let reserve = TitleReserve(directory: directory)
        for n in 1...3 { await reserve.write(fiche("Histoire \(n)"), .info, of: key(n), secret: "clé") }
        let given = Task { () -> [String: Set<String>] in
            withUnsafeCurrentTask { $0?.cancel() }
            return await reserve.fresh(of: source)
        }
        let fresh = await given.value, read = await reserve.fresh(of: source)
        XCTAssertEqual(fresh, [:])
        XCTAssertEqual(read.count, 3)
    }

    func testTheReserveFollowsTheList() async {
        let reserve = TitleReserve(directory: directory)
        for n in 1...5 { await reserve.write(fiche("Histoire \(n)"), .info, of: key(n), secret: "clé") }
        await reserve.write(fiche("Ailleurs"), .info, of: key(1, of: other), secret: "clé")
        // A title gone, another under a number given again.
        let list = ["movie-1": "Film 1", "movie-2": "Film 2", "movie-3": "Un film nouveau", "movie-5": "Film 5", "movie-9": "Film 9"]
        let gone = await reserve.reconcile(source: source) { list[$0] }
        XCTAssertEqual(gone, 2)
        let fresh = await reserve.fresh(of: source)
        XCTAssertEqual(fresh, ["movie-1": [TitleReserve.mark(of: "Film 1")], "movie-2": [TitleReserve.mark(of: "Film 2")], "movie-5": [TitleReserve.mark(of: "Film 5")]])
        // Another source keeps its own.
        let elsewhere = await reserve.count(of: other)
        XCTAssertEqual(elsewhere, 1)
        await reserve.remove(source: source)
        let left = await reserve.count()
        XCTAssertEqual(left, 1)
        await reserve.removeAll()
        let empty = await reserve.count()
        XCTAssertEqual(empty, 0)
    }

    func testPreparingAgainAfterAClockRollbackKeepsTheOfflineCopy() async {
        let reserve = TitleReserve(directory: directory), now = Date()
        let ahead = now.addingTimeInterval(86_400)
        await reserve.write(fiche("Demain"), .info, of: key(1), secret: "clé", at: ahead, now: ahead)
        await reserve.write([String](), .silence, of: key(2), secret: "clé", at: ahead, now: ahead)
        await reserve.write(fiche("Maintenant"), .info, of: key(3), secret: "clé", at: now.addingTimeInterval(30), now: now)
        let fresh = await reserve.fresh(of: source, now: now)
        XCTAssertEqual(Set(fresh.keys), ["movie-3"])
        let kept = await story(reserve, key(1))
        XCTAssertEqual(kept, "Demain")
    }

    func testAnOldFicheIsAskedAgain() async {
        let reserve = TitleReserve(directory: directory)
        await reserve.write(fiche("Récente"), .info, of: key(1), secret: "clé")
        await reserve.write(fiche("Ancienne"), .info, of: key(2), secret: "clé", at: Date().addingTimeInterval(-TitleReserve.freshness - 10))
        let fresh = await reserve.fresh(of: source), old = await story(reserve, key(2))
        XCTAssertEqual(Set(fresh.keys), ["movie-1"])
        // It shows meanwhile.
        XCTAssertEqual(old, "Ancienne")
    }

    /// The fiche of the title that had the number before does not hide that
    /// the one that has it now had nothing to say.
    func testTheFicheOfTheFormerTitleLeavesTheSilenceOfTheNewOne() async {
        let reserve = TitleReserve(directory: directory)
        await reserve.write(fiche("Ancienne"), .info, of: key(1), secret: "clé")
        await reserve.write([String](), .silence, of: key(1, "Film nouveau"), secret: "clé")
        let fresh = await reserve.fresh(of: source)
        XCTAssertEqual(fresh["movie-1"], [TitleReserve.mark(of: "Film 1"), TitleReserve.mark(of: "Film nouveau")])
    }

    func testAFileThatCannotBeReadIsMadeAgain() async throws {
        try Data(repeating: 7, count: 9_000).write(to: directory.appendingPathComponent("fiches.sqlite"))
        let reserve = TitleReserve(directory: directory)
        let before = await story(reserve, key(1))
        XCTAssertNil(before)
        let written = await reserve.write(fiche("Après"), .info, of: key(1), secret: "clé")
        XCTAssertTrue(written)
    }

    /// Two questions on one title may be under way: the answer that was asked
    /// for last stays, whichever comes last.
    func testASlowAnswerDoesNotTakeThePlaceOfALaterOne() async {
        let reserve = TitleReserve(directory: directory), now = Date()
        await reserve.write(fiche("Demandée après"), .info, of: key(1), secret: "clé", at: now)
        let late = await reserve.write(fiche("Demandée avant"), .info, of: key(1), secret: "clé", at: now.addingTimeInterval(-30))
        let told = await story(reserve, key(1))
        XCTAssertTrue(late, "Not kept, and not for want of room.")
        XCTAssertEqual(told, "Demandée après")
        // The number goes to another title: what was asked for the former one
        // comes too late, and takes the place of nothing.
        await reserve.write(fiche("Un autre film"), .info, of: key(1, "Film nouveau"), secret: "clé", at: now.addingTimeInterval(10))
        await reserve.write(fiche("De l’ancien"), .info, of: key(1), secret: "clé", at: now.addingTimeInterval(5))
        let other = await story(reserve, key(1, "Film nouveau")), former = await story(reserve, key(1))
        XCTAssertEqual(other, "Un autre film"); XCTAssertNil(former)
        // Written by a clock that was ahead, it does not keep its place for ever.
        await reserve.write(fiche("De demain"), .info, of: key(2), secret: "clé", at: now.addingTimeInterval(86_400))
        await reserve.write(fiche("D’aujourd’hui"), .info, of: key(2), secret: "clé", at: now, now: now)
        let today = await story(reserve, key(2))
        XCTAssertEqual(today, "D’aujourd’hui")
    }

    /// A provider that says nothing of a title leaves what is known of it,
    /// and is not asked again before a week: each time it stays silent.
    func testASilenceLeavesWhatIsKnownAndLastsAWeek() async {
        let reserve = TitleReserve(directory: directory), now = Date(), old = now.addingTimeInterval(-TitleReserve.freshness - 86_400)
        await reserve.write(fiche("Connue"), .info, of: key(1), secret: "clé", at: old)
        for n in 1...2 { await reserve.write([String](), .silence, of: key(n), secret: "clé", at: now) }
        let known = await story(reserve, key(1)), count = await reserve.count(), fresh = await reserve.fresh(of: source, now: now)
        XCTAssertEqual(known, "Connue"); XCTAssertEqual(count, 1, "A silence is no fiche.")
        XCTAssertEqual(Set(fresh.keys), ["movie-1", "movie-2"], "Nor is it asked for at each launch.")
        let later = now.addingTimeInterval(TitleReserve.silenceFreshness + 10)
        let due = await reserve.fresh(of: source, now: later)
        XCTAssertEqual(due, [:])
        // Silent again: for another week.
        await reserve.write([String](), .silence, of: key(1), secret: "clé", at: later, now: later)
        let again = await reserve.fresh(of: source, now: later.addingTimeInterval(6 * 86_400)), still = await story(reserve, key(1))
        XCTAssertEqual(Set(again.keys), ["movie-1"]); XCTAssertEqual(still, "Connue")
        // It goes with its title.
        let gone = await reserve.reconcile(source: source) { $0 == "movie-1" ? "Film 1" : nil }
        XCTAssertEqual(gone, 1)
    }

    /// « Vider », « Actualiser »: an answer asked for before it does not bring
    /// back what had just gone.
    func testAnAnswerFromBeforeTheEmptyingIsNotKept() async {
        let reserve = TitleReserve(directory: directory), now = Date()
        func programmes(_ source: UUID? = nil) async -> [String]? {
            await reserve.read(.programmes, as: [String].self, of: key(1, of: source), secret: "clé")?.value
        }
        await reserve.write(fiche("Avant"), .info, of: key(1), secret: "clé", at: now.addingTimeInterval(-60))
        await reserve.removeAll(now: now)
        let refused = await reserve.write(fiche("Tardive"), .info, of: key(1), secret: "clé", at: now.addingTimeInterval(-1), now: now)
        let count = await reserve.count()
        XCTAssertTrue(refused, "It is not for want of room."); XCTAssertEqual(count, 0)
        await reserve.write(fiche("D’après"), .info, of: key(1), secret: "clé", at: now.addingTimeInterval(1), now: now.addingTimeInterval(2))
        let after = await story(reserve, key(1))
        XCTAssertEqual(after, "D’après")
        // Of one sort, for one source.
        let then = now.addingTimeInterval(100)
        await reserve.forget(.programmes, of: source, now: then)
        for place in [source, other] { await reserve.write(["journal"], .programmes, of: key(1, of: place), secret: "clé", at: then.addingTimeInterval(-5), now: then) }
        await reserve.write(fiche("Voisine"), .info, of: key(2), secret: "clé", at: then.addingTimeInterval(-5), now: then)
        let late = await programmes(), elsewhere = await programmes(other), beside = await story(reserve, key(2))
        XCTAssertNil(late); XCTAssertEqual(elsewhere, ["journal"]); XCTAssertEqual(beside, "Voisine")
        // The clock is set back since: nothing is refused until it catches up.
        await reserve.write(["recule"], .programmes, of: key(1), secret: "clé", at: now.addingTimeInterval(20), now: now.addingTimeInterval(20))
        let back = await programmes()
        XCTAssertEqual(back, ["recule"])
    }

    /// An answer that was on its way for a source that went, or for the
    /// account before, is not kept; that of the account since is.
    func testNothingComesBackOfASourceThatWent() async {
        let reserve = TitleReserve(directory: directory)
        await reserve.write(fiche("Avant"), .info, of: key(1), secret: "clé")
        await reserve.write(fiche("Ailleurs"), .info, of: key(1, of: other), secret: "clé")
        await reserve.remove(source: source)
        let refused = await reserve.write(fiche("Tardive"), .info, of: key(2), secret: "clé")
        XCTAssertTrue(refused, "It is not for want of room.")
        let gone = await reserve.count(of: source), stays = await reserve.count(of: other)
        XCTAssertEqual(gone, 0); XCTAssertEqual(stays, 1)

        await reserve.remove(source: other, opening: "nouvelle clé")
        await reserve.write(fiche("Du compte d’avant"), .info, of: key(2, of: other), secret: "clé")
        await reserve.write(fiche("Du compte d’après"), .info, of: key(3, of: other), secret: "nouvelle clé")
        let before = await story(reserve, key(2, of: other)), after = await story(reserve, key(3, of: other), "nouvelle clé")
        XCTAssertNil(before); XCTAssertEqual(after, "Du compte d’après")
    }

    func testTheReserveUsesTheSameBytesBeforeAndAfterRelaunch() async {
        let first = TitleReserve(directory: directory)
        let composed = "clé", decomposed = "cle\u{301}"
        await first.write(fiche("Avant"), .info, of: key(1), secret: composed)
        let wrong = await story(first, key(1), decomposed)
        XCTAssertNil(wrong)
        await first.remove(source: source, opening: decomposed)
        await first.write(fiche("Après"), .info, of: key(1), secret: decomposed)
        let later = TitleReserve(directory: directory)
        let found = await story(later, key(1), decomposed)
        XCTAssertEqual(found, "Après")
        let former = await story(later, key(1), composed)
        XCTAssertNil(former)
    }

    func testTheProgrammesOfASourceAreForgottenOnRequest() async {
        let reserve = TitleReserve(directory: directory)
        for source in [source, other] {
            await reserve.write(["journal"], .programmes, of: key(1, of: source), secret: "clé")
            await reserve.write(fiche("Reste"), .info, of: key(1, of: source), secret: "clé")
        }
        await reserve.forget(.programmes, of: source)
        let gone = await reserve.read(.programmes, as: [String].self, of: key(1), secret: "clé"), elsewhere = await reserve.read(.programmes, as: [String].self, of: key(1, of: other), secret: "clé")
        let count = await reserve.count()
        XCTAssertNil(gone); XCTAssertEqual(elsewhere?.value, ["journal"]); XCTAssertEqual(count, 2)
    }

    /// The file opens, and its pages say nothing: it is made again at the
    /// next need of it.
    func testAFileWhosePagesAreSpoiltIsMadeAgain() async throws {
        // Each launch closes the file as it ends.
        func launch(_ work: (TitleReserve) async -> Void) async { await work(TitleReserve(directory: directory)) }
        await launch { reserve in for n in 0..<60 { await reserve.write(self.fiche(UUID().uuidString + " histoire \(n)"), .info, of: self.key(n), secret: "clé") } }
        let file = directory.appendingPathComponent("fiches.sqlite")
        let handle = try FileHandle(forWritingTo: file), size = try handle.seekToEnd()
        XCTAssertGreaterThan(size, 12_288)
        // All but the first page, which holds what the tables are.
        try handle.seek(toOffset: 4_096)
        try handle.write(contentsOf: Data(repeating: 0xA5, count: Int(size) - 4_096))
        try handle.close()
        let next = TitleReserve(directory: directory)
        for n in 0..<3 { let lost = await story(next, key(n)); XCTAssertNil(lost) }
        let written = await next.write(fiche("Après"), .info, of: key(71), secret: "clé"), told = await story(next, key(71)), count = await next.count()
        XCTAssertTrue(written); XCTAssertEqual(told, "Après"); XCTAssertEqual(count, 1)
    }

    func testOnlyASpoiltFileIsMadeAgain() {
        let spoilt: [Int32] = [11, 26, 11 + 256], others: [Int32] = [5, 6, 8, 10, 13, 14, 23]
        for code in spoilt { XCTAssertTrue(TitleReserve.isSpoilt(code)); XCTAssertTrue(TitleReserve.isMadeAgain(code)) }
        // Locked, full, refused: what it holds is worth waiting for.
        for code in others { XCTAssertFalse(TitleReserve.isSpoilt(code)); XCTAssertFalse(TitleReserve.isMadeAgain(code)) }
        // A request that says nothing to it is no reason while it works; that of its opening is.
        XCTAssertFalse(TitleReserve.isSpoilt(SQLITE_ERROR)); XCTAssertTrue(TitleReserve.isMadeAgain(SQLITE_ERROR))
    }

    /// The file of another version, whose tables hold something else.
    func testAFileOfAnotherVersionIsMadeAgain() async {
        var former: OpaquePointer?
        XCTAssertEqual(sqlite3_open(directory.appendingPathComponent("fiches.sqlite").path, &former), SQLITE_OK)
        XCTAssertEqual(sqlite3_exec(former, "CREATE TABLE feuille (titre TEXT); INSERT INTO feuille VALUES ('ancienne');", nil, nil, nil), SQLITE_OK)
        XCTAssertEqual(sqlite3_close(former), SQLITE_OK)
        let reserve = TitleReserve(directory: directory)
        let written = await reserve.write(fiche("Nouvelle"), .info, of: key(1), secret: "clé"), told = await story(reserve, key(1)), count = await reserve.count()
        XCTAssertTrue(written); XCTAssertEqual(told, "Nouvelle"); XCTAssertEqual(count, 1)
    }

    func testAFolderThatRefusesIsLeftAlone() async {
        let reserve = TitleReserve(directory: URL(fileURLWithPath: "/dev/null/flux"))
        let written = await reserve.write(fiche("Rien"), .info, of: key(1), secret: "clé"), count = await reserve.count()
        XCTAssertFalse(written); XCTAssertEqual(count, 0)
    }

    // MARK: The pictures

    private func address(_ n: Int) -> URL { URL(string: "https://images.invalid/\(n).jpg")! }

    func testReserveNamesKeepTheirExistingLowercaseDigestPrefixes() {
        XCTAssertEqual(TitleReserve.mark(of: "Titre étendu 🎬"), "f3a288def279d8c2")
        XCTAssertEqual(ArtworkReserve.name(of: address(0).absoluteString), "560ce366030fd7f831922ec0a5a05d5297738d76")
        XCTAssertEqual(TitleReserve.mark(of: ""), "e3b0c44298fc1c14")
    }

    func testInvalidPictureTalliesAreRecountedBeforeWriting() throws {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let tally = directory.appendingPathComponent("compte")
        for record in ["42 broken 123", "42 1", "1 \(Int64.max)", "\(Int.max) 45"] {
            try (record + " 1800000000").write(to: tally, atomically: true, encoding: .utf8)
            let reserve = ArtworkReserve(directory: directory, today: { now })
            XCTAssertEqual(reserve.census().count, 0)
            XCTAssertEqual(reserve.census().bytes, 0)
        }
    }

    func testAPictureIsFoundAgainAtTheNextLaunch() {
        let first = ArtworkReserve(directory: directory)
        XCTAssertTrue(first.write(Data([1, 2, 3]), for: address(1), grain: .whole))
        XCTAssertTrue(first.write(Data([4, 5]), for: address(2), grain: .small))
        XCTAssertTrue(first.write(Data([6]), for: address(3), grain: .medium))
        let next = ArtworkReserve(directory: directory)
        for pixels in [512, 1024, 1536] { XCTAssertEqual(next.read(address(1), pixels: pixels), Data([1, 2, 3])) }
        // The copy made for a sleeve is not shown in large; a larger one serves a sleeve.
        XCTAssertEqual(next.read(address(2), pixels: 512), Data([4, 5]))
        XCTAssertNil(next.read(address(2), pixels: 1024))
        XCTAssertEqual(next.read(address(3), pixels: 512), Data([6])); XCTAssertEqual(next.read(address(3), pixels: 1024), Data([6]))
        XCTAssertNil(next.read(address(3), pixels: 1536))
        XCTAssertTrue(next.holds(address(2))); XCTAssertFalse(next.holds(address(2), pixels: 1024)); XCTAssertFalse(next.holds(address(4)))
        XCTAssertEqual(next.census().count, 3); XCTAssertEqual(next.census().bytes, 6)
        next.write(Data([7, 7]), for: address(4), grain: .whole)
        next.write(Data([7, 7, 7]), for: address(4), grain: .whole)
        XCTAssertEqual(next.census().count, 4); XCTAssertEqual(next.census().bytes, 9)
        next.removeAll()
        XCTAssertNil(next.read(address(1), pixels: 512)); XCTAssertEqual(next.census().count, 0)
    }

    /// The figure of Réglages does not go through thousands of files at each
    /// launch: a file that the tally does not know of shows it.
    func testThePicturesAreCountedOnceAWeek() throws {
        final class Days: @unchecked Sendable { var day = Date() }
        let days = Days()
        func launch() -> ArtworkReserve { ArtworkReserve(directory: directory, today: { days.day }) }
        let first = launch()
        for n in 0..<5 { first.write(Data([1, 2]), for: address(n), grain: .whole) }
        first.settle()
        XCTAssertEqual(first.census().count, 5)
        try FileManager.default.createDirectory(at: directory.appendingPathComponent("zz"), withIntermediateDirectories: true)
        try Data([9, 9, 9]).write(to: directory.appendingPathComponent("zz/inconnue.0"))
        XCTAssertEqual(launch().census().count, 5); XCTAssertEqual(launch().census().bytes, 10)
        // Closed while a picture had just come: what is there is counted.
        let cut = launch()
        XCTAssertEqual(cut.census().count, 5)
        cut.write(Data([4]), for: address(8), grain: .whole)
        XCTAssertEqual(launch().census().count, 7)
        let next = launch()
        next.remove(address(8))
        XCTAssertEqual(next.census().count, 6); XCTAssertEqual(next.census().bytes, 13)
        try FileManager.default.removeItem(at: directory.appendingPathComponent("zz/inconnue.0"))
        XCTAssertEqual(launch().census().count, 6)
        days.day += ArtworkReserve.recount + 1
        XCTAssertEqual(launch().census().count, 5)
        launch().removeAll()
        XCTAssertEqual(launch().census().count, 0)
    }

    func testConcurrentCopiesOfTheSamePictureCountOnce() throws {
        let reserve = ArtworkReserve(directory: directory), url = address(1)
        XCTAssertEqual(reserve.census().count, 0)
        DispatchQueue.concurrentPerform(iterations: 24) { n in
            XCTAssertTrue(reserve.write(Data(repeating: 1, count: n + 1), for: url, grain: .whole))
        }
        reserve.settle()
        let final = try XCTUnwrap(reserve.read(url, pixels: 512))
        XCTAssertEqual(reserve.census().count, 1)
        XCTAssertEqual(reserve.census().bytes, Int64(final.count))
    }

    func testPicturesThatComeWhileTheyAreCountedAreCounted() async {
        let reserve = ArtworkReserve(directory: directory)
        for turn in 0..<8 {
            await withTaskGroup(of: Void.self) { group in
                for n in 0..<24 { group.addTask { reserve.write(Data(repeating: 1, count: n + 1), for: self.address(turn * 24 + n), grain: .whole) } }
            }
            reserve.settle()
            XCTAssertEqual(reserve.census().count, (turn + 1) * 24)
            XCTAssertEqual(reserve.census().bytes, Int64((turn + 1) * 300))
        }
    }

    func testTheOldestPicturesGoWhenTheRoomIsFull() throws {
        let reserve = ArtworkReserve(directory: directory, megabytes: 1)
        let picture = Data(repeating: 1, count: 100_000), start = Date().addingTimeInterval(-86_400 * 40)
        for n in 0..<10 { reserve.write(picture, for: address(n), grain: .whole) }
        reserve.settle()
        XCTAssertTrue(reserve.isFull)
        // Seen in that order, the first one forty days ago.
        for n in 0..<10 {
            let name = ArtworkReserve.name(of: address(n).absoluteString)
            let file = directory.appendingPathComponent(String(name.prefix(2))).appendingPathComponent(name.dropFirst(2) + ".0")
            try FileManager.default.setAttributes([.modificationDate: start.addingTimeInterval(Double(n) * 86_400)], ofItemAtPath: file.path)
        }
        // One of the oldest is looked at again: it is the last to go.
        XCTAssertNotNil(reserve.read(address(0), pixels: 512))
        XCTAssertEqual(reserve.census().bytes, 1_000_000)
        for n in 10..<12 { reserve.write(picture, for: address(n), grain: .whole) }
        reserve.settle()
        let left = (0..<12).filter { reserve.holds(address($0)) }
        XCTAssertLessThanOrEqual(reserve.census().bytes, 1_000_000)
        XCTAssertEqual(reserve.census().count, left.count)
        XCTAssertTrue(left.contains(0)); XCTAssertTrue(left.contains(11))
        XCTAssertFalse(left.contains(1)); XCTAssertFalse(left.contains(2))
    }

    /// The system empties the folder, and the tally still says that it is full.
    func testARoomThatTheSystemEmptiedIsNotFull() throws {
        let reserve = ArtworkReserve(directory: directory, megabytes: 1)
        for n in 0..<10 { reserve.write(Data(repeating: 1, count: 95_000), for: address(n), grain: .whole) }
        reserve.settle()
        XCTAssertTrue(reserve.isFull); XCTAssertTrue(reserve.isStillFull())
        for n in 0..<6 {
            let name = ArtworkReserve.name(of: address(n).absoluteString)
            try FileManager.default.removeItem(at: directory.appendingPathComponent(String(name.prefix(2))).appendingPathComponent(name.dropFirst(2) + ".0"))
        }
        XCTAssertTrue(reserve.isFull, "Nothing told it.")
        XCTAssertFalse(reserve.isStillFull())
        XCTAssertFalse(reserve.isFull); XCTAssertEqual(reserve.census().count, 4)
    }

    /// Another picture may stand at an address since two months: whoever
    /// reads it is told, once a day, until its server says that it is the one.
    func testAPictureThatCameLongAgoIsTold() throws {
        final class Told: @unchecked Sendable { var urls: [URL] = [] }
        let told = Told(), now = Date()
        let reserve = ArtworkReserve(directory: directory, old: { url, _ in told.urls.append(url) })
        reserve.write(Data([1]), for: address(1), grain: .whole); reserve.write(Data([2]), for: address(2), grain: .small)
        func make(_ n: Int, _ grain: ArtworkReserve.Grain, came: Double, seen: Double) throws {
            let name = ArtworkReserve.name(of: address(n).absoluteString)
            let file = directory.appendingPathComponent(String(name.prefix(2))).appendingPathComponent(name.dropFirst(2) + ".\(grain.rawValue)")
            try FileManager.default.setAttributes([.creationDate: now.addingTimeInterval(-came * 86_400), .modificationDate: now.addingTimeInterval(-seen * 86_400)], ofItemAtPath: file.path)
        }
        try make(1, .whole, came: 61, seen: 2); try make(2, .small, came: 30, seen: 2)
        XCTAssertEqual(reserve.read(address(1), pixels: 512), Data([1])); XCTAssertEqual(reserve.read(address(2), pixels: 512), Data([2]))
        XCTAssertEqual(told.urls, [address(1)])
        _ = reserve.read(address(1), pixels: 512)
        XCTAssertEqual(told.urls.count, 1, "Once a day.")
        XCTAssertEqual(reserve.grains(of: address(1)), [.whole]); XCTAssertEqual(reserve.grains(of: address(2)), [.small]); XCTAssertEqual(reserve.grains(of: address(3)), [])
        reserve.confirm(address(1), since: now.addingTimeInterval(-61 * 86_400))
        let name = ArtworkReserve.name(of: address(1).absoluteString)
        let file = directory.appendingPathComponent(String(name.prefix(2))).appendingPathComponent(name.dropFirst(2) + ".0")
        try FileManager.default.setAttributes([.modificationDate: now.addingTimeInterval(-2 * 86_400)], ofItemAtPath: file.path)
        XCTAssertEqual(reserve.read(address(1), pixels: 512), Data([1]))
        XCTAssertEqual(told.urls.count, 1)
    }

    /// The copies of one address may come from two pictures that stood there
    /// one after the other: the word of the server is for those that came
    /// since the date it was asked about.
    func testAnAnswerConfirmsOnlyTheCopiesItSpeaksOf() throws {
        final class Told: @unchecked Sendable { var urls: [URL] = [] }
        let told = Told(), now = Date(), reserve = ArtworkReserve(directory: directory, old: { url, _ in told.urls.append(url) })
        func path(_ grain: ArtworkReserve.Grain) -> String {
            let name = ArtworkReserve.name(of: address(1).absoluteString)
            return directory.appendingPathComponent(String(name.prefix(2))).appendingPathComponent(name.dropFirst(2) + ".\(grain.rawValue)").path
        }
        func make(_ grain: ArtworkReserve.Grain, came: Double) throws {
            try FileManager.default.setAttributes([.creationDate: now.addingTimeInterval(-came * 86_400), .modificationDate: now.addingTimeInterval(-2 * 86_400)], ofItemAtPath: path(grain))
        }
        reserve.write(Data([1]), for: address(1), grain: .small); reserve.write(Data([2, 2]), for: address(1), grain: .medium)
        try make(.small, came: 100); try make(.medium, came: 70)
        reserve.confirm(address(1), since: now.addingTimeInterval(-70 * 86_400))
        XCTAssertEqual(reserve.read(address(1), pixels: 1024), Data([2, 2])); XCTAssertEqual(told.urls, [])
        XCTAssertEqual(reserve.read(address(1), pixels: 512), Data([1])); XCTAssertEqual(told.urls, [address(1)])
        // Another one stands there: it takes the place of them all.
        XCTAssertTrue(reserve.renew(address(1), with: Data([3, 3, 3]), grain: .medium))
        XCTAssertEqual(reserve.grains(of: address(1)), [.medium])
        for pixels in [512, 1024] { XCTAssertEqual(reserve.read(address(1), pixels: pixels), Data([3, 3, 3])) }
        // The same one, from a server that says nothing of dates.
        try make(.medium, came: 80)
        XCTAssertFalse(reserve.renew(address(1), with: Data([3, 3, 3]), grain: .medium))
        XCTAssertEqual(reserve.read(address(1), pixels: 1024), Data([3, 3, 3])); XCTAssertEqual(told.urls.count, 1)
        reserve.settle()
        XCTAssertEqual(reserve.census().count, 1); XCTAssertEqual(reserve.census().bytes, 3)
        // Beside a small copy of the former picture, the same bytes again: that copy goes, and
        // what may show of it from memory with it.
        reserve.write(Data([1]), for: address(1), grain: .small)
        XCTAssertTrue(reserve.renew(address(1), with: Data([3, 3, 3]), grain: .medium))
        XCTAssertEqual(reserve.grains(of: address(1)), [.medium])
    }

    /// The disk refuses the new one: the former is still there.
    func testAPictureThatCannotBeWrittenLeavesTheFormer() throws {
        let reserve = ArtworkReserve(directory: directory), files = FileManager.default
        reserve.write(Data([1]), for: address(1), grain: .small)
        let folder = directory.appendingPathComponent(String(ArtworkReserve.name(of: address(1).absoluteString).prefix(2)))
        try files.setAttributes([.posixPermissions: 0o500], ofItemAtPath: folder.path)
        defer { try? files.setAttributes([.posixPermissions: 0o700], ofItemAtPath: folder.path) }
        XCTAssertFalse(reserve.renew(address(1), with: Data([9, 9]), grain: .medium))
        XCTAssertEqual(reserve.read(address(1), pixels: 512), Data([1]))
    }

    func testWithoutARoomNothingIsKept() {
        let reserve = ArtworkReserve(directory: directory, megabytes: 200)
        reserve.write(Data([1]), for: address(1), grain: .whole)
        reserve.give(megabytes: 0)
        XCTAssertFalse(reserve.isOpen)
        XCTAssertFalse(reserve.write(Data([1]), for: address(1), grain: .whole))
        XCTAssertNil(reserve.read(address(1), pixels: 512))
        reserve.give(megabytes: 200)
        XCTAssertNil(reserve.read(address(1), pixels: 512))
        XCTAssertEqual(ArtworkReserve.room(nil), ArtworkReserve.roomDefault)
        XCTAssertEqual(ArtworkReserve.room(0), 0); XCTAssertEqual(ArtworkReserve.room(123), ArtworkReserve.roomDefault)
        XCTAssertTrue(ArtworkReserve.rooms.contains(ArtworkReserve.roomDefault))
    }
    #endif
}

// MARK: What is prepared

extension ReserveTests {
    private func title(_ id: String, _ name: String, _ kind: IPTVMediaKind, group: String = "Films", day: Int? = nil) -> IPTVItem {
        IPTVItem(id: id, sourceID: UUID(uuidString: "00000000-0000-0000-0000-000000000001")!, name: name, group: group, logoURL: nil, kind: kind, directURL: nil,
                 xtreamStreamID: id, fileExtension: nil, isSeriesCollection: kind == .series, addedOn: day)
    }

    func testWhatIsPreparedBeginsWithTheTitlesOfTheUser() {
        let index = CatalogIndex([
            title("f1", "Ancien", .movie, day: 100), title("f2", "Neuf", .movie, day: 900), title("f3", "Moyen", .movie, day: 500),
            title("f4", "Réservé", .movie, group: "XXX Adultes", day: 950),
            title("s1", "Vieille série", .series, group: "Séries", day: 50), title("s2", "Série neuve", .series, group: "Séries", day: 800),
            title("c1", "Une", .live, group: "FR | Généralistes"), title("c2", "Deux", .live, group: "FR | Généralistes")
        ])
        func ids(_ places: [Int32]) -> [String] { places.map { index.items[Int($0)].id } }
        // Those of the user first, in their order; then the last ones of each kind.
        XCTAssertEqual(ids(index.preparation(first: ["c2", "f1", "inconnu", "c2"], codes: [:], newest: 1, everything: false)), ["c2", "f1", "f2", "s2"])
        // Then the channels, and the rest from the newest to the oldest, each once.
        XCTAssertEqual(ids(index.preparation(first: ["f1"], codes: [:], newest: 1, everything: true)), ["f1", "f2", "s2", "c1", "c2", "f3", "s1"])
        // A title that the user chose is prepared wherever it stands.
        XCTAssertEqual(ids(index.preparation(first: ["f4"], codes: [:], newest: 0, everything: false)), ["f4"])
    }

    /// Of a film in several languages, the catalogue shows the version in the
    /// one that its user keeps: that one is prepared.
    func testTheVersionInTheLanguageOfTheUserIsPrepared() {
        func film(_ id: String, _ name: String, _ group: String, tmdb: String) -> IPTVItem {
            IPTVItem(id: id, sourceID: UUID(uuidString: "00000000-0000-0000-0000-000000000001")!, name: name, group: group, logoURL: nil, kind: .movie, directURL: nil,
                     xtreamStreamID: id, fileExtension: nil, details: IPTVDetails(tmdbID: tmdb), addedOn: 100)
        }
        let index = CatalogIndex((1...4).flatMap { n in [film("a\(n)", "EN - Work \(n)", "EN | Films", tmdb: "\(n)"), film("b\(n)", "FR - Work \(n)", "FR | Films", tmdb: "\(n)")] })
        func ids(_ codes: Set<String>) -> Set<String> {
            Set(index.preparation(first: [], codes: codes.isEmpty ? [:] : [.movie: codes], newest: 50, everything: true).map { index.items[Int($0)].id })
        }
        let shown = (try? index.matching(kind: .movie, search: "", countryCodes: ["fr"])).map { Set($0.all.items.map(\.id)) }
        XCTAssertEqual(shown, ["b1", "b2", "b3", "b4"])
        XCTAssertEqual(ids(["fr"]), shown)
        XCTAssertEqual(ids([]).count, 4, "One version of each, whatever its language.")
    }

    /// A preparation given up while its places are sought has none to give.
    func testAPreparationGivenUpGoesNoFurther() async {
        let index = CatalogIndex((0..<3000).map { (n: Int) in title("f" + String(n), "Film " + String(n), .movie, day: n) })
        let given = Task { () -> [Int32] in
            withUnsafeCurrentTask { $0?.cancel() }
            return index.preparation(first: [], codes: [:], newest: 50, everything: true)
        }
        let none = await given.value
        XCTAssertEqual(none, [])
        XCTAssertEqual(index.preparation(first: [], codes: [:], newest: 50, everything: true).count, 3000)
    }

    func testAListWithoutDatesPreparesOnlyTheTitlesOfTheUser() {
        let index = CatalogIndex([title("f1", "Un", .movie), title("f2", "Deux", .movie), title("f3", "Trois", .movie)])
        XCTAssertEqual(index.preparation(first: ["f3"], codes: [:], newest: 50, everything: false), [2])
        XCTAssertEqual(index.preparation(first: ["f3"], codes: [:], newest: 50, everything: true), [2, 0, 1])
    }
}
