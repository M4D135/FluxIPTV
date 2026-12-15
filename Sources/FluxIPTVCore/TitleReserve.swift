#if canImport(CryptoKit)
import CryptoKit
import Foundation

/// Keep the existing lowercase disk keys without formatting each byte separately.
enum ReserveMark {
    private static let digits = Array("0123456789abcdef".utf8)

    static func hex(_ value: String, bytes: Int) -> String {
        var result = [UInt8]()
        result.reserveCapacity(2 * bytes)
        for byte in SHA256.hash(data: Data(value.utf8)).prefix(bytes) {
            result.append(digits[Int(byte >> 4)])
            result.append(digits[Int(byte & 15)])
        }
        return String(decoding: result, as: UTF8.self)
    }
}
#endif

#if canImport(CryptoKit) && canImport(SQLite3) && canImport(Darwin)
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
    public enum Leaf: String, Sendable {
        case info = "fiche", seasons = "saisons", programmes = "programmes"
        /// Its provider had nothing to say of it: apart from what it said one day, which stays.
        case silence = "rien"
    }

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
    /// A title of which its provider says nothing is not prepared again before that long.
    public static let silenceFreshness: TimeInterval = 7 * 86_400

    private let file: URL
    private var database: OpaquePointer?
    private var keys: [UUID: (digest: SHA256.Digest, key: SymmetricKey)] = [:]
    /// The disk refused: nothing is tried again before then.
    private var refused = Date.distantPast
    static let refusal: TimeInterval = 60
    /// What opens the sources that went, or whose account changed: an answer
    /// that was still on its way for what they were is not kept. Empty for
    /// one that went.
    private var opens: [UUID: String] = [:]
    /// When its user emptied it, whole or of one sort for a source: an answer asked for before
    /// that may still be on its way, and brought back what had just gone.
    private var emptied: [String: Date] = [:]

    public init(directory: URL) { file = directory.appendingPathComponent("fiches.sqlite") }
    deinit { if let database { sqlite3_close_v2(database) } }

    public static func mark(of name: String) -> String {
        ReserveMark.hex(name, bytes: 8)
    }

    public func read<Value: Decodable & Sendable>(_ leaf: Leaf, as type: Value.Type = Value.self, of key: Key, secret: String) -> (value: Value, kept: Date)? {
        guard let statement = prepared("SELECT bytes, kept FROM feuille WHERE source = ?1 AND title = ?2 AND leaf = ?3 AND name = ?4") else { return nil }
        defer { sqlite3_finalize(statement) }
        bind([key.source.uuidString, key.title, leaf.rawValue, Self.mark(of: key.name)], to: statement)
        let step = sqlite3_step(statement)
        guard step == SQLITE_ROW, let bytes = sqlite3_column_blob(statement, 0) else { spoilt = spoilt || Self.isSpoilt(step); return nil }
        let sealed = Data(bytes: bytes, count: Int(sqlite3_column_bytes(statement, 0)))
        let kept = Date(timeIntervalSince1970: sqlite3_column_double(statement, 1))
        guard let box = try? AES.GCM.SealedBox(combined: sealed), let opened = try? AES.GCM.open(box, using: seal(key.source, secret)),
              let plain = try? (opened as NSData).decompressed(using: .lzfse) as Data,
              let value = try? JSONDecoder().decode(Value.self, from: plain) else { return nil }
        return (value, kept)
    }

    /// - Parameter date: when it was asked. A slow answer does not take the
    ///   place of one that was asked after it, whatever the number was called
    ///   then: the latest question is that of the title that stands there now.
    /// - Returns: false when the device could not keep it.
    @discardableResult
    public func write<Value: Encodable & Sendable>(_ value: Value, _ leaf: Leaf, of key: Key, secret: String, at date: Date = Date(),
                                                   now: Date = Date()) -> Bool {
        if let opening = opens[key.source], opening != Self.mark(of: secret) { return true }
        // A date still to come was written before the clock was set back.
        if [Self.everything, Self.sort(leaf, of: key.source)].contains(where: { emptied[$0].map { date < $0 && $0 <= now } ?? false }) { return true }
        guard let plain = try? JSONEncoder().encode(value), let packed = try? (plain as NSData).compressed(using: .lzfse) as Data,
              let sealed = try? AES.GCM.seal(packed, using: seal(key.source, secret)).combined,
              let statement = prepared("INSERT INTO feuille (source, title, leaf, name, bytes, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
                                       + " ON CONFLICT (source, title, leaf) DO UPDATE SET name = excluded.name, bytes = excluded.bytes, kept = excluded.kept"
                                       + " WHERE feuille.kept <= excluded.kept OR feuille.kept > ?7") else { return false }
        defer { sqlite3_finalize(statement) }
        bind([key.source.uuidString, key.title, leaf.rawValue, Self.mark(of: key.name)], to: statement)
        _ = sealed.withUnsafeBytes { sqlite3_bind_blob(statement, 5, $0.baseAddress, Int32($0.count), Self.copied) }
        sqlite3_bind_double(statement, 6, date.timeIntervalSince1970)
        sqlite3_bind_double(statement, 7, now.timeIntervalSince1970 + 60)
        let step = sqlite3_step(statement)
        spoilt = spoilt || Self.isSpoilt(step)
        return step == SQLITE_DONE
    }

    /// The titles of a source that a preparation passes over, and the marks of
    /// the names under which: their fiche is kept and still fresh, or their
    /// provider had nothing to say of them a few days ago. A fiche of the title
    /// that had the number before does not hide the silence of the one that has it.
    public func fresh(of source: UUID, now: Date = Date()) -> [String: Set<String>] {
        var found: [String: Set<String>] = [:]
        for (leaf, age) in [(Leaf.silence, Self.silenceFreshness), (.info, Self.freshness)] {
            guard let statement = prepared("SELECT title, name FROM feuille WHERE leaf = ?1 AND source = ?2 AND kept > ?3 AND kept <= ?4") else { return found }
            defer { sqlite3_finalize(statement) }
            bind([leaf.rawValue, source.uuidString], to: statement)
            sqlite3_bind_double(statement, 3, now.timeIntervalSince1970 - age)
            // Same tolerance for a clock set back as when replacing a leaf.
            sqlite3_bind_double(statement, 4, now.timeIntervalSince1970 + 60)
            while sqlite3_step(statement) == SQLITE_ROW {
                // A preparation given up wants none of it.
                if Task.isCancelled { return found }
                guard let title = sqlite3_column_text(statement, 0), let name = sqlite3_column_text(statement, 1) else { continue }
                found[String(cString: title), default: []].insert(String(cString: name))
            }
        }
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

    /// - Parameter opening: what opens it from now on, for a source that stays.
    public func remove(source: UUID, opening secret: String? = nil) {
        keys.removeValue(forKey: source)
        opens[source] = secret.map(Self.mark) ?? ""
        guard let statement = prepared("DELETE FROM feuille WHERE source = ?1") else { return }
        bind([source.uuidString], to: statement)
        sqlite3_step(statement); sqlite3_finalize(statement)
        run("PRAGMA incremental_vacuum")
    }

    /// What is kept of one sort, for a source whose user asks for it again.
    public func forget(_ leaf: Leaf, of source: UUID, now: Date = Date()) {
        emptied[Self.sort(leaf, of: source)] = now
        guard let statement = prepared("DELETE FROM feuille WHERE source = ?1 AND leaf = ?2") else { return }
        bind([source.uuidString, leaf.rawValue], to: statement)
        sqlite3_step(statement); sqlite3_finalize(statement)
        run("PRAGMA incremental_vacuum")
    }

    private static let everything = ""
    private static func sort(_ leaf: Leaf, of source: UUID) -> String { source.uuidString + "|" + leaf.rawValue }

    public func removeAll(now: Date = Date()) {
        keys.removeAll()
        emptied[Self.everything] = now
        close()
        refused = .distantPast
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
    private func close() {
        if let database { sqlite3_close_v2(database) }
        database = nil; spoilt = false
    }
    /// A page of the file said nothing that can be read: it is made again at
    /// the next need of it.
    private var spoilt = false
    static func isSpoilt(_ code: Int32) -> Bool { [SQLITE_CORRUPT, SQLITE_NOTADB].contains(code & 0xff) }
    /// Whether a file that does not open is made again: it is spoilt, or its
    /// tables are those of another version, which this one cannot read.
    static func isMadeAgain(_ code: Int32) -> Bool { isSpoilt(code) || code == SQLITE_ERROR }

    private static let copied = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

    private func seal(_ source: UUID, _ secret: String) -> SymmetricKey {
        // Swift strings may compare equal even when their UTF-8 bytes differ.
        let bytes = Data(secret.utf8), digest = SHA256.hash(data: bytes)
        if let known = keys[source], known.digest == digest { return known.key }
        let made = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: bytes), salt: Data(source.uuidString.utf8),
                                          info: Data("flux fiches 1".utf8), outputByteCount: 32)
        keys[source] = (digest, made)
        return made
    }

    private func bind(_ texts: [String], to statement: OpaquePointer) {
        for (place, text) in texts.enumerated() { sqlite3_bind_text(statement, Int32(place + 1), text, -1, Self.copied) }
    }

    @discardableResult private func run(_ text: String) -> Bool { sqlite3_exec(open(), text, nil, nil, nil) == SQLITE_OK }

    private func prepared(_ text: String) -> OpaquePointer? {
        guard let database = open() else { return nil }
        var statement: OpaquePointer?
        let code = sqlite3_prepare_v2(database, text, -1, &statement, nil)
        guard code == SQLITE_OK else { sqlite3_finalize(statement); spoilt = spoilt || Self.isSpoilt(code); return nil }
        return statement
    }

    /// The database, made at the first need of it. One that is spoilt is made
    /// again: what it held is worth asking again. One that the device does not
    /// give for now — it is locked, its disk is full — stays as it is.
    private func open() -> OpaquePointer? {
        if spoilt { close(); erase() }
        if let database { return database }
        guard abs(refused.timeIntervalSinceNow) > Self.refusal else { return nil }
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        for attempt in 0..<2 {
            if attempt == 1 { erase() }
            var opened: OpaquePointer?
            var code = sqlite3_open_v2(file.path, &opened, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_FULLMUTEX, nil)
            if code == SQLITE_OK {
                code = sqlite3_exec(opened, """
                   PRAGMA auto_vacuum = INCREMENTAL; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA cache_size = -512;
                   CREATE TABLE IF NOT EXISTS feuille (source TEXT NOT NULL, title TEXT NOT NULL, leaf TEXT NOT NULL, name TEXT NOT NULL,
                       kept REAL NOT NULL, bytes BLOB NOT NULL, PRIMARY KEY (source, title, leaf));
                   CREATE INDEX IF NOT EXISTS reperes ON feuille (leaf, source, kept, title, name);
                   """, nil, nil, nil)
            }
            if code == SQLITE_OK {
                sqlite3_busy_timeout(opened, 2_000)
                #if !os(tvOS)
                // Out of the backup of a Mac or an iPhone, as the lists are.
                for file in files { try? (file as NSURL).setResourceValue(true, forKey: .isExcludedFromBackupKey) }
                #endif
                database = opened
                return opened
            }
            sqlite3_close_v2(opened)
            guard Self.isMadeAgain(code) else { break }
        }
        refused = Date()
        return nil
    }
}
#endif
