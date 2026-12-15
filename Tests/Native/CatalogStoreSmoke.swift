import Foundation
import CryptoKit

// "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12) and "la
// liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque demarage, on
// doit pouvoir choisir ça et ça doit fonctionner" (David, 7/12): the list of a source is kept on
// the device, closed to whoever has not its identifiers, read by the build before it when its
// format has not changed, and its provider is asked again when the list is older than its user
// chose — at each launch, at each return to the front, every hour.
@main
struct CatalogStoreSmoke {
    static func check(_ condition: Bool, _ message: String) {
        if !condition { fatalError(message) }
    }

    static func main() async {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("flux-catalog-store-" + UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = UUID()
        let other = UUID()
        defer {
            UserDefaults.standard.removeObject(forKey: CatalogStore.fetchedKey(source))
            UserDefaults.standard.removeObject(forKey: CatalogStore.fetchedKey(other))
        }
        let secret = "http://provider.invalid:8080\nuser\nsecret"
        let items = (1...3000).map { number in
            IPTVItem(id: "live-\(number)", sourceID: source, name: "FR: Chaîne d’essai \(number) ᴴᴰ", group: "FR| ESSAI",
                     logoURL: nil, kind: .live, directURL: URL(string: "http://provider.invalid:8080/live/user/secret/\(number).ts"),
                     xtreamStreamID: nil, fileExtension: nil)
        }
        let guide = URL(string: "http://provider.invalid:8080/xmltv.php?username=user&password=secret")!
        let store = CatalogStore(directory: directory, build: "92")

        let before = Date()
        guard let written = await store.write(items, guideURL: guide, id: source, secret: secret) else { fatalError("the list was not kept") }
        check(written >= before, "the list says when it was read")
        guard let kept = await store.read(source, secret: secret) else { fatalError("the kept list was not read back") }
        check(kept.items == items && kept.guideURL == guide && kept.fetched == written, "the kept list is the list that was read")

        // Nothing of an address, and so nothing of an identifier, is written in clear.
        let file = directory.appendingPathComponent(source.uuidString + ".flux")
        let bytes = (try? Data(contentsOf: file)) ?? Data()
        check(bytes.count > 1000, "the list is on the device")
        for word in ["provider.invalid", "secret", "live-3000", "ESSAI"] {
            check(bytes.range(of: Data(word.utf8)) == nil, "the kept file says \(word)")
        }

        // Other identifiers, another source: the list is read at its provider.
        check(await store.read(source, secret: secret + "x") == nil, "a list opens with other identifiers")
        check(await store.read(UUID(), secret: secret) == nil, "a list opens for another source")

        // « Garder la liste d'un build précédent quand le format (Stored.version) n'a pas changé »
        // (David, 7/12): the build is written inside the list, not in the name of its file.
        let newer = CatalogStore(directory: directory, build: "93")
        guard let readByAnotherBuild = await newer.read(source, secret: secret) else { fatalError("another build does not read the kept list") }
        check(readByAnotherBuild.items == items && readByAnotherBuild.fetched == written, "the list of the build before is the list that was read")
        // The date lives in UserDefaults, not in the build: it stays true when the file is purged.
        check(store.keptDate(source) != nil && newer.keptDate(source) != nil, "the date of a kept list is not of a build")
        check(newer.keptDate(UUID()) == nil, "a source without a list has a date")
        try? FileManager.default.removeItem(at: file)
        check(newer.keptDate(source) != nil, "a purged list keeps its date")
        check(await newer.read(source, secret: secret) == nil, "a purged list is read again at its provider")
        await newer.write(items, guideURL: guide, id: source, secret: secret)

        // A list of another format is read again at its provider; the file of the format before is
        // let go with the first list of this one.
        func put(version: Int, fetched: Date) {
            guard let probe = try? JSONEncoder().encode(OtherFormat(version: version, build: "93", fetched: fetched, guide: guide.absoluteString, items: items)) else {
                fatalError("the probe of another format was not written")
            }
            let probeKey = HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: Data(secret.utf8)),
                                                  salt: Data(source.uuidString.utf8), info: Data("flux catalogue 1".utf8), outputByteCount: 32)
            if let sealed = try? AES.GCM.seal(probe, using: probeKey).combined { try? sealed.write(to: file) }
        }
        put(version: 2, fetched: Date())
        check(await newer.read(source, secret: secret) == nil, "a list of another format is read again at its provider")

