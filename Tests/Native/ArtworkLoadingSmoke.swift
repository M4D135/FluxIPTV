import Foundation
import ImageIO

/// Hold oversized replies open after the offending header or chunk. The loader
/// must cancel them immediately, without waiting for the server to finish.
private final class ArtworkFixtureProtocol: URLProtocol, @unchecked Sendable {
    static let lock = NSLock()
    private static var started: Set<String> = []
    private static var stopped: Set<String> = []
    static func didStart(_ name: String) -> Bool { lock.withLock { started.contains(name) } }
    static func didStop(_ name: String) -> Bool { lock.withLock { stopped.contains(name) } }
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let url = request.url!, name = url.lastPathComponent
        _ = Self.lock.withLock { Self.started.insert(name) }
        let limit = ArtworkTransfer.maximumBytes
        var fields = ["Content-Type": "image/png"]
        if name == "declared" { fields["Content-Length"] = String(limit + 1) }
        client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: name == "missing" ? 404 : 200,
                                                             httpVersion: "HTTP/1.1", headerFields: fields)!, cacheStoragePolicy: .notAllowed)
        if name == "declared" || name == "missing" { client?.urlProtocol(self, didLoad: Data(count: 4096)) }
        if name == "exact" || name == "chunked" {
            let chunk = Data(repeating: 0x7b, count: limit / 4)
            for _ in 0..<4 { client?.urlProtocol(self, didLoad: chunk) }
            if name == "chunked" { client?.urlProtocol(self, didLoad: Data([1])) }
            else { client?.urlProtocolDidFinishLoading(self) }
        }
    }
    override func stopLoading() {
        if let name = request.url?.lastPathComponent { _ = Self.lock.withLock { Self.stopped.insert(name) } }
    }
}

enum ArtworkLoadingSmoke {
    struct Failure: LocalizedError {
        let errorDescription: String?
        init(_ text: String) { errorDescription = text }
    }

    static func verify() async throws {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [ArtworkFixtureProtocol.self]
        config.timeoutIntervalForResource = 10
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        func fetch(_ name: String) async -> Data? {
            await ArtworkTransfer().data(from: URL(string: "https://artwork.invalid/" + name)!, using: session)
        }
        guard let exact = await fetch("exact"), exact.count == ArtworkTransfer.maximumBytes,
              exact.first == 0x7b, exact.last == 0x7b else { throw Failure("Artwork changed a body exactly at the limit.") }
        for name in ["declared", "chunked", "missing", "hold"] {
            let clock = ContinuousClock.now
            let load = Task { await fetch(name) }
            if name == "hold" {
                for _ in 0..<100 where !ArtworkFixtureProtocol.didStart(name) { try await Task.sleep(for: .milliseconds(5)) }
                guard ArtworkFixtureProtocol.didStart(name) else { throw Failure("Artwork transfer did not start.") }
                load.cancel()
            }
            let result = await load.value
            for _ in 0..<100 where !ArtworkFixtureProtocol.didStop(name) { try await Task.sleep(for: .milliseconds(5)) }
            guard result == nil, ArtworkFixtureProtocol.didStop(name), clock.duration(to: .now) < .seconds(5) else {
                throw Failure("Artwork did not cancel the rejected or abandoned reply: " + name)
            }
        }
        let small = DockPackArtwork.icon("neon-90", "live", pixels: 120)
        let large = DockPackArtwork.icon("neon-90", "live", pixels: 250)
        guard small.canDisplay(whileLoading: large), !small.canDisplay(whileLoading: .icon("ambre", "live", pixels: 250)),
              let thumbnail = await DockPackArt.shared.load(large), max(thumbnail.image.width, thumbnail.image.height) == 256,
              DockPackArt.cached(large) === thumbnail,
              let horizontal = await DockPackArt.shared.load(.plate("neon-90", standing: false)),
              let vertical = await DockPackArt.shared.load(.plate("neon-90", standing: true)),
              horizontal.image.width > horizontal.image.height, horizontal.image.width == vertical.image.height,
              horizontal.image.height == vertical.image.width else { throw Failure("Dock pack geometry, reuse or identity changed.") }
        print("PASS: artwork transfer limits, immediate cancellation, dock image sizes and reuse.")
    }
}
