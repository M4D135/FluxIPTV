import Foundation
import CoreFoundation
#if canImport(FoundationXML)
import FoundationXML
#endif
#if canImport(zlib)
import zlib
#endif

public enum EPGGuideStatus: Equatable, Sendable {
    /// - `unavailable`: no guide exists for this source (e.g. M3U without `url-tvg` or manual guide), or no source is active.
    /// - `loading`: whole-XMLTV download in progress, or an on-demand source has at least one in-flight channel request.
    /// - `ready`: whole-XMLTV loaded, or an on-demand source is active and idle (per-channel misses show "Programme non communiqué").
    /// - `failed`: whole-XMLTV download/parse failed (never used for on-demand sources).
    case unavailable, loading, ready, failed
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

    public init(channelID: String, title: String, start: Date, end: Date,
                subtitle: String? = nil, summary: String? = nil, category: String? = nil) {
        self.channelID = channelID
        self.title = title
        self.start = start
        self.end = end
        self.subtitle = subtitle
        self.summary = summary
        self.category = category
    }

    /// How much of it has gone by.
    public func fraction(at date: Date) -> Double {
        let length = end.timeIntervalSince(start)
        return length > 0 ? min(1, max(0, date.timeIntervalSince(start) / length)) : 0
    }
}

public enum EPGError: Error, Equatable { case invalidDocument, limitExceeded, unsupportedCompression }

/// Sorted, deduplicated programmes of a single channel with binary-search lookup.
public struct EPGSchedule: Codable, Equatable, Sendable {
    public let entries: [EPGProgramme]
    // A provider can publish overlapping events. The largest end up to a row
    // is monotonic even when an earlier, longer event outlasts the next one.
    private let latestEnds: [Date]

    public static let empty = EPGSchedule([])
    public var isEmpty: Bool { entries.isEmpty }
    public var latestEnd: Date? { latestEnds.last }

    public init(_ entries: [EPGProgramme]) {
        self.entries = entries
        var latest = Date.distantPast
        latestEnds = entries.map { latest = max(latest, $0.end); return latest }
    }

    public init(from decoder: Decoder) throws {
        self.init(try decoder.singleValueContainer().decode([EPGProgramme].self))
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(entries)
    }

    public static func == (lhs: EPGSchedule, rhs: EPGSchedule) -> Bool {
        lhs.entries == rhs.entries
    }

    private func firstUnfinished(at date: Date) -> Int {
        var lo = 0, hi = latestEnds.count
        while lo < hi {
            let mid = lo + (hi - lo) / 2
            if latestEnds[mid] <= date { lo = mid + 1 } else { hi = mid }
        }
        return lo
    }

    public func programmes(from date: Date, before end: Date? = nil, limit: Int = 24) -> [EPGProgramme] {
        guard limit > 0, end.map({ date < $0 }) ?? true, !entries.isEmpty else { return [] }
        var result: [EPGProgramme] = []
        for entry in entries.dropFirst(firstUnfinished(at: date)) {
            if let end, entry.start >= end { break }
            guard entry.end > date else { continue }
            result.append(entry)
            if result.count == limit { break }
        }
        return result
    }

    public func currentProgramme(at date: Date) -> EPGProgramme? {
        guard !entries.isEmpty else { return nil }
        var current: EPGProgramme?
        for entry in entries.dropFirst(firstUnfinished(at: date)) {
            if entry.start > date { break }
            if entry.end > date { current = entry }
        }
        return current
    }
}

public struct EPGIndex: Codable, Sendable {
    fileprivate var schedules: [String: EPGSchedule]
    fileprivate var names: [String: String]

    public static let empty = EPGIndex(schedules: [:], names: [:])
    public var isEmpty: Bool { schedules.isEmpty }
    /// How many programmes it holds, all channels together.
    public var programmeCount: Int { schedules.values.reduce(0) { $0 + $1.entries.count } }

    private func schedule(for item: IPTVItem) -> EPGSchedule? {
        guard item.kind == .live else { return nil }
        if let id = item.epgChannelID { return schedules[id] }
        return names[Self.nameKey(item.name)].flatMap { schedules[$0] }
    }

