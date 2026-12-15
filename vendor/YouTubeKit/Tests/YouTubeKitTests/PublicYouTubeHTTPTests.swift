import Foundation
import XCTest
@testable import YouTubeKit

final class PublicYouTubeHTTPTests: XCTestCase {
    /// Answers in the place of the network: nothing leaves the machine.
    private final class Answers: URLProtocol, @unchecked Sendable {
        struct Answer {
            var status = 200
            var blocks: [Data] = []
            var headers: [String: String] = [:]
            var redirect: URL?
            /// Never ends.
            var silent = false
        }
        private static let lock = NSLock()
        nonisolated(unsafe) private static var known: [String: Answer] = [:]
        nonisolated(unsafe) private static var seen: [URLRequest] = []
        static func set(_ answers: [String: Answer]) { lock.withLock { known = answers; seen = [] } }
        static var requests: [URLRequest] { lock.withLock { seen } }

        override class func canInit(with request: URLRequest) -> Bool { true }
        override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
        override func startLoading() {
            let url = request.url!
            let answer = Self.lock.withLock { Self.seen.append(request); return Self.known[url.path] } ?? Answer(status: 404)
            if let redirect = answer.redirect {
                let response = HTTPURLResponse(url: url, statusCode: 302, httpVersion: nil, headerFields: ["Location": redirect.absoluteString])!
                client?.urlProtocol(self, wasRedirectedTo: URLRequest(url: redirect), redirectResponse: response)
                // Refused, it is itself the answer.
                client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
                client?.urlProtocolDidFinishLoading(self)
                return
            }
            let response = HTTPURLResponse(url: url, statusCode: answer.status, httpVersion: nil, headerFields: answer.headers)!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            for block in answer.blocks { client?.urlProtocol(self, didLoad: block) }
            if !answer.silent { client?.urlProtocolDidFinishLoading(self) }
        }
        override func stopLoading() {}
    }

    private func http() -> PublicYouTubeHTTP {
        let http = PublicYouTubeHTTP(protocols: [Answers.self])
        addTeardownBlock { http.close() }
        return http
    }
    private func url(_ path: String) -> URLRequest { URLRequest(url: URL(string: "https://www.youtube.com" + path)!) }

    func testAnAnswerInSeveralBlocksComesWhole() async throws {
        Answers.set(["/watch": .init(blocks: [Data("une ".utf8), Data("page ".utf8), Data("entière".utf8)])])
        let data = try await http().data(for: url("/watch"))
        XCTAssertEqual(String(data: data, encoding: .utf8), "une page entière")
    }

    func testTheRequestsOfOneTrailerCrossWithoutMixing() async throws {
        Answers.set(Dictionary(uniqueKeysWithValues: (0..<12).map { ("/p\($0)", Answers.Answer(blocks: [Data("\($0)-".utf8), Data("\($0)".utf8)])) }))
        let http = http()
        try await withThrowingTaskGroup(of: (Int, String?).self) { group in
            for number in 0..<12 { group.addTask { (number, String(data: try await http.data(for: URLRequest(url: URL(string: "https://www.youtube.com/p\(number)")!)), encoding: .utf8)) } }
            for try await (number, text) in group { XCTAssertEqual(text, "\(number)-\(number)") }
        }
    }

    func testNoAccountNorCookieIsEverSent() async throws {
        Answers.set(["/watch": .init(blocks: [Data("ok".utf8)])])
        var request = url("/watch")
        request.setValue("Bearer x", forHTTPHeaderField: "Authorization")
        request.setValue("SID=x", forHTTPHeaderField: "Cookie")
        _ = try await http().data(for: request)
        let sent = try XCTUnwrap(Answers.requests.first)
        XCTAssertNil(sent.value(forHTTPHeaderField: "Authorization"))
        XCTAssertNil(sent.value(forHTTPHeaderField: "Cookie"))
        XCTAssertFalse(sent.httpShouldHandleCookies)
    }

