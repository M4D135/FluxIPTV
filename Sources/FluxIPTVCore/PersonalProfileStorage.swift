import Foundation
#if canImport(CommonCrypto)
import CommonCrypto
import Security
#endif

/// The principal profile keeps the application's original preferences domain.
/// Other profiles get independent domains; switching never copies preferences between them.
public enum PersonalProfileStorage {
    private static let lock = NSLock()
    nonisolated(unsafe) private static var selected = "principal"

    public static var defaults: UserDefaults {
        lock.lock()
        let id = selected
        lock.unlock()
        return defaults(for: id)
    }
    public static func defaults(for profileID: String) -> UserDefaults {
        if profileID == "principal" { return .standard }
        let name = (Bundle.main.bundleIdentifier ?? "DockIPTV") + ".profile." + profileID
        return UserDefaults(suiteName: name)!
    }
    public static func removeDomain(for id: String) {
        guard id != "principal" else { return }
        let domain = (Bundle.main.bundleIdentifier ?? "DockIPTV") + ".profile." + id
        UserDefaults.standard.removePersistentDomain(forName: domain)
    }
    public static func activate(_ id: String) {
        lock.lock()
        selected = id
        lock.unlock()
    }
}

/// A complete document is replaced atomically. A corrupt file is an error,
/// never a reason to reopen a previous adult session.
public struct PersonalLibraryStore {
    public let directory: URL
    /// Where a television keeps the files of the library. tvOS gives an
    /// application its preferences as its only lasting storage: it refuses
    /// Application Support and may purge Caches, which would drop the
    /// parental lock (the 0.9.66 could not open on an Apple TV, David, 13/12).
    private let preferences: UserDefaults?
    public init(directory: URL) { self.directory = directory; preferences = nil }
    /// Each file of the library becomes one value of these preferences,
    /// named after its path inside the library.
    public init(preferences: UserDefaults) {
        directory = URL(fileURLWithPath: "/PersonalLibrary", isDirectory: true)
        self.preferences = preferences
    }
    public static var application: Self {
        #if os(tvOS)
        return Self(preferences: UserDefaults(suiteName: (Bundle.main.bundleIdentifier ?? "DockIPTV") + ".personal-library")!)
        #else
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return Self(directory: base.appendingPathComponent(Bundle.main.bundleIdentifier ?? "DockIPTV")
            .appendingPathComponent("PersonalLibrary"))
        #endif
    }
    private var documentURL: URL { directory.appendingPathComponent("profiles.json") }
    private var lockURL: URL { directory.appendingPathComponent("parent.lock") }
    public func load() throws -> PersonalLibraryDocument {
        do { return try JSONDecoder().decode(PersonalLibraryDocument.self, from: contents(of: documentURL)).validated() }
        catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoSuchFileError {
            let initial = PersonalLibraryDocument()
            try save(initial)
            return initial
        }
    }
    /// What a title allowed to a child is known by: the name that its provider
    /// gave it, and its year and its number of TMDB once a list said them. A
    /// list that gives another year or another number under its number gives
    /// another title, whatever its key says; another name too, unless its key
    /// still says the same work (labels that change: « FR - », « 4K-FR - »).
    public struct TitleFacts: Codable, Equatable, Sendable {
        public var name: String
        public var year: Int?
        public var tmdb: String?
        /// The other names that its key gave it since: « The Lion King » for « Le Roi Lion ».
        public var also: [String]?
        public init(name: String, year: Int? = nil, tmdb: String? = nil, also: [String]? = nil) {
            self.name = name; self.year = year; self.tmdb = tmdb; self.also = also
        }
        /// Those of the title at `id`.
        public init?(_ id: String, in versions: CatalogVersions) {
            guard let item = versions.rawItem(id: id) else { return nil }
            name = item.name
            year = item.kind == .live ? nil : CatalogVersions.year(of: item, key: versions.key(for: id))
            tmdb = item.kind == .live ? nil : CatalogVersions.tmdb(of: item)
        }
        /// Whether the title at `id` is this one. `key`: the one that it was known by.
        public func agree(with versions: CatalogVersions, at id: String, key: String?) -> Bool {
            guard let now = TitleFacts(id, in: versions) else { return false }
            if let year, let other = now.year, other != year { return false }
            if let tmdb, let other = now.tmdb, other != tmdb { return false }
            // The year that its name writes, whatever its fields still say: that of the names that it
            // was known by, or else its own, which a date of release may put a year later.
            // « The Lion King (2019) » is not « Le Roi Lion (1994) ».
            if let written = CatalogVersions.title(of: now.name).year {
                let said = ([name] + (also ?? [])).compactMap { CatalogVersions.title(of: $0).year }
                if said.isEmpty ? year.map({ abs($0 - written) > 1 }) ?? false : said.contains(where: { $0 != written }) { return false }
            }
            // The same number of TMDB, under no other year: the same film, under any name.
            if let tmdb, now.tmdb == tmdb { return true }
            if knowsName(now.name) { return true }
            // Another name for the same work, its key says.
            guard let key else { return false }
            return key == versions.key(for: id)
        }
        /// Whether `name` is one of those that it was given.
        func knowsName(_ now: String) -> Bool { ([name] + (also ?? [])).contains { CatalogVersions.isSameTitle($0, now) } }
    }
    public struct WorkReferences: Codable, Equatable, Sendable {
        public var keys: [String: String] = [:]
        public var anchors: [String: String] = [:]
        /// The names of the titles allowed to a child that have no key: their
        /// provider gives neither a number nor a year to know them by.
        public var names: [String: String] = [:]
        /// What each title allowed to a child is known by.
        public var facts: [String: TitleFacts] = [:]
        public init(keys: [String: String] = [:], anchors: [String: String] = [:], names: [String: String] = [:],
                    facts: [String: TitleFacts] = [:]) {
            self.keys = keys; self.anchors = anchors; self.names = names; self.facts = facts
        }
        public init(from decoder: Decoder) throws {
            let fields = try decoder.container(keyedBy: CodingKeys.self)
            keys = try fields.decode([String: String].self, forKey: .keys)
            anchors = try fields.decode([String: String].self, forKey: .anchors)
            // Those written before 0.9.71 have none.
            names = try fields.decodeIfPresent([String: String].self, forKey: .names) ?? [:]
            facts = try fields.decodeIfPresent([String: TitleFacts].self, forKey: .facts) ?? [:]
        }
        /// A child is allowed a title, not a number: what the one that stands
        /// at `id` is known by from now on.
        /// - Returns: whether there was something to learn.
        public mutating func learn(_ id: String, from versions: CatalogVersions) -> Bool {
            guard let title = versions.rawItem(id: id) else { return false }
            // Nothing is learnt of a title from another one that took its place.
            if let known = facts[id], !known.agree(with: versions, at: id, key: keys[id]) { return false }
            let kept = keys[id]
            var learnt = false
            if kept == nil {
                let key = versions.key(for: id)
                if let name = names[id] {
                    // It has a key since: that of this title, not of one that took its place.
                    if let key, CatalogVersions.isSameTitle(name, title.name) { keys[id] = key; names[id] = nil; learnt = true }
                } else if let key { keys[id] = key; learnt = true } else { names[id] = title.name; learnt = true }
            }
            // Told by the title that was allowed, not by one that took its place; and by the key
            // that 0.9.70 kept of it, which may say more of it than a list that tells less.
            if facts[id] == nil, knows(title, in: versions), var known = TitleFacts(id, in: versions) {
                if let kept {
                    let told = CatalogVersions.told(by: kept)
                    known.year = known.year ?? told.year; known.tmdb = known.tmdb ?? told.tmdb
                }
                facts[id] = known; learnt = true
            }
            return learnt
        }
        /// What a list says of the titles allowed to a child that was not known
        /// of them yet: their year, their number of TMDB.
        /// - Returns: whether something was learnt.
        public mutating func confirm(_ versions: CatalogVersions) -> Bool {
            var changed = false
            for (id, known) in facts {
                guard known.agree(with: versions, at: id, key: keys[id]), let now = TitleFacts(id, in: versions) else { continue }
                var more = known
                if more.year == nil { more.year = now.year }
                if more.tmdb == nil { more.tmdb = now.tmdb }
                // Another name that its key gave it: the next list may give it under another key.
                if !known.knowsName(now.name) { more.also = Array(((known.also ?? []) + [now.name]).suffix(4)) }
                if more != known { facts[id] = more; changed = true }
            }
            return changed
        }
        /// Whether a title is still the one that was allowed under its number: as
        /// what its lists said of it; before they said anything, as its key.
        public func recognizes(_ item: IPTVItem, in versions: CatalogVersions) -> Bool {
            if let known = facts[item.id] { return known.agree(with: versions, at: item.id, key: keys[item.id]) }
            return knows(item, in: versions)
        }
        private func knows(_ item: IPTVItem, in versions: CatalogVersions) -> Bool {
            if let allowed = keys[item.id] {
                return allowed == versions.key(for: item.id) || versions.continues(allowed, at: item.id, certain: true)
            }
            return names[item.id].map { CatalogVersions.isSameTitle($0, item.name) } ?? true
        }
        /// What was kept of a work goes on with the title that still stands at
        /// its place, when the last list of `source` gives it another key.
        /// `renamed`: the new key of each of those works. `certain`: for a child,
        /// whose titles are known by what their lists said of them.
        public mutating func follow(_ versions: CatalogVersions, source: UUID, certain: Bool = false) -> (changed: Bool, renamed: [String: String]) {
            let scope = source.uuidString + "|"
            let lost = keys.filter { $0.value.hasPrefix(scope) && versions.representativeID(forKey: $0.value) == nil }
            var renamed: [String: String] = [:], changed = false
            func goesOn(_ id: String, _ former: String) -> Bool {
                guard certain, let known = facts[id] else { return versions.continues(former, at: id, certain: certain) }
                return known.agree(with: versions, at: id, key: nil)
            }
            for (id, former) in lost.sorted(by: { $0.key < $1.key }) where goesOn(id, former) {
                changed = true
                guard let key = versions.key(for: id) else { keys.removeValue(forKey: id); continue }
                keys[id] = key
                // Versions that part: the one that holds the position leads.
                if renamed[former] == nil || anchors[former] == id { renamed[former] = key }
            }
            // Those that are not in the list follow their work. For a child, what their former key said
            // of one that its lists never told goes into what it is known by: the year and the number
            // of TMDB of a version that 0.9.70 kept come back with it; not the name of another one.
            func follows(_ id: String, _ former: String, to key: String) {
                if certain, facts[id] == nil {
                    let told = CatalogVersions.told(by: former)
                    if told.year != nil || told.tmdb != nil {
                        facts[id] = TitleFacts(name: names[id] ?? told.name ?? "", year: told.year, tmdb: told.tmdb)
                    }
                }
                keys[id] = key
            }
            for (id, former) in lost where keys[id] == former { if let key = renamed[former] { follows(id, former, to: key) } }
            for (former, key) in renamed {
                guard let anchor = anchors.removeValue(forKey: former) else { continue }
                if anchors[key] == nil { anchors[key] = anchor }
            }
            // A title allowed to a child that the list names otherwise, while a version that the
            // child may not open keeps its former key: its key goes with it all the same, and where
            // its progress stands.
            guard certain else { return (changed, renamed) }
            var moved: [String: String] = [:]
            for (id, known) in facts.sorted(by: { $0.key < $1.key }) {
                guard let former = keys[id], former.hasPrefix(scope), lost[id] == nil, versions.key(for: id) != former,
                      known.agree(with: versions, at: id, key: nil) else { continue }
                changed = true
                guard let key = versions.key(for: id) else { keys.removeValue(forKey: id); continue }
                keys[id] = key
                if anchors[former] == id, anchors[key] == nil { anchors[key] = anchors.removeValue(forKey: former) }
                if moved[former] == nil { moved[former] = key }
                // The version that the child chose follows too.
                if renamed[former] == nil { renamed[former] = key }
            }
            // Those that are in no list go with the work of the versions that the child may open, and
            // where its progress stands: the one that keeps the former key is not for the child.
            for (id, former) in keys.sorted(by: { $0.key < $1.key }) where lost[id] == nil && versions.rawItem(id: id) == nil {
                guard let key = moved[former] else { continue }
                follows(id, former, to: key)
                if anchors[former] == id, anchors[key] == nil { anchors[key] = anchors.removeValue(forKey: former) }
            }
            return (changed, renamed)
        }
    }
    private func referenceFile(_ profileID: String) throws -> URL {
        try PersonalLibraryValidation.id(profileID)
        // Preserve case on case-insensitive volumes and support all validated ID lengths.
        let hex = profileID.utf8.map { String(format: "%02x", $0) }.joined()
        var path = directory.appendingPathComponent("works", isDirectory: true)
        var tail = hex[...]
        while tail.count > 128 {
            path.appendPathComponent(String(tail.prefix(128)), isDirectory: true)
            tail = tail.dropFirst(128)
        }
        return path.appendingPathComponent(String(tail) + ".json")
    }
    public func workReferences(for id: String) throws -> WorkReferences? {
        do { return try JSONDecoder().decode(WorkReferences.self, from: contents(of: referenceFile(id))) }
        catch let e as NSError where e.domain == NSCocoaErrorDomain && e.code == NSFileReadNoSuchFileError { return nil }
    }
    public func saveWorkReferences(_ value: WorkReferences, for id: String) throws {
        try write(JSONEncoder().encode(value), to: referenceFile(id))
    }
    public func removeWorkReferences(for id: String) throws {
        let url = try referenceFile(id)
        if exists(url) { try remove(url) }
    }
    public func captureLegacy(_ preferences: UserDefaults, keys: [String]) throws {
        let path = directory.appendingPathComponent("principal-before-migration.plist")
        guard !exists(path) else { return }
        var values: [String: Any] = [:]
        for key in keys { values[key] = preferences.object(forKey: key) }
        let bytes = try PropertyListSerialization.data(fromPropertyList: values, format: .binary, options: 0)
        try write(bytes, to: path)
    }
    public func save(_ document: PersonalLibraryDocument) throws {
        let value = try document.validated()
        try write(JSONEncoder().encode(value), to: documentURL)
    }
    private func write(_ data: Data, to url: URL) throws {
        if let preferences {
            let name = key(url)
            let packed = try Self.pack(data)
            try ensureRoom(for: name, count: packed.count, in: preferences)
            preferences.set(packed, forKey: name)
            return
        }
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true,
                                               attributes: [.posixPermissions: 0o700])
        try data.write(to: url, options: .atomic)
    }
    /// A missing value reads as a missing file, which every caller already
    /// tells apart from a damaged one.
    func contents(of url: URL) throws -> Data {
        guard let preferences else { return try Data(contentsOf: url) }
        guard let value = preferences.object(forKey: key(url)) else { throw CocoaError(.fileReadNoSuchFile) }
        guard let packed = value as? Data, let data = try? Self.unpack(packed) else { throw CocoaError(.fileReadCorruptFile) }
        return data
    }
    /// tvOS stops an application that writes more than 1 MiB in one domain of
    /// preferences: on its simulator, two values of 600 KiB in one domain
    /// abort the writer, 900 KiB in each of two domains pass (13/12). The
    /// library refuses before, and keeps what it had.
    static let preferencesBudget = 768 * 1024
    private static let keyPrefix = "dockiptv.library"
    private func ensureRoom(for name: String, count: Int, in preferences: UserDefaults) throws {
        var total = name.utf8.count + count
        for (other, value) in preferences.dictionaryRepresentation() where other.hasPrefix(Self.keyPrefix) && other != name {
            total += other.utf8.count + ((value as? Data)?.count ?? 0)
        }
        guard total <= Self.preferencesBudget else {
            throw PersonalLibraryError.invalid("La bibliothèque personnelle dépasse la place que l’Apple TV lui laisse (\(total / 1024) Ko sur \(Self.preferencesBudget / 1024)).")
        }
    }
    /// The identifiers repeat their source: compressed, the library takes a
    /// fraction of that place. Apple's systems only; a test on Linux keeps the
    /// bytes as they are.
    private static func pack(_ data: Data) throws -> Data {
        #if canImport(Darwin)
        return try (data as NSData).compressed(using: .lzfse) as Data
        #else
        return data
        #endif
    }
    private static func unpack(_ data: Data) throws -> Data {
        #if canImport(Darwin)
        return try (data as NSData).decompressed(using: .lzfse) as Data
        #else
        return data
        #endif
    }
    private func exists(_ url: URL) -> Bool {
        guard let preferences else { return FileManager.default.fileExists(atPath: url.path) }
        return preferences.object(forKey: key(url)) != nil
    }
    private func remove(_ url: URL) throws {
        guard let preferences else { return try FileManager.default.removeItem(at: url) }
        preferences.removeObject(forKey: key(url))
    }
    private func key(_ url: URL) -> String {
        Self.keyPrefix + String(url.standardizedFileURL.path.dropFirst(directory.standardizedFileURL.path.count))
    }

    private struct ParentLock: Codable { var salt: Data; var digest: Data; var failures = 0; var retryAfter: Date? }
    public var hasParentLock: Bool { exists(lockURL) }
    public func createParentLock(pin: String) throws {
        guard !hasParentLock, (4...12).contains(pin.utf8.count), pin.utf8.allSatisfy({ (48...57).contains($0) }) else {
            throw PersonalLibraryError.invalid("Choisissez un code de 4 à 12 chiffres.")
        }
        #if canImport(CommonCrypto)
        var salt = [UInt8](repeating: 0, count: 16)
        guard SecRandomCopyBytes(kSecRandomDefault, salt.count, &salt) == errSecSuccess else { throw lockError }
        let value = ParentLock(salt: Data(salt), digest: try derive(pin: pin, salt: Data(salt)))
        try write(JSONEncoder().encode(value), to: lockURL)
        #else
        throw lockError
        #endif
    }
    private var lockError: PersonalLibraryError { .invalid("Verrou parental indisponible.") }
    public func verify(pin: String, now: Date = Date()) throws {
        var value = try JSONDecoder().decode(ParentLock.self, from: contents(of: lockURL))
        guard value.retryAfter.map({ $0 <= now }) ?? true else { throw PersonalLibraryError.invalid("Patientez avant un nouvel essai.") }
        guard value.salt.count == 16, value.digest.count == 32, (0...20).contains(value.failures) else { throw lockError }
        let candidate = try derive(pin: pin, salt: value.salt)
        let difference = zip(candidate, value.digest).reduce(UInt8(0)) { $0 | ($1.0 ^ $1.1) }
        if difference == 0 {
            value.failures = 0; value.retryAfter = nil
        } else {
            value.failures = min(20, value.failures + 1)
            if value.failures >= 3 { value.retryAfter = now.addingTimeInterval(min(3600, pow(2, Double(value.failures - 3)) * 30)) }
        }
        try write(JSONEncoder().encode(value), to: lockURL)
        guard difference == 0 else { throw PersonalLibraryError.invalid("Code parental incorrect.") }
    }
    private func derive(pin: String, salt: Data) throws -> Data {
        #if canImport(CommonCrypto)
        var result = [UInt8](repeating: 0, count: 32)
        let status = salt.withUnsafeBytes { bytes in
            CCKeyDerivationPBKDF(CCPBKDFAlgorithm(kCCPBKDF2), pin, pin.utf8.count,
                                  bytes.bindMemory(to: UInt8.self).baseAddress, salt.count,
                                  CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256), 210_000, &result, 32)
        }
        guard status == kCCSuccess else { throw lockError }
        return Data(result)
        #else
        throw lockError
        #endif
    }
}
