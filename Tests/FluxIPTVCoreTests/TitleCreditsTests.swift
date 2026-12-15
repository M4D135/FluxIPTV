import XCTest
@testable import FluxIPTVCore

final class TitleCreditsTests: XCTestCase {
    private func item(details: IPTVDetails = IPTVDetails()) -> IPTVItem {
        IPTVItem(id: "fixture", sourceID: UUID(), name: "Film de test", group: "Test", logoURL: nil,
                 kind: .movie, directURL: nil, xtreamStreamID: "1", fileExtension: "mp4", details: details)
    }

    func testNullPlaceholdersDoNotHideValidBackdropAndCrew() {
        let response: [String: Any] = ["info": [
            "backdrop_path": [NSNull(), "/relative.jpg", "https://images.invalid/wide.jpg"] as [Any],
            "credits": ["crew": [NSNull(), ["job": "Director", "name": "Lou"]] as [Any]],
            "crew": [false, ["job": "Producer", "name": "Zoé"]] as [Any]
        ] as [String: Any]]
        let info = XtreamClient.titleInfo(response, item: item())
        XCTAssertEqual(info.backdropURL?.absoluteString, "https://images.invalid/wide.jpg")
        XCTAssertEqual(info.credits.directors.map(\.name), ["Lou"])
        XCTAssertEqual(info.credits.producers.map(\.name), ["Zoé"])
    }

    func testStructuredProviderCreditsKeepNamesCharactersPortraitsAndExplicitCrewJobs() throws {
        let response: [String: Any] = ["info": ["credits": [
            "cast": [
                ["name": "Camille Martin", "character": "Louise", "profile_path": "https://images.example.test/camille.jpg?signature=fixture"],
                ["name": "Gabriel Bernard", "character": "Paul", "profile_path": "/relative-profile.jpg"]
            ],
            "crew": [
                ["name": "Alex Laurent", "job": "Director", "profile_url": "https://images.example.test/alex.jpg"],
                ["name": "Lou Perrin", "job": "Producer"],
                ["name": "Marie Duval", "job": "Executive Producer"],
                ["name": "Sam Morel", "job": "Assistant Director", "department": "Directing"],
                ["name": "Jules Robert", "job": "Production Design", "department": "Art"]
            ]
        ]]]
        let credits = XtreamClient.titleInfo(response, item: item()).credits
        XCTAssertEqual(credits.cast.map(\.name), ["Camille Martin", "Gabriel Bernard"])
        XCTAssertEqual(credits.cast.map(\.role), ["Louise", "Paul"])
        XCTAssertEqual(credits.cast.first?.portraitURL?.absoluteString, "https://images.example.test/camille.jpg?signature=fixture")
        XCTAssertNil(credits.cast.last?.portraitURL)
        XCTAssertEqual(credits.directors.map(\.name), ["Alex Laurent"])
        XCTAssertEqual(credits.producers.map(\.name), ["Lou Perrin", "Marie Duval"])
        XCTAssertEqual(credits.producers.map(\.role), ["Producer", "Executive Producer"])
        XCTAssertFalse(credits.isEmpty)
    }

    func testPeopleFromInfoMovieDataAndTopLevelAreEnrichedWithoutDuplicates() {
        let response: [String: Any] = [
            "info": ["cast": "Camille Martin, Gabriel Bernard", "director": "Alex Laurent"],
            "movie_data": ["actors": [
                ["name": "Camille Martin", "role": "Louise", "portrait_url": "https://images.example.test/camille.jpg"],
                ["name": "Léa Perrin", "role": "Lucie"]
            ], "directors": [["name": "Alex Laurent", "portrait_url": "https://images.example.test/alex.jpg"]]],
            "credits": ["crew": [["name": "Lou Duval", "job": "Producer"]]]
        ]
        let credits = XtreamClient.titleInfo(response, item: item(details: IPTVDetails(cast: "Camille Martin, Noé Petit"))).credits
        XCTAssertEqual(credits.cast.map(\.name), ["Camille Martin", "Gabriel Bernard", "Léa Perrin"])
        XCTAssertEqual(credits.cast.first?.role, "Louise")
        XCTAssertEqual(credits.cast.first?.portraitURL?.path, "/camille.jpg")
        XCTAssertEqual(credits.directors.map(\.name), ["Alex Laurent"])
        XCTAssertEqual(credits.directors.first?.portraitURL?.path, "/alex.jpg")
        XCTAssertEqual(credits.producers.map(\.name), ["Lou Duval"])
    }