    fileprivate static func nameKey(_ name: String) -> String {
        name.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: Locale(identifier: "en_US_POSIX"))
            .split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    public func programmes(for item: IPTVItem, from date: Date, before end: Date? = nil, limit: Int = 24) -> [EPGProgramme] {
        schedule(for: item)?.programmes(from: date, before: end, limit: limit) ?? []
    }

    public func currentProgramme(for item: IPTVItem, at date: Date) -> EPGProgramme? {
        schedule(for: item)?.currentProgramme(at: date)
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
    /// The names of zones a guide writes in place of an offset. Those that
    /// two countries share with different hours (IST, AST) are left out: a
    /// programme at the wrong hour is worse than none.
    private static let zoneHours: [String: Int] = [
        "UTC": 0, "GMT": 0, "Z": 0, "BST": 1, "WET": 0, "WEST": 1, "CET": 1, "CEST": 2, "EET": 2, "EEST": 3,
        "MSK": 3, "TRT": 3, "EAT": 3, "WAT": 1, "CAT": 2, "SAST": 2,
        "EST": -5, "EDT": -4, "CST": -6, "CDT": -5, "MST": -7, "MDT": -6, "PST": -8, "PDT": -7,
        "AKST": -9, "AKDT": -8, "HST": -10, "BRT": -3, "ART": -3,
        "WIB": 7, "ICT": 7, "SGT": 8, "HKT": 8, "AWST": 8, "JST": 9, "KST": 9,
        "AEST": 10, "AEDT": 11, "NZST": 12, "NZDT": 13
    ]

    static func date(_ string: String) -> Date? {
        let parts = string.split(maxSplits: 2, whereSeparator: \.isWhitespace)
        guard !parts.isEmpty, parts.count <= 2 else { return nil }
        guard parts[0].utf8.count <= 14, parts.count == 1 || parts[1].utf8.count <= 6 else { return nil }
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
                guard let hours = zoneHours[zone] else { return nil }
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
    // Consecutive slots and many channels share the same boundaries.
    private var dates: [String: Date] = [:]
    private func date(_ text: String) -> Date? {
        guard text.utf8.count <= 32 else { return XMLTVGuide.date(text) }
        if let known = dates[text] { return known }
        guard let value = XMLTVGuide.date(text) else { return nil }
        if dates.count == 4096 { dates.removeAll(keepingCapacity: true) }
        dates[text] = value
        return value
    }
    private var names: [String: String] = [:]
    private var ambiguous = Set<String>()
    private var depth = 0
    private var channel: String?
    private var programme: Row?
    private var field: String?
    private var text = ""
    private var truncated = false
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
                guard let start = a["start"].flatMap(date) else { return }
                let stop = a["stop"].flatMap(date)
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
            truncated = false
            let language = (a["lang"] ?? "").prefix(while: { $0 != "-" && $0 != "_" }).lowercased()
            rank = languages.firstIndex(of: language) ?? (language.isEmpty ? languages.count : languages.count + 1)
        }
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        guard field != nil, !truncated else { return }
        let room = (field == "desc" ? 8192 : 1024) - text.utf8.count
        if string.utf8.count <= room { text.append(string); return }
        truncated = true
        guard room > 0 else { return }
        // Stop at a UTF-8 scalar boundary, even across parser callbacks.
        let bytes = string.utf8
        var end = bytes.index(bytes.startIndex, offsetBy: room)
        while bytes[end] & 0xC0 == 0x80 { bytes.formIndex(before: &end) }
        text += String(decoding: bytes[..<end], as: UTF8.self)
    }

    func parser(_ parser: XMLParser, foundCDATA data: Data) {
        guard field != nil, !truncated else { return }
        self.parser(parser, foundCharacters: String(decoding: data.prefix(8192 + 4), as: UTF8.self))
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
        // Release each channel's temporary rows as its schedule takes their place.
        for channel in Array(rows.keys) {
            try Task.checkCancellation()
            guard var sorted = rows.removeValue(forKey: channel) else { continue }
            sorted.sort { $0.start < $1.start }
            var entries: [EPGProgramme] = []
            entries.reserveCapacity(min(sorted.count, 1024))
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
            if !entries.isEmpty { index.schedules[channel] = EPGSchedule(entries) }
        }
        return index
    }
}

