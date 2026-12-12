import Foundation

/// A provider's explicit archive capability. A day-count badge alone is not
/// enough to construct a URL. Older catalogues decode with no capability.
public struct IPTVCatchup: Hashable, Codable, Sendable {
    public enum Kind: String, Codable, Sendable { case xtream, template }
    public let kind: Kind
    public let days: Int
    public let mode: String?
    public let template: String?
    public let timeZoneID: String?
    public let correctionSeconds: Int?

    public init(kind: Kind, days: Int, mode: String? = nil, template: String? = nil, correctionSeconds: Int = 0, timeZoneID: String? = nil) {
        self.kind = kind
        self.days = min(90, max(0, days))
        self.mode = mode
        self.template = template
        self.timeZoneID = timeZoneID
        self.correctionSeconds = min(86_400, max(-86_400, correctionSeconds))
    }
}

/// Archive URLs follow the provider's Xtream route or its M3U template.
/// Supported M3U substitutions follow kodi-pvr/pvr.iptvsimple's README.
/// Unknown modes/tokens are refused rather than guessed. No request is made here.
public enum CatchupPlayback {
    public static func isAvailable(channel: IPTVItem, programme: EPGProgramme, now: Date = Date()) -> Bool {
        guard channel.kind == .live, let capability = channel.catchup, capability.days > 0,
              programme.start < now, programme.end > programme.start,
              programme.end.timeIntervalSince(programme.start) <= 86_400,
              programme.start >= now.addingTimeInterval(-Double(capability.days) * 86_400) else { return false }
        if capability.kind == .xtream { return channel.xtreamStreamID?.isEmpty == false || capability.mode == "xc" }
        guard ["default", "append", "shift"].contains(capability.mode ?? "default"),
              let template = capability.template, template.count <= 8192,
              template.contains("{") else { return false }
        return true
    }

    public static func url(channel: IPTVItem, programme: EPGProgramme, liveURL: URL, now: Date = Date()) -> URL? {
        guard isAvailable(channel: channel, programme: programme, now: now), let capability = channel.catchup,
              let live = try? IPTVURL.validated(liveURL.absoluteString) else { return nil }
        let length = min(programme.end, now).timeIntervalSince(programme.start)
        guard length >= 1 else { return nil }
        let start = programme.start.addingTimeInterval(Double(capability.correctionSeconds ?? 0))
        let end = start.addingTimeInterval(length)
        var calendar = Calendar(identifier: .gregorian)
        if let identifier = capability.timeZoneID {
            guard let zone = TimeZone(identifier: identifier) else { return nil }
            calendar.timeZone = zone
            // The archive route carries a wall clock without a UTC offset.
            // Neither occurrence of a repeated local time identifies one programme.
            let offset = zone.secondsFromGMT(for: start)
            for day in [-86_400.0, 86_400.0] {
                let otherOffset = zone.secondsFromGMT(for: start.addingTimeInterval(day))
                if otherOffset != offset,
                   zone.secondsFromGMT(for: start.addingTimeInterval(Double(offset - otherOffset))) == otherOffset { return nil }
            }
        } else {
            calendar.timeZone = TimeZone(secondsFromGMT: 0)!
        }
        let components = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: start)
        func padded(_ n: Int?) -> String { String(format: "%02d", n ?? 0) }
        let stamp = "\(components.year ?? 1970)-\(padded(components.month))-\(padded(components.day)):\(padded(components.hour))-\(padded(components.minute))"
        if capability.kind == .xtream {
            // Only a canonical live URL built from this configured source is
            // accepted, with the same stream identifier. Never a guessed host.
            guard var parts = URLComponents(url: live, resolvingAgainstBaseURL: false),
                  let streamID = channel.xtreamStreamID ?? live.lastPathComponent.split(separator: ".").first.map(String.init),
                  !streamID.isEmpty, streamID.allSatisfy(\.isNumber) else { return nil }
            var path = parts.percentEncodedPath.split(separator: "/").map(String.init)
            guard path.count >= 4, path[path.count - 4] == "live",
                  path.last?.split(separator: ".").first.map(String.init) == streamID,
                  !path[path.count - 3].isEmpty, !path[path.count - 2].isEmpty else { return nil }
            let credentials = Array(path.suffix(3).prefix(2))
            path.removeLast(4)
            path += ["timeshift"] + credentials + [String(Int(ceil(length / 60))), stamp, streamID + ".ts"]
            parts.percentEncodedPath = "/" + path.joined(separator: "/")
            parts.query = nil
            parts.fragment = nil
            return parts.url
        }
        guard var template = capability.template else { return nil }
        let seconds = Int(programme.start.timeIntervalSince1970) + (capability.correctionSeconds ?? 0)
        let values = ["utc": String(seconds), "utcend": String(Int(end.timeIntervalSince1970)),
                      "lutc": String(Int(now.timeIntervalSince1970)), "duration": String(Int(ceil(length))),
                      "Y": String(components.year ?? 1970), "m": padded(components.month), "d": padded(components.day),
                      "H": padded(components.hour), "M": padded(components.minute), "S": padded(components.second)]
        for (alias, key) in [("start", "utc"), ("end", "utcend"), ("now", "lutc"), ("timestamp", "lutc"), ("duration", "duration")] {
            template = template.replacingOccurrences(of: "${\(alias)}", with: values[key]!)
        }
        for (key, value) in values { template = template.replacingOccurrences(of: "{\(key)}", with: value) }
        if let regex = try? NSRegularExpression(pattern: #"\{duration:([1-9][0-9]{0,5})\}"#) {
            let matches = regex.matches(in: template, range: NSRange(template.startIndex..., in: template)).reversed()
            for match in matches {
                guard let range = Range(match.range, in: template), let divisorRange = Range(match.range(at: 1), in: template),
                      let divisor = Double(template[divisorRange]) else { return nil }
                template.replaceSubrange(range, with: String(Int(ceil(length / divisor))))
            }
        }
        guard !template.contains("{"), !template.contains("}"), !template.contains("\n"), !template.contains("\r") else { return nil }
        if ["append", "shift"].contains(capability.mode ?? "default") {
            guard template.hasPrefix("?") || template.hasPrefix("&") else { return nil }
            var base = live.absoluteString.components(separatedBy: "#")[0]
            let suffix = String(template.dropFirst())
            base += (live.query == nil ? "?" : "&") + suffix
            return try? IPTVURL.validated(base)
        }
        return try? IPTVURL.validated(template)
    }

    /// An archive has its own bookmark; opening it never changes the channel's
    /// live identity or stores credentials in a second catalogue.
    public static func item(channel: IPTVItem, programme: EPGProgramme, liveURL: URL, now: Date = Date()) -> IPTVItem? {
        guard let url = url(channel: channel, programme: programme, liveURL: liveURL, now: now) else { return nil }
        return IPTVItem(id: "replay:\(channel.id):\(Int(programme.start.timeIntervalSince1970))", sourceID: channel.sourceID,
                        name: programme.title, group: channel.name, logoURL: channel.logoURL, kind: .movie,
                        directURL: url, xtreamStreamID: nil, fileExtension: url.pathExtension,
                        details: IPTVDetails(synopsis: programme.summary,
                                             duration: String(Int(ceil(programme.end.timeIntervalSince(programme.start) / 60)))))
    }
}
