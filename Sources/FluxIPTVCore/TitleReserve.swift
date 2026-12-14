import CryptoKit
import Foundation
import SQLite3

/// What a provider says of its titles, kept on the device: the stories, the
/// credits, the seasons. "il enregistre les chaînes, films, séries etc.
/// intéressant peut-être les jaquettes et histoire afin de mettre en cache
/// permanent qui se met à jour quand on met à jour la liste" (David,
/// 14/12/2026). Three hundred fiches were kept before, each in its file; those
/// of a whole library hold in one now.
///
/// What a provider says of a title may carry the address it is played at,
/// with the account in it: each leaf is sealed with a key made of what opens
/// the source, as its list is, and the file names no title.
public actor TitleReserve {
    /// What is kept of a title.
    public enum Leaf: String, Sendable { case info = "fiche", seasons = "saisons", programmes = "programmes" }

    /// A provider gives a number again to another title: what is kept is that
    /// of the number and of the name.
    public struct Key: Hashable, Sendable {
        let source: UUID, title: String, name: String
        public init(source: UUID, title: String, name: String) { self.source = source; self.title = title; self.name = name }
        public init(_ item: IPTVItem) { self.init(source: item.sourceID, title: item.id, name: item.name) }
    }

    /// A fiche is asked again after that long: a note moves, a story is
    /// written at last.
    public static let freshness: TimeInterval = 60 * 86_400
    /// Episodes come every week: the seasons are asked again after that long,
    /// and what is kept serves when the provider does not answer.
    public static let seasonsFreshness: TimeInterval = 6 * 3_600

    private let file: URL
    private var database: OpaquePointer?
    private var keys: [String: SymmetricKey] = [:]
    /// The disk refused: nothing is tried again before the next launch.
    private var refused = false

    public init(directory: URL) { file = directory.appendingPathComponent("fiches.sqlite") }
    deinit { if let database { sqlite3_close_v2(database) } }

    static func mark(of name: String) -> String {
        SHA256.hash(data: Data(name.utf8)).prefix(8).map { String(format: "%02x", $0) }.joined()
    }

    public func read<Value: Decodable & Sendable>(_ leaf: Leaf, as type: Value.Type = Value.self, of key: Key, secret: String) -> (value: Value, kept: Date)? {
        guard let statement = prepared("SELECT bytes, kept FROM feuille WHERE source = ?1 AND title = ?2 AND leaf = ?3 AND name = ?4") else { return nil }
        defer { sqlite3_finalize(statement) }
        bind([key.source.uuidString, key.title, leaf.rawValue, Self.mark(of: key.name)], to: statement)
        guard sqlite3_step(statement) == SQLITE_ROW, let bytes = sqlite3_column_blob(statement, 0) else { return nil }
        let sealed = Data(bytes: bytes, count: Int(sqlite3_column_bytes(statement, 0)))
        let kept = Date(timeIntervalSince1970: sqlite3_column_double(statement, 1))
        guard let box = try? AES.GCM.SealedBox(combined: sealed), let opened = try? AES.GCM.open(box, using: seal(key.source, secret)),
              let plain = try? (opened as NSData).decompressed(using: .lzfse) as Data,
              let value = try? JSONDecoder().decode(Value.self, from: plain) else { return nil }
        return (value, kept)
    }

    @discardableResult
    public func write<Value: Encodable & Sendable>(_ value: Value, _ leaf: Leaf, of key: Key, secret: String, at date: Date = Date()) -> Bool {
        guard let plain = try? JSONEncoder().encode(value), let packed = try? (plain as NSData).compressed(using: .lzfse) as Data,
              let sealed = try? AES.GCM.seal(packed, using: seal(key.source, secret)).combined,
              let statement = prepared("INSERT OR REPLACE INTO feuille (source, title, leaf, name, bytes, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6)") else { return false }
        defer { sqlite3_finalize(statement) }
        bind([key.source.uuidString, key.title, leaf.rawValue, Self.mark(of: key.name)], to: statement)
        _ = sealed.withUnsafeBytes { sqlite3_bind_blob(statement, 5, $0.baseAddress, Int32($0.count), Self.copied) }
        sqlite3_bind_double(statement, 6, date.timeIntervalSince1970)
        return sqlite3_step(statement) == SQLITE_DONE
    }

    /// The titles of a source whose fiche is kept and still fresh: those that a
    /// preparation passes over.
    public func fresh(of source: UUID, now: Date = Date()) -> Set<String> {
        guard let statement = prepared("SELECT title FROM feuille WHERE source = ?1 AND leaf = ?2 AND kept > ?3") else { return [] }
        defer { sqlite3_finalize(statement) }
        bind([source.uuidString, Leaf.info.rawValue], to: statement)
        sqlite3_bind_double(statement, 3, now.timeIntervalSince1970 - Self.freshness)
        var found = Set<String>()
        while sqlite3_step(statement) == SQLITE_ROW { if let title = sqlite3_column_text(statement, 0) { found.insert(String(cString: title)) } }
        return found
    }

    /// What is kept under a leaf since longer than that goes: the programmes
    /// of a channel are worth nothing the day after.
    public func forget(_ leaf: Leaf, before date: Date) {
        guard let statement = prepared("DELETE FROM feuille WHERE leaf = ?1 AND kept < ?2") else { return }
        bind([leaf.rawValue], to: statement)
        sqlite3_bind_double(statement, 2, date.timeIntervalSince1970)
        sqlite3_step(statement); sqlite3_finalize(statement)
        if sqlite3_changes(database) > 0 { run("PRAGMA incremental_vacuum") }
    }

    /// The list of a source was read again: what it no longer holds, or holds
    /// under another name, goes. `name` says how the list calls a title.
    /// - Returns: how many titles went.
    @discardableResult
    public func reconcile(source: UUID, name: @Sendable (String) -> String?) -> Int {
        // The marks tell it, without going through what is kept.
        guard let kept = prepared("SELECT DISTINCT title, name FROM feuille INDEXED BY reperes WHERE source = ?1") else { return 0 }
        bind([source.uuidString], to: kept)
        var gone: [(title: String, name: String)] = []
        while sqlite3_step(kept) == SQLITE_ROW {
            guard let title = sqlite3_column_text(kept, 0), let mark = sqlite3_column_text(kept, 1) else { continue }
            let entry = (String(cString: title), String(cString: mark))
            if name(entry.0).map({ Self.mark(of: $0) }) != entry.1 { gone.append(entry) }
        }
        sqlite3_finalize(kept)
        guard !gone.isEmpty, run("BEGIN") else { return 0 }
        if let statement = prepared("DELETE FROM feuille WHERE source = ?1 AND title = ?2 AND name = ?3") {
            for entry in gone {
                bind([source.uuidString, entry.title, entry.name], to: statement)
                sqlite3_step(statement); sqlite3_reset(statement)
            }
            sqlite3_finalize(statement)
        }
        run("COMMIT"); run("PRAGMA incremental_vacuum")
        return gone.count
    }

    public func remove(source: UUID) {
        guard let statement = prepared("DELETE FROM feuille WHERE source = ?1") else { return }
        bind([source.uuidString], to: statement)
        sqlite3_step(statement); sqlite3_finalize(statement)
        run("PRAGMA incremental_vacuum")
    }

    public func removeAll() {
        if let database { sqlite3_close_v2(database) }
        database = nil; refused = false
        erase()
    }

    /// How many fiches are kept, of one source or of them all.
    public func count(of source: UUID? = nil) -> Int {
        guard let statement = prepared("SELECT COUNT(*) FROM feuille WHERE leaf = ?1" + (source == nil ? "" : " AND source = ?2")) else { return 0 }
        defer { sqlite3_finalize(statement) }
        bind([Leaf.info.rawValue] + (source.map { [$0.uuidString] } ?? []), to: statement)
        return sqlite3_step(statement) == SQLITE_ROW ? Int(sqlite3_column_int64(statement, 0)) : 0
    }

    /// The room they take on the disk.
    public nonisolated var bytes: Int64 {
        files.reduce(0) { $0 + Int64((try? $1.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0) }
    }

    // MARK: The file

    private nonisolated var files: [URL] { ["", "-wal", "-shm"].map { URL(fileURLWithPath: file.path + $0) } }
    private nonisolated func erase() { for file in files { try? FileManager.default.removeItem(at: file) } }

    private static let copied = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

    private func seal(_ source: UUID, _ secret: String) -> SymmetricKey {
        let id = source.uuidString + "|" + secret
        if let known = keys[id] { return known }
        let made = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: Data(secret.utf8)), salt: Data(source.uuidString.utf8),
                                          info: Data("flux fiches 1".utf8), outputByteCount: 32)
        keys[id] = made
        return made
    }

    private func bind(_ texts: [String], to statement: OpaquePointer) {
        for (place, text) in texts.enumerated() { sqlite3_bind_text(statement, Int32(place + 1), text, -1, Self.copied) }
    }

    @discardableResult private func run(_ text: String) -> Bool { sqlite3_exec(open(), text, nil, nil, nil) == SQLITE_OK }

    private func prepared(_ text: String) -> OpaquePointer? {
        guard let database = open() else { return nil }
        var statement: OpaquePointer?
        guard sqlite3_prepare_v2(database, text, -1, &statement, nil) == SQLITE_OK else { sqlite3_finalize(statement); return nil }
        return statement
    }

    /// The database, made at the first need of it. One that cannot be read is
    /// made again: what it held is worth asking again.
    private func open() -> OpaquePointer? {
        if let database { return database }
        guard !refused else { return nil }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        for attempt in 0..<2 {
            if attempt == 1 { erase() }
            var opened: OpaquePointer?
            if sqlite3_open_v2(file.path, &opened, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX, nil) == SQLITE_OK,
               sqlite3_exec(opened, """
                   PRAGMA auto_vacuum = INCREMENTAL; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA cache_size = -512;
                   CREATE TABLE IF NOT EXISTS feuille (source TEXT NOT NULL, title TEXT NOT NULL, leaf TEXT NOT NULL, name TEXT NOT NULL,
                       kept REAL NOT NULL, bytes BLOB NOT NULL, PRIMARY KEY (source, title, leaf));
                   CREATE INDEX IF NOT EXISTS reperes ON feuille (leaf, source, kept, title, name);
                   """, nil, nil, nil) == SQLITE_OK {
                sqlite3_busy_timeout(opened, 2_000)
                #if !os(tvOS)
                // Out of the backup of a Mac or an iPhone, as the lists are.
                for file in files { try? (file as NSURL).setResourceValue(true, forKey: .isExcludedFromBackupKey) }
                #endif
                database = opened
                return opened
            }
            sqlite3_close_v2(opened)
        }
        refused = true
        return nil
    }
}
