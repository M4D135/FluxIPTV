import Foundation
import Darwin

/// One HTTP body feeds both the live decoder and delayed readers. Bytes and
/// indexes are session-local and disappear when the channel is closed.
final class LiveTransportBuffer: NSObject, URLSessionDataDelegate, @unchecked Sendable {
    private struct AccessPoint {
        let seconds: Double
        let offset: Int64
        let tables: Data
    }

    private let condition = NSCondition()
    private let capacity: Int
    private let storage: Storage
    private var written: Int64 = 0
    private var oldestOffset: Int64 = 0
    private let retention: Double
    /// Seconds of the channel held before its first reader is served. VLC
    /// keeps almost nothing ahead of a stream it is handed (its network
    /// cache is for the addresses it opens itself): every hole of the
    /// network froze the picture (David, 13/12: « ça fige accroche »).
    private let cushion: Double
    private var firstArrival: TimeInterval?
    private var points: ArraySlice<AccessPoint> = []
    private var tail = Data()
    private var pmtPID = -1, videoPID = -1, pcrPID = -1
    private var tables = Data(), pat = Data()
    private var lastPCR: Int64?
    private var seconds = 0.0
    private var ended = false
    private var refused: Int?
    private var programmeSince: TimeInterval?
    private var lastArrival: TimeInterval = 0
    private var videoPackets = 0
    private var network: URLSession?

    /// What the connection has given so far: what the opening of a channel
    /// waits on, and what it tells its viewer when nothing comes.
    struct Arrival {
        var bytes: Int64 = 0
        /// Its server answered with this HTTP status instead of a stream.
        var refused: Int?
        var ended = false
        /// The tables of a transport stream have been read in it.
        var programme = false
        /// The tables name a video.
        var namesVideo = false
        /// A transport stream that has run for a while without any video in
        /// it. Its own clock does not tell: it often travels with the video.
        var pictureless = false
    }
    var arrival: Arrival {
        condition.lock(); defer { condition.unlock() }
        let now = ProcessInfo.processInfo.systemUptime
        let runs = programmeSince.map { now - $0 >= 4 && now - lastArrival < 3 } ?? false
        return Arrival(bytes: written, refused: refused, ended: ended, programme: programmeSince != nil,
                       namesVideo: videoPID >= 0, pictureless: runs && videoPackets == 0)
    }

    init(capacity: Int = Int.max, retention: Double = 900, cushion: Double = 0) {
        self.capacity = max(188 * 8, capacity)
        storage = Storage(capacity: self.capacity)
        self.retention = retention
        self.cushion = max(0, cushion)
        super.init()
    }

    func start(_ url: URL) {
        let config = URLSessionConfiguration.ephemeral
        config.urlCache = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        let session = URLSession(configuration: config, delegate: self, delegateQueue: nil)
        network = session
        session.dataTask(with: url).resume()
    }

