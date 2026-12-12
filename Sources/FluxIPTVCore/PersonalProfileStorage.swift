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
    public init(directory: URL) { self.directory = directory }
    public static var application: Self {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        return Self(directory: base.appendingPathComponent(Bundle.main.bundleIdentifier ?? "DockIPTV")
            .appendingPathComponent("PersonalLibrary"))
    }
    private var documentURL: URL { directory.appendingPathComponent("profiles.json") }
    private var lockURL: URL { directory.appendingPathComponent("parent.lock") }
    public func load() throws -> PersonalLibraryDocument {
        do { return try JSONDecoder().decode(PersonalLibraryDocument.self, from: Data(contentsOf: documentURL)).validated() }
        catch let error as NSError where error.domain == NSCocoaErrorDomain && error.code == NSFileReadNoSuchFileError {
            let initial = PersonalLibraryDocument()
            try save(initial)
            return initial
        }
    }
    public struct WorkReferences: Codable {
        public var keys: [String: String] = [:]
        public var anchors: [String: String] = [:]
        public init(keys: [String: String] = [:], anchors: [String: String] = [:]) {
            self.keys = keys; self.anchors = anchors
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
        do { return try JSONDecoder().decode(WorkReferences.self, from: Data(contentsOf: referenceFile(id))) }
        catch let e as NSError where e.domain == NSCocoaErrorDomain && e.code == NSFileReadNoSuchFileError { return nil }
    }
    public func saveWorkReferences(_ value: WorkReferences, for id: String) throws {
        try write(JSONEncoder().encode(value), to: referenceFile(id))
    }
    public func removeWorkReferences(for id: String) throws {
        let url = try referenceFile(id)
        if FileManager.default.fileExists(atPath: url.path) { try FileManager.default.removeItem(at: url) }
    }
    public func captureLegacy(_ preferences: UserDefaults, keys: [String]) throws {
        let path = directory.appendingPathComponent("principal-before-migration.plist")
        guard !FileManager.default.fileExists(atPath: path.path) else { return }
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
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true,
                                               attributes: [.posixPermissions: 0o700])
        try data.write(to: url, options: .atomic)
    }

    private struct ParentLock: Codable { var salt: Data; var digest: Data; var failures = 0; var retryAfter: Date? }
    public var hasParentLock: Bool { FileManager.default.fileExists(atPath: lockURL.path) }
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
        var value = try JSONDecoder().decode(ParentLock.self, from: Data(contentsOf: lockURL))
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
