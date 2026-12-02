import SwiftUI
import ImageIO
import Foundation

/// RAM-only, bounded thumbnail cache shared by the three Apple targets.
/// Artwork is optional; loading/decoding is never a prerequisite for playback.
final class FluxBitmap: NSObject, @unchecked Sendable {
    let image: CGImage
    init(_ image: CGImage) { self.image = image }
}

/// Episode rows and their detail pane can share one poster. Only cancel the
/// underlying transfer when every view waiting for that bitmap has moved on.
private actor ArtworkFlights {
    private struct Flight {
        let id: UUID
        let worker: Task<Void, Never>
        var waiters: [UUID: CheckedContinuation<FluxBitmap?, Never>]
    }

    private var flights: [String: Flight] = [:]

    func value(for key: String, load: @escaping @Sendable () async -> FluxBitmap?) async -> FluxBitmap? {
        guard !Task.isCancelled else { return nil }
        let id = UUID()
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                if flights[key] != nil {
                    flights[key]?.waiters[id] = continuation
                    return
                }
                let worker = Task {
                    let bitmap = await load()
                    // A cancelled flight may have been replaced while awaiting I/O.
                    guard flights[key]?.id == id, let flight = flights.removeValue(forKey: key) else { return }
                    for waiter in flight.waiters.values { waiter.resume(returning: bitmap) }
                }
                flights[key] = Flight(id: id, worker: worker, waiters: [id: continuation])
            }
        } onCancel: {
            Task { await self.cancel(key: key, id: id) }
        }
    }

    private func cancel(key: String, id: UUID) {
        guard let waiter = flights[key]?.waiters.removeValue(forKey: id) else { return }
        if flights[key]?.waiters.isEmpty == true {
            flights.removeValue(forKey: key)?.worker.cancel()
        }
        waiter.resume(returning: nil)
    }
}

/// Each transfer has its own body and cancellation, while the shared session reuses connections.
final class ArtworkTransfer: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    static let maximumBytes = 8 * 1024 * 1024
    private let lock = NSLock()
    private var stopped = false
    private var task: URLSessionDataTask?
    private var completion: CheckedContinuation<Data?, Never>?
    // Only the session's serial delegate queue touches the response and its body.
    private var accepted = false
    private var body = Data()

    func data(from url: URL, using session: URLSession) async -> Data? {
        await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                lock.lock()
                guard !stopped else { lock.unlock(); continuation.resume(returning: nil); return }
                let request = session.dataTask(with: url)
                request.delegate = self
                completion = continuation
                task = request
                lock.unlock()
                request.resume()
            }
        } onCancel: {
            self.lock.lock()
            self.stopped = true
            let request = self.task
            self.lock.unlock()
            request?.cancel()
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        accepted = (response as? HTTPURLResponse).map { (200..<300).contains($0.statusCode) } == true
            && response.expectedContentLength <= Int64(Self.maximumBytes)
        completionHandler(accepted ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard accepted else { return }
        guard data.count <= Self.maximumBytes - body.count else {
            accepted = false
            body = Data()
            dataTask.cancel()
            return
        }
        body.append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        lock.lock()
        let cancelled = stopped
        let continuation = completion
        completion = nil
        self.task = nil
        lock.unlock()
        let result = accepted && !cancelled && error == nil ? body : nil
        body = Data()
        continuation?.resume(returning: result)
    }
}

