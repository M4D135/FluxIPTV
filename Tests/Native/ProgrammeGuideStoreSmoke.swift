import Foundation

private final class FixtureGuideProtocol: URLProtocol {
    static let lock = NSLock()
    static var didStartHold = false
    static var didStopHold = false
    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "epg.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let path = request.url!.lastPathComponent
        if path == "hold" {
            Self.lock.withLock { Self.didStartHold = true }
            return
        }
        let header = path == "oversized" ? ["Content-Length":"70000000"] : [:]
        let code = path == "denied" ? 403 : 200
        let response = HTTPURLResponse(url: request.url!, statusCode: code, httpVersion: "HTTP/1.1", headerFields: header)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        if path == "plain" {
            for part in ["<tv><programme channel=\"tv.1\" start=\"202612020900 +0000\" stop=\"202612021000 +0000\">",
                         "<title lang=\"en\">News</title><title lang=\"fr\">Journal</title>", "</programme></tv>"] {
                client?.urlProtocol(self, didLoad: Data(part.utf8))
            }
        }
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {
        if request.url?.lastPathComponent == "hold" { Self.lock.withLock { Self.didStopHold = true } }
    }
}

@main private enum VerifyGuideStore {
    static func main() async throws {
        func fixtureURL(_ path: String) -> URL { URL(string: "https://epg.invalid/" + path + "?q=private-fixture-marker")! }
        func configuration() -> URLSessionConfiguration {
            let config = URLSessionConfiguration.ephemeral
            config.protocolClasses = [FixtureGuideProtocol.self]
            return config
        }
        let endpoint = fixtureURL("plain")
        let index = try await ProgrammeGuideStore.fetch(endpoint, preferredLanguages: ["fr"], configuration: configuration())
        let sourceID = UUID()
        let channel = IPTVItem(id: "item", sourceID: sourceID, name: "One", group: "", logoURL: nil,
                               kind: .live, directURL: nil, xtreamStreamID: nil, fileExtension: nil, epgChannelID: "tv.1")
        precondition(index.programmes(for: channel, from: .distantPast).first?.title == "Journal")
        print("URLSession data delegate, chunked feed and language preference: OK")
        for (path, expected) in [("denied", EPGError.invalidDocument), ("oversized", .limitExceeded)] {
            let url = endpoint.deletingLastPathComponent().appendingPathComponent(path)
            do { _ = try await ProgrammeGuideStore.fetch(url, preferredLanguages: ["fr"], configuration: configuration()); fatalError("unvalidated response") }
            catch { precondition(error as? EPGError == expected) }
        }
        print("HTTP 403 and advertised oversized body rejected: OK")
        let hold = endpoint.deletingLastPathComponent().appendingPathComponent("hold")
        let download = Task { try await ProgrammeGuideStore.fetch(hold, preferredLanguages: ["fr"], configuration: configuration()) }
        for _ in 0..<100 where !FixtureGuideProtocol.lock.withLock({ FixtureGuideProtocol.didStartHold }) { try await Task.sleep(nanoseconds: 5_000_000) }
        precondition(FixtureGuideProtocol.lock.withLock { FixtureGuideProtocol.didStartHold })
        download.cancel()
        do { _ = try await download.value; fatalError("fetch was not cancelled") } catch { precondition(error is CancellationError) }
        for _ in 0..<100 where !FixtureGuideProtocol.lock.withLock({ FixtureGuideProtocol.didStopHold }) { try await Task.sleep(nanoseconds: 5_000_000) }
        precondition(FixtureGuideProtocol.lock.withLock { FixtureGuideProtocol.didStopHold })
        print("In-flight task cancellation reached URLProtocol.stopLoading: OK")
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let store = ProgrammeGuideStore(directory: folder)
        defer { try? FileManager.default.removeItem(at: folder) }
        await store.write(index, id: sourceID, url: endpoint, language: "fr")
        let file = folder.appendingPathComponent(sourceID.uuidString + ".json")
        let json = try Data(contentsOf: file)
        let raw = String(decoding: json, as: UTF8.self)
        precondition(!raw.contains("private-fixture-marker") && !raw.contains("epg.invalid"))
        let cached = await store.read(sourceID, url: endpoint, language: "fr")
        precondition(cached?.fresh == true && cached?.index.programmes(for: channel, from: .distantPast).count == 1)
        let another = await store.read(UUID(), url: endpoint, language: "fr")
        let changedURL = await store.read(sourceID, url: hold, language: "fr")
        let changedLanguage = await store.read(sourceID, url: endpoint, language: "en")
        precondition(another == nil && changedURL == nil && changedLanguage == nil)
        for hours in [10, 180] {
            var object = try JSONSerialization.jsonObject(with: json) as! [String: Any]
            object["fetched"] = Date().addingTimeInterval(-TimeInterval(hours * 3600)).timeIntervalSinceReferenceDate
            try JSONSerialization.data(withJSONObject: object).write(to: file)
            let cached = await store.read(sourceID, url: endpoint, language: "fr")
            if hours < 168 { precondition(cached?.fresh == false) } else { precondition(cached == nil) }
        }
        await store.write(index, id: sourceID, url: endpoint, language: "fr")
        precondition(FileManager.default.fileExists(atPath: file.path))
        // A valid but empty document leaves the readable guide alone.
        let empty = try XMLTVGuide.parse(Data("<tv></tv>".utf8), preferredLanguages: ["fr"])
        await store.write(empty, id: sourceID, url: endpoint, language: "fr")
        let kept = await store.read(sourceID, url: endpoint, language: "fr")
        precondition(kept?.index.programmes(for: channel, from: .distantPast).count == 1)
        print("An empty index is neither written over the cache nor served: OK")
        await store.remove(sourceID)
        precondition(!FileManager.default.fileExists(atPath: file.path))
        print("Private cache round-trip, isolation by UUID, endpoint & language, soft/exact expiry and removal: OK")
    }
}
