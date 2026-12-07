import Foundation

/// The free key of The Movie Database, kept in the private storage of the
/// application with the credentials of the sources, never written to a log nor
/// to the repository, and never shown back in full. Without a key no question
/// is asked of TMDB (David, 7/12: « on reouve jamais les banndes annonce »).
enum TMDBKeyStore {
    private struct Entry: Codable { var key: String }

    /// The application has one key, not one per source: it is kept under a
    /// fixed number of its own, apart from the sources.
    private static let id = UUID(uuidString: "ab10cd2e-3456-4789-abcd-ef0123456789")!

    private static var store: PrivateCredentialStore? {
        guard let base = try? FileManager.default.url(for: .applicationSupportDirectory,
                                                      in: .userDomainMask, appropriateFor: nil, create: true) else { return nil }
        return PrivateCredentialStore(directory: base.appendingPathComponent("FluxIPTV/credentials-local-v1", isDirectory: true))
    }

    /// Nil when there is no key, or an empty one: the source stays off.
    static func read() -> String? {
        guard let store, let entry = try? store.read(Entry.self, for: id) else { return nil }
        let trimmed = entry.key.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// An empty key removes what was kept, so the source goes back off.
    static func save(_ key: String) {
        let trimmed = key.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { delete(); return }
        guard let store else { return }
        try? store.save(Entry(key: trimmed), for: id)
    }

    static func delete() {
        guard let store else { return }
        try? store.remove(for: id)
    }
}