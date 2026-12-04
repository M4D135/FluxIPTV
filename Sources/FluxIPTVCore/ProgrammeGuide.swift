import Foundation
#if canImport(FoundationXML)
import FoundationXML
#endif
#if canImport(zlib)
import zlib
#endif

public enum EPGGuideStatus: Equatable, Sendable {
    /// `disabled`: its user turned the guide off, and nothing of it is asked of the provider.
    case unavailable, loading, ready, failed, disabled
}

public struct EPGProgramme: Identifiable, Hashable, Codable, Sendable {
    public var id: String { "\(channelID):\(Int64(start.timeIntervalSince1970))" }
    public let channelID: String
    public let title: String
    public let start: Date
    public let end: Date
    public let subtitle: String?
    public let summary: String?
    public let category: String?
    /// How much of it has gone by.
    public func fraction(at date: Date) -> Double {
        let length = end.timeIntervalSince(start)
        return length > 0 ? min(1, max(0, date.timeIntervalSince(start) / length)) : 0
    }
}

public enum EPGError: Error, Equatable { case invalidDocument, limitExceeded, unsupportedCompression }

public struct EPGIndex: Codable, Sendable {
    fileprivate var schedules: [String: Schedule]
    fileprivate var names: [String: String]

    public static let empty = EPGIndex(schedules: [:], names: [:])
    public var isEmpty: Bool { schedules.isEmpty }
    /// How many programmes it holds, all channels together.
    public var programmeCount: Int { schedules.values.reduce(0) { $0 + $1.entries.count } }

    fileprivate struct Schedule: Codable, Sendable {
        let entries: [EPGProgramme]
        // A provider can publish overlapping events. The largest end up to a row
        // is monotonic even when an earlier, longer event outlasts the next one.
        let latestEnds: [Date]

        init(_ entries: [EPGProgramme]) {
            self.entries = entries
            var latest = Date.distantPast
            latestEnds = entries.map { latest = max(latest, $0.end); return latest }
        }

        init(from decoder: Decoder) throws {
            self.init(try decoder.singleValueContainer().decode([EPGProgramme].self))
        }

        func encode(to encoder: Encoder) throws {
            var c = encoder.singleValueContainer()
            try c.encode(entries)
        }

        func firstUnfinished(at date: Date) -> Int {
            var lo = 0, hi = latestEnds.count
            while lo < hi {
                let mid = lo + (hi - lo) / 2
                if latestEnds[mid] <= date { lo = mid + 1 } else { hi = mid }
            }
            return lo
        }
    }

    private func schedule(for item: IPTVItem) -> Schedule? {
        guard item.kind == .live else { return nil }
        if let id = item.epgChannelID { return schedules[id] }
        return names[Self.nameKey(item.name)].flatMap { schedules[$0] }
    }

    fileprivate static func nameKey(_ name: String) -> String {
        name.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    public func programmes(for item: IPTVItem, from date: Date, before end: Date? = nil, limit: Int = 24) -> [EPGProgramme] {
        guard limit > 0, end.map({ date < $0 }) ?? true, let schedule = schedule(for: item) else { return [] }
        var result: [EPGProgramme] = []
        for entry in schedule.entries.dropFirst(schedule.firstUnfinished(at: date)) {
            if let end, entry.start >= end { break }
            guard entry.end > date else { continue }
            result.append(entry)
            if result.count == limit { break }
        }
        return result
    }

    public func currentProgramme(for item: IPTVItem, at date: Date) -> EPGProgramme? {
        guard let schedule = schedule(for: item) else { return nil }
        var current: EPGProgramme?
        for entry in schedule.entries.dropFirst(schedule.firstUnfinished(at: date)) {
            if entry.start > date { break }
            if entry.end > date { current = entry }
        }
        return current
    }
}

public enum XMLTVGuide {
    public static let maximumInputBytes = 64 * 1024 * 1024
    public static let maximumXMLBytes = 96 * 1024 * 1024

    public static func xtreamURL(server: URL, username: String, password: String) throws -> URL {
        let server = try IPTVURL.validated(server.absoluteString)
        let base = ["player_api.php", "get.php", "xmltv.php"].contains(server.lastPathComponent.lowercased())
            ? server.deletingLastPathComponent() : server
        guard var parts = URLComponents(url: base.appendingPathComponent("xmltv.php"), resolvingAgainstBaseURL: false) else {
            throw IPTVError.invalidURL
        }
        parts.fragment = nil
        parts.queryItems = [URLQueryItem(name: "username", value: username), URLQueryItem(name: "password", value: password)]
        parts.percentEncodedQuery = parts.percentEncodedQuery?.replacingOccurrences(of: "+", with: "%2B")
        guard let url = parts.url else { throw IPTVError.invalidURL }
        return url
    }

