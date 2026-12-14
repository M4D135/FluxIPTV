import Foundation
import CryptoKit

/// « Plus de tampon pour la fluidité » (chantier 3, David 7/12) : the details a
/// source gave for a title stay on the device with its list — the fiche of a
/// title seen yesterday opens from the disk, not from the provider. Only what
/// the provider gave is written here, kept by the source and the identifier of
/// the title; a title is never kept of another source under the same name.
actor TitleInfoStore {
    /// The fiches kept on the disk: beyond this, the oldest are let go, as the
    /// memory keeps its own last ones (chantier 3: « ≈ 300 fiches + disque »).
    static let maximumStored = 300

    private let directory: URL

    init(directory: URL? = nil) {
        if let directory {
            self.directory = directory
        } else {
            let base: URL
            #if os(tvOS)
            // With the lists of a television, in Caches, which the system may
            // purge: a fiche is worth asking again (David, 7/12).
            base = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("FluxCatalogues", isDirectory: true)
            #else
            // With the lists of a Mac and an iPhone, out of Caches and out of
            // the backup: the details carry the addresses of an account.
            base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
                .appendingPathComponent("FluxCatalogues", isDirectory: true)
            #endif
            self.directory = base.appendingPathComponent("fiches", isDirectory: true)
        }
    }

    /// The kept details of a title, by its source, its identifier and its
    /// name: a provider gives a number again to another title.
    private nonisolated func file(_ item: IPTVItem) -> URL {
        let key = SHA256.hash(data: Data("\(item.sourceID.uuidString)|\(item.id)|\(item.name)".utf8))
        return directory.appendingPathComponent(key.map { String(format: "%02x", $0) }.joined() + ".json")
    }

    func read(_ item: IPTVItem) -> IPTVTitleInfo? {
        guard !Task.isCancelled,
              let bytes = try? Data(contentsOf: file(item)),
              let info = try? JSONDecoder().decode(IPTVTitleInfo.self, from: bytes) else { return nil }
        return info
    }

    /// A source that became another account keeps its identity: what the
    /// former one said of its titles, and where it played them, goes with it.
    func removeAll() { try? FileManager.default.removeItem(at: directory) }

    func write(_ info: IPTVTitleInfo, for item: IPTVItem) {
        guard !Task.isCancelled, let data = try? JSONEncoder().encode(info) else { return }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            #if !os(tvOS)
            // Out of the backup of a Mac or an iPhone, its folder as its file,
            // as the lists are (David, 7/12).
            try? (directory as NSURL).setResourceValue(true, forKey: URLResourceKey.isExcludedFromBackupKey)
            try? (file(item) as NSURL).setResourceValue(true, forKey: URLResourceKey.isExcludedFromBackupKey)
            #endif
            try data.write(to: file(item), options: .atomic)
            prune()
        } catch { /* The fiche stays in memory if the disk is full or unavailable. */ }
    }

    /// The oldest fiches beyond `maximumStored` are let go.
    private func prune() {
        guard let files = try? FileManager.default.contentsOfDirectory(at: directory,
                  includingPropertiesForKeys: [.contentModificationDateKey]) else { return }
        let kept = files.filter { $0.pathExtension == "json" }.compactMap { url -> (URL, Date)? in
            guard let values = try? url.resourceValues(forKeys: [.contentModificationDateKey]) else { return nil }
            return (url, values.contentModificationDate ?? .distantPast)
        }.sorted { $0.1 > $1.1 }
        for (file, _) in kept.dropFirst(Self.maximumStored) {
            try? FileManager.default.removeItem(at: file)
        }
    }
}