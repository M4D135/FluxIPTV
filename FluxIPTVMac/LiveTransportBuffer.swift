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
    /// Where the last picture begins, and what had been received until then.
    private struct Picture {
        let offset: Int64, time: Int64
        let seconds: Double, clock: Int64?
        let counters: [UInt8]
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
    // Expiration must also work on streams with no random access markers or PCR.
    private var checkpoints: ArraySlice<(seconds: Double, arrival: TimeInterval, end: Int64)> = []
    /// The packet being received: the readers are only given whole ones, and
    /// another connection can take over from the last of them.
    private var tail = Data()
    private var tables = TransportTables()
    private var lastPCR: Int64?
    private var lastPicture: Picture?
    private var heldSince: TimeInterval?
    /// The counter of the last packet of each PID, and what is added to those
    /// of this connection: they go on from one to the next. A jump in them
    /// makes a decoder wait for its next whole picture.
    private var counters = [UInt8](repeating: LiveTransportBuffer.unknown, count: 0x2000)
    private var shifts = [UInt8](repeating: 0, count: 0x2000)
    private var renumbers = false
    private static let unknown: UInt8 = 0xff
    /// The last packets as they came.
    private var signature = Data()
    private var seconds = 0.0
    private var ended = false
    private var refused: Int?
    private var programmeSince: TimeInterval?
    private var lastArrival: TimeInterval = 0
    private var videoPackets = 0
    private var network: URLSession?

    /// How long a channel that stops coming is asked for again before its
    /// readers are told that it ended. Zero: never.
    private let patience: TimeInterval
    private var address: URL?
    private var connection: URLSessionDataTask?
    /// The current connection has given something.
    private var heard = false
    /// The seam with the connection before, until it is made, and whether this
    /// connection already gives its own packets.
    private var splice: LiveSplice?
    private var parted = false
    private var watch: DispatchSourceTimer?
    /// Counted by the watch, which sleeps when the application does: the time
    /// since the channel last grew, and since the connection last spoke.
    private var dry: TimeInterval = 0, silent: TimeInterval = 0
    /// Requests since the channel last went on, and bodies that ended on what
    /// was already there.
    private var tries = 0, repeats = 0
    private var secondsAtCut = 0.0, writtenAtCut: Int64 = 0
    /// Connections left for their silence, and the time since the last one: a
    /// server that sends its channel by whole segments is always silent.
    private var silences = 0, calm: TimeInterval = 0
    /// Up to where the last reader has been given the channel.
    private var readOffset: Int64 = 0
    /// What its decoder has shown by now, at the pace of the channel: it takes
    /// all there is at once, and keeps the reserve to itself.
    private var shown: Double?
    private var joins = 0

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
        /// Times the channel was taken up again without its decoder noticing.
        var joins = 0
    }
    var arrival: Arrival {
        condition.lock(); defer { condition.unlock() }
        let now = ProcessInfo.processInfo.systemUptime
        let runs = programmeSince.map { now - $0 >= 4 && now - lastArrival < 3 } ?? false
        return Arrival(bytes: written, refused: refused, ended: ended, programme: programmeSince != nil,
                       namesVideo: tables.videoPID >= 0, pictureless: runs && videoPackets == 0,
                       joins: joins)
    }

    init(capacity: Int = Int.max, retention: Double = 900, cushion: Double = 0, patience: TimeInterval = 0) {
        self.capacity = max(188 * 8, capacity)
        storage = Storage(capacity: self.capacity)
        self.retention = retention
        self.cushion = max(0, cushion)
        self.patience = max(0, patience)
        super.init()
    }

    func start(_ url: URL) {
        let config = URLSessionConfiguration.ephemeral
        config.urlCache = nil
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        let session = URLSession(configuration: config, delegate: self, delegateQueue: nil)
        condition.lock()
        network = session
        address = url
        if patience > 0 {
            let timer = DispatchSource.makeTimerSource(queue: .global(qos: .userInitiated))
            timer.schedule(deadline: .now() + Self.beat, repeating: Self.beat, leeway: .milliseconds(50))
            timer.setEventHandler { [weak self] in self?.watchConnection() }
            watch = timer
            timer.resume()
        }
        condition.unlock()
        connect()
    }

    /// Asks for the channel, for the first time or again.
    private func connect() {
        condition.lock()
        guard !ended, connection == nil, let network, let address else { condition.unlock(); return }
        let task = network.dataTask(with: address)
        connection = task
        heard = false
        silent = 0
        condition.unlock()
        task.resume()
    }

    func stop() {
        condition.lock()
        finish()
        storage.close()
        tail = Data()
        points.removeAll()
        checkpoints.removeAll()
        let closing = network
        network = nil
        condition.unlock()
        closing?.invalidateAndCancel()
    }

    /// Nothing more will come, under the lock.
    private func finish() {
        ended = true
        connection = nil
        splice = nil
        watch?.cancel()
        watch = nil
        condition.broadcast()
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        let status = (response as? HTTPURLResponse)?.statusCode ?? 200
        let accepted = (200...299).contains(status)
        condition.lock()
        let current = dataTask === connection
        if current, !accepted, written == 0 { refused = status }
        condition.unlock()
        completionHandler(current && accepted ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        condition.lock()
        guard dataTask === connection, !ended else { condition.unlock(); return }
        heard = true
        silent = 0
        let replaces = lastPicture.map { readOffset <= $0.offset } ?? false
        guard let step = splice?.receive(data, at: ProcessInfo.processInfo.systemUptime, replaces: replaces) else {
            condition.unlock()
            append(data)
            return
        }
        switch step {
        case .joined, .again, .whole: splice = nil; joins += 1
        // Its readers are told the end: a new decoder opens the channel.
        case .rearranged: finish()
        case .waits, .passes, .foreign: break
        }
        switch step {
        case .again, .passes, .whole:
            // Received in part, the last picture would stay damaged on screen.
            if replaces { dropLastPicture() }
            if !parted { shifts = [UInt8](repeating: Self.unknown, count: shifts.count) }
            parted = true
            renumbers = true
        case .waits, .joined, .foreign, .rearranged: break
        }
        condition.unlock()
        switch step {
        case .joined(let bytes), .again(let bytes), .passes(let bytes), .whole(let bytes): append(bytes)
        case .foreign, .rearranged: dataTask.cancel()
        case .waits: break
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        condition.lock()
        guard task === connection else { condition.unlock(); return }
        connection = nil
        let delay = takeUpAgain(atItsEnd: error == nil && heard)
        if delay == nil { finish() }
        condition.unlock()
        guard let delay else { return }
        DispatchQueue.global(qos: .userInitiated).asyncAfter(deadline: .now() + delay) { [weak self] in self?.connect() }
    }

    // MARK: A channel that stops coming

    private static let beat: TimeInterval = 0.5
    /// A connection that has not answered yet is given this long.
    private static let answer: TimeInterval = 8
    /// One that falls silent is left when the decoder is about to have shown
    /// everything, and no sooner: after a hole of the network, all that was
    /// on its way comes at once, where another connection would have lost it.
    /// 4.5 seconds made both worse at the bench, holes of five seconds and
    /// connections that had died.
    private static let silence: TimeInterval = 3, idle: TimeInterval = 12
    private static let lastMoment = 0.75

    /// Prepares the next connection, under the lock: when it is asked for, or
    /// nil when the channel is over. Only a channel that was received is.
    private func takeUpAgain(atItsEnd: Bool) -> TimeInterval? {
        guard !ended, patience > 0, dry < patience, programmeSince != nil else { return nil }
        let wentOn = lastPCR == nil ? written - writtenAtCut > 1 << 20 : seconds - secondsAtCut > 2
        if wentOn { tries = 0; repeats = 0 } else if atItsEnd { repeats += 1 }
        secondsAtCut = seconds
        writtenAtCut = written
        tail = Data()
        // Cut again before a whole picture came: one is still needed.
        let missing = splice != nil && parted
        parted = false
        // A short loop, sent from its start to each connection, is all known.
        splice = repeats > 1 ? LiveSplice(tables: tables)
            : LiveSplice(end: missing ? Data() : signature, clock: lastPCR, picture: missing ? nil : lastPicture?.time, tables: tables)
        defer { tries += 1 }
        return [0, 0.4, 0.8, 1.5, 2.5][min(tries, 4)]
    }

    /// What was received since the last picture began goes. No reader has
    /// reached it.
    private func dropLastPicture() {
        guard let picture = lastPicture else { return }
        written = picture.offset
        seconds = picture.seconds
        lastPCR = picture.clock
        counters = picture.counters
        while let last = points.last, last.offset >= picture.offset { points.removeLast() }
        while let last = checkpoints.last, last.end > written { checkpoints.removeLast() }
        lastPicture = nil
    }

    private func watchConnection() {
        condition.lock()
        guard !ended, programmeSince != nil else { condition.unlock(); return }
        dry += Self.beat
        silent += Self.beat
        calm += Self.beat
        if calm >= 60 { silences = 0 }
        if let shown { self.shown = min(seconds, shown + Self.beat) }
        var left: URLSessionDataTask?
        if dry >= patience {
            left = connection
            finish()
        } else if let connection {
            let limit = !heard ? Self.answer : reserve < Self.lastMoment ? Self.silence * Double(1 << min(silences, 2)) : Self.idle
            if silent >= limit { silences += 1; calm = 0; left = connection }
        }
        condition.unlock()
        left?.cancel()
    }

    /// The seconds that the decoder still has to show, or that its reader has
    /// yet to give it when it plays behind the live picture.
    private var reserve: Double {
        guard seconds > 1, written > 0 else { return 0 }
        return max(seconds - (shown ?? 0), Double(written - readOffset) * seconds / Double(written))
    }

    /// The video its tables name, once they have been read.
    var codec: TransportTables.Codec? {
        condition.lock(); defer { condition.unlock() }
        return programmeSince != nil && tables.videoPID >= 0 ? tables.codec : nil
    }

    /// The same, for Réglages › Diagnostic.
    var ahead: Double { condition.lock(); defer { condition.unlock() }; return reserve }

    /// Up to where the readers are served. The last picture is held until it
    /// is whole: cut in its middle, it can still be taken again from its start
    /// on another connection.
    private var readable: Int64 {
        guard !ended, patience > 0, lastPCR != nil, let picture = lastPicture, seconds - picture.seconds < 0.25 else { return written }
        return picture.offset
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
            let end = min(start + min(capacity - 188, 64 * 1024), data.endIndex)
            condition.lock()
            guard !ended else { condition.unlock(); return }
            dry = 0
            let base = written
            let heldOffset = lastPicture?.offset
            tail.append(data[start..<end])
            start = end
            var consumed = 0
            // Only a splice can change the bytes used to match the next connection.
            let raw = renumbers ? Data(tail.suffix(LiveSplice.signature + 188)) : nil
            tail.withUnsafeMutableBytes { raw in
                let p = raw.bindMemory(to: UInt8.self)
                while consumed + 188 <= p.count {
                    if p[consumed] == 0x47 && (consumed + 188 >= p.count || p[consumed + 188] == 0x47) {
                        if patience > 0 { number(p, at: consumed) }
                        index(UnsafeBufferPointer(p), at: consumed, offset: base + Int64(consumed))
                        consumed += 188
                    } else { consumed += 1 }
                }
            }
            guard consumed > 0 else { condition.unlock(); continue }
            if patience > 0 {
                let packets = (raw ?? tail).dropLast(tail.count - consumed)
                if consumed >= LiveSplice.signature {
                    signature = Data(packets.suffix(LiveSplice.signature))
                } else {
                    signature = Data(signature.suffix(LiveSplice.signature - consumed))
                    signature.append(packets)
                }
            }
            storage.append(tail.prefix(consumed), at: written)
            tail = Data(tail.dropFirst(consumed))
            written += Int64(consumed)
            lastArrival = ProcessInfo.processInfo.systemUptime
            if firstArrival == nil { firstArrival = lastArrival }
            let floor = max(storage.oldestReadable, written - Int64(capacity), expiredOffset())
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
            oldestOffset = max(oldestOffset, floor)
            if seconds > retention, let first = points.first { oldestOffset = max(oldestOffset, first.offset) }
            // Some streams keep sending packets but lose both PCR and picture
            // timestamps. Never hold or rewind a stale picture indefinitely.
            if let picture = lastPicture {
                if picture.offset != heldOffset { heldSince = lastArrival }
                if picture.offset < oldestOffset || written - picture.offset > 4 * 1024 * 1024
                    || lastArrival - (heldSince ?? lastArrival) > 1 {
                    lastPicture = nil
                }
            }
            storage.discard(before: oldestOffset)
            condition.broadcast()
            condition.unlock()
        }
    }

    /// One end offset per second, even for audio-only channels. Keep a
    /// partial second rather than discard bytes still inside the window.
    private func expiredOffset() -> Int64 {
        guard retention.isFinite else { return oldestOffset }
        if checkpoints.last.map({ seconds - $0.seconds >= 1 || lastArrival - $0.arrival >= 1 }) ?? true {
            checkpoints.append((seconds, lastArrival, written))
        }
        var expired = oldestOffset
        while let first = checkpoints.first,
              seconds - first.seconds > retention || lastArrival - first.arrival > retention {
            expired = max(expired, first.end)
            checkpoints.removeFirst()
        }
        if checkpoints.startIndex >= 256 { checkpoints = Array(checkpoints)[...] }
        return expired
    }

    private func number(_ p: UnsafeMutableBufferPointer<UInt8>, at i: Int) {
        let pid = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
        guard pid != 0x1fff else { return }
        let own = p[i+3] & 0x0f, last = counters[pid]
        var counter = own
        if p[i+3] & 0x10 == 0 {
            // A packet without a content is not counted.
            if renumbers, last != Self.unknown { counter = last }
        } else {
            if shifts[pid] == Self.unknown { shifts[pid] = last == Self.unknown ? 0 : (last &+ 1 &- own) & 0x0f }
            counter = (own &+ shifts[pid]) & 0x0f
            counters[pid] = counter
        }
        if counter != own { p[i+3] = p[i+3] & 0xf0 | counter }
    }

    /// Only offer positions for which this stream supplied the programme tables
    /// and a random-access video packet. The incoming programme clock provides the time.
    private func index(_ p: UnsafeBufferPointer<UInt8>, at i: Int, offset: Int64) {
        let pid = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
        let control = (p[i+3] >> 4) & 3
        let adaptation = control >= 2 ? Int(p[i+4]) : -1
        guard adaptation <= 183, p[i+1] & 0x80 == 0 else { return }
        let flags: UInt8 = adaptation >= 1 ? p[i+5] : 0
        if pid == tables.videoPID, control & 1 != 0 { videoPackets &+= 1 }
        // A declared discontinuity may precede the next PCR packet.
        if pid == tables.clockPID, flags & 0x80 != 0 {
            points.removeAll()
            lastPicture = nil
            lastPCR = nil
        }
        if pid == tables.clockPID, adaptation >= 7, flags & 0x10 != 0 {
            let stamp = Int64(p[i+6]) << 25 | Int64(p[i+7]) << 17 | Int64(p[i+8]) << 9 | Int64(p[i+9]) << 1 | Int64(p[i+10] >> 7)
            if let previous = lastPCR {
                let lap: Int64 = 1 << 33, delta = (stamp - previous + lap) % lap
                if delta < 900_000 { seconds += Double(delta) / 90_000 }
                // A few seconds sent again are nothing new, and no other channel.
                else if delta < lap - 900_000 { points.removeAll(); lastPicture = nil }
            }
            lastPCR = stamp
        }
        guard control & 1 != 0 else { return }
        let starts = p[i+1] & 0x40 != 0
        let payload = i + 4 + (adaptation >= 0 ? 1 + adaptation : 0)
        if patience > 0, starts, pid == tables.videoPID, let time = TransportTables.pictureTime(p, payload: payload, limit: i + 188) {
            var before = counters
            before[pid] = (before[pid] &- 1) & 0x0f
            lastPicture = Picture(offset: offset, time: time, seconds: seconds, clock: lastPCR, counters: before)
        }
        if starts, pid == tables.videoPID, flags & 0x40 != 0, lastPCR != nil, !tables.packets.isEmpty {
            if points.last.map({ seconds - $0.seconds >= 0.25 }) ?? true {
                points.append(AccessPoint(seconds: seconds, offset: offset, tables: tables.packets))
            }
        }
        guard pid == 0 || pid == tables.tablesPID else { return }
        let programme = tables.tablesPID, video = tables.videoPID, clock = tables.clockPID, codec = tables.codec
        let described = tables.read(p, at: i, pid: pid, payload: payload, starts: starts)
        // A new programme map can reuse the same table PID. Its clock
        // and pictures no longer belong to the previous seek points.
        if tables.tablesPID != programme || tables.videoPID != video || tables.clockPID != clock || tables.codec != codec {
            points.removeAll()
            lastPCR = nil
            lastPicture = nil
            videoPackets = 0
            programmeSince = nil
        }
        if described, programmeSince == nil {
            programmeSince = ProcessInfo.processInfo.systemUptime
        }
    }

    /// What was received lately stays in memory, which serves ordinary live
    /// playback by itself. What leaves it, and may still be gone back to, goes to
    /// one anonymous file, a megabyte at a time: a channel only passed through
    /// writes nothing to the flash memory of the device, nor does one whose
    /// window fits in memory. Until the 0.9.70 every byte was written as it came.
    /// The file grows a chunk at a time. Reuse an expired extent before growing
    /// it; under storage pressure reuse the oldest one.
    private final class Storage {
        private static let chunkSize: Int64 = 8 * 1024 * 1024
        /// What is written in one go; a chunk holds whole blocks.
        private static let block: Int64 = 1024 * 1024
        private static let reserve = 512 * 1024 * 1024
        private static let directory = FileManager.default.temporaryDirectory
        private var tail: Data
        private var end: Int64 = 0
        /// Whether there is more to keep than the memory holds, and a file to keep it.
        private var spills: Bool
        /// What comes before was written, or was too old to be. It only grows.
        private var spilled: Int64 = 0
        /// What comes before is asked for no more.
        private var floor: Int64 = 0
        private var fd: Int32 = -1
        private var chunks: [Int64: Int64] = [:]
        private var freeSlots: [Int64] = []
        private var nextSlot: Int64 = 0
        private var firstChunk: Int64 = 0
        private(set) var closed = false
        private var inMemory: Int64 { max(0, end - Int64(tail.count)) }
        var oldestReadable: Int64 {
            spilled > 0 && spills ? min(max(floor, firstChunk * Self.chunkSize), inMemory) : inMemory
        }

        init(capacity: Int) {
            tail = Data(count: min(capacity, 32 * 1024 * 1024))
            spills = capacity > tail.count
        }

        private func openFile() {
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

        /// Writes the blocks of the memory that `count` more bytes at `offset` would cover.
        private func spill(before covered: Int64) {
            while spills, spilled < covered {
                let start = spilled
                spilled += Self.block
                // Too old already: the window of the channel has left it behind.
                guard spilled > floor else { continue }
                if fd < 0 { openFile() }
                var copied: Int64 = 0
                while fd >= 0, copied < Self.block {
                    let position = start + copied
                    let chunk = position / Self.chunkSize, local = position % Self.chunkSize
                    if let slot = slot(for: chunk) {
                        let n = tail.withUnsafeBytes { bytes -> Int in
                            let at = Int(position % Int64(bytes.count))
                            let length = min(Int(min(Self.block - copied, Self.chunkSize - local)), bytes.count - at)
                            return pwrite(fd, bytes.baseAddress!.advanced(by: at), length, slot * Self.chunkSize + local)
                        }
                        if n > 0 { copied += Int64(n); continue }
                        if n < 0 && errno == EINTR { continue }
                    }
                    Darwin.close(fd); fd = -1
                }
                // Without a file the memory alone serves the channel.
                if fd < 0 { spills = false; chunks.removeAll(); freeSlots.removeAll() }
            }
        }

        func append(_ data: Data, at offset: Int64) {
            let size = tail.count
            spill(before: offset + Int64(data.count - size))
            let at = Int(offset % Int64(size)), first = min(data.count, size - at)
            data.withUnsafeBytes { source in
                guard let bytes = source.baseAddress else { return }
                tail.withUnsafeMutableBytes { destination in
                    guard let dst = destination.baseAddress else { return }
                    dst.advanced(by: at).copyMemory(from: bytes, byteCount: first)
                    if first < data.count { dst.copyMemory(from: bytes.advanced(by: first), byteCount: data.count - first) }
                }
            }
            // A picture taken again writes a little further back.
            end = max(end, offset + Int64(data.count))
        }

        func discard(before offset: Int64) {
            floor = max(floor, offset)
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
            guard fd >= 0, offset < spilled, let slot = chunks[offset / Self.chunkSize] else { return -1 }
            let local = offset % Self.chunkSize
            // Not past what was written: the rest is still in memory.
            let length = min(count, Int(min(Self.chunkSize - local, spilled - offset)))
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
            guard state == .open, !owner.storage.closed else { return 0 }
            if !prefix.isEmpty {
                let n = min(len, prefix.count)
                prefix.copyBytes(to: buffer, count: n)
                prefix = Data(prefix.dropFirst(n))
                return n
            }
            owner.readOffset = offset
            defer { owner.readOffset = offset }
            while offset >= owner.readable, !owner.ended, state == .open { owner.condition.wait() }
            guard state == .open, !owner.storage.closed else { return 0 }
            if owner.shown == nil { owner.shown = 0 }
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
            let n = min(len, Int(owner.readable - offset))
            guard n > 0 else { state = .atEnd; return 0 }
            let count = owner.storage.read(at: offset, into: buffer, count: n)
            guard count > 0 else { state = .error; return -1 }
            offset += Int64(count)
            return count
        }
    }
}
