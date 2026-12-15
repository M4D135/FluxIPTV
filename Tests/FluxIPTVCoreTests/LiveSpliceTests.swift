import XCTest
@testable import FluxIPTVCore

/// A small channel: its tables, a picture every 40 ms, a whole one every two
/// seconds, some sound and some stuffing. The clock begins where it is told.
private struct Station {
    var clock: Int64 = 1_000_000
    /// Added to the counters of the packets: the same pictures, other bytes.
    var shift: UInt8 = 0
    var marks = true, unit: UInt8 = 0x67, kind: UInt8 = 0x1b, video = true
    var describes = 1

    static let programme = 0x1000, pictures = 0x100, sound = 0x101

    private static func packet(_ pid: Int, starts: Bool, counter: UInt8, clock: Int64? = nil, whole: Bool = false, _ content: [UInt8]) -> [UInt8] {
        var head: [UInt8] = [0x47, (starts ? 0x40 : 0) | UInt8(pid >> 8), UInt8(pid & 0xff)]
        var field: [UInt8] = []
        if clock != nil || whole || content.count < 184 {
            var flags: UInt8 = whole ? 0x40 : 0
            var body: [UInt8] = []
            if let clock {
                flags |= 0x10
                let lap = clock & ((1 << 33) - 1)
                body = [UInt8(truncatingIfNeeded: lap >> 25), UInt8(truncatingIfNeeded: lap >> 17), UInt8(truncatingIfNeeded: lap >> 9),
                        UInt8(truncatingIfNeeded: lap >> 1), UInt8(truncatingIfNeeded: lap << 7) | 0x7e, 0]
            }
            let room = 184 - content.count
            if room == 1 { field = [0] }
            else { field = [UInt8(room - 1), flags] + body + [UInt8](repeating: 0xff, count: max(0, room - 2 - body.count)) }
        }
        head.append((field.isEmpty ? 0x10 : content.isEmpty ? 0x20 : 0x30) | (counter & 0x0f))
        let bytes = head + field + content
        precondition(bytes.count == 188, "\(bytes.count)")
        return bytes
    }

    private func tables(_ counter: UInt8) -> [UInt8] {
        let programmes: [UInt8] = [0, 0x00, 0xb0, 13, 0, 1, 0xc1, 0, 0, 0, 1, 0xe0 | UInt8(Self.programme >> 8), UInt8(Self.programme & 0xff), 1, 2, 3, 4]
        var entries: [UInt8] = []
        // The descriptions of the sounds come first: the video is read last.
        for _ in 1..<describes { entries += [0x06, 0xe1, 0x40, 0xf0, 150] + [UInt8](repeating: 0x5a, count: 150) }
        entries += [0x0f, 0xe0 | UInt8(Self.sound >> 8), UInt8(Self.sound & 0xff), 0xf0, 0]
        if video { entries += [kind, 0xe0 | UInt8(Self.pictures >> 8), UInt8(Self.pictures & 0xff), 0xf0, 0] }
        let timed = video ? Self.pictures : Self.sound
        let length = 9 + entries.count + 4
        var section: [UInt8] = [0x02, 0xb0 | UInt8(length >> 8), UInt8(length & 0xff), 0, 1, 0xc1, 0, 0, 0xe0 | UInt8(timed >> 8), UInt8(timed & 0xff), 0xf0, 0] + entries + [9, 9, 9, 9]
        var result = Self.packet(0, starts: true, counter: counter &+ shift, programmes + [UInt8](repeating: 0xff, count: 184 - programmes.count))
        var first = true, part = counter &* UInt8(describes)
        section.insert(0, at: 0)
        while !section.isEmpty {
            let piece = Array(section.prefix(184))
            section.removeFirst(piece.count)
            result += Self.packet(Self.programme, starts: first, counter: part &+ shift, piece + [UInt8](repeating: 0xff, count: 184 - piece.count))
            first = false; part &+= 1
        }
        return result
    }

