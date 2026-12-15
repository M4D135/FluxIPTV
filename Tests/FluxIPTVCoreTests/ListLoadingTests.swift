import Foundation
#if canImport(FoundationNetworking)
import FoundationNetworking
#endif
import XCTest
@testable import FluxIPTVCore

final class ListLoadingTests: XCTestCase {
    func testEveryStepWaitsThenLoadsThenSaysWhatCame() {
        var list = ListLoading()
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
        var list = ListLoading()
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
        var list = ListLoading()
        for step in [ListLoading.Step.live, .movie, .series] { list.begin(step); list.end(step, count: 3) }
        list.install()
        list.begin(.guide)
        list.end(.guide, count: nil)
        XCTAssertEqual(list[.guide], .unavailable)
        XCTAssertEqual(list[.live], .received(3))
        XCTAssertTrue(list.isComplete)
    }

    /// The guide has no setting any more (David, 7/12): its step is always
    /// there, and nothing turns it off.
    func testTheGuideIsAlwaysThereAndNothingTurnsItOff() {
        var list = ListLoading()
        XCTAssertEqual(list[.guide], .waiting)
        XCTAssertTrue(list.wantsGuide)
        list.begin(.live)
        list.end(.live, count: 10)
        list.begin(.movie)
        list.install()
        XCTAssertEqual(list[.guide], .waiting, "the guide waits for its turn and stays")
        XCTAssertEqual(list[.live], .received(10))
        XCTAssertEqual(list[.movie], .unavailable, "what the provider never said a word of is not on its way")
        XCTAssertFalse(list.isComplete)
        list.begin(.guide)
        list.end(.guide, count: 5)
        XCTAssertEqual(list[.guide], .received(5))
        XCTAssertTrue(list.isComplete)
    }

    func testWhatWasNeverSaidOfASectionIsNotOnItsWayOnceTheListIsInstalled() {
        var list = ListLoading()
        list.begin(.live)
        list.end(.live, count: 4)
        list.begin(.movie)
        list.install()
        XCTAssertEqual(list[.movie], .unavailable)
        XCTAssertEqual(list[.series], .unavailable)
        XCTAssertEqual(list[.guide], .waiting)
    }

    func testTheBarOnlyAdvancesThroughALoadAndEndsFull() {
        var list = ListLoading()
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

    func testAStepIsFoundFromTheKindOfItsTitles() {
        XCTAssertEqual(IPTVMediaKind.allCases.map(ListLoading.Step.init), [.live, .movie, .series])
        XCTAssertEqual(ListLoading.Step.allCases.map(\.frenchTitle), ["TV", "Films", "Séries", "Guide"])
    }

    func testOnDemandGuideShowsOnDemandAndFinishesWithSections() {
        var list = ListLoading(guideOnDemand: true)
        XCTAssertEqual(list[.guide], .onDemand)
        XCTAssertFalse(list.wantsGuide)
        XCTAssertEqual(list.fraction, 0, accuracy: 0.0001)
        var seen = [list.fraction]
        for step in [ListLoading.Step.live, .movie, .series] {
            list.begin(step); seen.append(list.fraction)
            list.end(step, count: 10); seen.append(list.fraction)
        }
        XCTAssertFalse(list.isComplete)
        list.install(); seen.append(list.fraction)
        XCTAssertTrue(list.isComplete, "the on-demand guide never holds the list back")
        XCTAssertEqual(list.fraction, 1, accuracy: 0.0001)
        // Starting or ending the guide step is ignored for on-demand sources.
        list.begin(.guide)
        list.end(.guide, count: 42)
        XCTAssertEqual(list[.guide], .onDemand)
        XCTAssertEqual(seen, seen.sorted())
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
            XCTAssertEqual(events.filter { $0 == .started(kind) }.count, 1)
            let start = events.firstIndex(of: .started(kind))
            let end = events.firstIndex { if case .ended(kind, _) = $0 { true } else { false } }
            XCTAssertNotNil(start)
            XCTAssertLessThan(try XCTUnwrap(start), try XCTUnwrap(end))
        }
    }

    func testCancelledParsingNeverDeliversAPartialList() async {
        let task = Task { () -> [Int] in
            let source = UUID()
            let rows = (1...1024).map { ["name": "Film \($0)", "stream_id": "\($0)"] }
            let text = (1...1024).map { "https://media.invalid/\($0).ts" }.joined(separator: "\n")
            withUnsafeCurrentTask { $0?.cancel() }
            return [M3UParser().parse(text, sourceID: source).count,
                    XtreamClient.decodeItems(rows, categories: [], sourceID: source, kind: .movie).count]
        }
        let counts = await task.value
        XCTAssertEqual(counts, [0, 0])
    }

    func testCancellingALoadStopsThePendingRequestAndReleasesItsCaller() async {
        let began = expectation(forNotification: PausedProvider.began, object: nil)
        let stopped = expectation(forNotification: PausedProvider.stopped, object: nil)
        let finished = expectation(description: "catalogue fetch returned")
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [PausedProvider.self]
        let client = XtreamClient(session: URLSession(configuration: config))
        let load = Task {
            defer { finished.fulfill() }
            do {
                _ = try await client.fetchCatalog(server: URL(string: "https://paused-source.invalid")!,
                                                   username: "test", password: "test", sourceID: UUID())
                XCTFail("An interrupted request must not install a catalogue")
            } catch {
                XCTAssertTrue(error is CancellationError || (error as? URLError)?.code == .cancelled)
            }
        }
        await fulfillment(of: [began], timeout: 5)
        load.cancel()
        await fulfillment(of: [stopped, finished], timeout: 5)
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

/// Holds the account read until the caller cancels it, without any network.
private final class PausedProvider: URLProtocol {
    static let began = Notification.Name("FluxIPTVTests.pausedProvider.began")
    static let stopped = Notification.Name("FluxIPTVTests.pausedProvider.stopped")
    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "paused-source.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        XCTAssertEqual(request.url?.host, "paused-source.invalid")
        XCTAssertEqual(request.timeoutInterval, 30)
        NotificationCenter.default.post(name: Self.began, object: nil)
    }
    override func stopLoading() { NotificationCenter.default.post(name: Self.stopped, object: nil) }
}
