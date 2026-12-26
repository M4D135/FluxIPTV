#if os(tvOS) && FLUX_PLAYBACK_RESUME_SMOKE
import Foundation
import Network
import UIKit

@main private final class SmokeApplication: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: "Playback", sessionRole: session.role)
        configuration.delegateClass = PlaybackScene.self
        return configuration
    }
}

private final class PlaybackScene: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        setbuf(stdout, nil)
        let window = UIWindow(windowScene: scene)
        self.window = window
        window.rootViewController = UIViewController()
        window.makeKeyAndVisible()
        DispatchQueue.global().asyncAfter(deadline: .now() + 240) {
            fputs("FAIL: tvOS playback smoke exceeded four minutes.\n", stderr)
            exit(1)
        }
        Task { @MainActor in
            do { try await exercise(window); exit(0) }
            catch { fputs("FAIL: \(error)\n", stderr); exit(1) }
        }
    }

    private func exercise(_ window: UIWindow) async throws {
        #if targetEnvironment(simulator)
        // Recent runtimes no longer offer an Apple TV HD. Exercise its policy
        // before the model is cached, including for movies and episodes.
        if ProcessInfo.processInfo.arguments.contains("--simulate-hd") {
            setenv("SIMULATOR_MODEL_IDENTIFIER", "AppleTV5,3", 1)
            guard FluxDeviceClass.current == .appleTVHD else { throw CocoaError(.featureUnsupported) }
        }
        #endif
        #if FLUX_HLS_SMOKE
        if ProcessInfo.processInfo.arguments.contains("--quality-hls") {
            let files = ["m3u8", "ts"].flatMap { Bundle.main.urls(forResourcesWithExtension: $0, subdirectory: nil) ?? [] }
                .filter { $0.lastPathComponent.hasPrefix("hls-") }
            let server = try FixtureHTTP(resources: Dictionary(uniqueKeysWithValues: files.map { ("/" + $0.lastPathComponent, $0) }))
            defer { server.stop() }
            let url = try await server.start(path: "hls-master.m3u8")
            try await PlaybackResumeSmoke.checkAdaptiveVideo(url, window: window)
            return
        }
        #endif
        if ProcessInfo.processInfo.arguments.contains("--quality-video") {
            guard let video = Bundle.main.url(forResource: "qualification-1080p50", withExtension: "mp4") else {
                throw CocoaError(.fileNoSuchFile)
            }
            let server = try FixtureHTTP(resources: ["/quality.mp4": video])
            defer { server.stop() }
            let url = try await server.start(path: "quality.mp4")
            try await PlaybackResumeSmoke.checkFullHDVideo(url, window: window)
            return
        }
        guard let video = Bundle.main.url(forResource: "trailer", withExtension: "mp4"),
              let transport = Bundle.main.url(forResource: "sample", withExtension: "ts") else {
            throw CocoaError(.fileNoSuchFile)
        }
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? FileManager.default.removeItem(at: directory) }
        try await PlaybackResumeSmoke.writeMedia(video: video, to: directory.appendingPathComponent("sample.mov"))
        let server = try FixtureHTTP(resources: ["/sample.mov": directory.appendingPathComponent("sample.mov"),
                                                 "/tone.caf": directory.appendingPathComponent("tone.caf")])
        defer { server.stop() }
        let url = try await server.start()
        try await PlaybackResumeSmoke.run(engines: [.native, .vlc], mediaURL: url, transport: transport, window: window)
    }
}

// Both decoders see normal HTTP requests, byte ranges and a genuine 404. Each
// Apple TV serves only its two synthetic files, entirely on its own loopback.
private final class FixtureHTTP {
    private let queue = DispatchQueue(label: "flux.fixture.http")
    private let listener: NWListener
    private let files: [String: Data]

    init(resources: [String: URL]) throws {
        let tcp = NWParameters.tcp
        tcp.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        listener = try NWListener(using: tcp)
        files = try resources.mapValues { try Data(contentsOf: $0, options: .mappedIfSafe) }
    }