/// Pure parser for per-channel Xtream Player API EPG responses
/// (`get_simple_data_table` and `get_short_epg`).
///
/// Timestamps (`start_timestamp`, `stop_timestamp`) are Unix seconds (UTC) and
/// always take precedence. When timestamps are absent, `"yyyy-MM-dd HH:mm:ss"`
/// strings (`start`, `end`, `stop`) without an explicit offset are interpreted
/// in UTC by default (matching `XMLTVGuide`, deterministic across time zones);
/// an explicit `Z` or `±HH:MM` / `±HHMM` suffix is honored when present.
public enum XtreamGuide {
    public static let defaultShortLimit = 24
    public static let utcTimeZone = TimeZone(secondsFromGMT: 0)!

    /// Returns whether a decoded JSON root looks like a valid Xtream EPG reply
    /// (as opposed to an error object or scalar refusal).
    public static func isValidResponse(_ response: Any) -> Bool {
        if let rows = response as? [Any] {
            return rows.isEmpty || rows.contains { $0 is [String: Any] }
        }
        guard let object = response as? [String: Any] else { return false }
        if object["error"] != nil { return false }
        if let message = object["message"], !(message is NSNull) { return false }
        if object.isEmpty { return true }
        guard let listings = object["epg_listings"] else { return false }
        return listings is [[String: Any]] || listings is [String: Any] || listings is NSNull || listings is [Any]
    }

    public static func parse(_ response: Any, channelID: String,
                             fallbackTimeZone: TimeZone = utcTimeZone) -> [EPGProgramme] {
        guard let rows = extractListings(response) else { return [] }
        var parsed: [EPGProgramme] = []
        parsed.reserveCapacity(rows.count)
        for row in rows {
            guard let title = decodeText(row["title"], maxBytes: 1024),
                  let start = moment(timestamp: row["start_timestamp"], text: row["start"], fallbackTimeZone: fallbackTimeZone),
                  let end = moment(timestamp: row["stop_timestamp"], text: nil)
                    ?? moment(timestamp: row["end_timestamp"], text: row["end"], fallbackTimeZone: fallbackTimeZone)
                    ?? moment(timestamp: nil, text: row["stop"], fallbackTimeZone: fallbackTimeZone),
                  end > start else { continue }
            let summary = decodeText(row["description"], maxBytes: 8192) ?? decodeText(row["desc"], maxBytes: 8192)
            let subtitle = decodeText(row["subtitle"], maxBytes: 1024) ?? decodeText(row["sub_title"], maxBytes: 1024)
            let category = decodeText(row["category"], maxBytes: 256)
            parsed.append(EPGProgramme(channelID: channelID, title: title, start: start, end: end,
                                       subtitle: subtitle, summary: summary, category: category))
        }
        return normalize(parsed)
    }

