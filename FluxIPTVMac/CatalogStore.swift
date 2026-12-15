import Foundation
import CryptoKit

/// tvOS enforces its limit on the entire domain, including the principal profile.
enum LibraryPreferences {
    static func fits(_ value: Any, key: String, in defaults: UserDefaults, profile: String = "principal") -> Bool {
        #if os(tvOS)
        let name = Bundle.main.bundleIdentifier.map { profile == "principal" ? $0 : $0 + ".profile." + profile }
        var domain = name.map { defaults.persistentDomain(forName: $0) ?? [:] } ?? defaults.dictionaryRepresentation()
        let previous = domain.updateValue(value, forKey: key)
        guard let bytes = try? PropertyListSerialization.data(fromPropertyList: domain, format: .binary, options: 0) else { return false }
        if bytes.count <= PersonalLibraryStore.preferencesBudget { return true }
        // Let older, larger domains shrink when a source or a list is removed.
        guard let previous, bytes.count < 1024 * 1024 else { return false }
        domain[key] = previous
        return bytes.count < ((try? PropertyListSerialization.data(fromPropertyList: domain, format: .binary, options: 0).count) ?? 0)
        #else
        return true
        #endif
    }

    @discardableResult
    static func store(_ value: Any, key: String, in defaults: UserDefaults, profile: String = "principal") -> Bool {
        guard fits(value, key: key, in: defaults, profile: profile) else { return false }
        defaults.set(value, forKey: key)
        return true
    }
}

