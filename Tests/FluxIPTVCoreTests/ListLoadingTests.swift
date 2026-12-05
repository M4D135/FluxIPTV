import XCTest
@testable import FluxIPTVCore

final class ListLoadingTests: XCTestCase {
    func testEveryStepWaitsThenLoadsThenSaysWhatCame() {
        var list = ListLoading(guide: true)
        XCTAssertEqual(ListLoading.Step.allCases.map { list[$0] }, [.waiting, .waiting, .waiting, .waiting])
        list.begin(.live)
        XCTAssertEqual(list[.live], .loading)
        XCTAssertEqual(list[.movie], .waiting)
        list.end(.live, count: 24_665)
        XCTAssertEqual(list[.live], .received(24_665))
        list.begin(.live)
        XCTAssertEqual(list[.live], .received(24_665), "a step that came does not start again")
        list.begin(.movie)
        list.end(.movie, count: nil)
        XCTAssertEqual(list[.movie], .unavailable)
        list.begin(.series)
        list.end(.series, count: 0)
        XCTAssertEqual(list[.series], .received(0))
        XCTAssertFalse(list.isComplete)
    }

    func testTheGuideIsTheLastStepAndWaitsForTheList() {
        var list = ListLoading(guide: true)
        list.begin(.guide)
        XCTAssertEqual(list[.guide], .waiting, "the guide starts once the list is there")
        list.install()
        XCTAssertTrue(list.listInstalled)
        XCTAssertFalse(list.isComplete)
        list.begin(.guide)
        XCTAssertEqual(list[.guide], .loading)
        list.end(.guide, count: 812)
        XCTAssertEqual(list[.guide], .received(812))
        XCTAssertTrue(list.isComplete)
        XCTAssertEqual(list.fraction, 1, accuracy: 0.0001)
    }

    func testAGuideThatDoesNotComeEndsItsStepAndNothingElse() {
        var list = ListLoading(guide: true)
        for step in [ListLoading.Step.live, .movie, .series] { list.begin(step); list.end(step, count: 3) }
        list.install()
        list.begin(.guide)
        list.end(.guide, count: nil)
        XCTAssertEqual(list[.guide], .unavailable)
        XCTAssertEqual(list[.live], .received(3))
        XCTAssertTrue(list.isComplete)
    }

    func testTheSettingOfTheGuideAddsAndRemovesItsStepWithoutTouchingTheOthers() {
        var list = ListLoading(guide: true)
        list.begin(.live)
        list.end(.live, count: 10)
        list.begin(.movie)
        list.setGuide(false)
        XCTAssertEqual(list[.guide], .off)
        XCTAssertFalse(list.wantsGuide)
        XCTAssertEqual(list[.live], .received(10))
        XCTAssertEqual(list[.movie], .loading)
        list.setGuide(true)
        XCTAssertEqual(list[.guide], .waiting)
        XCTAssertTrue(list.wantsGuide)

        // Ticked again while it waits, or given back while it loads: it keeps its place.
        list.install()
        list.begin(.guide)
        list.setGuide(true)
        XCTAssertEqual(list[.guide], .loading)
        list.setGuide(false)
        XCTAssertEqual(list[.guide], .off)
        XCTAssertTrue(list.isComplete, "without the guide the installed list is all there is")
        // A transfer let go of says nothing any more.
        list.end(.guide, count: 5)
        XCTAssertEqual(list[.guide], .off)
    }

    func testAListWithoutItsGuideIsCompleteOnceInstalled() {
        var list = ListLoading(guide: false)
        XCTAssertEqual(list[.guide], .off)
        for step in [ListLoading.Step.live, .movie, .series] { list.begin(step); list.end(step, count: 1) }
        XCTAssertFalse(list.isComplete)
        list.install()
        list.begin(.guide)
        XCTAssertEqual(list[.guide], .off)
        XCTAssertTrue(list.isComplete)
        XCTAssertEqual(list.fraction, 1, accuracy: 0.0001)
    }

    func testWhatWasNeverSaidOfASectionIsNotOnItsWayOnceTheListIsInstalled() {
        var list = ListLoading(guide: true)
        list.begin(.live)
        list.end(.live, count: 4)
        list.begin(.movie)
        list.install()
        XCTAssertEqual(list[.movie], .unavailable)
        XCTAssertEqual(list[.series], .unavailable)
        XCTAssertEqual(list[.guide], .waiting)
    }

    func testTheBarOnlyAdvancesThroughALoadAndEndsFull() {
        for guide in [true, false] {
            var list = ListLoading(guide: guide)
            var seen = [list.fraction]
            func note() { seen.append(list.fraction) }
            for step in [ListLoading.Step.live, .movie, .series] {
                list.begin(step); note()
                list.end(step, count: 1); note()
            }
            list.install(); note()
            list.begin(.guide); note()
            list.end(.guide, count: 1); note()
            XCTAssertEqual(seen.first ?? 1, 0, accuracy: 0.0001)
            XCTAssertEqual(seen, seen.sorted())
            XCTAssertEqual(seen.last ?? 0, 1, accuracy: 0.0001)
            XCTAssertTrue(seen.allSatisfy { (0...1).contains($0) })
        }
    }

