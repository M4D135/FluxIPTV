import Foundation

// "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12): the list
// of a source is kept on the device, closed to whoever has not its identifiers, and its provider
// is asked again when the list is older than its user chose.
@main
struct CatalogStoreSmoke {
    static func check(_ condition: Bool, _ message: String) {
        if !condition { fatalError(message) }
    }

    static func main() async {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("flux-catalog-store-" + UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let source = UUID()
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
        let file = directory.appendingPathComponent(source.uuidString + ".92.flux")
        let bytes = (try? Data(contentsOf: file)) ?? Data()
        check(bytes.count > 1000, "the list is on the device")
        for word in ["provider.invalid", "secret", "live-3000", "ESSAI"] {
            check(bytes.range(of: Data(word.utf8)) == nil, "the kept file says \(word)")
        }

        // Other identifiers, another source, another build of the application: the list is read at its provider.
        check(await store.read(source, secret: secret + "x") == nil, "a list opens with other identifiers")
        check(await store.read(UUID(), secret: secret) == nil, "a list opens for another source")
        let newer = CatalogStore(directory: directory, build: "93")
        check(await newer.read(source, secret: secret) == nil, "another build reads the kept list")
        // Nothing has to be opened to know it: the first screen of a new build says at once that its provider is asked.
        check(store.keptDate(source) != nil && newer.keptDate(source) == nil, "another build has a date for the kept list")
        check(newer.keptDate(UUID()) == nil, "a source without a list has a date")
        // The file of the first builds, and the one of the build before, leave with the first list of this one.
        let first = directory.appendingPathComponent(source.uuidString + ".flux")
        try? bytes.write(to: first)
        check(newer.keptDate(source) == nil, "the file of the first builds is read")
        let other = UUID()
        await store.write(items, guideURL: nil, id: other, secret: secret)
        await newer.write(items, guideURL: guide, id: source, secret: secret)
        check(newer.keptDate(source) != nil && store.keptDate(source) == nil && !FileManager.default.fileExists(atPath: first.path),
              "the lists of the builds before stay on the device")
        check(store.keptDate(other) != nil, "the list of another source left with them")
        await newer.remove(source)
        check(newer.keptDate(source) == nil, "a removed source keeps the list of its build")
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

        // 1 day, 3 days, or only when its user asks.
        let now = Date()
        let hour: TimeInterval = 3600
        check(CatalogStore.choice(nil) == "1" && CatalogStore.choice("7") == "1" && CatalogStore.choice("manual") == "manual", "the choice of a frequency")
        check(!CatalogStore.isDue(now.addingTimeInterval(-23 * hour), choice: "1", now: now), "a list of 23 hours is read again with one day")
        check(CatalogStore.isDue(now.addingTimeInterval(-25 * hour), choice: nil, now: now), "a list of 25 hours is kept with one day")
        check(!CatalogStore.isDue(now.addingTimeInterval(-71 * hour), choice: "3", now: now), "a list of 71 hours is read again with three days")
        check(CatalogStore.isDue(now.addingTimeInterval(-73 * hour), choice: "3", now: now), "a list of 73 hours is kept with three days")
        check(!CatalogStore.isDue(now.addingTimeInterval(-400 * 24 * hour), choice: "manual", now: now), "a list is read again though only its user asks")
        check(CatalogStore.isDue(now.addingTimeInterval(2 * hour), choice: "manual", now: now), "a list read in the future is trusted")
        print("CatalogStoreSmoke: ok")
    }
}

extension CatalogStore.Kept: Equatable {
    static func == (left: CatalogStore.Kept, right: CatalogStore.Kept) -> Bool {
        left.fetched == right.fetched && left.items == right.items && left.guideURL == right.guideURL
    }
}
