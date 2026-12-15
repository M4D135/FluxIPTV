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
              let cache = try? JSONDecoder().decode(Cached.self, from: bytes),
              cache.version == 1, !cache.index.isEmpty else { return nil }
        guard (0...Self.maximumAge).contains(Date().timeIntervalSince(cache.fetched)) else {
            remove(id)
            return nil
        }
        guard cache.language == language, cache.endpointFingerprint == fingerprint(url) else { return nil }
        return cache
    }

    func write(_ index: EPGIndex, id: UUID, url: URL, language: String) {
        // An empty index never stands over the schedule that was written.
        guard !Task.isCancelled, !index.isEmpty else { return }
        let cache = Cached(version: 1, language: language, endpointFingerprint: fingerprint(url), fetched: Date(), index: index)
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
        let bytes = try await ProgrammeGuideDownload().data(from: url, configuration: configuration)
        let index = try XMLTVGuide.parse(bytes, preferredLanguages: preferredLanguages)
        // A valid but empty document must not replace a usable schedule, not even in memory.
        guard !index.isEmpty else { throw EPGError.invalidDocument }
        return index
    }
}

/// Enforce the transfer limit as bytes arrive, including chunked responses and HTTP content decoding.
private final class ProgrammeGuideDownload: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var stopped = false
    private var task: URLSessionDataTask?
    private var completion: CheckedContinuation<Data, Error>?
    // URLSession delivers response/data/completion on its serial delegate queue.
    private var body = Data()
    private var failure: EPGError?

    func data(from url: URL, configuration config: URLSessionConfiguration) async throws -> Data {
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                lock.lock()
                guard !stopped else { lock.unlock(); continuation.resume(throwing: CancellationError()); return }
                config.timeoutIntervalForRequest = 30
                config.timeoutIntervalForResource = 90
                config.urlCache = nil
                config.urlCredentialStorage = nil
                config.httpCookieStorage = nil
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
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            failure = .invalidDocument; completionHandler(.cancel); return
        }
        guard response.expectedContentLength <= Int64(XMLTVGuide.maximumInputBytes) else {
            failure = .limitExceeded; completionHandler(.cancel); return
        }
        completionHandler(.allow)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard failure == nil else { return }
        guard data.count <= XMLTVGuide.maximumInputBytes - body.count else {
            failure = .limitExceeded; dataTask.cancel(); return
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
        if cancelled { continuation?.resume(throwing: CancellationError()) }
        else if let failure { continuation?.resume(throwing: failure) }
        else if error != nil { continuation?.resume(throwing: EPGError.invalidDocument) }
        else { continuation?.resume(returning: body) }
    }
}