/// The list of a source, kept on the device between two updates: "mise à jour playlist on doit
/// pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12) and "la liste doit se lancer une fois
/// par jour ou une fois tous les 3 jours ou à chaque demarage, on doit pouvoir choisir ça et ça
/// doit fonctionner" (David, 7/12). It was read again at its provider each time the application
/// opened. Its addresses carry the identifiers of the account: the file is sealed with a key made
/// of those identifiers (`secret`, what opens the source), so that it says nothing to whoever has
/// not them.
actor CatalogStore {
    struct Kept: Sendable {
        let fetched: Date
        let items: [IPTVItem]
        let guideURL: URL?
        /// The seal of its file, where it was written as the versions before
        /// 0.9.71 wrote it: it is worth writing again, the next launch then
        /// reads it ten times faster.
        var former: Data?
        var isFormer: Bool { former != nil }
    }

    /// The list as it was written before 0.9.71.
    private struct Stored: Codable {
        let version: Int
        let build: String
        let fetched: Date
        let guide: String?
        let items: [IPTVItem]
    }

    /// "launch", "1", "3" or "manual", as in the web application.
    static let refreshKey = "fluxiptv.list.refresh"
    static let choices = ["launch", "1", "3", "manual"]
    static func choice(_ stored: String?) -> String { stored.flatMap { choices.contains($0) ? $0 : nil } ?? "1" }
    /// How old a kept list may be before its provider is asked again; nil when only its user asks.
    static func maximumAge(_ stored: String?) -> TimeInterval? {
        switch choice(stored) {
        case "manual": return nil
        case "3": return 3 * 86400
        case "launch": return 0
        default: return 86400
        }
    }
    /// Whether the provider is due for a kept list read at `fetched`.
    static func isDue(_ fetched: Date, choice stored: String?, now: Date = Date()) -> Bool {
        let age = now.timeIntervalSince(fetched)
        // A clock set back since the list was read says nothing of its age.
        guard age >= -60 else { return true }
        guard let limit = maximumAge(stored) else { return false }
        // A launch is due even within the clock-skew tolerance.
        return limit == 0 || age >= limit
    }
    /// Whether an application left open asks its provider again: when it comes back to the front
    /// and every hour. "À chaque démarrage" (David, 7/12) is asked of a launch, not of a return to
    /// the front, so a list kept under it is never due while the application is open.
    static func isDueWhileOpen(_ fetched: Date, choice stored: String?, now: Date = Date()) -> Bool {
        choice(stored) == "launch" ? false : isDue(fetched, choice: stored, now: now)
    }
    /// The format of the lists kept as a text, which are still read. `PackedCatalog` writes the
    /// others, and says which way it wrote them; a list of any other format is read again at its
    /// provider, and the file of the format before is let go (David, 7/12).
    static let formerVersion = 1
    /// When the list of a source was last kept. The date lives in UserDefaults and not only in the
    /// file: a television purges its Caches, and its due date stays true (David, 7/12).
    nonisolated static func fetchedKey(_ id: UUID) -> String { "fluxiptv.list.fetched." + id.uuidString }

    private let directory: URL
    private let build: String
    private let maxStoredBytes = 256 * 1024 * 1024

    init(directory: URL? = nil, build: String? = nil) {
        if let directory {
            self.directory = directory
        } else {
            #if os(tvOS)
            // A television keeps its list in Caches, which the system may purge; its date in
            // UserDefaults keeps the due date true (David, 7/12).
            self.directory = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("FluxCatalogues", isDirectory: true)
            #else
            // A Mac and an iPhone keep their list out of Caches, which the system may purge, and
            // out of the backup: the file carries the addresses of an account (David, 7/12).
            self.directory = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("FluxCatalogues", isDirectory: true)
            #endif
        }
        // The build is written inside the list, which says who read it; the name of the file does
        // not carry it, so that the list of the build before is read again when its format has not
        // changed (David, 7/12).
        self.build = build ?? (Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "")
    }

    /// The list of a source, by its source: it survives the builds of the application.
    private nonisolated func file(_ id: UUID) -> URL { directory.appendingPathComponent("\(id.uuidString).flux") }

    /// Every file of a source, however the builds before named it.
    private func files(_ id: UUID) -> [URL] {
        let kept = (try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)) ?? []
        return kept.filter { $0.lastPathComponent.hasPrefix(id.uuidString + ".") }
    }

    private func key(_ id: UUID, _ secret: String) -> SymmetricKey {
        HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: Data(secret.utf8)), salt: Data(id.uuidString.utf8),
                               info: Data("flux catalogue 1".utf8), outputByteCount: 32)
    }

    /// When the list kept of a source was sealed, without opening it: the date of UserDefaults
    /// first, which a purged file of a television leaves behind, then the file of the builds
    /// before, for a list kept before that date was written.
    nonisolated func keptDate(_ id: UUID) -> Date? {
        if let kept = UserDefaults.standard.object(forKey: Self.fetchedKey(id)) as? Date { return kept }
        let kept = (try? FileManager.default.contentsOfDirectory(at: directory,
                                                                 includingPropertiesForKeys: [.contentModificationDateKey])) ?? []
        return kept.filter { $0.lastPathComponent.hasPrefix(id.uuidString + ".") }
            .compactMap { try? $0.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate }
            .max()
    }

    /// Whether a list of this source is there to be opened. Its date alone does
    /// not say it: a television purges its Caches, and the date stays.
    nonisolated func holds(_ id: UUID) -> Bool { FileManager.default.fileExists(atPath: file(id).path) }

    func read(_ id: UUID, secret: String) -> Kept? {
        let path = file(id)
        guard !Task.isCancelled,
              let info = try? path.resourceValues(forKeys: [.fileSizeKey]), let size = info.fileSize, size <= maxStoredBytes,
              let sealed = try? Data(contentsOf: path, options: .mappedIfSafe), sealed.count <= maxStoredBytes, !Task.isCancelled,
              let box = try? AES.GCM.SealedBox(combined: sealed),
              let data = try? AES.GCM.open(box, using: key(id, secret)), !Task.isCancelled else { return nil }
        if let list = PackedCatalog(data) {
            return list.items.isEmpty ? nil : Kept(fetched: list.fetched, items: list.items, guideURL: list.guide.flatMap(URL.init(string:)))
        }
        guard let stored = try? JSONDecoder().decode(Stored.self, from: data),
              stored.version == Self.formerVersion, !stored.items.isEmpty else { return nil }
        return Kept(fetched: stored.fetched, items: stored.items, guideURL: stored.guide.flatMap(URL.init(string:)), former: box.tag)
    }
    /// The seal of the file of a source as it is now, its last bytes.
    private func seal(of id: UUID) -> Data? {
        guard let handle = try? FileHandle(forReadingFrom: file(id)) else { return nil }
        defer { try? handle.close() }
        guard let end = try? handle.seekToEnd(), end >= 16 else { return nil }
        try? handle.seek(toOffset: end - 16)
        return try? handle.readToEnd()
    }

    /// When the list was sealed, or nil when the device could not keep it: the list in memory stays usable.
    /// `fetched`: when its provider gave it, for a list that is only written again.
    @discardableResult
    func write(_ items: [IPTVItem], guideURL: URL?, id: UUID, secret: String, fetched: Date = Date()) -> Date? {
        guard !Task.isCancelled, !items.isEmpty else { return nil }
        let data = PackedCatalog(build: build, fetched: fetched, guide: guideURL?.absoluteString, items: items).packed()
        guard !Task.isCancelled, data.count <= maxStoredBytes - 28,
              let sealed = try? AES.GCM.seal(data, using: key(id, secret)).combined, sealed.count <= maxStoredBytes,
              !Task.isCancelled else { return nil }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try sealed.write(to: file(id), options: .atomic)
            #if !os(tvOS)
            // Out of the backup of a Mac or an iPhone, its folder as its file (David, 7/12).
            try? (directory as NSURL).setResourceValue(true, forKey: URLResourceKey.isExcludedFromBackupKey)
            try? (file(id) as NSURL).setResourceValue(true, forKey: URLResourceKey.isExcludedFromBackupKey)
            #endif
            // The files the builds before left are let go: the list of a source is one file,
            // whatever build reads it (David, 7/12).
            let current = file(id).lastPathComponent
            for old in files(id) where old.lastPathComponent != current {
                try? FileManager.default.removeItem(at: old)
            }
            LibraryPreferences.store(fetched, key: Self.fetchedKey(id), in: .standard)
            return fetched
        } catch { return nil }
    }

    /// Writes again a list of a former version, with the date that its provider gave it. Not over
    /// one that came since: the seal tells it, a date does not where a clock was ahead.
    func renew(_ kept: Kept, id: UUID, secret: String) {
        guard let former = kept.former, seal(of: id) == former else { return }
        write(kept.items, guideURL: kept.guideURL, id: id, secret: secret, fetched: kept.fetched)
    }

    func remove(_ id: UUID) {
        guard !Task.isCancelled else { return }
        for kept in files(id) { try? FileManager.default.removeItem(at: kept) }
        UserDefaults.standard.removeObject(forKey: Self.fetchedKey(id))
    }
}
