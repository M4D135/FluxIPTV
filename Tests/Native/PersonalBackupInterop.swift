import Foundation

@main struct PersonalBackupInterop {
    static func main() throws {
        let w = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let source = UUID(uuidString: "01234567-89ab-cdef-8123-456789abcdef")!
        let target = UUID(uuidString: "11111111-2222-4333-8444-555555555555")!
        let item = source.uuidString + ":movie:17"
        var p = PersonalProfile(id: "principal", name: "Profil Apple")
        p.allowedIDs = [item]
        p.collections = [PersonalCollection(id: "saga", name: "Saga", itemIDs: [item])]
        p.hiddenGroups = [PersonalHiddenGroup(sourceID: source.uuidString, name: "Autre")]
        p.portableState.favoriteLists = [PersonalFavoriteList(id: "movies", name: "Titres", kind: .movie, itemIDs: [item])]
        p.portableState.history = [PersonalProgress(id: item, seconds: 45, duration: 180, completed: true)]
        p.portableState.history.append(PersonalProgress(id: source.uuidString + ":series:7:episode:19",
                                                        seconds: 91, duration: 0, completed: false))
        try PersonalBackupTransfer.exporting([p]).write(to: w.appendingPathComponent("interop-apple.json"))
        let data = try Data(contentsOf: w.appendingPathComponent("interop-web.json"))
        let backup = try PersonalBackupTransfer.preview(data, pairing: [source.uuidString.lowercased(): target], contains: { $0 == target.uuidString + ":movie:17" || $0 == target.uuidString + ":series:7" })
        guard backup.profiles.count == 1, backup.matched == 3, backup.missing == 0,
              ViewingHistory(portable: backup.profiles[0].portableState.history).resumeSeconds(for: target.uuidString + ":series:7:episode:19") == 91,
              backup.profiles[0].collections.first?.itemIDs == [target.uuidString + ":movie:17"],
              backup.profiles[0].hiddenGroups.first?.sourceID == target.uuidString,
              backup.profiles[0].portableState.history.first?.seconds == 51,
              backup.profiles[0].portableState.history.first?.completed == true else { throw PersonalLibraryError.invalid("Web vers Apple : échec.") }
        print("Web → Apple : identité fournisseur, catégorie masquée, collection et reprise vérifiées.")
    }
}