        // The text that the versions before 0.9.71 wrote still opens, and is written again without
        // its provider, which is asked when it was to be: the date stays.
        let old = Date(timeIntervalSince1970: 1_700_000_000.5)
        put(version: 1, fetched: old)
        UserDefaults.standard.set(old, forKey: CatalogStore.fetchedKey(source))
        guard let former = await newer.read(source, secret: secret) else { fatalError("the list of a former version is not read") }
        check(former.isFormer && former.items == items && former.guideURL == guide && former.fetched == old, "the list of a former version is the list that was read")
        let heavy = (try? Data(contentsOf: file).count) ?? 0
        await newer.renew(former, id: source, secret: secret)
        guard let renewed = await newer.read(source, secret: secret) else { fatalError("the list written again is not read") }
        check(!renewed.isFormer && renewed.items == items && renewed.guideURL == guide && renewed.fetched == old && newer.keptDate(source) == old,
              "the list written again is the same, with its date")
        let light = (try? Data(contentsOf: file).count) ?? 0
        check(light > 1000 && light * 3 < heavy, "the list written again is not lighter: \(light) for \(heavy)")
        // A list that came since is not written over.
        await newer.write(Array(items.prefix(5)), guideURL: nil, id: source, secret: secret)
        await newer.renew(former, id: source, secret: secret)
        check(await newer.read(source, secret: secret)?.items.count == 5, "a former list took the place of the last one")
        // Nor one that a clock set back since dates from before.
        put(version: 1, fetched: old)
        guard let early = await newer.read(source, secret: secret) else { fatalError("the list of a former version is not read") }
        let earlier = old.addingTimeInterval(-86_400)
        put(version: 1, fetched: earlier)
        // The date alone would let it through: the file that stands says that it is another list.
        UserDefaults.standard.set(earlier, forKey: CatalogStore.fetchedKey(source))
        let standing = try? Data(contentsOf: file)
        await newer.renew(early, id: source, secret: secret)
        check(standing != nil && (try? Data(contentsOf: file)) == standing, "a former list took the place of one with an older date")
        await newer.write(items, guideURL: guide, id: source, secret: secret)
        check(await newer.read(source, secret: secret)?.items == items, "the list of this format is kept again")
        let legacy = directory.appendingPathComponent(source.uuidString + ".92.flux")
        try? bytes.write(to: legacy)
        await store.write(items, guideURL: nil, id: source, secret: secret)
        check(!FileManager.default.fileExists(atPath: legacy.path), "the file of a build before is let go")
        await newer.write(items, guideURL: nil, id: other, secret: secret)
        check(newer.keptDate(other) != nil, "another source has its list")
        await newer.remove(source)
        let removedList = await newer.read(source, secret: secret)
        check(newer.keptDate(source) == nil && removedList == nil, "a removed source keeps neither list nor date")
        await store.write(items, guideURL: guide, id: source, secret: secret)
        check(await store.write([], guideURL: nil, id: source, secret: secret) == nil, "an empty list is kept")
        check(await store.read(source, secret: secret) != nil, "an empty list replaced the kept one")

        // A file that was cut or changed says nothing.
        try? bytes.prefix(bytes.count / 2).write(to: file)
        check(await store.read(source, secret: secret) == nil, "a cut file is read")
        await store.write(items, guideURL: nil, id: source, secret: secret)
        check(await store.read(source, secret: secret)?.guideURL == nil, "a list without a guide gained one")
        await store.remove(source)
        check(await store.read(source, secret: secret) == nil, "a removed source keeps its list")

