import SwiftUI
import ImageIO
import Foundation
#if os(tvOS)
import UIKit
#endif

/// The thumbnails shared by the three Apple targets: bounded in memory, over
/// those that the device keeps (`ArtworkReserve`).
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
    private let limit: Int

    init(limit: Int = ArtworkTransfer.maximumBytes) {
        self.limit = limit
    }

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

    /// With `since`: its server had nothing newer to give.
    var isUnchanged: Bool { lock.lock(); defer { lock.unlock() }; return answer == 304 }
    var isOK: Bool { lock.lock(); defer { lock.unlock() }; return answer == 200 }
    /// It asks for fewer questions.
    var isBusy: Bool { lock.lock(); defer { lock.unlock() }; return answer == 429 }
    private var answer: Int?

    /// - Parameter since: asks for the picture only if another one stands there since.
    func data(from url: URL, using session: URLSession, since: Date? = nil) async -> Data? {
        await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                lock.lock()
                guard !stopped else { lock.unlock(); continuation.resume(returning: nil); return }
                var asked = URLRequest(url: url)
                if let since { asked.setValue(Self.day(since), forHTTPHeaderField: "If-Modified-Since") }
                let request = session.dataTask(with: asked)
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

    private static func day(_ date: Date) -> String {
        let writer = DateFormatter()
        writer.locale = Locale(identifier: "en_US_POSIX"); writer.timeZone = TimeZone(identifier: "GMT")
        writer.dateFormat = "EEE, dd MMM yyyy HH:mm:ss 'GMT'"
        return writer.string(from: date)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        status = (response as? HTTPURLResponse)?.statusCode
        // We never request a range. A partial body can still decode as an image.
        accepted = status == 200 && response.expectedContentLength <= Int64(limit)
        completionHandler(accepted ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        guard accepted else { return }
        guard data.count <= limit - body.count else {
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
        answer = status
        if !cancelled, !(accepted && error == nil) {
            missed = status.map { $0 == 404 || $0 == 410 ? .gone : (400..<500).contains($0) && $0 != 408 && $0 != 429 ? .refused : .failed } ?? .unreachable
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
    /// What is read from the device waits for nothing of the network: a server
    /// that no longer answers held back the sleeves that were kept.
    private static let readers = ArtworkGate(limit: 3)
    private static let flights = ArtworkFlights()
    /// Several screens of sleeves. At 32 MB it held 46 of them, two screens
    /// of a television: going back up a list asked the network for pictures
    /// shown a moment before, and showed their placeholders meanwhile (3/12).
    /// The system empties it when memory runs short.
    static let cache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 800
        cache.totalCostLimit = 144 * 1024 * 1024
        return cache
    }()
    /// Those that are drawn large: a screen of them, and what comes next.
    static let largeCache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 60
        cache.totalCostLimit = 96 * 1024 * 1024
        return cache
    }()
    /// The logos of the channels, apart: a larger frame would show blurred one
    /// that was decoded for a tile.
    static let logoCache: NSCache<NSString, FluxBitmap> = {
        let cache = NSCache<NSString, FluxBitmap>()
        cache.countLimit = 800
        cache.totalCostLimit = 64 * 1024 * 1024
        return cache
    }()
    /// What a picture is decoded for.
    enum Size: Sendable {
        /// The logo of a channel, on its tile or its row: two hundred points at
        /// the most. A whole row of them comes with each press down a list, and
        /// a television draws each one for the first time as it arrives.
        case logo
        /// A sleeve among others, a face.
        case sleeve
        /// A large sleeve, a wide card.
        case large

        var pixels: Int {
            switch self {
            case .logo: FluxGraphics.device.modest ? 256 : 400
            case .sleeve: 512
            case .large: 1024
            }
        }
        /// The finest that this device shows any use of: a point of the
        /// screen of a modest television is one pixel.
        static var finest: Size { FluxGraphics.device.modest ? .sleeve : .large }
    }
    static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpMaximumConnectionsPerHost = connections
        configuration.timeoutIntervalForRequest = 12
        configuration.timeoutIntervalForResource = 20
        return URLSession(configuration: configuration)
    }()

    /// What did not come lately, and is not asked for at each passage.
    static let misses = ArtworkMisses(file: FluxKept.folder("FluxCatalogues").appendingPathComponent("images-absentes"))

    /// What the device keeps of them, from one launch to the next.
    static let reserve = ArtworkReserve(directory: FluxKept.folder("FluxJaquettes"),
                                        megabytes: ArtworkReserve.room(UserDefaults.standard.object(forKey: ArtworkReserve.roomKey)),
                                        old: { renew($0, since: $1) })
    private static let renewals = ArtworkGate(limit: 1)
    /// When they may be: a video has the device and the network to itself, and
    /// a server that asks for fewer questions, or that does not answer, is
    /// left alone for an hour. A picture that waits is told again the next day.
    private final class RenewalRest: @unchecked Sendable {
        private let lock = NSLock()
        private var playing = false, until = Date.distantPast
        var isOver: Bool { lock.lock(); defer { lock.unlock() }; return !playing && Date() >= until }
        func plays(_ open: Bool) { lock.lock(); playing = open; lock.unlock() }
        func begin() { lock.lock(); until = Date().addingTimeInterval(3_600); lock.unlock() }
    }
    private static let renewalRest = RenewalRest()
    static func videoIsOpen(_ open: Bool) { renewalRest.plays(open) }
    /// A picture kept for two months is asked about again, behind everything
    /// else: its server says in two words that it is still the one, or gives
    /// the one that stands there now, which shows the next time.
    private static func renew(_ url: URL, since: Date) {
        #if !FLUX_CATALOG_UI_TESTING
        guard renewalRest.isOver else { return }
        Task.detached(priority: .background) {
            guard await renewals.acquire() else { return }
            if renewalRest.isOver {
                let transfer = ArtworkTransfer(), data = await transfer.data(from: url, using: quietSession, since: since)
                if transfer.isUnchanged { reserve.confirm(url, since: since) }
                else if transfer.isBusy || transfer.miss == .unreachable { renewalRest.begin() }
                else if let data, isPicture(data),
                        let made = copy(of: data, pixels: max(reserve.grains(of: url).map(\.rawValue).max() ?? 0, Size.sleeve.pixels)),
                        reserve.renew(url, with: made.data, grain: made.grain) {
                    for size in [Size.logo, .sleeve, .large] { cache(of: size).removeObject(forKey: url.absoluteString as NSString) }
                    SelectionBackdropComposer.cache.removeAllObjects()
                }
            }
            await renewals.release()
        }
        #endif
    }
    // ImageIO can identify even the first few bytes of a truncated file.
    // Accept trailing data but never replace a kept picture without its end.
    private static let jpegEnd = Data([0xff, 0xd9])
    private static let pngEnd = Data([0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82])
    // An EXIF preview may have its own JPEG end before the main scan starts.
    private static func jpegScan(_ data: Data) -> Int? {
        data.withUnsafeBytes { (bytes: UnsafeRawBufferPointer) -> Int? in
            var offset = 2
            while offset < bytes.count, bytes[offset] == 0xff {
                repeat { offset += 1 } while offset < bytes.count && bytes[offset] == 0xff
                guard offset < bytes.count else { return nil }
                let marker = bytes[offset]
                offset += 1
                if marker == 0x01 { continue }
                guard marker != 0xd9, offset + 2 <= bytes.count else { return nil }
                let length = Int(bytes[offset]) * 256 + Int(bytes[offset + 1])
                guard length >= 2, length <= bytes.count - offset else { return nil }
                offset += length
                if marker == 0xda { return data.startIndex + offset }
            }
            return nil
        }
    }

    private static func hasEnding(_ data: Data) -> Bool {
        if data.starts(with: [0xff, 0xd8]) {
            guard let start = jpegScan(data) else { return false }
            return data.range(of: jpegEnd, options: .backwards, in: start..<data.endIndex) != nil
        }
        if data.starts(with: [0x89, 0x50, 0x4e, 0x47]) { return data.range(of: pngEnd, options: .backwards) != nil }
        return true
    }

    private static func isPicture(_ data: Data) -> Bool {
        guard hasEnding(data),
              let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache as String: false] as CFDictionary) else { return false }
        return CGImageSourceGetType(source) != nil && CGImageSourceGetCount(source) > 0
    }
    #if FLUX_CATALOG_UI_TESTING
    /// The provider of a check, which answers from inside it.
    nonisolated(unsafe) static var fixtureProtocols: [AnyClass] = []
    #endif
    /// What is kept ahead of the screen: never over a connection that is
    /// counted, and behind everything else.
    static let quietSession: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil
        configuration.httpMaximumConnectionsPerHost = 2
        configuration.timeoutIntervalForRequest = 15
        configuration.timeoutIntervalForResource = 40
        configuration.allowsExpensiveNetworkAccess = false
        configuration.allowsConstrainedNetworkAccess = false
        configuration.networkServiceType = .background
        #if FLUX_CATALOG_UI_TESTING
        configuration.protocolClasses = fixtureProtocols + (configuration.protocolClasses ?? [])
        #endif
        return URLSession(configuration: configuration)
    }()

    private static func cache(of size: Size) -> NSCache<NSString, FluxBitmap> {
        switch size {
        case .logo: logoCache
        case .sleeve: cache
        case .large: largeCache
        }
    }
    static func cached(_ url: URL, size: Size = .sleeve) -> FluxBitmap? { cache(of: size).object(forKey: url.absoluteString as NSString) }

    /// The largest picture already decoded for this address, whatever it was
    /// decoded for: `width` pixels wide at least, or all that there is of it.
    static func anyCached(_ url: URL, width: Int = 0) -> FluxBitmap? {
        for size in [Size.large, .sleeve, .logo] {
            guard let found = cached(url, size: size) else { continue }
            if found.image.width >= width || max(found.image.width, found.image.height) < size.pixels { return found }
        }
        return nil
    }

    /// The bytes of a picture of the web, within the connections that the
    /// artwork shares; nothing for an answer that is not a picture's. `kept`:
    /// the device had them.
    static func bytes(_ url: URL, pixels: Int) async -> (data: Data, kept: Bool)? {
        if let kept = await readKept(url, pixels: pixels, priority: .userInitiated, read: { $0 }) { return (kept, true) }
        guard !Task.isCancelled, !misses.holds(url), await gate.acquire() else { return nil }
        let result = await transfer(url)
        await gate.release()
        return result.map { ($0, false) }
    }

    // A slow disk must not keep an unbounded line of downloads and bitmaps
    // alive after their tiles have gone. Only the optional disk copy can skip.
    private final class PendingCopies: @unchecked Sendable {
        let queue = DispatchQueue(label: "flux.artwork.copies", qos: .background, autoreleaseFrequency: .workItem)
        private let lock = NSLock()
        private var available = connections * ArtworkTransfer.maximumBytes

        func submit(cost: Int, write: @escaping @Sendable () -> Void) {
            lock.lock()
            guard cost <= available else { lock.unlock(); return }
            available -= cost
            lock.unlock()
            queue.async {
                write()
                self.lock.lock(); self.available += cost; self.lock.unlock()
            }
        }
    }
    private static let copies = PendingCopies()

    /// Bytes that gave a picture stay on the device, behind everything else.
    /// `drawn`: the copy of that size, where it was already made.
    static func keepDrawn(_ data: Data, for url: URL, pixels: Int, drawn: CGImage? = nil) {
        guard !url.isFileURL, reserve.isOpen else { return }
        let image = data.count > ArtworkReserve.wholeLimit ? drawn : nil
        let cost = max(64 * 1024, data.count) + (image.map { $0.bytesPerRow * $0.height } ?? 0)
        copies.submit(cost: cost) { _ = keep(data, for: url, pixels: pixels, drawn: image) }
    }
    /// Bytes that gave none: cut short as they were written, or no picture.
    static func undrawable(_ url: URL, kept: Bool) {
        if kept { reserve.remove(url) } else { misses.record(.failed, for: url) }
    }

    /// The bytes of `url`, and what is learnt of an address that has none.
    private static func transfer(_ url: URL, quietly: Bool = false) async -> Data? { await answer(url, quietly: quietly).data }
    private static func answer(_ url: URL, quietly: Bool) async -> (data: Data?, busy: Bool) {
        // Those that waited behind a server without an answer wait no more.
        guard !misses.holds(url) else { return (nil, false) }
        let transfer = ArtworkTransfer()
        let data = await transfer.data(from: url, using: quietly ? quietSession : session)
        if let bytes = data, !hasEnding(bytes) {
            if !Task.isCancelled { misses.record(.failed, for: url) }
            return (nil, false)
        }
        if data != nil { misses.answered(url) }
        // A connection that is counted lets nothing be kept ahead: it says
        // nothing of the server, which answers what is on screen.
        else if let miss = transfer.miss, !quietly || miss == .refused || miss == .gone { misses.record(miss, for: url) }
        return (data, transfer.isBusy)
    }

    /// Loads these pictures in memory, in this order, on half of the
    /// connections: those of what shows keep the other half.
    static func prepare(_ urls: [URL], size: Size = .sleeve) async {
        await withTaskGroup(of: Void.self) { group in
            var remaining = urls.makeIterator()
            func next() -> URL? {
                while let url = remaining.next() { if cached(url, size: size) == nil, !misses.holds(url) { return url } }
                return nil
            }
            for _ in 0..<(connections / 2) {
                guard let url = next() else { break }
                group.addTask { _ = await load(url, size: size) }
            }
            while await group.next() != nil {
                guard !Task.isCancelled, let url = next() else { continue }
                group.addTask { _ = await load(url, size: size) }
            }
        }
    }

    static func load(_ url: URL, size: Size = .sleeve) async -> FluxBitmap? {
        if let image = cached(url, size: size) { return image }
        guard reserve.isOpen || !misses.holds(url) else { return nil }
        return await flights.value(for: "\(size.pixels):" + url.absoluteString) {
            if let kept = await loadKept(url, size: size) { return kept }
            guard !misses.holds(url), await gate.acquire() else { return nil }
            let result = await loadWithinBudget(url, size: size)
            await gate.release()
            return result
        }
    }

    /// The picture that the device kept of `url`, if it did.
    private static func loadKept(_ url: URL, size: Size) async -> FluxBitmap? {
        let pixels = size.pixels
        guard let result = await readKept(url, pixels: pixels, priority: .utility, read: { decode($0, pixels: pixels) }) else { return nil }
        remember(result, for: url, size: size)
        return result
    }

    // Banners and tiles share the same cancellable disk budget.
    private static func readKept<Value: Sendable>(_ url: URL, pixels: Int, priority: TaskPriority,
                                                  read: @escaping @Sendable (Data) -> Value?) async -> Value? {
        guard reserve.isOpen, await readers.acquire() else { return nil }
        let worker = Task.detached(priority: priority) { () -> Value? in
            guard !Task.isCancelled, let data = reserve.read(url, pixels: pixels) else { return nil }
            guard !Task.isCancelled, hasEnding(data), let value = read(data) else {
                // Cut short as it was written, or no picture at all.
                if !Task.isCancelled { reserve.remove(url) }
                return nil
            }
            return value
        }
        let result = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
        await readers.release()
        return Task.isCancelled ? nil : result
    }

    private static func remember(_ bitmap: FluxBitmap, for url: URL, size: Size) {
        cache(of: size).setObject(bitmap, forKey: url.absoluteString as NSString, cost: bitmap.image.bytesPerRow * bitmap.image.height)
    }

    private static func thumbnail(_ data: Data, pixels: Int) -> CGImage? {
        let sourceOptions = [kCGImageSourceShouldCache as String: false] as CFDictionary
        guard let source = CGImageSourceCreateWithData(data as CFData, sourceOptions) else { return nil }
        let options: [String: Any] = [kCGImageSourceCreateThumbnailFromImageAlways as String: true,
                       kCGImageSourceCreateThumbnailWithTransform as String: true,
                       kCGImageSourceShouldCacheImmediately as String: true,
                       kCGImageSourceThumbnailMaxPixelSize as String: pixels]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }

    private static func decode(_ data: Data, pixels: Int) -> FluxBitmap? {
        guard !Task.isCancelled, let thumb = thumbnail(data, pixels: pixels), !Task.isCancelled else { return nil }
        #if os(tvOS)
        // In the form the screen draws, made here: it was otherwise made
        // on the thread that moves the selection, as the row arrived.
        return FluxBitmap(UIImage(cgImage: thumb).preparingForDisplay()?.cgImage ?? thumb)
        #else
        return FluxBitmap(thumb)
        #endif
    }

    /// Keeps on the device a picture that came: as it is when it is light,
    /// else a copy of the size it is drawn at. `drawn`: that copy, where it
    /// was already made.
    private static func keep(_ data: Data, for url: URL, pixels: Int, drawn: CGImage? = nil) -> Bool {
        guard reserve.isOpen, !url.isFileURL, hasEnding(data),
              let made = copy(of: data, pixels: pixels, drawn: drawn) else { return false }
        return reserve.write(made.data, for: url, grain: made.grain)
    }
    private static func copy(of data: Data, pixels: Int, drawn: CGImage? = nil) -> (data: Data, grain: ArtworkReserve.Grain)? {
        if data.count <= ArtworkReserve.wholeLimit { return (data, .whole) }
        guard let image = drawn ?? thumbnail(data, pixels: pixels) else { return nil }
        // A logo keeps its cut out: what surrounds it is not white.
        let opaque = [.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo)
        let copy = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(copy, (opaque ? "public.jpeg" : "public.png") as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(destination, image, [kCGImageDestinationLossyCompressionQuality as String: 0.86] as CFDictionary)
        guard CGImageDestinationFinalize(destination) else { return nil }
        return (copy as Data, .copy(for: pixels))
    }

    /// What came of a picture kept ahead: the device has it, its server has
    /// none, asks for fewer questions, or said nothing of use.
    enum Ahead: Sendable { case kept, absent, busy, silent }

    /// Keeps the picture of `url` on the device without showing it, behind
    /// everything that is on screen. Nothing is drawn of it.
    static func keepAhead(_ url: URL, pixels: Int = 512) async -> Ahead {
        if reserve.holds(url, pixels: pixels) { return .kept }
        guard reserve.isOpen, !Task.isCancelled else { return .silent }
        let said = await answer(url, quietly: true)
        guard let data = said.data, !Task.isCancelled else { return said.busy ? .busy : misses.isGone(url) ? .absent : .silent }
        return await Task.detached(priority: .background) {
            // An answer that is no picture.
            guard isPicture(data) else { misses.record(.failed, for: url); return .silent }
            return keep(data, for: url, pixels: pixels) ? .kept : .silent
        }.value
    }

    private static func loadWithinBudget(_ url: URL, size: Size) async -> FluxBitmap? {
        guard !Task.isCancelled else { return nil }
        // Re-check after waiting; another view may have filled the cache.
        if let image = cached(url, size: size) { return image }
        guard let data = await transfer(url), !Task.isCancelled else { return nil }
        let pixels = size.pixels
        let worker = Task.detached(priority: .utility) { decode(data, pixels: pixels) }
        let result = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
        guard !Task.isCancelled else { return nil }
        // An answer that is no picture.
        guard let result else { misses.record(.failed, for: url); return nil }
        remember(result, for: url, size: size)
        // It shows first, and is kept after: a logo at the size of a sleeve, which
        // serves every frame it may be drawn in.
        keepDrawn(data, for: url, pixels: max(Size.sleeve.pixels, pixels), drawn: size == .logo ? nil : result.image)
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

    static func prepare(size: ArtworkLoader.Size, pictures: @escaping @Sendable () -> [URL]) {
        work?.cancel()
        work = Task.detached(priority: .utility) {
            // The pictures of the rows that show go first, and nothing is
            // asked for while a list is running past.
            try? await Task.sleep(for: .milliseconds(180))
            guard !Task.isCancelled else { return }
            let urls = pictures()
            guard !Task.isCancelled else { return }
            await ArtworkLoader.prepare(urls, size: size)
        }
    }
}

struct ArtworkView<Placeholder: View>: View {
    let url: URL?
    let fit: Bool
    let size: ArtworkLoader.Size
    let placeholder: Placeholder
    @Environment(\.fluxArtwork) private var artworkEnabled
    @State private var held = Held()
    /// One more for each picture that came in.
    @State private var arrivals = 0

    private struct Request: Equatable {
        let url: URL
        let size: ArtworkLoader.Size
    }
    private var request: Request? { artworkEnabled ? url.map { Request(url: $0, size: size) } : nil }

    /// Keep a visible picture across cache evictions, not across lazy row reuse.
    private final class Held {
        var request: Request?
        var bitmap: FluxBitmap?

        func clear() {
            request = nil
            bitmap = nil
        }
    }

    init(url: URL?, fit: Bool, size: ArtworkLoader.Size = .sleeve, @ViewBuilder placeholder: () -> Placeholder) {
        self.url = url
        self.fit = fit
        self.size = size
        self.placeholder = placeholder()
    }

    /// A picture already in memory shows with the row it is on, not after its
    /// placeholder.
    private var bitmap: FluxBitmap? {
        _ = arrivals
        guard let request else { return nil }
        if held.request == request, let bitmap = held.bitmap { return bitmap }
        // Decoded for another size, it shows until the one asked for comes:
        // a change of look in the catalogue shows no empty sleeve.
        guard let cached = ArtworkLoader.cached(request.url, size: size) else { return ArtworkLoader.anyCached(request.url) }
        held.request = request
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
        .task(id: request) {
            guard !Task.isCancelled else { return }
            guard let request else { held.clear(); return }
            guard held.request != request || held.bitmap == nil else { return }
            held.clear()
            guard let loaded = await ArtworkLoader.load(request.url, size: size), !Task.isCancelled else { return }
            held.request = request
            held.bitmap = loaded
            arrivals += 1
        }
        .onDisappear { held.clear() }
    }
}