    /// What the channel sends from its picture `first` to its picture `last`.
    func body(_ first: Int, _ last: Int) -> Data {
        var bytes: [UInt8] = []
        for n in first..<last {
            let time = clock + Int64(n) * 3_600
            if n % 5 == 0 { bytes += tables(UInt8(truncatingIfNeeded: n / 5)) }
            let key = n % 50 == 0
            let plain: UInt8 = kind == 0x24 ? 0x02 : kind == 0x02 ? 0x00 : 0x41
            if video {
                let at = (time + 60_000) & ((1 << 33) - 1)
                let stamp: [UInt8] = [0x21 | UInt8(at >> 30) << 1, UInt8(truncatingIfNeeded: at >> 22), UInt8(truncatingIfNeeded: at >> 14) | 1,
                                      UInt8(truncatingIfNeeded: at >> 7), UInt8(truncatingIfNeeded: at << 1) | 1]
                let opening: [UInt8] = [0, 0, 1, 0xe0, 0, 0, 0x80, 0x80, 5] + stamp + [0, 0, 0, 1, key ? unit : plain]
                let picture = opening + (0..<400).map { UInt8(truncatingIfNeeded: n &* 31 &+ $0 &* 7) | 1 }
                for part in 0..<3 {
                    let slice = Array(picture.dropFirst(part * 150).prefix(150))
                    bytes += Self.packet(Self.pictures, starts: part == 0, counter: UInt8(truncatingIfNeeded: n * 3 + part) &+ shift,
                                         clock: part == 0 ? time : nil, whole: part == 0 && key && marks, slice)
                }
            }
            let sound = [0, 0, 1, 0xc0, 0, 0, 0x80, 0, 0] + (0..<90).map { UInt8(truncatingIfNeeded: n &* 13 &+ $0) | 1 }
            bytes += Self.packet(Self.sound, starts: true, counter: UInt8(truncatingIfNeeded: n) &+ shift, clock: video ? nil : time, sound)
            if n % 3 == 0 { bytes += Self.packet(0x1fff, starts: false, counter: 0, [UInt8](repeating: 0xff, count: 184)) }
        }
        return Data(bytes)
    }
}

final class LiveSpliceTests: XCTestCase {
    private typealias SeenPacket = (pid: Int, at: Int, starts: Bool, carries: Bool, clock: Int64?, picture: Int64?)

    /// Every packet of a body: its PID, its offset, and what it carries.
    private func packets(_ body: Data) -> [SeenPacket] {
        let bytes = [UInt8](body)
        precondition(bytes.count % 188 == 0)
        // Typed and in parts: the compiler of the CI (Swift 6.2 on Linux) gave up on the whole.
        return bytes.withUnsafeBufferPointer { (p: UnsafeBufferPointer<UInt8>) -> [SeenPacket] in
            stride(from: 0, to: p.count, by: 188).map { (i: Int) -> SeenPacket in
                let field: Int = p[i+3] & 0x20 != 0 ? 1 + Int(p[i+4]) : 0
                let carries: Bool = p[i+3] & 0x10 != 0
                let starts: Bool = p[i+1] & 0x40 != 0
                let timed: Bool = field >= 8 && p[i+5] & 0x10 != 0
                var clock: Int64?
                if timed {
                    let high: Int64 = Int64(p[i+6]) << 25 | Int64(p[i+7]) << 17
                    let low: Int64 = Int64(p[i+8]) << 9 | Int64(p[i+9]) << 1 | Int64(p[i+10] >> 7)
                    clock = high | low
                }
                let pid: Int = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
                var picture: Int64?
                if pid == Station.pictures && starts {
                    picture = TransportTables.pictureTime(p, payload: i + 4 + field, limit: i + 188)
                }
                return (pid, i, starts, carries, clock, picture)
            }
        }
    }

    /// The splice of a body cut after `old`, as the local reader makes it.
    private func splice(after old: Data) -> LiveSplice {
        let read = packets(old)
        return LiveSplice(end: Data(old.suffix(LiveSplice.signature)), clock: read.last { $0.clock != nil }?.clock,
                          picture: read.last { $0.picture != nil }?.picture)
    }

    /// What a splice gives for a body, in pieces of changing sizes: the bytes
    /// the channel carries on with, and what is left of the old body.
    private func feed(_ splice: inout LiveSplice, after old: Data, _ body: Data, replaces: Bool = false, pace: Double = 0.001) -> Data? {
        var rest = body, size = 37, now = 100.0, channel = old
        while !rest.isEmpty {
            let piece = Data(rest.prefix(size))
            rest = rest.dropFirst(piece.count)
            size = size * 5 % 4_099 + 1
            now += pace
            switch splice.receive(piece, at: now, replaces: replaces) {
            case .waits: continue
            case .foreign, .rearranged: return nil
            case .passes(let sound): channel += sound
            case .joined(let first), .whole(let first): return channel + first + rest
            case .again(let first):
                XCTAssertTrue(replaces)
                return channel.prefix(packets(old).last { $0.picture != nil }!.at) + first + rest
            }
        }
        return nil
    }