    func testAStepIsFoundFromTheKindOfItsTitles() {
        XCTAssertEqual(IPTVMediaKind.allCases.map(ListLoading.Step.init), [.live, .movie, .series])
        XCTAssertEqual(ListLoading.Step.allCases.map(\.frenchTitle), ["TV", "Films", "Séries", "Guide"])
    }

    func testOnDemandGuideShowsOnDemandAndFinishesWithSections() {
        var list = ListLoading(guide: true, guideOnDemand: true)
        XCTAssertEqual(list[.guide], .onDemand)
        XCTAssertFalse(list.wantsGuide)
        XCTAssertEqual(list.fraction, 0, accuracy: 0.0001)
        var seen = [list.fraction]
        for step in [ListLoading.Step.live, .movie, .series] {
            list.begin(step); seen.append(list.fraction)
            list.end(step, count: 10); seen.append(list.fraction)
        }
        XCTAssertFalse(list.isComplete)
        // Toggling the checkbox off and back on switches between .off and .onDemand without changing fraction.
        let beforeToggle = list.fraction
        list.setGuide(false)
        XCTAssertEqual(list[.guide], .off)
        XCTAssertEqual(list.fraction, beforeToggle, accuracy: 0.0001)
        list.setGuide(true)
        XCTAssertEqual(list[.guide], .onDemand)
        XCTAssertFalse(list.wantsGuide)
        XCTAssertEqual(list.fraction, beforeToggle, accuracy: 0.0001)

        list.install(); seen.append(list.fraction)
        XCTAssertTrue(list.isComplete, "on-demand guide never holds the list back")
        XCTAssertEqual(list.fraction, 1, accuracy: 0.0001)
        // Starting or ending the guide step is ignored for on-demand sources.
        list.begin(.guide)
        list.end(.guide, count: 42)
        XCTAssertEqual(list[.guide], .onDemand)
        XCTAssertEqual(seen, seen.sorted())

        // Disabled from the start on an on-demand source: toggling on returns to .onDemand.
        var offFirst = ListLoading(guide: false, guideOnDemand: true)
        XCTAssertEqual(offFirst[.guide], .off)
        offFirst.setGuide(true)
        XCTAssertEqual(offFirst[.guide], .onDemand)
    }

    // MARK: What a provider says of its sections

    func testAProviderTellsWhatItReadsAndHowMuchCame() async throws {
        let told = Told()
        let client = XtreamClient(session: ProviderFixture.session())
        let result = try await client.fetchCatalogSections(
            server: URL(string: "http://xtream.invalid")!, username: "u", password: "p", sourceID: UUID(),
            progress: { await told.add($0) })
        XCTAssertEqual(result.unavailable, [.series])
        let events = await told.events
        XCTAssertEqual(Array(events.prefix(1)), [.started(.live)])
        XCTAssertEqual(events.filter { $0 == .ended(.live, count: 2) }.count, 1)
        XCTAssertEqual(events.filter { $0 == .ended(.movie, count: 1) }.count, 1)
        XCTAssertEqual(events.filter { $0 == .ended(.series, count: nil) }.count, 1)
        for kind in IPTVMediaKind.allCases {
            let start = events.firstIndex(of: .started(kind))
            let end = events.firstIndex { if case .ended(kind, _) = $0 { true } else { false } }
            XCTAssertNotNil(start)
            XCTAssertLessThan(try XCTUnwrap(start), try XCTUnwrap(end))
        }
    }

    func testAProgrammeGuideSaysHowManyProgrammesItHolds() throws {
        XCTAssertEqual(EPGIndex.empty.programmeCount, 0)
        let xml = """
        <tv><programme channel="a" start="202612020900 +0000" stop="202612021000 +0000"><title>Un</title></programme>
        <programme channel="a" start="202612021000 +0000" stop="202612021100 +0000"><title>Deux</title></programme>
        <programme channel="b" start="202612021000 +0000" stop="202612021100 +0000"><title>Trois</title></programme></tv>
        """
        XCTAssertEqual(try XMLTVGuide.parse(Data(xml.utf8)).programmeCount, 3)
    }
}

private actor Told {
    private(set) var events: [XtreamClient.CatalogProgress] = []
    func add(_ event: XtreamClient.CatalogProgress) { events.append(event) }
}

/// A provider that answers from here: two channels, one film and no series.
private final class ProviderFixture: URLProtocol {
    static func session() -> URLSession {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [ProviderFixture.self]
        return URLSession(configuration: configuration)
    }
    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "xtream.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let items = URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems ?? []
        let answer: String?
        switch items.first(where: { $0.name == "action" })?.value {
        case nil: answer = #"{"user_info":{"auth":1}}"#
        case "get_live_streams": answer = #"[{"name":"Une","stream_id":1},{"name":"Deux","stream_id":2}]"#
        case "get_vod_streams": answer = #"[{"name":"Film","stream_id":3,"container_extension":"mkv"}]"#
        case "get_series": answer = nil
        default: answer = "[]"
        }
        let response = HTTPURLResponse(url: request.url!, statusCode: answer == nil ? 404 : 200, httpVersion: "HTTP/1.1", headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data((answer ?? "").utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}