    func testSimpleCastAndDirectorStringsStillProduceUsableCreditsWithoutInventingPhotosOrRoles() {
        let info = IPTVTitleInfo(item: item(details: IPTVDetails(cast: "Camille Martin, Gabriel Bernard; Camille Martin", director: "Alex Laurent")))
        XCTAssertEqual(info.credits.cast.map(\.name), ["Camille Martin", "Gabriel Bernard"])
        XCTAssertEqual(info.credits.directors.map(\.name), ["Alex Laurent"])
        XCTAssertTrue(info.credits.cast.allSatisfy { $0.role == nil && $0.portraitURL == nil })
        XCTAssertTrue(info.credits.directors.allSatisfy { $0.role == nil && $0.portraitURL == nil })
        XCTAssertTrue(info.credits.producers.isEmpty)
        XCTAssertTrue(IPTVTitleInfo(item: item()).credits.isEmpty)
    }

    func testExplicitProducerAndDirectorCollectionsAreReadWithoutInferringCompanies() {
        let credits = XtreamClient.credits([
            "actors": ["Camille Martin", "Gabriel Bernard"],
            "directors": [["name": "Alex Laurent", "role": "Réalisation"]],
            "producers": ["Lou Duval", ["name": "Noé Petit", "job": "Producer"]],
            "production_companies": [["name": "Studio de test"]]
        ])
        XCTAssertEqual(credits.cast.map(\.name), ["Camille Martin", "Gabriel Bernard"])
        XCTAssertEqual(credits.directors.first?.role, "Réalisation")
        XCTAssertEqual(credits.producers.map(\.name), ["Lou Duval", "Noé Petit"])
    }

    func testUnusableCreditEntriesAndUnsafeOrRelativePortraitsAreNotPresentedAsImages() {
        let credits = XtreamClient.credits(["cast": [
            ["name": "Camille Martin", "profile_path": "/relative.jpg", "image_url": "https://images.example.test/absolute.jpg"],
            ["name": "Gabriel Bernard", "portrait_url": "file:///tmp/person.jpg"],
            ["name": "Alex Laurent", "portrait_url": "javascript:alert(1)"],
            ["name": "Lou Duval", "portrait_url": "https://user:secret@example.test/person.jpg"],
            ["name": "Noé Petit", "portrait_url": "https://images.example.test/person.jpg", "character": "null"],
            ["character": "Missing person", "portrait_url": "https://images.example.test/unknown.jpg"],
            ["name": " null "], ["name": ""], ["name": NSNull()], ["name": 17]
        ] as [[String: Any]]])
        XCTAssertEqual(credits.cast.count, 5)
        XCTAssertEqual(credits.cast.first?.portraitURL?.path, "/absolute.jpg")
        XCTAssertTrue(credits.cast[1...3].allSatisfy { $0.portraitURL == nil })
        XCTAssertNil(credits.cast.last?.role)
    }

    func testDuplicateCreditsKeepProviderPriorityAndStableIdentityWhenEnriched() {
        let original = IPTVPersonCredit(name: "Camille Martin", role: "Louise", portraitURL: URL(string: "https://images.example.test/preferred.jpg"))
        let names = IPTVTitleCredits(cast: [IPTVPersonCredit(name: "Camille Martin")])
        let rich = IPTVTitleCredits(cast: [original, IPTVPersonCredit(name: " camille martin ", role: "Other", portraitURL: URL(string: "https://images.example.test/other.jpg"))])
        let combined = names.fillingMissing(from: rich)
        XCTAssertEqual(combined.cast.count, 1)
        XCTAssertEqual(combined.cast.first?.role, "Louise")
        XCTAssertEqual(combined.cast.first?.portraitURL, original.portraitURL)
        XCTAssertEqual(combined.cast.first?.id, names.cast.first?.id)
    }
}