    public static func parse(data: Data, channelID: String,
                             fallbackTimeZone: TimeZone = utcTimeZone) throws -> [EPGProgramme] {
        guard let json = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]),
              isValidResponse(json) else {
            throw IPTVError.invalidResponse
        }
        return parse(json, channelID: channelID, fallbackTimeZone: fallbackTimeZone)
    }

    /// Sorts by start time and deduplicates entries sharing the same start second
    /// (matching `EPGProgramme.id`), keeping the richer entry.
    public static func normalize(_ programmes: [EPGProgramme]) -> [EPGProgramme] {
        // A cached reply may predate the range check in moment().
        let valid = programmes.filter {
            !$0.title.isEmpty && $0.end > $0.start && $0.start.timeIntervalSince1970 >= -62_135_596_800
                && $0.end.timeIntervalSince1970 < firstSecondOfYear10000
        }
        let sorted = valid.sorted { a, b in
            if a.start != b.start { return a.start < b.start }
            if a.end != b.end { return a.end < b.end }
            return a.title < b.title
        }
        var result: [EPGProgramme] = []
        result.reserveCapacity(sorted.count)
        var lastSecond: Int64?
        for entry in sorted {
            let second = Int64(entry.start.timeIntervalSince1970)
            if lastSecond == second, let previous = result.last {
                // Prefer the entry with a summary, or the longer span.
                let preferNew = (previous.summary == nil && entry.summary != nil)
                    || (previous.summary == nil && entry.summary == nil && entry.end > previous.end)
                if preferNew { result[result.count - 1] = entry }
            } else {
                result.append(entry)
                lastSecond = second
            }
        }
        return result
    }

    private static func extractListings(_ response: Any) -> [[String: Any]]? {
        if let rows = XtreamClient.rows(response) { return rows }
        guard let object = response as? [String: Any], object["error"] == nil else { return nil }
        guard let raw = object["epg_listings"] else { return nil }
        if let indexed = raw as? [String: Any] { return XtreamClient.indexedRows(indexed) }
        return XtreamClient.rows(raw)
    }

    /// Decodes a provider text field: valid base64 UTF-8 without control characters
    /// is decoded; otherwise the trimmed plain text is preserved.
    static func decodeText(_ raw: Any?, maxBytes: Int = 4096) -> String? {
        guard let raw = raw as? String else { return nil }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return nil }
        let chosen: String
        if let decoded = decodeBase64(trimmed) {
            let cleaned = decoded.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !cleaned.isEmpty else { return nil }
            chosen = cleaned
        } else {
            chosen = trimmed
        }
        return capped(chosen, maxBytes: maxBytes)
    }

    private static func decodeBase64(_ text: String) -> String? {
        // Strip MIME line breaks only; any space or tab means plain text.
        var compact = ""
        compact.reserveCapacity(text.utf8.count)
        for byte in text.utf8 {
            if byte == 0x0A || byte == 0x0D { continue }
            let valid = (byte >= 65 && byte <= 90) || (byte >= 97 && byte <= 122)
                || (byte >= 48 && byte <= 57) || byte == 43 || byte == 47 || byte == 61
            guard valid else { return nil }
            compact.append(Character(UnicodeScalar(byte)))
        }
        guard !compact.isEmpty, compact.count.isMultiple(of: 4),
              let data = Data(base64Encoded: compact),
              let decoded = String(data: data, encoding: .utf8) else { return nil }
        // Reject accidental base64 decodes of short ASCII words (e.g. "Film") that
        // produce C0/C1 control characters.
        let hasControl = decoded.unicodeScalars.contains { scalar in
            let v = scalar.value
            return (v < 0x20 && v != 0x09 && v != 0x0A && v != 0x0D) || v == 0x7F || (0x80...0x9F).contains(v)
        }
        return hasControl ? nil : decoded
    }

    private static func capped(_ text: String, maxBytes: Int) -> String {
        guard text.utf8.count > maxBytes else { return XtreamClient.native(text) }
        var end = text.startIndex
        var count = 0
        for index in text.indices {
            let step = text[index].utf8.count
            if count + step > maxBytes { break }
            count += step
            end = text.index(after: index)
        }
        return XtreamClient.native(String(text[..<end]))
    }

    private static let firstSecondOfYear10000: TimeInterval = 253_402_300_800

    static func moment(timestamp: Any?, text: Any?, fallbackTimeZone: TimeZone = utcTimeZone) -> Date? {
        if let seconds = positiveTimestamp(timestamp), seconds < firstSecondOfYear10000 {
            return Date(timeIntervalSince1970: seconds)
        }
        if let raw = text as? String {
            return parseDateString(raw, fallbackTimeZone: fallbackTimeZone)
        }
        return nil
    }

    private static func positiveTimestamp(_ raw: Any?) -> TimeInterval? {
        switch raw {
        case let value as String:
            let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty, let number = Double(trimmed), number.isFinite, number > 0 else { return nil }
            return number
        case let value as NSNumber:
            // JSON booleans bridge as NSNumber; reject them.
            guard CFGetTypeID(value) != CFBooleanGetTypeID() else { return nil }
            let number = value.doubleValue
            guard number.isFinite, number > 0 else { return nil }
            return number
        default:
            return nil
        }
    }

    /// Parses `"yyyy-MM-dd HH:mm:ss"` (or ISO-8601 `"yyyy-MM-dd'T'HH:mm:ss"` with
    /// optional `Z` or `±HH:MM`/`±HHMM` suffix). When no timezone suffix is present,
    /// interprets the civil date in `fallbackTimeZone` (UTC by default).
    static func parseDateString(_ raw: String, fallbackTimeZone: TimeZone = utcTimeZone) -> Date? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        let bytes = Array(trimmed.utf8)
        guard bytes.count >= 19,
              bytes[4] == 45, bytes[7] == 45,
              (bytes[10] == 32 || bytes[10] == 84 || bytes[10] == 116),
              bytes[13] == 58, bytes[16] == 58 else { return nil }
        func digits(_ range: Range<Int>) -> Int? {
            var value = 0
            for i in range {
                let b = bytes[i]
                guard (48...57).contains(b) else { return nil }
                value = value * 10 + Int(b - 48)
            }
            return value
        }
        guard let y = digits(0..<4), let m = digits(5..<7), let d = digits(8..<10),
              let h = digits(11..<13), let min = digits(14..<16), let sec = digits(17..<19) else { return nil }
        let leap = y.isMultiple(of: 4) && (!y.isMultiple(of: 100) || y.isMultiple(of: 400))
        let lengths = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        guard y >= 1970, (1...12).contains(m), (1...lengths[m - 1]).contains(d),
              h < 24, min < 60, sec < 60 else { return nil }
        var tail = trimmed.dropFirst(19)
        // Skip optional fractional seconds (.123)
        if tail.first == "." {
            tail = tail.dropFirst()
            let fracCount = tail.prefix(while: { $0.isASCII && $0.isNumber }).count
            guard fracCount > 0 else { return nil }
            tail = tail.dropFirst(fracCount)
        }
        let zoneText = tail.trimmingCharacters(in: .whitespaces).uppercased()
        var explicitOffset: Int?
        if !zoneText.isEmpty {
            if zoneText == "Z" || zoneText == "UTC" || zoneText == "GMT" {
                explicitOffset = 0
            } else if let sign = zoneText.first, sign == "+" || sign == "-" {
                let rawZone = zoneText.dropFirst()
                let zoneDigits = rawZone.filter { $0 != ":" }
                guard (rawZone.count == 4 || (rawZone.count == 5 && rawZone.dropFirst(2).first == ":")),
                      zoneDigits.utf8.count == 4, zoneDigits.utf8.allSatisfy({ (48...57).contains($0) }),
                      let zh = Int(zoneDigits.prefix(2)), let zm = Int(zoneDigits.suffix(2)),
                      zh < 24, zm < 60 else { return nil }
                explicitOffset = (zh * 3600 + zm * 60) * (sign == "-" ? -1 : 1)
            } else {
                return nil
            }
        }
        if let offset = explicitOffset {
            let prior = y - 1
            let days = prior * 365 + prior / 4 - prior / 100 + prior / 400
                + lengths.prefix(m - 1).reduce(0, +) + d - 1 - 719162
            return Date(timeIntervalSince1970: TimeInterval(days * 86400 + h * 3600 + min * 60 + sec - offset))
        }
        if fallbackTimeZone.secondsFromGMT() == 0 && fallbackTimeZone.nextDaylightSavingTimeTransition == nil {
            let prior = y - 1
            let days = prior * 365 + prior / 4 - prior / 100 + prior / 400
                + lengths.prefix(m - 1).reduce(0, +) + d - 1 - 719162
            return Date(timeIntervalSince1970: TimeInterval(days * 86400 + h * 3600 + min * 60 + sec))
        }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = fallbackTimeZone
        return calendar.date(from: DateComponents(year: y, month: m, day: d, hour: h, minute: min, second: sec))
    }
}
