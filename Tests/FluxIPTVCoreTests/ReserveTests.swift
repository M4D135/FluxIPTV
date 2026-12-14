import XCTest
@testable import FluxIPTVCore

/// What the device keeps of a library: its fiches, its seasons, its pictures.
final class ReserveTests: XCTestCase {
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

    func testTheReserveFollowsTheList() async {
        let reserve = TitleReserve(directory: directory)
        for n in 1...5 { await reserve.write(fiche("Histoire \(n)"), .info, of: key(n), secret: "clé") }
        await reserve.write(fiche("Ailleurs"), .info, of: key(1, of: other), secret: "clé")
        // A title gone, another under a number given again.
        let list = ["movie-1": "Film 1", "movie-2": "Film 2", "movie-3": "Un film nouveau", "movie-5": "Film 5", "movie-9": "Film 9"]
        let gone = await reserve.reconcile(source: source) { list[$0] }
        XCTAssertEqual(gone, 2)
        let fresh = await reserve.fresh(of: source)
        XCTAssertEqual(fresh, ["movie-1", "movie-2", "movie-5"])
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

    func testAnOldFicheIsAskedAgain() async {
        let reserve = TitleReserve(directory: directory)
        await reserve.write(fiche("Récente"), .info, of: key(1), secret: "clé")
        await reserve.write(fiche("Ancienne"), .info, of: key(2), secret: "clé", at: Date().addingTimeInterval(-TitleReserve.freshness - 10))
        let fresh = await reserve.fresh(of: source), old = await story(reserve, key(2))
        XCTAssertEqual(fresh, ["movie-1"])
        // It shows meanwhile.
        XCTAssertEqual(old, "Ancienne")
    }

    func testAFileThatCannotBeReadIsMadeAgain() async throws {
        try Data(repeating: 7, count: 9_000).write(to: directory.appendingPathComponent("fiches.sqlite"))
        let reserve = TitleReserve(directory: directory)
        let before = await story(reserve, key(1))
        XCTAssertNil(before)
        let written = await reserve.write(fiche("Après"), .info, of: key(1), secret: "clé")
        XCTAssertTrue(written)
    }

    func testAFolderThatRefusesIsLeftAlone() async {
        let reserve = TitleReserve(directory: URL(fileURLWithPath: "/dev/null/flux"))
        let written = await reserve.write(fiche("Rien"), .info, of: key(1), secret: "clé"), count = await reserve.count()
        XCTAssertFalse(written); XCTAssertEqual(count, 0)
    }

    // MARK: The pictures

    private func address(_ n: Int) -> URL { URL(string: "https://images.invalid/\(n).jpg")! }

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

    func testAListWithoutDatesPreparesOnlyTheTitlesOfTheUser() {
        let index = CatalogIndex([title("f1", "Un", .movie), title("f2", "Deux", .movie), title("f3", "Trois", .movie)])
        XCTAssertEqual(index.preparation(first: ["f3"], codes: [:], newest: 50, everything: false), [2])
        XCTAssertEqual(index.preparation(first: ["f3"], codes: [:], newest: 50, everything: true), [2, 0, 1])
    }
}
