import Foundation

/// The tables of a transport stream: which programme it carries, on which PID
/// its clock runs, and on which its video comes. A channel with many sound
/// tracks and subtitles describes them over several packets.
public struct TransportTables: Sendable {
    public enum Codec: Sendable { case mpeg2, h264, hevc, other }

    public static let packet = 188
    public private(set) var tablesPID = -1
    public private(set) var clockPID = -1
    public private(set) var videoPID = -1
    public private(set) var codec = Codec.other
    /// The packets of both tables, to be put before a body taken up midway.
    /// Empty as long as the programme is not described.
    public private(set) var packets = Data()

    private var programme = Data()
    /// The description being received: its bytes, and the packets they came in.
    private var section = Data(), carriers = Data()

    public init() {}

    /// Takes the packet at `i`, whose content begins at `payload`. True when
    /// it ends a description of the programme.
    public mutating func read(_ p: UnsafeBufferPointer<UInt8>, at i: Int, pid: Int, payload: Int, starts: Bool) -> Bool {
        let limit = i + Self.packet
        guard payload < limit else { return false }
        if pid == 0 {
            if starts { readProgrammes(p, at: i, from: payload + 1 + Int(p[payload]), limit: limit) }
            return false
        }
        guard pid == tablesPID else { return false }
        if starts {
            let from = payload + 1 + Int(p[payload])
            guard from + 3 <= limit, p[from] == 2 else { section = Data(); return false }
            section = Data(p[from..<limit])
            carriers = Data(p[i..<limit])
        } else {
            guard !section.isEmpty else { return false }
            section.append(contentsOf: p[payload..<limit])
            carriers.append(contentsOf: p[i..<limit])
        }
        let length = 3 + (Int(section[1] & 0x0f) << 8 | Int(section[2]))
        guard section.count >= length else { return false }
        let whole = section
        section = Data()
        guard length >= 16 else { return false }
        describe(whole, until: length - 4) // CRC
        return true
    }

    /// When the picture that begins at `payload` is decoded, in 1/90 000 of a
    /// second: the same in every stream made of this channel.
    public static func pictureTime(_ p: UnsafeBufferPointer<UInt8>, payload: Int, limit: Int) -> Int64? {
        guard payload + 14 <= limit, p[payload] == 0, p[payload+1] == 0, p[payload+2] == 1, p[payload+6] & 0xc0 == 0x80 else { return nil }
        let given = p[payload+7] >> 6
        guard given >= 2 else { return nil }
        let at = payload + (given == 3 ? 14 : 9)
        guard at + 5 <= limit else { return nil }
        // In three parts: the compilers of the CI (Xcode 26.3, Swift on Linux) gave up on the whole.
        let high: Int64 = Int64((p[at] >> 1) & 7) << 30
        let middle: Int64 = Int64(p[at+1]) << 22 | Int64(p[at+2] >> 1) << 15
        let low: Int64 = Int64(p[at+3]) << 7 | Int64(p[at+4] >> 1)
        return high | middle | low
    }

    private mutating func readProgrammes(_ p: UnsafeBufferPointer<UInt8>, at i: Int, from start: Int, limit: Int) {
        guard start + 12 <= limit, p[start] == 0 else { return }
        let stop = start + 3 + (Int(p[start+1] & 0x0f) << 8 | Int(p[start+2])) - 4
        guard stop + 4 <= limit else { return }
        var entry = start + 8
        while entry + 4 <= stop {
            if p[entry] != 0 || p[entry+1] != 0 {
                let next = Int(p[entry+2] & 0x1f) << 8 | Int(p[entry+3])
                if next != tablesPID {
                    tablesPID = next
                    clockPID = -1; videoPID = -1; codec = .other
                    packets = Data(); section = Data()
                }
                programme = Data(p[i..<limit])
                return
            }
            entry += 4
        }
    }

    private mutating func describe(_ table: Data, until last: Int) {
        clockPID = Int(table[8] & 0x1f) << 8 | Int(table[9])
        videoPID = -1; codec = .other
        packets = programme + carriers
        var entry = 12 + (Int(table[10] & 0x0f) << 8 | Int(table[11]))
        while entry + 5 <= last {
            let kind: Codec? = switch table[entry] {
            case 0x01, 0x02: .mpeg2
            case 0x1b: .h264
            case 0x24: .hevc
            case 0x10, 0x42: .other
            default: nil
            }
            if let kind {
                codec = kind
                videoPID = Int(table[entry+1] & 0x1f) << 8 | Int(table[entry+2])
                return
            }
            entry += 5 + (Int(table[entry+3] & 0x0f) << 8 | Int(table[entry+4]))
        }
    }
}