    func testTheSameBytesAreJoinedWithoutLosingOne() {
        let station = Station()
        let all = station.body(0, 400), start = station.body(0, 120).count
        for cut in stride(from: start + 94 * 188, to: start + 420 * 188, by: 5 * 188) {
            let old = all.prefix(cut)
            for replaces in [false, true] {
                var splice = splice(after: old)
                XCTAssertEqual(feed(&splice, after: old, all.dropFirst(start), replaces: replaces), all, "cut at \(cut)")
            }
        }
    }

    func testTheLastPictureIsTakenAgainFromOtherBytes() throws {
        let old = Station().body(0, 130), other = Station(shift: 5)
        var splice = splice(after: old)
        let channel = try XCTUnwrap(feed(&splice, after: old, other.body(60, 260), replaces: true))
        XCTAssertEqual(channel, Station().body(0, 129) + other.body(129, 260))
    }

    func testTheSoundGoesOnUntilTheNextWholePicture() throws {
        // A reader already has a part of the last picture: it cannot go back.
        let old = Station().body(0, 130), other = Station(shift: 5)
        var splice = splice(after: old)
        let channel = try XCTUnwrap(feed(&splice, after: old, other.body(60, 260)))
        XCTAssertEqual(channel.prefix(old.count), old)
        // The tables that come just before the picture 150 pass by themselves.
        XCTAssertEqual(channel.suffix(other.body(150, 260).count), other.body(150, 260))
        let between = packets(Data(channel.dropFirst(old.count).dropLast(other.body(150, 260).count)))
        XCTAssertEqual(between.filter { $0.pid == Station.sound }.count, 20)
        let clocks = between.filter { $0.pid == Station.pictures }
        XCTAssertFalse(clocks.contains { $0.carries || $0.starts })
        XCTAssertEqual(clocks.compactMap(\.clock), (130..<150).map { 1_000_000 + Int64($0) * 3_600 })
        XCTAssertFalse(between.contains { $0.pid == 0x1fff })
    }

    func testAHoleIsCrossedAtTheFirstWholePicture() throws {
        let station = Station(), old = station.body(0, 130)
        for replaces in [false, true] {
            var splice = splice(after: old)
            let channel = try XCTUnwrap(feed(&splice, after: old, station.body(180, 300), replaces: replaces))
            XCTAssertEqual(channel.prefix(old.count), old)
            XCTAssertEqual(channel.suffix(station.body(200, 300).count), station.body(200, 300))
        }
    }

    func testAnotherClockIsNotWaitedFor() throws {
        let old = Station(clock: 5_000_000).body(0, 130)
        let clocks: [Int64] = [400_000_000, 0, (1 << 33) - 1_000_000]
        for clock in clocks {
            let other = Station(clock: clock, shift: 3)
            var splice = splice(after: old)
            let channel = try XCTUnwrap(feed(&splice, after: old, other.body(20, 150)))
            XCTAssertEqual(channel.suffix(other.body(50, 150).count), other.body(50, 150), "\(clock)")
            XCTAssertEqual(packets(Data(channel.dropFirst(old.count))).filter { $0.pid == Station.sound }.count, 130)
        }
        // A loop already known by heart is taken up at once.
        var again = LiveSplice()
        let loop = Station(clock: 5_000_000).body(0, 100)
        XCTAssertEqual(feed(&again, after: old, loop), old + loop.dropFirst(188))
    }

    func testTheClockGoesRoundWithoutTroublingTheSeam() throws {
        let lap: Int64 = 1 << 33
        let station = Station(clock: lap - 130 * 3_600 + 7), old = station.body(0, 130)
        var splice = splice(after: old)
        let other = Station(clock: station.clock, shift: 1)
        XCTAssertEqual(feed(&splice, after: old, other.body(100, 260)).map { $0.suffix(other.body(150, 260).count) }, other.body(150, 260))
    }

