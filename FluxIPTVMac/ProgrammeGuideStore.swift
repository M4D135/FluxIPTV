import Foundation
import CryptoKit

/// Only parsed programme text, channel identifiers and a one-way source fingerprint reach disk.
actor ProgrammeGuideStore {
    static let freshness: TimeInterval = 6 * 3600
    static let maximumAge: TimeInterval = 7 * 86400

    struct Cached: Codable {
        let version: Int
        let language: String
        let endpointFingerprint: String
        let fetched: Date
        let index: EPGIndex
        var fresh: Bool { Date().timeIntervalSince(fetched) < ProgrammeGuideStore.freshness }
    }

    private let directory: URL
    private let maxStoredBytes = 128 * 1024 * 1024

    init(directory: URL? = nil) {
        self.directory = directory ?? FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("FluxProgrammeGuides", isDirectory: true)
    }

    private func file(_ id: UUID) -> URL { directory.appendingPathComponent(id.uuidString + ".json") }
    private func fingerprint(_ url: URL) -> String {
        SHA256.hash(data: Data(url.absoluteString.utf8)).map { String(format: "%02x", $0) }.joined()
    }

    func read(_ id: UUID, url: URL, language: String) -> Cached? {
        let path = file(id)
        guard !Task.isCancelled,
              let info = try? path.resourceValues(forKeys: [.fileSizeKey]), let size = info.fileSize, size <= maxStoredBytes,
              let bytes = try? Data(contentsOf: path, options: .mappedIfSafe), bytes.count <= maxStoredBytes,
              !Task.isCancelled else { return nil }
        do {
            let cache = try JSONDecoder().decode(Cached.self, from: bytes, configuration: (language, fingerprint(url)))
            return Task.isCancelled || cache.index.isEmpty ? nil : cache
        } catch Cached.Miss.expired {
            remove(id)
            return nil
        } catch { return nil }
    }

    func write(_ index: EPGIndex, id: UUID, url: URL, language: String, fetched: Date = Date()) {
        guard !Task.isCancelled, !index.isEmpty else { return }
        let cache = Cached(version: 1, language: language, endpointFingerprint: fingerprint(url), fetched: fetched, index: index)
        guard let data = try? JSONEncoder().encode(cache), !Task.isCancelled, data.count <= maxStoredBytes else { return }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try data.write(to: file(id), options: .atomic)
            let files = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: [.contentModificationDateKey, .fileSizeKey])
            let sizes = files.filter { $0.pathExtension == "json" }.compactMap { url -> (URL, Date, Int)? in
                guard let info = try? url.resourceValues(forKeys: [.contentModificationDateKey, .fileSizeKey]) else { return nil }
                return (url, info.contentModificationDate ?? .distantPast, info.fileSize ?? 0)
            }.sorted { $0.1 > $1.1 }
            var total = 0
            for (file, modified, size) in sizes {
                if Date().timeIntervalSince(modified) > Self.maximumAge {
                    try? FileManager.default.removeItem(at: file)
                    continue
                }
                total += size
                if total > maxStoredBytes { try? FileManager.default.removeItem(at: file) }
            }
        } catch { /* The in-memory guide remains usable if caches are full or unavailable. */ }
    }

    func remove(_ id: UUID) { try? FileManager.default.removeItem(at: file(id)) }

    nonisolated static func fetch(_ url: URL, preferredLanguages: [String],
                                  configuration: URLSessionConfiguration = .ephemeral) async throws -> EPGIndex {
        configuration.timeoutIntervalForRequest = 30
        configuration.timeoutIntervalForResource = 90
        configuration.httpCookieStorage = nil
        let bytes: Data
        do {
            bytes = try await LibraryDownload.data(from: url, limit: XMLTVGuide.maximumInputBytes, configuration: configuration).0
        } catch is CancellationError { throw CancellationError() }
        catch URLError.dataLengthExceedsMaximum { throw EPGError.limitExceeded }
        catch { throw EPGError.invalidDocument }
        let index = try XMLTVGuide.parse(bytes, preferredLanguages: preferredLanguages)
        // A valid but empty document must not replace a usable schedule.
        guard !index.isEmpty else { throw EPGError.invalidDocument }
        return index
    }
}