        // « À chaque démarrage », 1 day, 3 days, or only when its user asks (David, 7/12).
        let now = Date()
        let hour: TimeInterval = 3600
        check(CatalogStore.choices == ["launch", "1", "3", "manual"], "the choices of a frequency, in the order of the selector")
        check(CatalogStore.choice(nil) == "1" && CatalogStore.choice("7") == "1" && CatalogStore.choice("manual") == "manual"
              && CatalogStore.choice("launch") == "launch", "the choice of a frequency")
        check(!CatalogStore.isDue(now.addingTimeInterval(-23 * hour), choice: "1", now: now), "a list of 23 hours is read again with one day")
        check(CatalogStore.isDue(now.addingTimeInterval(-25 * hour), choice: nil, now: now), "a list of 25 hours is kept with one day")
        check(!CatalogStore.isDue(now.addingTimeInterval(-71 * hour), choice: "3", now: now), "a list of 71 hours is read again with three days")
        check(CatalogStore.isDue(now.addingTimeInterval(-73 * hour), choice: "3", now: now), "a list of 73 hours is kept with three days")
        check(!CatalogStore.isDue(now.addingTimeInterval(-400 * 24 * hour), choice: "manual", now: now), "a list is read again though only its user asks")
        check(CatalogStore.isDue(now.addingTimeInterval(2 * hour), choice: "manual", now: now), "a list read in the future is trusted")
        // A clock set back since the list was read says nothing of its age: its provider is asked.
        check(CatalogStore.isDue(now.addingTimeInterval(2 * hour), choice: "1", now: now), "a clock set back asks its provider with one day")
        check(CatalogStore.isDue(now.addingTimeInterval(2 * hour), choice: "3", now: now), "a clock set back asks its provider with three days")
        // « À chaque démarrage » : at its launch the provider is asked again, whatever the age.
        check(CatalogStore.isDue(now, choice: "launch", now: now), "a list is due at each launch")
        check(CatalogStore.isDue(now.addingTimeInterval(-400 * 24 * hour), choice: "launch", now: now), "an old list is due at each launch")
        check(CatalogStore.isDue(now.addingTimeInterval(2 * hour), choice: "launch", now: now), "a list read in the future is due at its launch")
        check(CatalogStore.isDue(now.addingTimeInterval(-2 * hour), choice: "launch", now: now), "a clock set back is due at each launch")
        // Not at each return to the front: "À chaque démarrage" is asked of a launch (David, 7/12).
        check(!CatalogStore.isDueWhileOpen(now, choice: "launch", now: now), "a list kept at each launch is not due while the application is open")
        check(!CatalogStore.isDueWhileOpen(now.addingTimeInterval(-400 * 24 * hour), choice: "launch", now: now), "an old list is not due while open at each launch")
        check(CatalogStore.isDueWhileOpen(now.addingTimeInterval(-25 * hour), choice: "1", now: now), "a list of 25 hours is due while open with one day")
        check(!CatalogStore.isDueWhileOpen(now.addingTimeInterval(-23 * hour), choice: "1", now: now), "a list of 23 hours is not due while open with one day")
        check(CatalogStore.isDueWhileOpen(now.addingTimeInterval(-73 * hour), choice: "3", now: now), "a list of 73 hours is due while open with three days")
        check(!CatalogStore.isDueWhileOpen(now.addingTimeInterval(-71 * hour), choice: "3", now: now), "a list of 71 hours is not due while open with three days")
        check(!CatalogStore.isDueWhileOpen(now.addingTimeInterval(-400 * 24 * hour), choice: "manual", now: now), "a list is not due while open though only its user asks")
        print("CatalogStoreSmoke: ok")
    }
}

/// A list of another format, sealed as the store seals its own.
private struct OtherFormat: Codable {
    let version: Int
    let build: String
    let fetched: Date
    let guide: String?
    let items: [IPTVItem]
}

extension CatalogStore.Kept: Equatable {
    static func == (left: CatalogStore.Kept, right: CatalogStore.Kept) -> Bool {
        left.fetched == right.fetched && left.items == right.items && left.guideURL == right.guideURL
    }
}