    func testAWholePictureWithoutItsMarkIsRecognized() throws {
        let wholes: [(UInt8, UInt8)] = [(0x1b, 0x67), (0x1b, 0x65), (0x24, 0x40), (0x24, 0x26), (0x02, 0xb3)]
        for (kind, unit) in wholes {
            let station = Station(marks: false, unit: unit, kind: kind), old = station.body(0, 130)
            var splice = splice(after: old)
            let channel = feed(&splice, after: old, station.body(180, 300))
            XCTAssertEqual(channel.map { $0.suffix(station.body(200, 300).count) }, station.body(200, 300), "\(kind) \(unit)")
        }
    }

    func testAStreamThatMarksNothingIsNotWaitedForWithoutEnd() throws {
        let station = Station(marks: false, unit: 0x41), old = station.body(0, 130)
        var splice = splice(after: old)
        let channel = try XCTUnwrap(feed(&splice, after: old, station.body(180, 1_000), pace: 0.02))
        XCTAssertGreaterThan(packets(Data(channel.dropFirst(old.count))).filter { $0.picture != nil }.count, 100)
    }

    func testAStreamWithoutVideoGoesOnAtItsSound() throws {
        let station = Station(video: false), old = station.body(0, 130)
        var splice = splice(after: old)
        let channel = try XCTUnwrap(feed(&splice, after: old, Station(shift: 2, video: false).body(100, 300)))
        XCTAssertEqual(packets(channel).filter { $0.pid == Station.sound }.count, 300, accuracy: 1)
    }

    func testAPageIsForeign() {
        var splice = splice(after: Station().body(0, 130))
        let page = Data(String(repeating: "<html>G GG</html>\n", count: 8_000).utf8)
        var last = LiveSplice.Step.waits
        for start in stride(from: 0, to: page.count, by: 5_000) where last == .waits {
            last = splice.receive(page[start..<min(page.count, start + 5_000)], at: 1)
        }
        XCTAssertEqual(last, .foreign)
    }

    func testStuffingIsNoSignature() throws {
        // The old body ended with nothing but stuffing: its clock decides.
        let station = Station()
        let stuffing = Data(([0x47, 0x1f, 0xff, 0x10] + [UInt8](repeating: 0xff, count: 184)))
        let old = station.body(0, 130) + (0..<20).reduce(into: Data()) { data, _ in data += stuffing }
        var splice = splice(after: old)
        let body = (0..<40).reduce(into: Data()) { data, _ in data += stuffing } + station.body(100, 260)
        XCTAssertEqual(feed(&splice, after: old, body).map { $0.suffix(station.body(150, 260).count) }, station.body(150, 260))
    }

    func testTheTablesOfAChannelWithManySoundsAreReadWhole() throws {
        let station = Station(describes: 4), body = station.body(0, 1)
        var tables = TransportTables(), ended = 0
        body.withUnsafeBytes { raw in
            let p = raw.bindMemory(to: UInt8.self)
            for i in stride(from: 0, to: p.count, by: 188) {
                let pid = Int(p[i+1] & 0x1f) << 8 | Int(p[i+2])
                let payload = i + 4 + (p[i+3] & 0x20 != 0 ? 1 + Int(p[i+4]) : 0)
                if tables.read(p, at: i, pid: pid, payload: payload, starts: p[i+1] & 0x40 != 0) { ended += 1 }
            }
        }
        XCTAssertEqual(ended, 1)
        XCTAssertEqual(tables.videoPID, Station.pictures)
        XCTAssertEqual(tables.clockPID, Station.pictures)
        XCTAssertEqual(tables.codec, .h264)
        XCTAssertEqual(tables.packets, body.prefix(tables.packets.count))
        XCTAssertGreaterThan(tables.packets.count, 3 * 188)

        let old = station.body(0, 130)
        var splice = splice(after: old)
        XCTAssertEqual(feed(&splice, after: old, station.body(180, 300)).map { $0.suffix(station.body(200, 300).count) }, station.body(200, 300))

        // The same pictures on another PID: their decoder would wait for ever.
        var moved = LiveSplice(clock: 1, tables: tables)
        let elsewhere = Station(video: false).body(0, 60)
        var last = LiveSplice.Step.waits
        for at in stride(from: 0, to: elsewhere.count, by: 4_000) where last != .rearranged {
            last = moved.receive(Data(elsewhere[at..<min(elsewhere.count, at + 4_000)]), at: 1)
        }
        XCTAssertEqual(last, .rearranged)
    }
}
