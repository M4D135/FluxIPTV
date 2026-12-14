import Foundation

/// A list of titles as it is kept on the device between two updates. It is
/// read again at each launch, before anything is shown: written as a text
/// that names each field of each title, ninety thousand of them took longer
/// to read than everything that the application makes of them.
///
/// A title is written after the one before it: of what it shares with it, an
/// address, a number, only the length is told. What many titles have alike,
/// their category, is written once and kept once in memory.
public struct PackedCatalog: Equatable, Sendable {
    public let build: String
    public let fetched: Date
    public let guide: String?
    public let items: [IPTVItem]

    /// « FLUX », then the number of this way of writing: a file that begins
    /// otherwise is not one of them.
    private static let mark: [UInt8] = [0x46, 0x4C, 0x55, 0x58, 2]

    public init(build: String, fetched: Date, guide: String?, items: [IPTVItem]) {
        self.build = build; self.fetched = fetched; self.guide = guide; self.items = items
    }

    /// Nil for anything else than what `packed` wrote, whole.
    public init?(_ data: Data) {
        let read = data.withUnsafeBytes { bytes -> PackedCatalog? in
            var reader = PackedReader(bytes)
            guard let mark = reader.raw(Self.mark.count), mark.elementsEqual(Self.mark),
                  let build = reader.text(), let day = reader.raw(8), let hasGuide = reader.byte(),
                  let guide = hasGuide == 0 ? .some(nil) : reader.text().map(Optional.some),
                  // A title takes three bytes at the least: a count that the
                  // file cannot hold asks for no room.
                  let count = reader.count(), count <= bytes.count / 3 else { return nil }
            let fetched = day.enumerated().reduce(UInt64(0)) { $0 | UInt64($1.element) << (8 * UInt64($1.offset)) }
            var items: [IPTVItem] = []
            items.reserveCapacity(count)
            for _ in 0..<count {
                guard let item = IPTVItem(from: &reader) else { return nil }
                items.append(item)
            }
            guard reader.isAtEnd else { return nil }
            return PackedCatalog(build: build, fetched: Date(timeIntervalSinceReferenceDate: Double(bitPattern: fetched)), guide: guide, items: items)
        }
        guard let read else { return nil }
        self = read
    }

    public func packed() -> Data {
        var writer = PackedWriter()
        writer.bytes.reserveCapacity(items.count * 128)
        writer.bytes.append(contentsOf: Self.mark)
        writer.add(build)
        let day = fetched.timeIntervalSinceReferenceDate.bitPattern
        for place in 0..<8 { writer.bytes.append(UInt8(truncatingIfNeeded: day >> (8 * UInt64(place)))) }
        writer.bytes.append(guide == nil ? 0 : 1)
        if let guide { writer.add(guide) }
        writer.add(count: items.count)
        for item in items { item.write(to: &writer) }
        return Data(writer.bytes)
    }
}

struct PackedWriter {
    var bytes: [UInt8] = []
    /// What each field was for the title before.
    private var before: [[UInt8]] = Array(repeating: [], count: PackedField.allCases.count)
    private var shared: [String: Int] = [:]

    mutating func add(count: Int) {
        var rest = UInt64(bitPattern: Int64(count))
        while rest >= 0x80 { bytes.append(UInt8(truncatingIfNeeded: rest) | 0x80); rest >>= 7 }
        bytes.append(UInt8(rest))
    }
    /// A number that may be under zero.
    mutating func add(number: Int) { add(count: number << 1 ^ number >> (Int.bitWidth - 1)) }
    mutating func add(_ text: String) {
        let text = Array(text.utf8)
        add(count: text.count); bytes.append(contentsOf: text)
    }
    /// After what the title before had there.
    mutating func add(_ text: String, _ field: PackedField) {
        let text = Array(text.utf8), old = before[field.rawValue]
        var same = 0
        while same < min(text.count, old.count), text[same] == old[same] { same += 1 }
        add(count: same); add(count: text.count - same)
        bytes.append(contentsOf: text[same...])
        before[field.rawValue] = text
    }
    /// The first time, whole; then its number.
    mutating func add(shared text: String) {
        if let known = shared[text] { add(count: known + 1); return }
        shared[text] = shared.count
        add(count: 0); add(text)
    }
}

struct PackedReader {
    private let bytes: UnsafeRawBufferPointer
    private var place = 0
    fileprivate var before: [[UInt8]] = Array(repeating: [], count: PackedField.allCases.count)
    private var shared: [String] = []
    fileprivate var lastSource: UUID?
    fileprivate var catchups: [String: IPTVCatchup] = [:]

    init(_ bytes: UnsafeRawBufferPointer) { self.bytes = bytes }
    var isAtEnd: Bool { place == bytes.count }

    @inline(__always) mutating func byte() -> UInt8? {
        guard place < bytes.count else { return nil }
        defer { place += 1 }
        return bytes[place]
    }
    mutating func raw(_ count: Int) -> UnsafeRawBufferPointer? {
        guard count >= 0, count <= bytes.count - place else { return nil }
        defer { place += count }
        return UnsafeRawBufferPointer(rebasing: bytes[place..<place + count])
    }
    /// Nil also for what is no count: longer than any file, or under zero.
    @inline(__always) mutating func count() -> Int? { word().flatMap { $0 <= UInt64(Int32.max) ? Int($0) : nil } }
    private mutating func word() -> UInt64? {
        var value: UInt64 = 0, shift: UInt64 = 0
        while let next = byte() {
            guard shift < 63 || next <= 1 else { return nil }
            value |= UInt64(next & 0x7F) << shift
            if next < 0x80 { return value }
            shift += 7
        }
        return nil
    }
    mutating func number() -> Int? { word().map { Int(bitPattern: UInt($0 >> 1)) ^ -Int(bitPattern: UInt($0 & 1)) } }
    mutating func text() -> String? { count().flatMap { raw($0) }.map { String(decoding: $0, as: UTF8.self) } }
    mutating func text(_ field: PackedField) -> String? {
        guard let same = count(), let more = count(), same <= before[field.rawValue].count, let rest = raw(more) else { return nil }
        return Self.take(same, rest, &before[field.rawValue])
    }
    fileprivate static func take(_ same: Int, _ rest: UnsafeRawBufferPointer, _ text: inout [UInt8]) -> String {
        text.removeSubrange(same...)
        text.append(contentsOf: rest)
        return String(decoding: text, as: UTF8.self)
    }
    mutating func sharedText() -> String? {
        guard let number = count() else { return nil }
        guard number == 0 else { return number <= shared.count ? shared[number - 1] : nil }
        guard let text = text() else { return nil }
        shared.append(text)
        return text
    }
}

/// What is the same from one title to the next is read once.
extension PackedReader {
    mutating func source() -> UUID? {
        guard let same = count(), let more = count() else { return nil }
        if more == 0, same == 36, let lastSource { return lastSource }
        guard same <= before[PackedField.source.rawValue].count, let rest = raw(more) else { return nil }
        lastSource = UUID(uuidString: Self.take(same, rest, &before[PackedField.source.rawValue]))
        return lastSource
    }
    mutating func catchup() -> IPTVCatchup? {
        guard let text = sharedText() else { return nil }
        if let known = catchups[text] { return known }
        let read = try? JSONDecoder().decode(IPTVCatchup.self, from: Data(text.utf8))
        if let read { catchups[text] = read }
        return read
    }
}

/// The fields told after those of the title before.
enum PackedField: Int, CaseIterable {
    case id, name, logo, backdrop, direct, guide, stream, synopsis, duration, cast, director, original, tmdb, trailer, source, catchup
}