    func testAnAnswerTooLargeIsRefused() async {
        let block = Data(count: 4 * 1024 * 1024)
        Answers.set(["/exact": .init(blocks: [block, block, block]), "/more": .init(blocks: [block, block, block, Data([0])]),
                     "/said": .init(blocks: [Data([0])], headers: ["Content-Length": "\(PublicYouTubeHTTP.limit + 1)"])])
        let http = http()
        let whole = try? await http.data(for: url("/exact"))
        XCTAssertEqual(whole?.count, PublicYouTubeHTTP.limit)
        for path in ["/more", "/said"] {
            do { _ = try await http.data(for: url(path)); XCTFail(path) }
            catch { XCTAssertEqual(error as? PublicYouTubeError, .invalidResponse, path) }
        }
    }

    func testErrorsAndForeignHostsAreRefused() async {
        Answers.set(["/gone": .init(status: 404), "/away": .init(redirect: URL(string: "https://accounts.google.com/signin")!)])
        let http = http()
        for path in ["/gone", "/away"] {
            do { _ = try await http.data(for: url(path)); XCTFail(path) }
            catch { XCTAssertEqual(error as? PublicYouTubeError, .network, path) }
        }
        do { _ = try await http.data(for: URLRequest(url: URL(string: "https://example.invalid/")!)); XCTFail("foreign host") }
        catch { XCTAssertEqual(error as? PublicYouTubeError, .invalidURL) }
        XCTAssertFalse(Answers.requests.contains { $0.url?.host == "accounts.google.com" || $0.url?.host == "example.invalid" })
    }

    func testACallerWhoLeavesStopsItsRequest() async {
        Answers.set(["/slow": .init(blocks: [Data("…".utf8)], silent: true)])
        let http = http(), request = url("/slow")
        for wait in [UInt64(0), 60_000_000] {
            let task = Task { try await http.data(for: request) }
            try? await Task.sleep(nanoseconds: wait)
            task.cancel()
            let result = await task.result
            guard case .failure = result else { return XCTFail("A request that was cancelled gave an answer.") }
        }
    }

    func testTheTimestampIsReadFromThePage() throws {
        func timestamp(_ html: String) throws -> Int? { try Extraction.extractSignatureTimestamp(from: Extraction.extractYtCfg(from: html)) }
        XCTAssertEqual(try timestamp(#"ytcfg.set({"SERVER":"x","STS":20431,"X":1});"#), 20431)
        XCTAssertEqual(try timestamp(#"<script>var other={"STS":12345};</script><script>ytcfg.set({"VISITOR_DATA":"v","STS":20431});</script>"#), 20431,
                       "That of the player, not the first number of the page.")
        XCTAssertEqual(try timestamp(#"ytcfg.set({"VISITOR_DATA":"v"});ytcfg.set("X",1);ytcfg.set({"STS":20431});ytcfg.set({"STS":null});"#), 20431,
                       "The page may say its configuration in several calls.")
        XCTAssertEqual(try Extraction.extractYtCfg(from: #"ytcfg.set({"VISITOR_DATA":"v"});ytcfg.set({"STS":20431});"#).visitorData, "v")
        XCTAssertEqual(try timestamp(#"ytcfg.set({"STS":20431});ytcfg.set({"VISITOR_DATA":"v\"#), 20431, "A page cut inside a later call.")
        XCTAssertNil(try timestamp(#"ytcfg.set({"SERVER":"x"});"#))
        XCTAssertNil(try timestamp(#"ytcfg.set({"STS":204312345});"#), "Another number than a day.")
        XCTAssertNil(try timestamp(#"ytcfg.set({"STS":null});"#))
        XCTAssertNil(try timestamp(#"ytcfg.set({"STS":"20431","VISITOR_DATA":"v"});"#))
        XCTAssertEqual(Extraction.extractSignatureTimestamp(fromJS: "a={signatureTimestamp:20431,b:1}"), 20431)
    }
}