    public static func parse(_ bytes: Data, preferredLanguages: [String] = Locale.preferredLanguages) throws -> EPGIndex {
        try Task.checkCancellation()
        guard bytes.count <= maximumInputBytes else { throw EPGError.limitExceeded }
        let xml: Data
        if bytes.starts(with: [0x1f, 0x8b]) {
            #if canImport(zlib)
            xml = try inflateGzip(bytes)
            #else
            throw EPGError.unsupportedCompression
            #endif
        } else { xml = bytes }
        let reader = XMLTVReader(preferredLanguages: preferredLanguages)
        let parser = XMLParser(data: xml)
        parser.shouldResolveExternalEntities = false
        parser.externalEntityResolvingPolicy = .never
        parser.delegate = reader
        let parsed = parser.parse()
        try Task.checkCancellation()
        if let error = reader.failure { throw error }
        guard parsed, parser.parserError == nil, reader.hasRoot else { throw EPGError.invalidDocument }
        return try reader.index()
    }

    #if canImport(zlib)
    private static func inflateGzip(_ input: Data) throws -> Data {
        var stream = z_stream()
        guard inflateInit2_(&stream, 15 + 16, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else {
            throw EPGError.invalidDocument
        }
        defer { inflateEnd(&stream) }
        return try input.withUnsafeBytes { src -> Data in
            stream.next_in = UnsafeMutablePointer(mutating: src.bindMemory(to: UInt8.self).baseAddress)
            stream.avail_in = uInt(input.count)
            var result = Data()
            let capacity = 64 * 1024
            var buffer = [UInt8](repeating: 0, count: capacity)
            while true {
                try Task.checkCancellation()
                let status = buffer.withUnsafeMutableBufferPointer { block -> Int32 in
                    stream.next_out = block.baseAddress
                    stream.avail_out = uInt(capacity)
                    return inflate(&stream, Z_NO_FLUSH)
                }
                let written = capacity - Int(stream.avail_out)
                guard written <= maximumXMLBytes - result.count else { throw EPGError.limitExceeded }
                result.append(buffer, count: written)
                if status == Z_STREAM_END {
                    if stream.avail_in == 0 { return result }
                    guard inflateReset(&stream) == Z_OK else { throw EPGError.invalidDocument }
                } else if status != Z_OK || (written == 0 && stream.avail_in == 0) {
                    throw EPGError.invalidDocument
                }
            }
        }
    }
    #endif

    /// XMLTV assumes UTC for a missing zone. Validate the civil date before applying the offset.
    static func date(_ string: String) -> Date? {
        let parts = string.split(whereSeparator: \.isWhitespace)
        guard !parts.isEmpty, parts.count <= 2 else { return nil }
        let digits = Array(parts[0].utf8)
        guard [4, 6, 8, 10, 12, 14].contains(digits.count),
              digits.allSatisfy({ (48...57).contains($0) }) else { return nil }
        func number(_ range: Range<Int>, _ fallback: Int) -> Int {
            guard range.upperBound <= digits.count else { return fallback }
            return range.reduce(0) { $0 * 10 + Int(digits[$1] - 48) }
        }
        let y = number(0..<4, 0), m = number(4..<6, 1), d = number(6..<8, 1)
        let h = number(8..<10, 0), min = number(10..<12, 0), sec = number(12..<14, 0)
        let leap = y.isMultiple(of: 4) && (!y.isMultiple(of: 100) || y.isMultiple(of: 400))
        let lengths = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        guard y > 0, (1...12).contains(m), (1...lengths[m - 1]).contains(d), h < 24, min < 60, sec < 60 else { return nil }
        var offset = 0
        if parts.count == 2 {
            let zone = parts[1].uppercased()
            if let sign = zone.first, sign == "+" || sign == "-" {
                let raw = zone.dropFirst()
                let zoneDigits = raw.filter { $0 != ":" }
                guard (raw.count == 4 || (raw.count == 5 && raw.dropFirst(2).first == ":")),
                      zoneDigits.utf8.count == 4, zoneDigits.utf8.allSatisfy({ (48...57).contains($0) }),
                      let hours = Int(zoneDigits.prefix(2)), let minutes = Int(zoneDigits.suffix(2)),
                      hours < 24, minutes < 60 else { return nil }
                offset = (hours * 3600 + minutes * 60) * (sign == "-" ? -1 : 1)
            } else {
                guard let hours = ["UTC": 0, "GMT": 0, "Z": 0, "BST": 1, "WET": 0, "WEST": 1,
                                   "CET": 1, "CEST": 2, "EET": 2, "EEST": 3,
                                   "EST": -5, "EDT": -4, "CST": -6, "CDT": -5,
                                   "MST": -7, "MDT": -6, "PST": -8, "PDT": -7][zone] else { return nil }
                offset = hours * 3600
            }
        }
        let prior = y - 1
        let days = prior * 365 + prior / 4 - prior / 100 + prior / 400
            + lengths.prefix(m - 1).reduce(0, +) + d - 1 - 719162
        return Date(timeIntervalSince1970: TimeInterval(days * 86400 + h * 3600 + min * 60 + sec - offset))
    }
}

private final class XMLTVReader: NSObject, XMLParserDelegate {
    private struct Field {
        var value: String?
        var priority = Int.max
        mutating func take(_ text: String, rank: Int) {
            if !text.isEmpty && rank < priority { value = text; priority = rank }
        }
    }

