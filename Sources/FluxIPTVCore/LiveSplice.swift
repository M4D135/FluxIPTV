import Foundation

// « le flux est saccadé sur toutes les chaines. ça fige accroche etc » (David,
// 13/12). The server of a channel closes its connection now and then, or lets
// it fall silent without closing it. The picture then stood still for twenty
// seconds, the time given to a stall, before the channel opened again. The
// local reader now asks for the channel again by itself, and the decoder never
// hears of it: this is the seam between the two connections.

/// Where the body of a new connection to a channel carries on from the one
/// before it. A server sends the same packets to all its viewers, and begins
/// with some that it has already sent: the seam is then exact, to the byte.
/// One that packs the channel for each viewer still sends the same pictures:
/// the last one is taken again from its start. Without any of this, the sound
/// goes on at once and the picture at its next whole one.
public struct LiveSplice: Sendable {
    public enum Step: Equatable, Sendable {
        /// Only what was already received so far.
        case waits
        /// These bytes, and all that follows them, come right after the old end.
        case joined(Data)
        /// The last picture comes again: what was received since it began
        /// gives way to these bytes, then to all that follows.
        case again(Data)
        /// Pictures are missing. The sound goes on with these bytes.
        case passes(Data)
        /// Then comes a picture that needs no other one, and all that follows.
        case whole(Data)
        /// No transport stream, the page of an error for example.
        case foreign
        /// The same channel on other PIDs: its decoder has to begin again.
        case rearranged
    }

    private static let packet = TransportTables.packet
    /// The whole packets the old end is recognized by.
    public static let signature = 16 * packet
    /// A body that stands further behind than this is not caught up with: it
    /// has another clock, or plays its loop again.
    static let overlap = 20.0
    /// How long a whole picture is waited for, and how much of the body may go
    /// by meanwhile. Some encoders never mark one.
    static let pictureWait: TimeInterval = 4
    static let pictureBytes = 16 * 1024 * 1024
    /// A body without a packet, then without its tables, is something else.
    static let pageBytes = 64 * 1024, tablesBytes = 8 * 1024 * 1024

    private let end: Data
    private let clock: Int64?
    private let picture: Int64?
    private let known: TransportTables

    /// The last packets read, as many as the signature has, then the rest.
    private var work = Data()
    private var next = 0, inStep = false
    private var packets = 0
    private var received = 0
    private var tables = TransportTables()
    /// What follows was not received yet.
    private var passed = false
    private var passedAt: TimeInterval?, passedBytes = 0
    private var firstAt: TimeInterval?
    /// The PIDs whose content has been taken up from a start of its own.
    private var opened: Set<Int> = []

    /// `end`: the last whole packets received, `signature` bytes of them.
    /// `clock` and `picture`: the last clock of the programme and the time of
    /// the last picture begun, in 1/90 000 of a second. `tables`: what its
    /// decoder knows of it. Without any of them, the new body is taken up at
    /// its first whole picture.
    public init(end: Data = Data(), clock: Int64? = nil, picture: Int64? = nil, tables: TransportTables = TransportTables()) {
        self.end = Self.tells(end) ? Data(end) : Data()
        self.clock = clock
        self.picture = picture
        known = tables
        passed = clock == nil && picture == nil && self.end.isEmpty
    }

    /// Stuffing and tables repeat themselves: they are found everywhere.
    private static func tells(_ end: Data) -> Bool {
        guard end.count >= signature else { return false }
        return end.withUnsafeBytes { raw in
            let p = raw.bindMemory(to: UInt8.self)
            return stride(from: 0, to: p.count - packet + 1, by: packet).reduce(0) { count, at in
                let pid = Int(p[at+1] & 0x1f) << 8 | Int(p[at+2])
                return pid >= 0x20 && pid != 0x1fff && p[at+3] & 0x10 != 0 ? count + 1 : count
            } >= 4
        }
    }

    /// Takes the next bytes of the new body, received at `now`. `replaces`:
    /// no reader has reached the last picture yet, it can be taken again.
    public mutating func receive(_ data: Data, at now: TimeInterval, replaces: Bool = false) -> Step {
        work.append(data)
        received += data.count
        let since = now - (firstAt ?? now)
        if firstAt == nil { firstAt = now }
        // Without a clock nothing tells when the old end goes by.
        if !passed, since > (clock == nil && picture == nil || tables.clockPID < 0 ? Self.pictureWait : Self.overlap) { passed = true }
        if passed, passedAt == nil { passedAt = now; passedBytes = received }
        let bytes = work
        var sound = Data()
        let step: Step? = bytes.withUnsafeBytes { raw in
            let p = raw.bindMemory(to: UInt8.self)
            while next + Self.packet <= p.count {
                let last = next + Self.packet == p.count
                guard p[next] == 0x47, last || p[next + Self.packet] == 0x47 else { next += 1; inStep = false; continue }
                // One byte alone proves no packet: the next one is waited for.
                if last, !inStep { break }
                inStep = true
                let at = next
                next += Self.packet
                packets += 1
                if ends(p, at: next) { return .joined(Data(p[next...])) }
                switch read(p, at: at, now: now, replaces: replaces) {
                case .known: break
                case .sound(let packet): sound.append(packet)
                case .whole: return .whole(sound + Data(p[at...]))
                case .lastPicture: return .again(Data(p[at...]))
                case .rearranged: return .rearranged
                }
            }
            return nil
        }
        if let step { return step }
        if received > (packets == 0 ? Self.pageBytes : Self.tablesBytes), tables.packets.isEmpty { return .foreign }
        let passing = max(0, next - end.count)
        if passing > 0 {
            work = Data(work.dropFirst(passing))
            next -= passing
        }
        return sound.isEmpty ? .waits : .passes(sound)
    }