    func stop() {
        condition.lock()
        ended = true
        storage.close()
        tail = Data()
        points.removeAll()
        condition.broadcast()
        condition.unlock()
        network?.invalidateAndCancel()
        network = nil
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        let status = (response as? HTTPURLResponse)?.statusCode ?? 200
        let accepted = (200...299).contains(status)
        if !accepted {
            condition.lock(); refused = status; condition.unlock()
        }
        completionHandler(accepted ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        append(data)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        condition.lock()
        ended = true
        condition.broadcast()
        condition.unlock()
    }

    var available: ClosedRange<Double>? {
        condition.lock(); defer { condition.unlock() }
        guard let first = points.first, seconds > first.seconds else { return nil }
        return first.seconds...seconds
    }

    /// How long the first reader still waits, under the lock: the time of the
    /// stream itself when the server sends its start in one go, else the time
    /// since it began to arrive. Nil once the cushion is there.
    private var cushionLeft: TimeInterval? {
        guard cushion > 0, !ended, seconds < cushion else { return nil }
        guard let firstArrival else { return cushion }
        let left = firstArrival + cushion - ProcessInfo.processInfo.systemUptime
        return left > 0 ? left : nil
    }

    func reader(at requested: Double? = nil) -> Reader {
        condition.lock(); defer { condition.unlock() }
        let point = requested.flatMap { target in points.last { $0.seconds <= target } ?? points.first }
        return Reader(owner: self, offset: point?.offset ?? oldestOffset,
                      startTime: point?.seconds ?? 0, prefix: point?.tables ?? Data(), waitsForCushion: requested == nil)
    }

    /// The network delegate is serial. A small suffix bridges packets split
    /// between URLSession callbacks. Even an unusually large callback is indexed in batches.
    func append(_ data: Data) {
        var start = data.startIndex
        while start < data.endIndex {
            let end = min(start + min(capacity, 64 * 1024), data.endIndex)
            let part = data[start..<end]
            condition.lock()
            guard !ended else { condition.unlock(); return }
            let base = written - Int64(tail.count)
            tail.append(part)
            var consumed = 0
            tail.withUnsafeBytes { raw in
                let p = raw.bindMemory(to: UInt8.self)
                while consumed + 188 <= p.count {
                    if p[consumed] == 0x47 && (consumed + 188 >= p.count || p[consumed + 188] == 0x47) {
                        index(p, at: consumed, offset: base + Int64(consumed))
                        consumed += 188
                    } else { consumed += 1 }
                }
            }
            tail = Data(tail.dropFirst(consumed))
            storage.append(part, at: written)
            written += Int64(part.count)
            lastArrival = ProcessInfo.processInfo.systemUptime
            if firstArrival == nil { firstArrival = lastArrival }
            let floor = max(storage.oldestReadable, written - Int64(capacity))
            // Offsets and times increase together. Expiration can remove only
            // a prefix. A packet arriving mid-window needs one comparison.
            let earliest = seconds - retention
            while let first = points.first, first.offset < floor || first.seconds < earliest {
                points.removeFirst()
            }
            // Occasionally release the discarded keys and their PAT/PMT data.
            if points.startIndex >= 256 {
                points = Array(points)[...]
            }
            oldestOffset = floor
            if seconds > retention, let first = points.first { oldestOffset = max(oldestOffset, first.offset) }
            storage.discard(before: oldestOffset)
            condition.broadcast()
            condition.unlock()
            start = end
        }
    }

    /// Only offer positions for which this stream supplied the programme tables
    /// and a random-access video packet. The incoming programme clock provides the time.
    private func index(_ p: UnsafeBufferPointer<UInt8>, at i: Int, offset: Int64) {
        let pid = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
        let control = (p[i+3] >> 4) & 3
        let adaptation = control >= 2 ? Int(p[i+4]) : -1
        guard adaptation <= 183, p[i+1] & 0x80 == 0 else { return }
        let flags: UInt8 = adaptation >= 1 ? p[i+5] : 0
        if pid == videoPID, control & 1 != 0 { videoPackets &+= 1 }
        if pid == pcrPID, adaptation >= 7, flags & 0x10 != 0 {
            let stamp = Int64(p[i+6]) << 25 | Int64(p[i+7]) << 17 | Int64(p[i+8]) << 9 | Int64(p[i+9]) << 1 | Int64(p[i+10] >> 7)
            if let previous = lastPCR {
                let delta = (stamp - previous + (1 << 33)) % (1 << 33)
                if delta < 900_000 { seconds += Double(delta) / 90_000 }
                else { points.removeAll() }
            }
            lastPCR = stamp
        }
        guard control & 1 != 0, p[i+1] & 0x40 != 0 else { return }
        if pid == videoPID, flags & 0x40 != 0, lastPCR != nil, !tables.isEmpty {
            if points.last.map({ seconds - $0.seconds >= 0.25 }) ?? true {
                points.append(AccessPoint(seconds: seconds, offset: offset, tables: tables))
            }
        }
        guard pid == 0 || pid == pmtPID else { return }
        let payload = i + 4 + (adaptation >= 0 ? 1 + adaptation : 0)
        guard payload < i+188 else { return }
        let section = payload + 1 + Int(p[payload])
        guard section + 12 <= i+188 else { return }
        let end = section + 3 + (Int(p[section+1] & 0x0f) << 8 | Int(p[section+2]))
        guard end <= i+188, end >= section+12 else { return }
        let tableEnd = end - 4 // CRC
        if pid == 0, p[section] == 0 {
            var entry = section + 8
            while entry + 4 <= tableEnd {
                if p[entry] != 0 || p[entry+1] != 0 {
                    let next = Int(p[entry+2] & 0x1f) << 8 | Int(p[entry+3])
                    if pmtPID != next { pmtPID = next; videoPID = -1; pcrPID = -1; tables = Data(); points.removeAll() }
                    pat = Data(buffer: UnsafeBufferPointer(rebasing: p[i..<i+188]))
                    break
                }
                entry += 4
            }
        } else if pid == pmtPID, p[section] == 2 {
            if programmeSince == nil { programmeSince = ProcessInfo.processInfo.systemUptime }
            pcrPID = Int(p[section+8] & 0x1f) << 8 | Int(p[section+9])
            var entry = section + 12 + (Int(p[section+10] & 0x0f) << 8 | Int(p[section+11]))
            while entry + 5 <= tableEnd {
                switch p[entry] {
                case 0x01, 0x02, 0x10, 0x1b, 0x24, 0x42:
                    videoPID = Int(p[entry+1] & 0x1f) << 8 | Int(p[entry+2])
                    tables = pat + Data(buffer: UnsafeBufferPointer(rebasing: p[i..<i+188]))
                    return
                default: break
                }
                entry += 5 + (Int(p[entry+3] & 0x0f) << 8 | Int(p[entry+4]))
            }
        }
    }

    /// One anonymous file grows a chunk at a time. Reuse an expired extent
    /// before growing the file; under storage pressure reuse the oldest one.
    /// The RAM tail sustains ordinary live playback if disk writes fail.
    private final class Storage {
        private static let chunkSize: Int64 = 8 * 1024 * 1024
        private static let reserve = 512 * 1024 * 1024
        private static let directory = FileManager.default.temporaryDirectory
        private var tail: Data
        private var end: Int64 = 0
        private var fd: Int32 = -1
        private var chunks: [Int64: Int64] = [:]
        private var freeSlots: [Int64] = []
        private var nextSlot: Int64 = 0
        private var firstChunk: Int64 = 0
        private(set) var closed = false
        var oldestReadable: Int64 {
            fd >= 0 ? min(firstChunk * Self.chunkSize, max(0, end - Int64(tail.count))) : max(0, end - Int64(tail.count))
        }

        init(capacity: Int) {
            tail = Data(count: min(capacity, 32 * 1024 * 1024))
            guard capacity > tail.count else { return }
            var template = Self.directory.appendingPathComponent("flux-live-XXXXXX").path.utf8CString
            fd = template.withUnsafeMutableBufferPointer { path in
                guard let name = path.baseAddress else { return -1 }
                let file = mkstemp(name)
                guard file >= 0 else { return -1 }
                guard unlink(name) == 0 else { Darwin.close(file); return -1 }
                _ = fcntl(file, F_SETFD, FD_CLOEXEC)
                return file
            }
        }

        func close() {
            if fd >= 0 { Darwin.close(fd); fd = -1 }
            tail = Data()
            closed = true
        }
        deinit { close() }

        private func slot(for chunk: Int64) -> Int64? {
            if let slot = chunks[chunk] { return slot }
            if let free = freeSlots.popLast() { chunks[chunk] = free; return free }
            let freeBytes = try? Self.directory.resourceValues(forKeys: [.volumeAvailableCapacityKey]).volumeAvailableCapacity
            if (freeBytes ?? 0) < Self.reserve + Int(Self.chunkSize) {
                guard let slot = chunks.removeValue(forKey: firstChunk) else { return nil }
                firstChunk += 1
                chunks[chunk] = slot
                return slot
            }
            chunks[chunk] = nextSlot
            nextSlot += 1
            return nextSlot - 1
        }

        func append(_ data: Data, at offset: Int64) {
            let size = tail.count
            let at = Int(offset % Int64(size)), first = min(data.count, size - at)
            data.withUnsafeBytes { source in
                guard let bytes = source.baseAddress else { return }
                tail.withUnsafeMutableBytes { destination in
                    guard let dst = destination.baseAddress else { return }
                    dst.advanced(by: at).copyMemory(from: bytes, byteCount: first)
                    if first < data.count { dst.copyMemory(from: bytes.advanced(by: first), byteCount: data.count - first) }
                }
                var copied = 0
                while fd >= 0 && copied < data.count {
                    let position = offset + Int64(copied)
                    let chunk = position / Self.chunkSize, local = position % Self.chunkSize
                    if let slot = slot(for: chunk) {
                        let length = min(data.count - copied, Int(Self.chunkSize - local))
                        let n = pwrite(fd, bytes.advanced(by: copied), length, slot * Self.chunkSize + local)
                        if n > 0 { copied += n; continue }
                        if n < 0 && errno == EINTR { continue }
                    }
                    Darwin.close(fd); fd = -1
                    chunks.removeAll(); freeSlots.removeAll()
                }
            }
            end = offset + Int64(data.count)
        }

        func discard(before offset: Int64) {
            guard fd >= 0 else { return }
            let kept = offset / Self.chunkSize
            while firstChunk < kept {
                if let slot = chunks.removeValue(forKey: firstChunk) { freeSlots.append(slot) }
                firstChunk += 1
            }
        }

        func read(at offset: Int64, into buffer: UnsafeMutablePointer<UInt8>, count: Int) -> Int {
            let size = tail.count
            if offset >= end - Int64(size) {
                let at = Int(offset % Int64(size)), n = min(count, size - at)
                tail.withUnsafeBytes { bytes in
                    UnsafeMutableRawPointer(buffer).copyMemory(from: bytes.baseAddress!.advanced(by: at), byteCount: n)
                }
                return n
            }
            guard fd >= 0, let slot = chunks[offset / Self.chunkSize] else { return -1 }
            let local = offset % Self.chunkSize
            let length = min(count, Int(Self.chunkSize - local))
            var n: Int
            repeat { n = pread(fd, buffer, length, slot * Self.chunkSize + local) } while n < 0 && errno == EINTR
            return n
        }
    }

    final class Reader: InputStream, @unchecked Sendable {
        let startTime: Double
        private let owner: LiveTransportBuffer
        private var offset: Int64
        private var prefix: Data
        private var state: Stream.Status = .notOpen
        private var waitsForCushion: Bool

        fileprivate init(owner: LiveTransportBuffer, offset: Int64, startTime: Double, prefix: Data, waitsForCushion: Bool) {
            self.waitsForCushion = waitsForCushion
            self.owner = owner; self.offset = offset; self.startTime = startTime; self.prefix = prefix
            super.init(data: Data())
        }

        override var streamStatus: Stream.Status {
            owner.condition.lock(); defer { owner.condition.unlock() }
            return state
        }
        override func open() {
            owner.condition.lock(); defer { owner.condition.unlock() }
            if state == .notOpen { state = .open }
        }
        override func close() {
            owner.condition.lock(); defer { owner.condition.unlock() }
            state = .closed
            owner.condition.broadcast()
        }
        override func setProperty(_ property: Any?, forKey key: Stream.PropertyKey) -> Bool { false }
        override func read(_ buffer: UnsafeMutablePointer<UInt8>, maxLength len: Int) -> Int {
            owner.condition.lock(); defer { owner.condition.unlock() }
            guard state == .open, len > 0 else { return 0 }
            while waitsForCushion, state == .open, let left = owner.cushionLeft {
                _ = owner.condition.wait(until: Date(timeIntervalSinceNow: min(left, 0.25)))
            }
            waitsForCushion = false
            if !prefix.isEmpty {
                let n = min(len, prefix.count)
                prefix.copyBytes(to: buffer, count: n)
                prefix = Data(prefix.dropFirst(n))
                return n
            }
            while offset >= owner.written, !owner.ended, state == .open { owner.condition.wait() }
            guard state == .open, !owner.storage.closed else { return 0 }
            if offset < owner.oldestOffset {
                // Paused beyond retention. Restart at the oldest surviving keyframe.
                guard let first = owner.points.first else { state = .atEnd; return 0 }
                offset = first.offset
                prefix = first.tables
                let n = min(len, prefix.count)
                prefix.copyBytes(to: buffer, count: n)
                prefix = Data(prefix.dropFirst(n))
                return n
            }
            let n = min(len, Int(owner.written - offset))
            guard n > 0 else { state = .atEnd; return 0 }
            let count = owner.storage.read(at: offset, into: buffer, count: n)
            guard count > 0 else { state = .error; return -1 }
            offset += Int64(count)
            return count
        }
    }
}
