import SwiftUI
import ImageIO
import Foundation
#if os(iOS) || os(tvOS)
import UIKit
#endif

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
    private var status: Int?
    private var missed: ArtworkMisses.Miss?
    /// Why no picture came, once `data` has answered; nil when it was
    /// cancelled, or when it did come.
    var miss: ArtworkMisses.Miss? { lock.lock(); defer { lock.unlock() }; return missed }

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
        status = (response as? HTTPURLResponse)?.statusCode
        accepted = status.map { (200..<300).contains($0) } == true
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
        if !cancelled, !(accepted && error == nil) {
            missed = status.map { (400..<500).contains($0) && $0 != 408 && $0 != 429 ? .refused : .failed } ?? .unreachable
        }
        lock.unlock()
        let result = accepted && !cancelled && error == nil ? body : nil
        body = Data()
        continuation?.resume(returning: result)
    }
}

enum ArtworkLoader {
    private static let connections = 6
    private static let gate = ArtworkGate(limit: connections)
    private static let flights = ArtworkFlights()
    /// Several screens of sleeves. At 32 MB it held 46 of them, two screens
    /// of a television: going back up a list asked the network for pictures
    /// shown a moment before, and showed their placeholders meanwhile (3/12).
    /// The system empties it when memory runs short.
    static let cache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        #if os(iOS)
        cache.countLimit = 400
        cache.totalCostLimit = 72 * 1024 * 1024
        #else
        cache.countLimit = 800
        cache.totalCostLimit = 144 * 1024 * 1024
        #endif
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
        configuration.httpMaximumConnectionsPerHost = connections
        configuration.timeoutIntervalForRequest = 12
        configuration.timeoutIntervalForResource = 20
        return URLSession(configuration: configuration)
    }()

    /// What did not come lately, and is not asked for at each passage.
    static let misses = ArtworkMisses()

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
        guard !misses.holds(url), await gate.acquire() else { return nil }
        let result = await transfer(url)
        await gate.release()
        return result
    }

    /// The bytes of `url`, and what is learnt of an address that has none.
    private static func transfer(_ url: URL) async -> Data? {
        // Those that waited behind a server without an answer wait no more.
        guard !misses.holds(url) else { return nil }
        let transfer = ArtworkTransfer()
        let data = await transfer.data(from: url, using: session)
        if data != nil { misses.answered(url) } else if let miss = transfer.miss { misses.record(miss, for: url) }
        return data
    }

    /// Loads these pictures in memory, in this order, on half of the
    /// connections: those of what shows keep the other half.
    static func prepare(_ urls: [URL]) async {
        await withTaskGroup(of: Void.self) { group in
            var remaining = urls.makeIterator()
            func next() -> URL? {
                while let url = remaining.next() { if cached(url) == nil, !misses.holds(url) { return url } }
                return nil
            }
            for _ in 0..<(connections / 2) {
                guard let url = next() else { break }
                group.addTask { _ = await load(url) }
            }
            while await group.next() != nil {
                guard !Task.isCancelled, let url = next() else { continue }
                group.addTask { _ = await load(url) }
            }
        }
    }

    static func load(_ url: URL, wallpaper: Bool = false, caseHD: Bool = false) async -> FluxBitmap? {
        if let image = cached(url, wallpaper: wallpaper, caseHD: caseHD) { return image }
        guard !misses.holds(url) else { return nil }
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
        guard let data = await transfer(url), !Task.isCancelled else { return nil }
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
            #if os(iOS) || os(tvOS)
            // In the form the screen draws, made here: it was otherwise made
            // on the thread that moves the selection, as the row arrived.
            return FluxBitmap(UIImage(cgImage: thumb).preparingForDisplay()?.cgImage ?? thumb)
            #else
            return FluxBitmap(thumb)
            #endif
        }
        let result = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
        guard !Task.isCancelled else { return nil }
        // An answer that is no picture.
        guard let result else { misses.record(.failed, for: url); return nil }
        (caseHD ? caseCache : wallpaper ? wallpaperCache : cache).setObject(result, forKey: url.absoluteString as NSString, cost: result.image.bytesPerRow * result.image.height)
        return result
    }
}

/// The pictures of the rows that a move may bring next, loaded while the
/// selection rests: a row that arrives shows its pictures with it. The last
/// row to come on the screen says where the list is going, and what an
/// earlier one had asked for is let go.
@MainActor enum ArtworkAhead {
    private static var work: Task<Void, Never>?

    /// The list is left: a stream that opens has the network to itself.
    static func stop() { work?.cancel(); work = nil }

    static func prepare(_ urls: [URL]) {
        work?.cancel()
        work = Task {
            // The pictures of the rows that show go first, and nothing is
            // asked for while a list is running past.
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled else { return }
            await ArtworkLoader.prepare(urls)
        }
    }
}

struct ArtworkView<Placeholder: View>: View {
    let url: URL?
    let fit: Bool
    let placeholder: Placeholder
    @Environment(\.fluxArtwork) private var artworkEnabled
    @State private var held = Held()
    /// One more for each picture that came in.
    @State private var arrivals = 0

    /// The picture shown, and its address: kept while the view lives,
    /// whatever the cache lets go.
    private final class Held {
        var url: URL?
        var bitmap: FluxBitmap?
    }

    init(url: URL?, fit: Bool, @ViewBuilder placeholder: () -> Placeholder) {
        self.url = url
        self.fit = fit
        self.placeholder = placeholder()
    }

    /// A picture already in memory shows with the row it is on, not after its
    /// placeholder.
    private var bitmap: FluxBitmap? {
        _ = arrivals
        guard artworkEnabled, let url else { return nil }
        if held.url == url, let bitmap = held.bitmap { return bitmap }
        guard let cached = ArtworkLoader.cached(url) else { return nil }
        held.url = url
        held.bitmap = cached
        return cached
    }

    var body: some View {
        Group {
            if let bitmap {
                Image(decorative: bitmap.image, scale: 1, orientation: .up)
                    .resizable().aspectRatio(contentMode: fit ? .fit : .fill)
            } else { placeholder }
        }
        .task(id: artworkEnabled ? url : nil) {
            guard artworkEnabled, let url else {
                held.url = nil
                held.bitmap = nil
                return
            }
            guard held.url != url || held.bitmap == nil else { return }
            guard let loaded = await ArtworkLoader.load(url), !Task.isCancelled else { return }
            held.url = url
            held.bitmap = loaded
            arrivals += 1
        }
    }
}