// Check the small fields before allocating the schedules of a discarded guide.
extension ProgrammeGuideStore.Cached: DecodableWithConfiguration {
    typealias DecodingConfiguration = (language: String, fingerprint: String)
    enum Miss: Error { case expired, changed }

    init(from decoder: Decoder, configuration: DecodingConfiguration) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        version = try fields.decode(Int.self, forKey: .version)
        guard version == 1 else { throw Miss.changed }
        fetched = try fields.decode(Date.self, forKey: .fetched)
        guard (0...ProgrammeGuideStore.maximumAge).contains(Date().timeIntervalSince(fetched)) else { throw Miss.expired }
        language = try fields.decode(String.self, forKey: .language)
        endpointFingerprint = try fields.decode(String.self, forKey: .endpointFingerprint)
        guard language == configuration.language, endpointFingerprint == configuration.fingerprint else { throw Miss.changed }
        try Task.checkCancellation()
        index = try fields.decode(EPGIndex.self, forKey: .index)
    }
}

/// Enforce the transfer limit as bytes arrive, including chunked responses and HTTP content decoding.
final class LibraryDownload: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private let limit: Int
    private init(limit: Int) { self.limit = limit }

    static func data(from url: URL, limit: Int, configuration: URLSessionConfiguration) async throws -> (Data, HTTPURLResponse) {
        try await LibraryDownload(limit: limit).receive(url, configuration: configuration)
    }

    private let lock = NSLock()
    private var stopped = false
    private var task: URLSessionDataTask?
    private var completion: CheckedContinuation<(Data, HTTPURLResponse), Error>?
    // URLSession delivers response/data/completion on its serial delegate queue.
    private var body = Data()
    private var failure: Error?
    private var response: HTTPURLResponse?

    private func receive(_ url: URL, configuration config: URLSessionConfiguration) async throws -> (Data, HTTPURLResponse) {
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                lock.lock()
                guard !stopped else { lock.unlock(); continuation.resume(throwing: CancellationError()); return }
                config.urlCache = nil
                config.urlCredentialStorage = nil
                config.requestCachePolicy = .reloadIgnoringLocalCacheData
                let session = URLSession(configuration: config, delegate: self, delegateQueue: nil)
                let task = session.dataTask(with: url)
                self.task = task
                completion = continuation
                lock.unlock()
                task.resume()
            }
        } onCancel: {
            self.lock.lock()
            self.stopped = true
            let task = self.task
            self.lock.unlock()
            task?.cancel()
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        guard let http = response as? HTTPURLResponse else {
            failure = URLError(.badServerResponse); completionHandler(.cancel); return
        }
        guard (200...299).contains(http.statusCode), http.statusCode != 206 else {
            failure = IPTVError.serverError(http.statusCode); completionHandler(.cancel); return
        }
        guard response.expectedContentLength <= Int64(limit) else {
            failure = URLError(.dataLengthExceedsMaximum); completionHandler(.cancel); return
        }
        self.response = http
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard failure == nil else { return }
        guard data.count <= limit - body.count else {
            failure = URLError(.dataLengthExceedsMaximum); dataTask.cancel(); return
        }
        body.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        let continuation = completion
        completion = nil
        self.task = nil
        let cancelled = stopped
        lock.unlock()
        session.finishTasksAndInvalidate()
        defer { body = Data() }
        if cancelled { continuation?.resume(throwing: CancellationError()) }
        else if let failure { continuation?.resume(throwing: failure) }
        else if let error { continuation?.resume(throwing: error) }
        // Content-Length describes the wire bytes. URLSession may have decompressed them.
        else if let response, response.value(forHTTPHeaderField: "Transfer-Encoding") == nil,
                (response.value(forHTTPHeaderField: "Content-Encoding") ?? "identity").lowercased() == "identity",
                response.expectedContentLength >= 0, Int64(body.count) != response.expectedContentLength {
            continuation?.resume(throwing: URLError(.badServerResponse))
        }
        else if let response { continuation?.resume(returning: (body, response)) }
        else { continuation?.resume(throwing: URLError(.badServerResponse)) }
    }
}