    private struct Row {
        let start: Date
        let end: Date?
        var title = Field(), subtitle = Field(), summary = Field(), category = Field()
    }

    private let languages: [String]
    private var rows: [String: [Row]] = [:]
    private var names: [String: String] = [:]
    private var ambiguous = Set<String>()
    private var depth = 0
    private var channel: String?
    private var programme: Row?
    private var field: String?
    private var text = ""
    private var rank = 0
    private var records = 0
    private var events = 0
    private(set) var hasRoot = false
    private(set) var failure: EPGError?

    init(preferredLanguages: [String]) {
        languages = preferredLanguages.map { $0.prefix(while: { $0 != "-" && $0 != "_" }).lowercased() }
    }

    func parser(_ parser: XMLParser, didStartElement name: String, namespaceURI: String?,
                qualifiedName qName: String?, attributes a: [String: String] = [:]) {
        depth += 1
        events += 1
        if events.isMultiple(of: 256), Task.isCancelled { parser.abortParsing(); return }
        guard depth <= 64, events <= 3_000_000 else { failure = .limitExceeded; parser.abortParsing(); return }
        if depth == 1 {
            hasRoot = name == "tv"
            if !hasRoot { failure = .invalidDocument; parser.abortParsing() }
        } else if depth == 2 {
            channel = nil
            programme = nil
            guard name == "channel" || name == "programme",
                  let id = a[name == "channel" ? "id" : "channel"]?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !id.isEmpty, id.utf8.count <= 512 else { return }
            if name == "programme" {
                records += 1
                guard records <= 300_000 else { failure = .limitExceeded; parser.abortParsing(); return }
                guard let start = a["start"].flatMap(XMLTVGuide.date) else { return }
                let stop = a["stop"].flatMap(XMLTVGuide.date)
                if a["stop"] != nil && (stop == nil || stop! <= start) { return }
                programme = Row(start: start, end: stop)
            }
            channel = id
        } else if depth == 3, channel != nil {
            if programme == nil {
                guard name == "display-name" else { return }
            } else {
                guard ["title", "sub-title", "desc", "category"].contains(name) else { return }
            }
            field = name
            text = ""
            let language = (a["lang"] ?? "").prefix(while: { $0 != "-" && $0 != "_" }).lowercased()
            rank = languages.firstIndex(of: language) ?? (language.isEmpty ? languages.count : languages.count + 1)
        }
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        guard field != nil else { return }
        let room = (field == "desc" ? 8192 : 1024) - text.utf8.count
        if room > 0 { text += String(decoding: string.utf8.prefix(room), as: UTF8.self) }
    }

    func parser(_ parser: XMLParser, foundCDATA data: Data) {
        guard field != nil else { return }
        self.parser(parser, foundCharacters: String(decoding: data.prefix(8192), as: UTF8.self))
    }

    func parser(_ parser: XMLParser, foundInternalEntityDeclarationWithName name: String, value: String?) {
        failure = .invalidDocument
        parser.abortParsing()
    }

    func parser(_ parser: XMLParser, didEndElement name: String, namespaceURI: String?, qualifiedName qName: String?) {
        defer { depth -= 1 }
        guard let channel else { return }
        if depth == 3, field == name {
            let value = text.trimmingCharacters(in: .whitespacesAndNewlines)
            switch name {
            case "display-name":
                let key = EPGIndex.nameKey(value)
                if !key.isEmpty && !ambiguous.contains(key) {
                    if let previous = names[key], previous != channel {
                        names.removeValue(forKey: key)
                        ambiguous.insert(key)
                    } else { names[key] = channel }
                }
            case "title": programme?.title.take(value, rank: rank)
            case "sub-title": programme?.subtitle.take(value, rank: rank)
            case "desc": programme?.summary.take(value, rank: rank)
            case "category": programme?.category.take(value, rank: rank)
            default: break
            }
            field = nil
            text = ""
        } else if depth == 2 {
            if let programme, programme.title.value != nil { rows[channel, default: []].append(programme) }
            self.channel = nil
            programme = nil
        }
    }

    func index() throws -> EPGIndex {
        var index = EPGIndex(schedules: [:], names: names)
        for (channel, list) in rows {
            try Task.checkCancellation()
            let sorted = list.sorted { $0.start < $1.start }
            var entries: [EPGProgramme] = []
            var i = 0
            while i < sorted.count {
                if i.isMultiple(of: 512) { try Task.checkCancellation() }
                let first = i
                i += 1
                while i < sorted.count, sorted[i].start == sorted[first].start { i += 1 }
                let row = sorted[first..<i].first(where: { $0.end != nil }) ?? sorted[first]
                // With no stop, the following distinct start is the only known boundary.
                guard let end = row.end ?? (i < sorted.count ? sorted[i].start : nil),
                      let title = row.title.value else { continue }
                entries.append(EPGProgramme(channelID: channel, title: title, start: row.start, end: end,
                                            subtitle: row.subtitle.value, summary: row.summary.value, category: row.category.value))
            }
            if !entries.isEmpty { index.schedules[channel] = EPGIndex.Schedule(entries) }
        }
        return index
    }
}