    /// The old end is the packets that end at `stop`.
    private func ends(_ p: UnsafeBufferPointer<UInt8>, at stop: Int) -> Bool {
        guard !end.isEmpty, stop >= end.count, let base = p.baseAddress else { return false }
        return end.withUnsafeBytes { raw in
            let last = end.count - Self.packet
            return memcmp(base + stop - Self.packet, raw.baseAddress! + last, Self.packet) == 0
                && memcmp(base + stop - end.count, raw.baseAddress!, end.count) == 0
        }
    }

    private enum Reading { case known, sound(Data), whole, lastPicture, rearranged }

    /// What this packet is to the channel that was cut.
    private mutating func read(_ p: UnsafeBufferPointer<UInt8>, at i: Int, now: TimeInterval, replaces: Bool) -> Reading {
        let pid = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
        let control = (p[i+3] >> 4) & 3
        let adaptation = control >= 2 ? Int(p[i+4]) : -1
        guard adaptation <= 183, p[i+1] & 0x80 == 0 else { return .known }
        let limit = i + Self.packet
        let flags: UInt8 = adaptation >= 1 ? p[i+5] : 0
        let payload = i + 4 + (adaptation >= 0 ? 1 + adaptation : 0)
        let carries = control & 1 != 0 && payload < limit
        let starts = carries && p[i+1] & 0x40 != 0
        let isTable = pid == 0 || pid == tables.tablesPID
        if carries, isTable, tables.read(p, at: i, pid: pid, payload: payload, starts: starts), known.videoPID >= 0,
           tables.videoPID != known.videoPID || tables.clockPID != known.clockPID { return .rearranged }
        let timed = pid == tables.clockPID && adaptation >= 7 && flags & 0x10 != 0
        if !passed, timed {
            let stamp = Int64(p[i+6]) << 25 | Int64(p[i+7]) << 17 | Int64(p[i+8]) << 9 | Int64(p[i+9]) << 1 | Int64(p[i+10] >> 7)
            // The times of the pictures are surer: the clock only has the last word.
            note(stamp, after: clock, by: picture == nil ? 0 : 1, now: now)
        }
        if !passed, starts, pid == tables.videoPID, let picture, let time = TransportTables.pictureTime(p, payload: payload, limit: limit) {
            if time == picture, replaces { return .lastPicture }
            note(time, after: picture, by: 0, now: now)
        }
        guard passed, !tables.packets.isEmpty, pid != 0x1fff else { return .known }
        if isTable { return .sound(Data(p[i..<limit])) }
        if pid == tables.videoPID {
            if starts, flags & 0x40 != 0 || Self.startsWhole(p[payload..<limit], tables.codec)
                || now - (passedAt ?? now) > Self.pictureWait || received - passedBytes > Self.pictureBytes { return .whole }
            // The clock travels with the pictures: it goes on without them.
            return timed ? .sound(Self.clockAlone(p, at: i)) : .known
        }
        if starts { opened.insert(pid) }
        if tables.videoPID < 0, starts { return .whole }
        return opened.contains(pid) ? .sound(Data(p[i..<limit])) : .known
    }

    /// Notes that the new body has gone past the old end, or that its times
    /// have nothing to do with those before.
    private mutating func note(_ stamp: Int64, after old: Int64?, by margin: Double, now: TimeInterval) {
        guard let old else { return }
        let lap: Int64 = 1 << 33
        var ahead = (stamp - old) % lap
        if ahead > lap / 2 { ahead -= lap } else if ahead < -lap / 2 { ahead += lap }
        let seconds = Double(ahead) / 90_000
        guard seconds > margin || seconds < -Self.overlap else { return }
        passed = true
        passedAt = now
        passedBytes = received
    }

    /// The packet at `i` without its picture.
    private static func clockAlone(_ p: UnsafeBufferPointer<UInt8>, at i: Int) -> Data {
        var bytes = Data(p[i..<i + 12])
        bytes[1] &= 0xbf
        bytes[3] = bytes[3] & 0xcf | 0x20
        bytes[4] = 183
        bytes[5] = 0x10
        return bytes + Data(repeating: 0xff, count: packet - 12)
    }

    /// A picture that needs no other one begins in this packet. Few encoders
    /// leave out the mark for it, but some do.
    private static func startsWhole(_ payload: Slice<UnsafeBufferPointer<UInt8>>, _ codec: TransportTables.Codec) -> Bool {
        var at = payload.startIndex
        while at + 3 < payload.endIndex {
            guard payload[at] == 0, payload[at+1] == 0, payload[at+2] == 1 else { at += 1; continue }
            let unit = payload[at+3]
            switch codec {
            case .h264: if [5, 7].contains(unit & 0x1f), unit & 0x80 == 0 { return true }
            case .hevc: if (16...21).contains((unit >> 1) & 0x3f) || [32, 33].contains((unit >> 1) & 0x3f), unit & 0x80 == 0 { return true }
            case .mpeg2: if unit == 0xb3 { return true }
            case .other: return false
            }
            at += 3
        }
        return false
    }
}
