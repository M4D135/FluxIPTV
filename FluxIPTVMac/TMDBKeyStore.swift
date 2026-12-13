import Foundation
#if os(tvOS)
import Security
#endif

/// The free key of The Movie Database, kept in the private storage of the
/// application with the credentials of the sources, never written to a log nor
/// to the repository, and never shown back in full. Without a key no question
/// is asked of TMDB (David, 7/12: « on reouve jamais les banndes annonce »).
enum TMDBKeyStore {
    #if !os(tvOS)
    private struct Entry: Codable { var key: String }

    /// The application has one key, not one per source: it is kept under a
    /// fixed number of its own, apart from the sources.
    private static let id = UUID(uuidString: "ab10cd2e-3456-4789-abcd-ef0123456789")!

    private static var store: PrivateCredentialStore? {
        guard let base = try? FileManager.default.url(for: .applicationSupportDirectory,
                                                      in: .userDomainMask, appropriateFor: nil, create: true) else { return nil }
        return PrivateCredentialStore(directory: base.appendingPathComponent("FluxIPTV/credentials-local-v1", isDirectory: true))
    }
    #endif

    /// Nil when there is no key, or an empty one: the source stays off.
    static func read() -> String? {
        guard let kept = storedKey() else { return nil }
        let trimmed = kept.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }

    /// An empty key removes what was kept, so the source goes back off.
    static func save(_ key: String) {
        let trimmed = key.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { delete(); return }
        #if os(tvOS)
        TMDBKeychain.save(trimmed)
        #else
        guard let store else { return }
        try? store.save(Entry(key: trimmed), for: id)
        #endif
    }

    static func delete() {
        #if os(tvOS)
        TMDBKeychain.delete()
        #else
        guard let store else { return }
        try? store.remove(for: id)
        #endif
    }

    private static func storedKey() -> String? {
        #if os(tvOS)
        return TMDBKeychain.read()
        #else
        guard let store, let entry = try? store.read(Entry.self, for: id) else { return nil }
        return entry.key
        #endif
    }
}

#if os(tvOS)
/// A television refuses Application Support, where the key of a Mac and of an
/// iPhone stands: there it was never kept. It goes, as the credentials of the
/// sources, to the Keychain (13/12).
private enum TMDBKeychain {
    private static var query: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: "com.m4d135.FluxIPTV.tmdb",
         kSecAttrAccount as String: "key"]
    }

    static func read() -> String? {
        var q = query
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var result: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &result) == errSecSuccess, let data = result as? Data else { return nil }
        return String(data: data, encoding: .utf8)
    }

    static func save(_ key: String) {
        let data = Data(key.utf8)
        if SecItemUpdate(query as CFDictionary, [kSecValueData as String: data] as CFDictionary) == errSecSuccess { return }
        var insert = query
        insert[kSecValueData as String] = data
        insert[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlocked
        _ = SecItemAdd(insert as CFDictionary, nil)
    }

    static func delete() {
        _ = SecItemDelete(query as CFDictionary)
    }
}
#endif