enum ArtworkLoader {
    private static let gate = ArtworkGate(limit:4)
    private static let flights = ArtworkFlights()
    static let cache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 120
        cache.totalCostLimit = 32 * 1024 * 1024
        return cache
    }()
    static let wallpaperCache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 8
        cache.totalCostLimit = 16 * 1024 * 1024
        return cache
    }()
    static let caseCache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 3
        cache.totalCostLimit = 16 * 1024 * 1024
        return cache
    }()
    static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpMaximumConnectionsPerHost = 4
        configuration.timeoutIntervalForRequest = 12
        configuration.timeoutIntervalForResource = 20
        return URLSession(configuration: configuration)
    }()

    static func cached(_ url: URL, wallpaper: Bool = false, caseHD: Bool = false) -> FluxBitmap? { (caseHD ? caseCache : wallpaper ? wallpaperCache : cache).object(forKey: url.absoluteString as NSString) }

    /// The largest picture already decoded for this address, whatever it
    /// was decoded for: the sleeve of the catalogue, a wallpaper, a fiche.
    static func anyCached(_ url: URL) -> FluxBitmap? {
        let key = url.absoluteString as NSString
        return caseCache.object(forKey: key) ?? wallpaperCache.object(forKey: key) ?? cache.object(forKey: key)
    }

    /// The bytes of a picture of the web, within the connections that the
    /// artwork shares; nothing for an answer that is not a picture's.
    static func bytes(_ url: URL) async -> Data? {
        guard await gate.acquire() else { return nil }
        let result = await ArtworkTransfer().data(from: url, using: session)
        await gate.release()
        return result
    }

    static func load(_ url: URL, wallpaper: Bool = false, caseHD: Bool = false) async -> FluxBitmap? {
        if let image = cached(url, wallpaper: wallpaper, caseHD: caseHD) { return image }
        let key = (caseHD ? "case:" : wallpaper ? "wall:" : "thumb:") + url.absoluteString
        return await flights.value(for: key) {
            guard await gate.acquire() else { return nil }
            let result = await loadWithinBudget(url, wallpaper: wallpaper, caseHD: caseHD)
            await gate.release()
            return result
        }
    }

    private static func loadWithinBudget(_ url:URL,wallpaper:Bool,caseHD:Bool) async -> FluxBitmap? {
        guard !Task.isCancelled else {return nil}
        // Re-check after waiting; another view may have filled the cache.
        if let image = cached(url,wallpaper:wallpaper,caseHD:caseHD) {return image}
        guard let data = await ArtworkTransfer().data(from: url, using: session), !Task.isCancelled else { return nil }
        let worker = Task.detached(priority: .utility) { () -> FluxBitmap? in
            guard !Task.isCancelled else { return nil }
            let sourceOptions = [kCGImageSourceShouldCache as String: false] as CFDictionary
            guard let source = CGImageSourceCreateWithData(data as CFData, sourceOptions) else { return nil }
            let options: [String: Any] = [kCGImageSourceCreateThumbnailFromImageAlways as String: true,
                           kCGImageSourceCreateThumbnailWithTransform as String: true,
                           kCGImageSourceShouldCacheImmediately as String: true,
                           kCGImageSourceThumbnailMaxPixelSize as String: caseHD ? 1536 : wallpaper ? 1024 : 512]
            guard let thumb = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
            guard !Task.isCancelled else { return nil }
            return FluxBitmap(thumb)
        }
        let result = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
        guard !Task.isCancelled, let result else { return nil }
        (caseHD ? caseCache : wallpaper ? wallpaperCache : cache).setObject(result, forKey: url.absoluteString as NSString, cost: result.image.bytesPerRow * result.image.height)
        return result
    }
}

struct ArtworkView<Placeholder: View>: View {
    let url: URL?
    let fit: Bool
    let placeholder: Placeholder
    @Environment(\.fluxArtwork) private var artworkEnabled
    @State private var bitmap: FluxBitmap?
    init(url: URL?, fit: Bool, @ViewBuilder placeholder: () -> Placeholder) {
        self.url = url
        self.fit = fit
        self.placeholder = placeholder()
    }
    var body: some View {
        Group {
            if artworkEnabled, let bitmap {
                Image(decorative: bitmap.image, scale: 1, orientation: .up)
                    .resizable().aspectRatio(contentMode: fit ? .fit : .fill)
            } else { placeholder }
        }
        .task(id: artworkEnabled ? url : nil) {
            guard artworkEnabled, let url else { bitmap = nil; return }
            bitmap = ArtworkLoader.cached(url)
            if bitmap == nil {
                let loaded = await ArtworkLoader.load(url)
                guard !Task.isCancelled else { return }
                bitmap = loaded
            }
        }
    }
}
