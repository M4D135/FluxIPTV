import Foundation

/// Portable provider references identify a type within an explicitly paired source.
/// Metadata and display names are never used to guess the identity of a title.
public enum PersonalBackupTransfer {
    public struct Preview {
        public var summary: PersonalBackupSummary
        public var profiles: [PersonalProfile]
        public var sourceAliases: [String]
        public var matched: Int
        public var missing: Int
        public var ambiguous: Int
    }

    private static func unresolved(_ id: String) -> String {
        if let alias = id.split(separator: ":", maxSplits: 1).first.flatMap({ UUID(uuidString: String($0)) }),
           let tail = id.split(separator: ":", maxSplits: 1).last,
           localID(String(tail), source: alias) != nil { return "unresolved:" + id }
        if id.range(of: "^unresolved:[a-f0-9]{1,64}$", options: .regularExpression) != nil { return id }
        return "unresolved:" + StableID.hash(id)
    }

    public static func portableID(_ id: String) -> String {
        if id.hasPrefix("unresolved:") {
            let ref = String(id.dropFirst("unresolved:".count))
            if let split = ref.firstIndex(of: ":"), let alias = UUID(uuidString: String(ref[..<split])),
               localID(String(ref[ref.index(after: split)...]), source: alias) != nil { return ref }
            return unresolved(id)
        }
        if id.hasPrefix("version:") {
            let raw = String(id.dropFirst("version:".count))
            let parts = raw.split(separator: ":", maxSplits: 1)
            if let first = parts.first, UUID(uuidString: String(first)) != nil {
                let ref = portableID(raw).components(separatedBy: ":")
                if ref.count == 2, ref[0] != "unresolved" { return ref[0] + ":version-" + ref[1] }
            }
            return "unresolved:" + StableID.hash(id)
        }
        // A season kept in the dock goes with its series.
        if let (series, number) = DockShortcut.season(of: id) {
            let ref = portableID(series)
            guard !ref.hasPrefix("unresolved:"), let split = ref.firstIndex(of: ":") else { return unresolved(id) }
            return ref[...split] + "season-\(number)-" + ref[ref.index(after: split)...]
        }
        let v = id.components(separatedBy: ":")
        guard let first = v.first, let alias = UUID(uuidString: first)?.uuidString.lowercased() else {
            return unresolved(id)
        }
        let digits: (String) -> Bool = { !$0.isEmpty && $0.count <= 32 && $0.utf8.allSatisfy { (48...57).contains($0) } }
        if v.count == 3, ["movie", "live", "series"].contains(v[1]), digits(v[2]) {
            return alias + ":" + v[1] + "-" + v[2]
        }
        if v.count == 5, v[1] == "series", v[3] == "episode", digits(v[2]), digits(v[4]) {
            return alias + ":episode-" + v[2] + "-" + v[4]
        }
        if v.count == 3, v[1] == "m3u", v[2].range(of: "^[a-f0-9]{1,16}$", options: .regularExpression) != nil {
            return alias + ":m3u-apple-" + v[2]
        }
        return unresolved(id)
    }

    private static func localID(_ tail: String, source: UUID) -> String? {
        if tail.hasPrefix("version-") {
            let media = String(tail.dropFirst("version-".count))
            guard !media.hasPrefix("version-"), let local = localID(media, source: source) else { return nil }
            return "version:" + local
        }
        if tail.hasPrefix("season-") {
            let parts = tail.split(separator: "-", maxSplits: 2)
            guard parts.count == 3, let number = Int(parts[1]), (0...9999).contains(number), !parts[2].hasPrefix("season-"),
                  let local = localID(String(parts[2]), source: source) else { return nil }
            return "season:\(number):" + local
        }
        let v = tail.components(separatedBy: "-")
        let prefix = source.uuidString + ":"
        let candidate: String
        let digits: (String) -> Bool = { !$0.isEmpty && $0.count <= 32 && $0.utf8.allSatisfy { (48...57).contains($0) } }
        if v.count == 2, ["movie", "live", "series"].contains(v[0]), digits(v[1]) {
            candidate = prefix + v[0] + ":" + v[1]
        } else if v.count == 3, v[0] == "episode", digits(v[1]), digits(v[2]) {
            candidate = prefix + "series:" + v[1] + ":episode:" + v[2]
        } else if v.count == 3, v[0] == "m3u", v[1] == "apple", v[2].range(of: "^[a-f0-9]{1,16}$", options: .regularExpression) != nil {
            candidate = prefix + "m3u:" + v[2]
        } else { return nil }
        return candidate
    }