    func start(path: String = "sample.mov") async throws -> URL {
        listener.newConnectionHandler = { [self] connection in
            connection.start(queue: queue)
            read(connection, header: Data())
        }
        return try await withCheckedThrowingContinuation { continuation in
            listener.stateUpdateHandler = { [self] state in
                switch state {
                case .ready:
                    listener.stateUpdateHandler = nil
                    guard let port = listener.port,
                          let url = URL(string: "http://127.0.0.1:\(port.rawValue)/\(path)") else {
                        continuation.resume(throwing: URLError(.badURL)); return
                    }
                    continuation.resume(returning: url)
                case .failed(let error):
                    listener.stateUpdateHandler = nil
                    continuation.resume(throwing: error)
                default: break
                }
            }
            listener.start(queue: queue)
        }
    }

    private func read(_ connection: NWConnection, header: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 8192) { [self] data, _, done, error in
            var bytes = header
            if let data { bytes.append(data) }
            guard bytes.count <= 32768, error == nil else { connection.cancel(); return }
            if let text = String(data: bytes, encoding: .utf8), text.contains("\r\n\r\n") { serve(connection, text) }
            else if done { connection.cancel() }
            else { read(connection, header: bytes) }
        }
    }

    private func range(_ value: String, size: Int) -> Range<Int>? {
        guard value.hasPrefix("bytes="), size > 0 else { return nil }
        let bounds = value.dropFirst(6).split(separator: "-", omittingEmptySubsequences: false)
        guard bounds.count == 2 else { return nil }
        if bounds[0].isEmpty {
            guard let suffix = Int(bounds[1]), suffix > 0 else { return nil }
            return (size - min(size, suffix))..<size
        }
        guard let first = Int(bounds[0]), (0..<size).contains(first) else { return nil }
        if bounds[1].isEmpty { return first..<size }
        guard let last = Int(bounds[1]), last >= first else { return nil }
        return first..<(min(last, size - 1) + 1)
    }

    private func serve(_ connection: NWConnection, _ header: String) {
        let lines = header.components(separatedBy: "\r\n")
        let request = lines[0].split(separator: " ")
        func send(_ status: String, fields: String = "", length: Int = 0, body: Data? = nil) {
            var response = Data("HTTP/1.1 \(status)\r\n\(fields)Content-Length: \(length)\r\nConnection: close\r\n\r\n".utf8)
            if let body { response.append(body) }
            connection.send(content: response, completion: .contentProcessed { _ in connection.cancel() })
        }
        guard request.count == 3 else { send("400 Bad Request"); return }
        guard request[0] == "GET" || request[0] == "HEAD" else { send("405 Method Not Allowed"); return }
        // The replay fixture appends ?utc=… to the same movie.
        let path = String(request[1].prefix { $0 != "?" })
        guard let file = files[path] else { send("404 Not Found"); return }
        let type: String
        switch (path as NSString).pathExtension {
        case "m3u8": type = "application/vnd.apple.mpegurl"
        case "ts": type = "video/mp2t"
        case "mp4": type = "video/mp4"
        case "mov": type = "video/quicktime"
        default: type = "audio/x-caf"
        }
        var fields = "Content-Type: \(type)\r\nAccept-Ranges: bytes\r\n"
        var bytes = file.startIndex..<file.endIndex
        let requested = lines.first { $0.lowercased().hasPrefix("range:") }
        if let requested {
            let value = requested.dropFirst(6).trimmingCharacters(in: .whitespaces).lowercased()
            guard let range = range(value, size: file.count) else {
                send("416 Range Not Satisfiable", fields: "Content-Range: bytes */\(file.count)\r\n"); return
            }
            bytes = range
            fields += "Content-Range: bytes \(bytes.lowerBound)-\(bytes.upperBound - 1)/\(file.count)\r\n"
        }
        send(requested == nil ? "200 OK" : "206 Partial Content", fields: fields, length: bytes.count,
             body: request[0] == "GET" ? file[bytes] : nil)
    }

    func stop() { listener.cancel() }
}
#endif
