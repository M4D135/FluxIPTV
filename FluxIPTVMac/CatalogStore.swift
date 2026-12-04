import Foundation
import CryptoKit

/// The list of a source, kept on the device between two updates: "mise à jour playlist on doit
/// pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12). It was read again at its provider each
/// time the application opened. Its addresses carry the identifiers of the account: the file is
/// sealed with a key made of those identifiers (`secret`, what opens the source), so that it says
/// nothing to whoever has not them.
actor CatalogStore {
    struct Kept: Sendable {
        let fetched: Date
        let items: [IPTVItem]
        let guideURL: URL?
    }

    private struct Stored: Codable {
        let version: Int
        let build: String
        let fetched: Date
        let guide: String?
        let items: [IPTVItem]
    }

    /// "1", "3" or "manual", as in the web application.
    static let refreshKey = "fluxiptv.list.refresh"
    static let choices = ["1", "3", "manual"]
    static func choice(_ stored: String?) -> String { stored.flatMap { choices.contains($0) ? $0 : nil } ?? "1" }
    /// How old a kept list may be before its provider is asked again; nil when only its user asks.
    static func maximumAge(_ stored: String?) -> TimeInterval? {
        switch choice(stored) {
        case "manual": return nil
        case "3": return 3 * 86400
        default: return 86400
        }
    }
    /// Whether the provider is due for a kept list read at `fetched`.
    static func isDue(_ fetched: Date, choice stored: String?, now: Date = Date()) -> Bool {
        let age = now.timeIntervalSince(fetched)
        // A clock set back since the list was read says nothing of its age.
        guard age >= -60 else { return true }
        guard let limit = maximumAge(stored) else { return false }
        return age >= limit
    }

    private let directory: URL
    private let build: String
    private let maxStoredBytes = 256 * 1024 * 1024

    init(directory: URL? = nil, build: String? = nil) {
        self.directory = directory ?? FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("FluxCatalogues", isDirectory: true)
        // Another build of the application may read a provider otherwise: it reads it itself.
        // Its name is in that of the file, which says so before anything of it is opened.
        self.build = build ?? (Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "")
    }

    private nonisolated func file(_ id: UUID) -> URL { directory.appendingPathComponent("\(id.uuidString).\(build).flux") }

    /// Every list kept of a source, by this build and by those before it.
    private func files(_ id: UUID) -> [URL] {
        let kept = (try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)) ?? []
        return kept.filter { $0.lastPathComponent.hasPrefix(id.uuidString + ".") }
    }

    private func key(_ id: UUID, _ secret: String) -> SymmetricKey {
        HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: Data(secret.utf8)), salt: Data(id.uuidString.utf8),
                               info: Data("flux catalogue 1".utf8), outputByteCount: 32)
    }

    /// When the list kept of a source was sealed, without opening it; nil when this build kept none.
    nonisolated func keptDate(_ id: UUID) -> Date? {
        (try? FileManager.default.attributesOfItem(atPath: file(id).path))?[.modificationDate] as? Date
    }

    func read(_ id: UUID, secret: String) -> Kept? {
        let path = file(id)
        guard !Task.isCancelled,
              let info = try? path.resourceValues(forKeys: [.fileSizeKey]), let size = info.fileSize, size <= maxStoredBytes,
              let sealed = try? Data(contentsOf: path, options: .mappedIfSafe),
              let box = try? AES.GCM.SealedBox(combined: sealed),
              let data = try? AES.GCM.open(box, using: key(id, secret)),
              let stored = try? JSONDecoder().decode(Stored.self, from: data),
              stored.version == 1, stored.build == build, !stored.items.isEmpty else { return nil }
        return Kept(fetched: stored.fetched, items: stored.items, guideURL: stored.guide.flatMap(URL.init(string:)))
    }

    /// When the list was sealed, or nil when the device could not keep it: the list in memory stays usable.
    @discardableResult
    func write(_ items: [IPTVItem], guideURL: URL?, id: UUID, secret: String) -> Date? {
        guard !Task.isCancelled, !items.isEmpty else { return nil }
        let fetched = Date()
        let stored = Stored(version: 1, build: build, fetched: fetched, guide: guideURL?.absoluteString, items: items)
        guard let data = try? JSONEncoder().encode(stored), !Task.isCancelled,
              let sealed = try? AES.GCM.seal(data, using: key(id, secret)).combined, sealed.count <= maxStoredBytes else { return nil }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try sealed.write(to: file(id), options: .atomic)
            // What another build kept is not read any more.
            for old in files(id) where old.lastPathComponent != file(id).lastPathComponent {
                try? FileManager.default.removeItem(at: old)
            }
            return fetched
        } catch { return nil }
    }

    func remove(_ id: UUID) { for kept in files(id) { try? FileManager.default.removeItem(at: kept) } }
}