    public static func exporting(_ profiles: [PersonalProfile]) throws -> Data {
        let portable = profiles.map { profile in
            var result = rewrite(profile, item: portableID, tracking: portableID, source: { $0.hasPrefix("unresolved:") ? String($0.dropFirst("unresolved:".count)).lowercased() : $0.lowercased() })
            // Native history only stores the episode ID. The web home shelf needs its parent too.
            for i in result.portableState.history.indices where result.portableState.history[i].seriesID == nil {
                let id = result.portableState.history[i].id
                if let marker = id.range(of: ":episode-"), let end = id[marker.upperBound...].firstIndex(of: "-") {
                    result.portableState.history[i].seriesID = id[..<marker.lowerBound] + ":series-" + id[marker.upperBound..<end]
                }
            }
            // Custom artwork may carry opaque credentials even in a path component.
            // Export only the known public TMDB image format.
            for index in result.overrides.indices {
                if let text = result.overrides[index].artworkURL,
                   text.range(of: "^https://image\\.tmdb\\.org/t/p/(?:original|w[0-9]+)/[A-Za-z0-9_-]+\\.(?:jpg|jpeg|png|webp)$", options: .regularExpression) == nil {
                    result.overrides[index].artworkURL = nil
                }
            }
            result.overrides.removeAll { $0.title == nil && $0.synopsis == nil && $0.artworkURL == nil && $0.tmdbID == nil }
            return result
        }
        return try PersonalBackup(profiles: portable).encoded()
    }

    public static func preview(_ data: Data, pairing: [String: UUID], contains: (String) -> Bool) throws -> Preview {
        let backup = try PersonalBackup.preview(data)
        let matching = Dictionary(grouping: pairing.keys, by: { pairing[$0]! })
        var aliases = Set<String>(), found = Set<String>(), absent = Set<String>(), ambiguous = Set<String>()
        func source(_ value: String) -> String {
            let key = value.lowercased()
            aliases.insert(key)
            guard let mapped = pairing[key], matching[mapped]?.count == 1 else { return "unresolved:" + key }
            return mapped.uuidString
        }
        var availability = [String: Bool]()
        func known(_ id: String) -> Bool {
            if let cached = availability[id] { return cached }
            let present = contains(id)
            availability[id] = present
            return present
        }
        func route(_ id: String, tracking: Bool) -> String {
            let v = id.split(separator: ":", maxSplits: 1).map(String.init)
            guard v.count == 2, UUID(uuidString: v[0]) != nil else { absent.insert(id); return unresolved(id) }
            let alias = v[0].lowercased()
            aliases.insert(alias)
            guard let target = pairing[alias] else { absent.insert(id); return unresolved(id) }
            guard matching[target]?.count == 1 else { ambiguous.insert(id); return unresolved(id) }
            guard let mapped = localID(v[1], source: target) else { absent.insert(id); return unresolved(id) }
            let mediaID = mapped.hasPrefix("version:") ? String(mapped.dropFirst("version:".count)) : DockShortcut.season(of: mapped)?.series ?? mapped
            // The catalogue lists series before their episodes are loaded. Only history and
            // observations may use the paired parent. Permissions still need an exact match.
            if tracking, v[1].hasPrefix("episode-"), let separator = mapped.range(of: ":episode:"),
               known(String(mapped[..<separator.lowerBound])) {
                found.insert(id)
                return mapped
            }
            guard known(mediaID) else { absent.insert(id); return unresolved(target.uuidString.lowercased() + ":" + v[1]) }
            found.insert(id)
            return mapped
        }
        let profiles = backup.profiles.map {
            rewrite($0, item: { route($0, tracking: false) }, tracking: { route($0, tracking: true) }, source: source)
        }
        // An episode used for both tracking and permissions may still need pairing.
        found.subtract(absent)
        return Preview(summary: backup.summary, profiles: profiles, sourceAliases: aliases.sorted(), matched: found.count, missing: absent.count, ambiguous: ambiguous.count)
    }

    private static func rewrite(_ profile: PersonalProfile, item: (String) -> String,
                                tracking: (String) -> String, source: (String) -> String) -> PersonalProfile {
        var p = profile
        p.allowedIDs = Set(p.allowedIDs.map(item))
        p.hiddenIDs = Set(p.hiddenIDs.map(item))
        for i in p.hiddenGroups.indices { p.hiddenGroups[i].sourceID = source(p.hiddenGroups[i].sourceID) }
        for i in p.collections.indices { p.collections[i].itemIDs = p.collections[i].itemIDs.map(item) }
        for i in p.followedSeries.indices {
            var f = p.followedSeries[i]
            f.id = item(f.id)
            f.sourceID = source(f.sourceID)
            f.episodeIDs = f.episodeIDs.map(tracking)
            f.newEpisodeIDs = f.newEpisodeIDs.map(tracking)
            p.followedSeries[i] = f
        }
        for i in p.overrides.indices { p.overrides[i].id = item(p.overrides[i].id) }
        for i in p.smartShelves.indices {
            if let id = p.smartShelves[i].sourceID {
                if let paired = UUID(uuidString: source(id.uuidString)) { p.smartShelves[i].sourceID = paired }
                else { p.smartShelves[i].enabled = false }
            }
        }
        for i in p.portableState.favoriteLists.indices { p.portableState.favoriteLists[i].itemIDs = p.portableState.favoriteLists[i].itemIDs.map(item) }
        for i in p.portableState.dockSections.indices { p.portableState.dockSections[i].itemIDs = p.portableState.dockSections[i].itemIDs.map(item) }
        for i in p.portableState.history.indices {
            p.portableState.history[i].id = tracking(p.portableState.history[i].id)
            p.portableState.history[i].seriesID = p.portableState.history[i].seriesID.map(item)
        }
        return p
    }
}
