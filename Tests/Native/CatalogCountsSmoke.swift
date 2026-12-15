import Foundation
import ImageIO

/// Runs against an isolated catalogue and preferences suite, without network or accounts.
enum CatalogCountsSmoke {
    @MainActor static func run() async throws {
        // Always the same names: macOS keeps a file for each one, emptied or not.
        let suite = "DockIPTV.Smoke.catalog-counts"
        let defaults = UserDefaults(suiteName: suite)!
        defaults.removePersistentDomain(forName: suite)
        defer { defaults.removePersistentDomain(forName: suite) }
        let source = IPTVSource(id: UUID(), name: "Bibliothèque", kind: .m3uFile)
        func title(_ id: String, _ group: String, _ kind: IPTVMediaKind = .live) -> IPTVItem {
            IPTVItem(id: id, sourceID: source.id, name: id, group: group, logoURL: nil,
                     kind: kind, directURL: nil, xtreamStreamID: nil, fileExtension: nil)
        }
        let france = title("Paris", "FR | Nouvelles"), spain = title("Madrid", "ES | Nouvelles")
        let germany = title("Berlin", "DE | Nouvelles"), film = title("Film", "Cinéma", .movie)
        let items = [france, spain, germany, film, france]
        let library = IPTVLibrary(catalogFixture: source, items: items, kind: .live, browsingDefaults: defaults)
        let list = library.currentPresets.first(where: \.isDefault)!
        library.toggleCountry("FR")
        library.toggleCountry("ES")
        library.selectedPresetID = list.id
        while library.isFiltering { try await Task.sleep(nanoseconds: 1_000_000) }
        precondition(library.catalogResults.all.items.isEmpty && library.favoriteCount(list) == 0)
        precondition(library.catalogCount(.live) == 3 && library.scopeCount() == 2)
        precondition(library.scopeCount(group: france.group) == 1 && !library.scopeGroups.contains(germany.group))

        library.toggleFavorite(spain, in: list.id)
        let refreshed = library.presets.list(id: list.id)!
        precondition(library.favoriteCount(refreshed) == 1)
        // A list shows what was kept, whatever the countries kept of the kind: Berlin is neither
        // French nor Spanish ("gros souci favoris zero dans serie-favoris", David, 10/12).
        library.toggleFavorite(germany, in: list.id)
        precondition(library.favoriteCount(library.presets.list(id: list.id)!) == 2)
        while library.isFiltering { try await Task.sleep(nanoseconds: 1_000_000) }
        precondition(Set(library.catalogResults.all.items.map(\.id)) == [spain.id, germany.id])
        let filmList = library.presets.lists(for: .movie).first(where: \.isDefault)!
        library.toggleFavorite(film, in: filmList.id)
        precondition(library.favoriteCount(library.presets.list(id: filmList.id)!) == 1)
        library.selectedPresetID = nil
        library.flushBrowsingPreferences()
        let reopened = IPTVLibrary(catalogFixture: source, items: items, kind: .live, browsingDefaults: defaults)
        precondition(reopened.countryCodes == ["FR", "ES"] && reopened.scopeCount() == 2)
        precondition(reopened.catalogCount(.series) == 0)
        let unavailable = IPTVLibrary(unavailableCatalogFixture: IPTVSource(id: UUID(), name: "Absent", kind: .xtream), kind: .live)
        precondition(unavailable.scopeCount() == nil && unavailable.catalogCount(.live) == nil)

        var old = try JSONDecoder().decode(IPTVSource.self, from: JSONEncoder().encode(source))
        precondition(old.catalogTotals == nil)
        old.recordCounts(CatalogIndex([france, spain, film]).totals(excluding: [.movie]))
        precondition(old.catalogTotals == ["live": 2, "series": 0])
        old.recordCounts(CatalogIndex([film]).totals(excluding: [.live]))
        let persisted = try JSONDecoder().decode(IPTVSource.self, from: JSONEncoder().encode(old))
        precondition(persisted.catalogTotals == ["live": 2, "movie": 1, "series": 0])
        try await checkPersonalLibrary(source)
        print("PASS: TV totals, multi-country lists, unvisited movie favorites, source migration, partial response and relaunch")
    }
    @MainActor private static func checkPersonalLibrary(_ source: IPTVSource) async throws {
        let suite = "DockIPTV.Smoke.personal."
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("dock-personal-fixture-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory); PersonalProfileStorage.activate("principal") }
        let store = PersonalLibraryStore(directory: directory)
        let childID = "6B1D2C5E-0000-4000-8000-00000000C41D"
        func domain(_ id: String) -> UserDefaults { UserDefaults(suiteName: suite + id)! }
        func emptyDomains() { for id in ["principal",childID] { domain(id).removePersistentDomain(forName: suite + id) } }
        emptyDomains()
        defer { emptyDomains() }
        let prefix = source.id.uuidString + ":movie:"
        let raw: (String, String, String) -> IPTVItem = { id, title, tmdb in
            IPTVItem(id: prefix + id, sourceID: source.id, name: title, group: "Films", logoURL: nil, kind: .movie,
                     directURL: directory.appendingPathComponent(id + ".mp4"), xtreamStreamID: nil, fileExtension: "mp4",
                     details: IPTVDetails(year: "2020", duration: "70", tmdbID: tmdb))
        }
        let hd = raw("1","Film HD","1"), uhd = raw("2","Film 4K","1"), stranger = raw("3","Suite","2")
        var history = ViewingHistory(); history.record(id: uhd.id, seconds: 60, duration: 3600)
        domain("principal").set(try JSONEncoder().encode(history), forKey: "fluxiptv.history.v1")
        var old = FavoritePresets(); _ = old.toggle(uhd, in: FavoritePresets.defaultID(for: .movie))
        domain("principal").set(try JSONEncoder().encode(old), forKey: "fluxiptv.favoritePresets.v2")
        func open(_ items: [IPTVItem]) throws -> IPTVLibrary {
            let lib = IPTVLibrary(catalogFixture: source, items: items, kind: .movie, browsingDefaults: domain("principal"))
            try lib.usePersonalFixture(store, defaults: domain)
            return lib
        }
        let library = try open([hd,uhd,stranger])
        precondition(library.catalogResults.all.items.count == 2 && library.isFavorite(hd))
        precondition(library.historyID(for: hd) == uhd.id)
        library.chooseVersion(uhd.id, for: hd)
        let chosen = library.preferredVersion(for: hd)
        let urls = try library.playbackURLs(for: chosen)
        precondition(chosen.id == uhd.id && urls.first == uhd.directURL)
        let filmList = FavoritePresets.defaultID(for: .movie)
        precondition(library.isFavorite(uhd, in: filmList))
        library.setFavorite([uhd], enabled: false)
        precondition(!library.isFavorite(hd, in: filmList))
        library.setFavorite([uhd], enabled: true)
        precondition(library.isFavorite(hd, in: filmList))
        let absent = try open([hd,stranger])
        precondition(absent.preferredVersion(for: hd).id == hd.id && absent.historyID(for: hd) == uhd.id)
        let returned = try open([hd,uhd,stranger])
        precondition(returned.preferredVersion(for: hd).id == uhd.id && returned.isFavorite(hd))
        var originalDock = DockShelf()
        for item in [hd,stranger] {
            _ = originalDock.assign(DockShortcut(item: item), to: [DockShelf.defaultSectionID])
        }
        let dockBytes = try JSONEncoder().encode(originalDock)
        domain(childID).set(dockBytes, forKey: DockShelf.storageKey)
        _ = returned.assignDock(DockShortcut(item: stranger), to: [DockShelf.defaultSectionID])
        try returned.editProfile { $0.hiddenIDs.insert(stranger.id) }
        precondition(returned.visibleDockShelf.sections[0].shortcuts.isEmpty)
        precondition(returned.dockShelf.sections[0].shortcuts.contains { $0.itemID == stranger.id })
        try returned.editProfile { $0.hiddenIDs.remove(stranger.id) }
        precondition(returned.visibleDockShelf.sections[0].shortcuts.contains { $0.itemID == stranger.id })
        try returned.configureParentLock("7619")
        try returned.modifyProfiles { doc in
            var child = PersonalProfile(id: childID, name: "Enfant", isChild: true); child.allowedIDs.insert(hd.id); doc.profiles.append(child)
        }
        domain(childID).set(Data("bad".utf8), forKey: "fluxiptv.history.v1")
        do {
            try returned.selectProfile(childID, pin: "", beforeChange: { preconditionFailure("La session doit rester ouverte") })
            preconditionFailure("Un historique illisible doit interrompre le changement de profil")
        } catch { precondition(returned.personalProfile.id == "principal" && returned.isFavorite(hd)) }
        domain(childID).removeObject(forKey: "fluxiptv.history.v1")
        try returned.selectProfile(childID, pin: "", beforeChange: {})
        for _ in 0..<120 where returned.catalogItem(id: hd.id) == nil { try await Task.sleep(for: .milliseconds(10)) }
        precondition(returned.mayOpen(hd) && !returned.mayOpen(uhd) && !returned.mayOpen(stranger))
        precondition(returned.visibleDockShelf.sections[0].shortcuts.map(\.itemID) == [hd.id])
        precondition(returned.catalogItem(id: stranger.id) == nil && returned.variants(for: hd).map(\.id) == [hd.id])
        precondition((try? returned.playbackURLs(for: stranger)) == nil)
        precondition(!returned.isFavorite(hd, in: FavoritePresets.defaultID(for: .movie)))
        let afterRestart = try open([hd,uhd,stranger]); precondition(afterRestart.personalProfile.id == childID)
        // The provider gives the number of the allowed film to another one:
        // nothing opens, until it is allowed under its new name.
        func installed(_ library: IPTVLibrary) async throws {
            let revision = library.personalRevision
            for _ in 0..<200 where library.personalRevision == revision { try await Task.sleep(for: .milliseconds(10)) }
            precondition(library.personalRevision != revision)
        }
        for other in [raw("1","Autre histoire","77"), raw("1","Autre histoire","")] {
            let reused = try open([other,uhd,stranger]); try await installed(reused)
            precondition(reused.personalProfile.id == childID && reused.catalogItem(id: hd.id) == nil && !reused.mayOpen(other))
            precondition((try? reused.playbackURLs(for: other)) == nil)
        }
        // The same film under a list that tells less of it stays open. Under another year, it is
        // another film for a child, until it is allowed again.
        let told: (String, String) -> IPTVItem = { year, tmdb in
            IPTVItem(id: hd.id, sourceID: source.id, name: "Film HD", group: "Films", logoURL: nil, kind: .movie,
                     directURL: hd.directURL, xtreamStreamID: nil, fileExtension: "mp4",
                     details: IPTVDetails(year: year, duration: "70", tmdbID: tmdb))
        }
        let bare = told("", ""), same = try open([bare,uhd,stranger]); try await installed(same)
        precondition(same.mayOpen(bare))
        let moved = told("2021", "1"), other = try open([moved,uhd,stranger]); try await installed(other)
        precondition(!other.mayOpen(moved) && other.catalogItem(id: hd.id) == nil)
        let decided = try open([raw("1","Autre histoire","77"),uhd,stranger]); try await installed(decided)
        try decided.selectProfile("principal", pin: "7619", beforeChange: {})
        for allowed in [false, true] {
            try decided.modifyProfiles { doc in
                let n = doc.profiles.firstIndex { $0.id == childID }!
                if allowed { doc.profiles[n].allowedIDs.insert(hd.id) } else { doc.profiles[n].allowedIDs.remove(hd.id) }
            }
        }
        try decided.selectProfile(childID, pin: "", beforeChange: {}); try await installed(decided)
        precondition(decided.catalogItem(id: hd.id)?.name == "Autre histoire")
        do {
            try afterRestart.selectProfile("principal", pin: "0000", beforeChange: {})
            preconditionFailure("La sortie du profil enfant doit vérifier le code")
        } catch { precondition(afterRestart.personalProfile.id == childID) }
        try afterRestart.selectProfile("principal", pin: "7619", beforeChange: {})
        precondition(afterRestart.isFavorite(hd) && afterRestart.preferredVersion(for: hd).id == uhd.id)
        let rule = SmartShelfRule(name: "À reprendre", kind: .movie, query: CatalogQuery(watched: .progress),
                                  order: .name, sourceID: source.id)
        try afterRestart.editProfile { profile in
            profile.smartShelves.append(rule)
            profile.collections.append(PersonalCollection(name: "Ordre personnel", itemIDs: [stranger.id, hd.id]))
        }
        let folder = "smart:" + rule.id
        func waitForFolder(_ library: IPTVLibrary, _ count: Int) async throws {
            for _ in 0..<200 {
                if library.ruleLists.first(where: { $0.id == folder })?.itemIDs.count == count { return }
                try await Task.sleep(for: .milliseconds(10))
            }
            preconditionFailure("Le dossier n’a pas atteint le compte attendu " + String(count))
        }
        try await waitForFolder(afterRestart, 1)
        let reopened = try open([hd,stranger])
        try await waitForFolder(reopened, 1)
        let filtered = await reopened.searchPersonal(kind: .movie, query: rule.query, languages: [], order: .name)
        precondition(filtered.items.map(\.id) == [hd.id])
        let collection = reopened.personalProfile.collections[0]
        precondition(reopened.listOrder("collection:movie:" + collection.id) == [stranger.id, hd.id])
        var watched = reopened.sessionHistory
        watched.markWatched(id: reopened.historyID(for: hd))
        reopened.updatePersonalHistory(watched)
        try await waitForFolder(reopened, 0)
        print("PASS: dossier intelligent conservé après relance, filtre hérité d’une version absente, marqué vu et collection ordonnée")
        print("PASS: migration et reprise par variante, flux choisi, relance, profil enfant, accès direct et PIN")
    }

}

/// The load of a list behind its panel, from its provider to its guide. The
/// provider answers from this file and the lists are kept in a folder of this
/// check: no account, nothing saved and no network.
enum ListLoadingSmoke {
    private struct Failure: Error, CustomStringConvertible { let description: String }

    private static func require(_ condition: Bool, _ what: String, line: Int = #line) throws {
        if !condition { throw Failure(description: "The load of a list, line \(line): \(what)") }
    }
    @MainActor private static func until(_ what: String, line: Int = #line, _ condition: () -> Bool) async throws {
        for _ in 0..<600 {
            if condition() { return }
            try await Task.sleep(nanoseconds: 10_000_000)
        }
        throw Failure(description: "The load of a list, line \(line): waited six seconds for \(what)")
    }

    /// Times the real library with a deterministic provider and verifies an abandoned request stays abandoned.
    @MainActor static func checkDetailEnrichment() async throws {
        URLProtocol.registerClass(LoadingProvider.self)
        defer { URLProtocol.unregisterClass(LoadingProvider.self) }
        let provider = LoadingProvider.state
        let now = { ProcessInfo.processInfo.systemUptime }
        for sample in 1...3 {
            let directory = FileManager.default.temporaryDirectory.appendingPathComponent("FluxDetail-" + UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: directory) }
            let source = IPTVSource(id: UUID(), name: "Fiches", kind: .xtream)
            let secret = IPTVSecret(endpoint: "http://list-loading.invalid", username: "test", password: "fixture", liveExtension: "m3u8")
            func load() async -> IPTVLibrary {
                let library = IPTVLibrary(providerFixture: [(source, secret)], directory: directory)
                library.fixtureGuideFetch = { _ in .empty }
                await library.selectSource(source.id)
                return library
            }
            let shown = await load()
            guard let item = shown.catalogItem(id: source.id.uuidString + ":movie:3") else { throw Failure(description: "Missing fixture film") }
            let action = "get_vod_info"
            let previous = provider.asked(action)
            provider.hold(action)
            defer { provider.release(action) }
            let abandoned = Task { await shown.info(for: item) }
            try await until("request for the abandoned fiche") { provider.asked(action) == previous + 1 }
            abandoned.cancel()
            _ = await abandoned.value
            provider.release(action)
            try require(shown.knownInfo(for: item) == nil, "cancelled details entered the active cache")
            let start = now()
            let supplied = await shown.info(for: item)
            let coldMS = (now() - start) * 1000
            let hot = now()
            let cached = await shown.info(for: item)
            let warmMS = (now() - hot) * 1000
            try require(cached.details.synopsis == "Synopsis du film 3" && supplied.details.synopsis == cached.details.synopsis,
                        "the visible film received its own metadata")
            try await untilKept("persisted title enrichment") { await shown.titleReserve.count() == 1 }
            let relaunched = await load()
            let disk = now()
            let restored = await relaunched.info(for: item)
            let diskMS = (now() - disk) * 1000
            try require(restored.details.synopsis == cached.details.synopsis && provider.asked(action) == previous + 2,
                        "disk metadata matches=\(restored.details.synopsis == cached.details.synopsis), provider reads=\(provider.asked(action) - previous)")
            guard let base = ProcessInfo.processInfo.environment["FLUX_DETAIL_FIXTURE_COVER"],
                  var components = URLComponents(string: base), components.host == "127.0.0.1" else {
                throw Failure(description: "The local artwork fixture is missing")
            }
            components.queryItems = [URLQueryItem(name: "sample", value: String(sample))]
            let poster = components.url!
            let imageStart = now()
            let image = await ArtworkLoader.load(poster, size: .large)
            let firstImageMS = (now() - imageStart) * 1000
            let cachedStart = now()
            let reused = await ArtworkLoader.load(poster, size: .large)
            let cachedImageMS = (now() - cachedStart) * 1000
            try require(image != nil && reused === image, "the usable HD artwork was not retained")
            print(String(format: "DETAIL_METADATA sample=%d coldMS=%.3f warmMS=%.3f diskMS=%.3f imageMS=%.3f cachedImageMS=%.3f",
                         sample, coldMS, warmMS, diskMS, firstImageMS, cachedImageMS))
        }
    }

    @MainActor private static func untilKept(_ what: String, line: Int = #line, _ condition: () async -> Bool) async throws {
        for _ in 0..<600 {
            if await condition() { return }
            try await Task.sleep(nanoseconds: 10_000_000)
        }
        throw Failure(description: "The reserve, line \(line): waited six seconds for \(what)")
    }

    /// What the device keeps of a library: prepared while nothing else is
    /// asked of it, found again without its provider, and in step with the list.
    @MainActor static func checkReserve() async throws {
        URLProtocol.registerClass(LoadingProvider.self)
        defer { URLProtocol.unregisterClass(LoadingProvider.self) }
        let settings = UserDefaults.standard
        defer { for key in [CatalogStore.refreshKey, ReserveDepth.storageKey] { settings.removeObject(forKey: key) } }
        settings.set("1", forKey: CatalogStore.refreshKey)
        settings.set(ReserveDepth.all.rawValue, forKey: ReserveDepth.storageKey)
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("FluxReserve-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory); ArtworkLoader.reserve.removeAll() }
        let provider = LoadingProvider.state
        provider.tells = true
        defer { provider.tells = false; provider.renames = false; for action in ["get_vod_info", "get_series_info", "cover"] { provider.breaks(action, false) } }
        let source = IPTVSource(id: UUID(), name: "Réserve", kind: .xtream)
        let secret = IPTVSecret(endpoint: "http://list-loading.invalid", username: "reserve", password: "fixture", liveExtension: "m3u8")
        func library() -> IPTVLibrary {
            let library = IPTVLibrary(providerFixture: [(source, secret)], directory: directory)
            library.fixtureGuideFetch = { _ in .empty }
            library.preparation.opening = .milliseconds(30)
            return library
        }
        func title(_ library: IPTVLibrary, _ rest: String) throws -> IPTVItem {
            guard let item = library.catalogItem(id: source.id.uuidString + rest) else { throw Failure(description: "Missing title " + rest) }
            return item
        }
        let cover = URL(string: "http://list-loading.invalid/cover-3.png")!
        let before = ["get_vod_info", "get_series_info", "cover"].reduce(into: [:]) { $0[$1] = provider.asked($1) }
        func asked(_ action: String) -> Int { provider.asked(action) - (before[action] ?? 0) }

        // Nothing is asked while a video plays.
        let shown = library()
        shown.preparation.isPlaying = { true }
        await shown.selectSource(source.id)
        try await until("the wait for the end of a video") { shown.preparation.phase == .waiting(.playing) }
        try require(asked("get_vod_info") == 0 && asked("cover") == 0, "something was asked during a video")
        // Left to itself it would look again thirty seconds later.
        shown.preparation.isPlaying = { false }
        shown.preparation.wake()
        try await until("the end of the preparation") { shown.preparation.phase == .done }
        let film = try title(shown, ":movie:3"), series = try title(shown, ":series:9")
        try require(asked("get_vod_info") == 1 && asked("get_series_info") == 1 && asked("cover") == 1
                    && shown.preparation.done == 3 && shown.preparation.wanted == 3,
                    "prepared once each: \(asked("get_vod_info")), \(asked("get_series_info")), \(asked("cover")), \(shown.preparation.done) of \(shown.preparation.wanted)")
        // Counted once it is done.
        try await until("what is kept to be counted") { shown.preparation.kept != nil }
        try require(shown.preparation.kept?.fiches == 2 && shown.preparation.kept?.pictures == 1, "what is kept: \(String(describing: shown.preparation.kept))")
        let episodes = try await shown.seasons(for: series)
        try require(episodes.flatMap(\.episodes).count == 2, "the episodes of the provider")

        // The provider answers nothing but its list: all of it is found again.
        for action in ["get_vod_info", "get_series_info", "cover"] { provider.breaks(action, true) }
        try await untilKept("the episodes on the disk") {
            await shown.titleReserve.read(.seasons, as: [IPTVSeason].self, of: TitleReserve.Key(series), secret: IPTVLibrary.reserveSeal(secret)) != nil
        }
        let later = library()
        await later.selectSource(source.id)
        let told = await later.info(for: film), again = try await later.seasons(for: series)
        try require(told.details.synopsis == "Synopsis du film 3" && again == episodes && asked("get_vod_info") == 1,
                    "the next launch without its provider: \(told.details.synopsis ?? "no story"), \(again.count)")
        let picture = await ArtworkLoader.load(cover, size: .large)
        try require(picture != nil && asked("cover") == 1, "the picture of the disk")
        try await until("a preparation without anything missing") { later.preparation.phase == .done }
        try require(later.preparation.wanted == 0, "\(later.preparation.wanted) asked again")

        // The number of the film goes to another one: its story goes with it.
        provider.renames = true
        for action in ["get_vod_info", "get_series_info", "cover"] { provider.breaks(action, false) }
        later.preparation.isPlaying = { true }
        await later.selectSource(source.id, refresh: true)
        try await untilKept("the reserve in step with the list") { await later.titleReserve.count() == 1 }
        later.preparation.isPlaying = { false }
        later.preparation.wake()
        try await until("the new film") { later.preparation.phase == .done }
        let count = await later.titleReserve.count()
        try require(count == 2 && asked("get_vod_info") == 2, "the new film was not prepared: \(count)")
        await later.emptyReserve()
        try require(later.preparation.kept?.fiches == 0 && later.preparation.kept?.pictures == 0, "an emptied reserve keeps nothing")
        print("PASS: the reserve waits for a video, is found again without its provider and follows the list.")
    }

    /// The fiche of a series and its episodes come in one answer: they are asked for once. An
    /// answer without its episodes does not stand for a series that has none, and what a profile
    /// corrects of a title stays its own.
    @MainActor static func checkSeries() async throws {
        URLProtocol.registerClass(LoadingProvider.self)
        defer { URLProtocol.unregisterClass(LoadingProvider.self) }
        let settings = UserDefaults.standard
        defer { for key in [CatalogStore.refreshKey, ReserveDepth.storageKey] { settings.removeObject(forKey: key) } }
        settings.set("1", forKey: CatalogStore.refreshKey)
        settings.set(ReserveDepth.seen.rawValue, forKey: ReserveDepth.storageKey)
        let provider = LoadingProvider.state
        provider.tells = true
        defer { provider.tells = false; for part in ["get_series_info", "episodes", "plot"] { provider.breaks(part, false) } }
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("FluxSeries-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let source = IPTVSource(id: UUID(), name: "Séries", kind: .xtream)
        let secret = IPTVSecret(endpoint: "http://list-loading.invalid", username: "series", password: "fixture", liveExtension: "m3u8")
        func open(_ folder: String) async throws -> (library: IPTVLibrary, series: IPTVItem) {
            let library = IPTVLibrary(providerFixture: [(source, secret)], directory: root.appendingPathComponent(folder))
            library.fixtureGuideFetch = { _ in .empty }
            await library.selectSource(source.id)
            guard let series = library.catalogItem(id: source.id.uuidString + ":series:9") else { throw Failure(description: "Missing series") }
            return (library, series)
        }
        let before = provider.asked("get_series_info")
        func asked() -> Int { provider.asked("get_series_info") - before }
        func count(_ seasons: [IPTVSeason]) -> Int { seasons.flatMap(\.episodes).count }

        // Selected, then opened, then opened again: one question.
        let (shown, series) = try await open("une")
        let told = await shown.info(for: series)
        var episodes = try await shown.seasons(for: series)
        try require(told.details.synopsis == "Une île" && count(episodes) == 2 && asked() == 1, "\(asked()) questions for a fiche and its episodes")
        episodes = try await shown.seasons(for: series)
        try require(count(episodes) == 2 && asked() == 1, "opened again, a series was asked again")
        try await untilKept("the episodes on the disk") {
            await shown.titleReserve.read(.seasons, as: [IPTVSeason].self, of: TitleReserve.Key(series), secret: IPTVLibrary.reserveSeal(secret)) != nil
        }
        // The same evening, the next launch asks nothing either.
        let (later, same) = try await open("une")
        _ = await later.info(for: same); episodes = try await later.seasons(for: same)
        try require(count(episodes) == 2 && asked() == 1, "the next launch asked for a series that the device has")
        // Asked for again by its user.
        episodes = try await later.seasons(for: same, force: true)
        try require(count(episodes) == 2 && asked() == 2, "\(asked()) questions once asked again")

        // Looked at ahead beside another one, only its fiche is kept; the answer of a provider
        // that forgets the episodes says nothing of them.
        let (beside, neighbour) = try await open("deux")
        _ = await beside.info(for: neighbour, episodes: false)
        let ahead = await beside.titleReserve.read(.seasons, as: [IPTVSeason].self, of: TitleReserve.Key(neighbour), secret: IPTVLibrary.reserveSeal(secret))
        try require(asked() == 3 && ahead == nil, "the episodes of a neighbour are kept")
        provider.breaks("episodes", true)
        let (cut, partial) = try await open("trois")
        let story = await cut.info(for: partial)
        provider.breaks("episodes", false)
        episodes = try await cut.seasons(for: partial)
        try require(story.details.synopsis == "Une île" && count(episodes) == 2 && asked() == 5, "a cut answer stands for a series without episodes: \(count(episodes)), \(asked())")

        // A provider that no longer answers says so to whoever insists, and leaves what is known.
        provider.breaks("get_series_info", true)
        let insisted = try? await cut.seasons(for: partial, force: true)
        episodes = try await cut.seasons(for: partial)
        try require(insisted == nil && count(episodes) == 2, "a provider that does not answer emptied a series")
        provider.breaks("get_series_info", false)

        // What a profile corrects shows on its screen, and only there.
        try cut.editProfile { $0.overrides.append(PersonalMetadataOverride(id: partial.id, title: "Mon île", synopsis: "La mienne")) }
        try await until("the corrected list") { cut.catalogItem(id: partial.id)?.name == "Mon île" }
        guard let corrected = cut.catalogItem(id: partial.id) else { throw Failure(description: "Missing series") }
        let mine = await cut.info(for: corrected)
        let kept = await cut.titleReserve.read(.info, as: IPTVTitleInfo.self, of: TitleReserve.Key(partial), secret: IPTVLibrary.reserveSeal(secret))
        try require(mine.details.synopsis == "La mienne" && kept?.value.details.synopsis == "Une île",
                    "a correction: \(mine.details.synopsis ?? "none") on screen, \(kept?.value.details.synopsis ?? "nothing") kept")
        episodes = try await cut.seasons(for: corrected)
        try require(count(episodes) == 2, "a series under another name lost its episodes")

        // Prepared for a profile that corrects its titles, what is kept for every profile is what
        // the provider says, even where it says less than that profile.
        settings.set(ReserveDepth.all.rawValue, forKey: ReserveDepth.storageKey)
        provider.breaks("plot", true)
        let suite = "DockIPTV.Smoke.corrections.", second = "6B1D2C5E-0000-4000-8000-00000000C41E", film = source.id.uuidString + ":movie:3"
        func domain(_ id: String) -> UserDefaults { UserDefaults(suiteName: suite + id)! }
        func emptyDomains() { for id in ["principal", second] { domain(id).removePersistentDomain(forName: suite + id) } }
        emptyDomains()
        defer { emptyDomains(); PersonalProfileStorage.activate("principal"); ArtworkLoader.reserve.removeAll() }
        let prepared = IPTVLibrary(providerFixture: [(source, secret)], directory: root.appendingPathComponent("quatre"))
        prepared.fixtureGuideFetch = { _ in .empty }
        prepared.preparation.opening = .milliseconds(30)
        prepared.preparation.isPlaying = { true }
        try prepared.usePersonalFixture(PersonalLibraryStore(directory: root.appendingPathComponent("deux-profils")), defaults: domain)
        await prepared.selectSource(source.id)
        guard let rawFilm = prepared.catalogItem(id: film) else { throw Failure(description: "Missing film") }
        try prepared.modifyProfiles { $0.profiles.append(PersonalProfile(id: second, name: "Autre", isChild: false)) }
        try prepared.editProfile {
            $0.overrides = [PersonalMetadataOverride(id: series.id, title: "Mon île", synopsis: "La mienne"),
                            PersonalMetadataOverride(id: film, title: "Mon film", synopsis: "Le mien")]
        }
        try await until("the corrected titles") { prepared.catalogItem(id: film)?.name == "Mon film" }
        try await until("the preparation behind a video") { prepared.preparation.phase == .waiting(.playing) }
        let earlier = await prepared.titleReserve.count()
        try require(earlier == 0, "\(earlier) fiches before the preparation")
        prepared.preparation.isPlaying = { false }
        prepared.preparation.wake()
        try await until("the preparation of corrected titles") { prepared.preparation.phase == .done }
        for (item, story) in [(series, "Une île"), (rawFilm, nil)] {
            let common = await prepared.titleReserve.read(.info, as: IPTVTitleInfo.self, of: TitleReserve.Key(item), secret: IPTVLibrary.reserveSeal(secret))
            try require(common?.value.details.genre == "Drame" && common?.value.details.synopsis == story,
                        "kept for every profile of \(item.name): \(common?.value.details.synopsis ?? "no story"), \(common?.value.details.genre ?? "no genre")")
        }
        let own = await prepared.info(for: prepared.catalogItem(id: film) ?? rawFilm)
        try prepared.selectProfile(second, pin: "", beforeChange: {})
        try await until("the titles of the other profile") { prepared.catalogItem(id: film)?.name == "Film" }
        let theirs = await prepared.info(for: rawFilm)
        try require(own.details.synopsis == "Le mien" && theirs.details.synopsis == nil && theirs.details.genre == "Drame",
                    "a correction: \(own.details.synopsis ?? "none") for its profile, \(theirs.details.synopsis ?? "none") for the other one")
        print("PASS: a series is asked for once, keeps its episodes through a cut answer, and its corrections stay with their profile.")
    }

    @MainActor static func run() async throws {
        URLProtocol.registerClass(LoadingProvider.self)
        defer { URLProtocol.unregisterClass(LoadingProvider.self) }
        // Before the first list: what is kept ahead asks over its own session.
        ArtworkLoader.fixtureProtocols = [LoadingProvider.self]
        let settings = UserDefaults.standard
        defer { settings.removeObject(forKey: CatalogStore.refreshKey) }
        settings.set("1", forKey: CatalogStore.refreshKey)
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("FluxLoading-" + UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        func source(_ name: String, manualGuide: Bool = true) -> (IPTVSource, IPTVSecret) {
            (IPTVSource(id: UUID(), name: name, kind: .xtream, hasManualGuide: manualGuide),
             IPTVSecret(endpoint: "http://list-loading.invalid", username: name, password: "fixture", liveExtension: "m3u8",
                        guideAddress: manualGuide ? "http://list-loading.invalid/xmltv.xml" : nil))
        }
        let a = source("A"), b = source("B"), first = a.0.id
        let provider = LoadingProvider.state, guide = GuideFixture()
        func library(_ sources: [(IPTVSource, IPTVSecret)], in folder: URL, build: String = "fixture") -> IPTVLibrary {
            let library = IPTVLibrary(providerFixture: sources, directory: folder, build: build)
            library.fixtureGuideFetch = { _ in try await guide.read() }
            return library
        }
        let shown = library([a, b], in: directory)
        let panel = shown.listLoading
        func idle() -> Bool { shown.synchronization == nil && !shown.isLoading }
        func channels() -> Int { shown.catalogCount(.live) ?? -1 }

        // A first load: each step says what came, and the guide waits for the list.
        provider.hold("get_vod_streams")
        guide.hold(true)
        Task { await shown.selectSource(first) }
        try await until("the channels of the first load") { shown.synchronization != nil && panel.value[.live] == .received(2) }
        try require(shown.isLoading && shown.synchronization?.hasList == false, "a first load has nothing behind it")
        try require(panel.value[.movie] == .loading && panel.value[.guide] == .waiting && channels() < 0,
                    "the films are on their way, \(panel.value[.movie]), and nothing is installed")
        // The home shelf asks for the guide meanwhile: it is the last step that reads it.
        await shown.loadGuide()
        try require(shown.guideStatus == .loading && guide.reads == 0, "the guide waits for the list")
        provider.release("get_vod_streams")
        try await until("the guide of the first load") { shown.synchronization != nil && panel.value[.guide] == .loading }
        try require(channels() == 2 && shown.isLoading && panel.value[.movie] == .received(1) && panel.value[.series] == .received(0),
                    "the list is there while its guide loads")
        guide.hold(false)
        try await until("the end of the first load", idle)
        try require(shown.guideStatus == .ready && guide.reads == 1 && shown.alertMessage == nil && shown.listFetched != nil
                    && panel.value[.guide] == .received(1), "a whole load: \(shown.guideStatus)")
        try require(provider.asked("get_live_streams") == 1 && provider.asked("get_vod_streams") == 1, "nothing was read twice")
        let store = CatalogStore(directory: directory.appendingPathComponent("lists"), build: "fixture")
        try await until("the list kept on the device") { store.keptDate(first) != nil }

        // Annuler during a refresh: the list, its date and its guide stay as they were.
        let fetched = shown.listFetched, kept = store.keptDate(first)
        provider.hold("get_live_streams")
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the refresh to cancel") { shown.synchronization != nil && panel.value[.movie] == .received(1) }
        try require(shown.synchronization?.hasList == true, "a list stands behind a refresh")
        shown.cancelLoading()
        try require(idle() && channels() == 2 && shown.listFetched == fetched && shown.guideStatus == .ready
                    && shown.alertMessage == nil && shown.credentialIssue == nil, "a cancelled refresh changes nothing")
        provider.release("get_live_streams")
        try await Task.sleep(nanoseconds: 200_000_000)
        try require(idle() && shown.listFetched == fetched && store.keptDate(first) == kept && guide.reads == 1, "nothing arrives after Annuler")

        // Annuler during the guide alone: the new list stays, with the guide that was there.
        guide.hold(true)
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the guide to cancel") { shown.synchronization != nil && panel.value[.guide] == .loading && guide.reads == 2 }
        shown.cancelLoading()
        try require(idle() && channels() == 2 && shown.guideStatus == .ready && shown.alertMessage == nil, "a cancelled guide leaves the list")
        guide.hold(false)

        // Two refreshes in a row: the second one is the one that ends.
        provider.hold("get_live_streams")
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the first of two refreshes") { shown.synchronization != nil && panel.value[.movie] == .received(1) }
        let earlier = shown.synchronization?.id
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the second of two refreshes") { shown.synchronization?.id != earlier && panel.value[.movie] == .received(1) }
        provider.release("get_live_streams")
        try await until("the end of two refreshes", idle)
        try require(channels() == 2 && shown.alertMessage == nil, "two refreshes leave one list and no message")

        // A guide that does not come ends its own step and says nothing else.
        guide.fails = true
        Task { await shown.selectSource(first, refresh: true) }
        // What failed stands long enough to be read.
        try await until("the failure of the guide") { shown.synchronization != nil && panel.value[.guide] == .unavailable }
        try await until("the end of a load without its guide", idle)
        try require(shown.alertMessage == nil && channels() == 2, "a guide never ends in a message")
        guide.fails = false

        // Another source, then Annuler: the one that was on screen is back.
        let before = shown.listFetched
        provider.hold("get_live_streams")
        Task { await shown.selectSource(b.0.id) }
        try await until("the other source") { shown.synchronization != nil && shown.selectedSourceID == b.0.id && panel.value[.movie] == .received(1) }
        try require(shown.fixtureLoadHolds.listBefore, "the first source is held for Annuler")
        shown.cancelLoading()
        try require(idle() && shown.selectedSourceID == first && channels() == 2 && shown.listFetched == before
                    && !shown.fixtureLoadHolds.listBefore, "the first source is back")
        provider.release("get_live_streams")
        // Once the other list is there, the one before it is let go: not at the end of its guide.
        guide.hold(true)
        Task { await shown.selectSource(b.0.id) }
        try await until("the guide of the other source") { shown.synchronization != nil && panel.value[.guide] == .loading }
        try require(channels() == 2 && shown.selectedSourceID == b.0.id && !shown.fixtureLoadHolds.listBefore, "two lists are held during the guide")
        guide.hold(false)
        try await until("the end of the other source", idle)
        await shown.selectSource(first)
        try require(idle() && channels() == 2 && shown.selectedSourceID == first, "the first source is kept on the device")

        // The form of a source: Annuler gives its form back, a refusal says so there.
        provider.hold("get_live_streams")
        let form = Task { try await shown.addXtream(name: "C", server: "http://list-loading.invalid", username: "c", password: "fixture", liveExtension: "ts") }
        try await until("the form that loads") { shown.synchronization?.inForm == true && panel.value[.movie] == .received(1) }
        shown.cancelLoading()
        do {
            try await form.value
            throw Failure(description: "a cancelled form added its source")
        } catch is CancellationError {}
        try require(idle() && shown.sources.count == 2 && shown.selectedSourceID == first && channels() == 2, "a cancelled form changes nothing")
        try require(!shown.fixtureLoadHolds.adding, "nothing is held of a cancelled form")
        provider.release("get_live_streams")
        // The reading of a whole text cannot be stopped: the form does not wait
        // for it, from its own key as from the panel of the window.
        for fromTheWindow in [false, true] {
            let reading = HeldReading()
            shown.fixtureAfterRead = { await reading.wait() }
            let text = Task { try await shown.addXtream(name: "C", server: "http://list-loading.invalid", username: "c", password: "fixture",
                                                        liveExtension: "ts", inForm: !fromTheWindow) }
            try await until("the text that is read") { reading.waits }
            if fromTheWindow { shown.cancelLoading() } else { text.cancel() }
            let given = ProcessInfo.processInfo.systemUptime
            do {
                try await text.value
                throw Failure(description: "a cancelled reading added its source")
            } catch is CancellationError {}
            try require(reading.waits && ProcessInfo.processInfo.systemUptime - given < 0.5, "the form waits for what cannot be stopped")
            try require(idle() && shown.sources.count == 2 && !shown.fixtureLoadHolds.adding, "a cancelled reading changes nothing")
            reading.end()
            try await Task.sleep(nanoseconds: 50_000_000)
            try require(idle() && shown.sources.count == 2 && shown.selectedSourceID == first && channels() == 2, "nothing arrives after it")
        }
        shown.fixtureAfterRead = nil
        provider.refuses = true
        do {
            try await shown.addXtream(name: "C", server: "http://list-loading.invalid", username: "c", password: "fixture", liveExtension: "ts")
            throw Failure(description: "a refused account was added")
        } catch IPTVError.authenticationFailed {}
        try require(idle() && shown.sources.count == 2 && shown.alertMessage == nil && !shown.fixtureLoadHolds.adding, "a refused form changes nothing")
        // A refresh that is refused is recoverable where it always was.
        await shown.selectSource(first, refresh: true)
        try require(idle() && shown.credentialIssue != nil && channels() == 2, "a refused refresh keeps its list")
        provider.refuses = false

        // A source renamed while its provider does not give the films: they stay, on the screen
        // and in the whole list kept on the device, which the same identifiers still open.
        let whole = store.keptDate(first)
        try require(whole != nil && shown.catalogCount(.movie) == 1, "the source to rename has a whole list")
        provider.breaks("get_vod_streams", true)
        try await shown.addXtream(name: "A bis", server: a.1.endpoint, username: a.1.username, password: a.1.password,
                                  liveExtension: a.1.liveExtension, replacing: a.0, guideAddress: a.1.guideAddress)
        try await until("the end of the renaming", idle)
        try await Task.sleep(nanoseconds: 100_000_000)
        try require(shown.sources.first { $0.id == first }?.name == "A bis" && channels() == 2 && shown.catalogCount(.movie) == 1,
                    "a renamed source keeps the films its provider did not give, \(String(describing: shown.catalogCount(.movie)))")
        try require(store.keptDate(first) == whole && shown.alertMessage?.contains("incomplet") == true,
                    "the whole list stays on the device, and its user is told")
        shown.alertMessage = nil
        // Another account under the same source has nothing to keep of it.
        try await shown.addXtream(name: "A ter", server: a.1.endpoint, username: "autre", password: a.1.password,
                                  liveExtension: a.1.liveExtension, replacing: a.0, guideAddress: a.1.guideAddress)
        try await until("the end of the other account", idle)
        try await until("the list of the former account to go") { store.keptDate(first) == nil }
        try require(channels() == 2 && shown.catalogCount(.movie) == nil, "the films of another account are not those of this one")
        shown.alertMessage = nil
        provider.breaks("get_vod_streams", false)
        try await shown.addXtream(name: a.0.name, server: a.1.endpoint, username: a.1.username, password: a.1.password,
                                  liveExtension: a.1.liveExtension, replacing: a.0, guideAddress: a.1.guideAddress)
        try await until("the first account again", idle)
        try await until("its list kept again") { store.keptDate(first) != nil }
        try require(channels() == 2 && shown.catalogCount(.movie) == 1 && shown.alertMessage == nil, "the first account is whole again")

        // A list kept on the device opens without its provider, its panel or its guide.
        let reads = guide.reads, lists = provider.asked("get_live_streams")
        let opened = library([a, b], in: directory)
        var panels = 0
        let watch = opened.$synchronization.sink { if $0 != nil { panels += 1 } }
        await opened.selectSource(first)
        try require(opened.catalogCount(.live) == 2 && !opened.isLoading && panels == 0, "the kept list opens by itself")
        try require(guide.reads == reads && provider.asked("get_live_streams") == lists, "a kept list asks its provider nothing")
        watch.cancel()

        // « Garder la liste d'un build précédent quand le format (Stored.version) n'a pas
        // changé » (David, 7/12) : the build is written inside the list, not in the name of its
        // file, and the list of the build before opens at once.
        let updated = library([a, b], in: directory, build: "later")
        let buildLists = provider.asked("get_live_streams")
        var buildPanels = 0
        let buildWatch = updated.$synchronization.sink { if $0 != nil { buildPanels += 1 } }
        await updated.selectSource(first)
        buildWatch.cancel()
        try require(updated.catalogCount(.live) == 2 && !updated.isLoading && buildPanels == 0
                    && provider.asked("get_live_streams") == buildLists, "the list of the build before opens at once")

        // Due, it opens at once all the same, and its provider is asked behind it: the home screen
        // does not wait a provider for a list that the device can show (David, 14/12).
        func grow(old id: UUID) { settings.set(Date(timeIntervalSinceNow: -2 * 86400), forKey: CatalogStore.fetchedKey(id)) }
        grow(old: first)
        let due = library([a, b], in: directory)
        var duePanels = 0
        let dueWatch = due.$synchronization.sink { if $0 != nil { duePanels += 1 } }
        let dueLists = provider.asked("get_live_streams")
        provider.hold("get_live_streams")
        await due.selectSource(first)
        try require(due.catalogCount(.live) == 2 && !due.isLoading && duePanels == 0, "a list that is due opens at once, without a panel")
        let dueFetched = due.listFetched
        try await until("its provider asked behind it") { provider.asked("get_live_streams") == dueLists + 1 }
        due.listRefreshCheck()
        try await Task.sleep(nanoseconds: 100_000_000)
        try require(provider.asked("get_live_streams") == dueLists + 1, "a list being asked for is asked once")
        // A video starts: it has the device for itself, and the list is asked again at its end.
        due.listRefreshCheck(playing: true)
        provider.release("get_live_streams")
        try await Task.sleep(nanoseconds: 200_000_000)
        try require(due.listFetched == dueFetched && due.listRefreshQueued, "nothing is installed under a video")
        due.listRefreshCheck()
        try await until("the list asked at the end of the video") { due.listFetched != dueFetched }
        try require(provider.asked("get_live_streams") == dueLists + 2 && duePanels == 0 && due.catalogCount(.live) == 2 && due.alertMessage == nil,
                    "one more request per section, at the end of the video")
        dueWatch.cancel()
        try await until("the date of the list that came") { store.keptDate(first).map { $0.timeIntervalSinceNow > -60 } ?? false }
        // Its provider refuses the account: the list stays, and the message says it, once.
        grow(old: first)
        provider.refuses = true
        let refused = library([a, b], in: directory)
        await refused.selectSource(first)
        try require(refused.synchronization == nil && refused.catalogCount(.live) == 2, "a refused update keeps the kept list")
        try await until("the refusal told") { refused.alertMessage != nil }
        refused.alertMessage = nil
        refused.listRefreshCheck()
        try await Task.sleep(nanoseconds: 300_000_000)
        try require(refused.alertMessage == nil && refused.catalogCount(.live) == 2, "a refusal is told once")
        provider.refuses = false
        // What the system took from Caches leaves its date behind: its provider is asked, on its panel.
        let purged = source("Purged"), purgedRoot = directory.appendingPathComponent("purged")
        settings.set(Date(), forKey: CatalogStore.fetchedKey(purged.0.id))
        defer { settings.removeObject(forKey: CatalogStore.fetchedKey(purged.0.id)) }
        let emptied = library([purged], in: purgedRoot)
        var emptiedPanels = 0
        let emptiedWatch = emptied.$synchronization.sink { if $0 != nil { emptiedPanels += 1 } }
        await emptied.selectSource(purged.0.id)
        emptiedWatch.cancel()
        try require(emptiedPanels > 0 && emptied.catalogCount(.live) == 2, "a list whose file is gone is asked for")

        // A first load given up: no list, no message, and nothing on its way. Its own source, in
        // its own folder: nothing of another folder's kept list is known here.
        let bareSource = source("Bare")
        let bare = library([bareSource], in: directory.appendingPathComponent("bare"))
        provider.hold("get_live_streams")
        Task { await bare.selectSource(bareSource.0.id) }
        try await until("the first load to cancel") { bare.synchronization != nil && bare.listLoading.value[.movie] == .received(1) }
        bare.cancelLoading()
        try require(bare.synchronization == nil && !bare.isLoading && bare.catalogCount(.live) == nil
                    && bare.alertMessage == nil && bare.credentialIssue == nil, "a cancelled first load ends on an empty home screen")
        provider.release("get_live_streams")
        try await Task.sleep(nanoseconds: 200_000_000)
        try require(bare.catalogCount(.live) == nil && bare.synchronization == nil, "nothing arrives after a cancelled first load")

        // Xtream without manual guide: on-demand per-channel guide ("À la demande"),
        // never waits for a whole XMLTV step during list synchronisation.
        let xtream = source("XtreamOnDemand", manualGuide: false)
        let onDemand = library([xtream], in: directory.appendingPathComponent("ondemand"))
        let guideReadsBefore = guide.reads
        final class StreamLog: @unchecked Sendable {
            private let lock = NSLock()
            private var items: [String] = []
            func append(_ id: String) { lock.withLock { items.append(id) } }
            func snapshot() -> [String] { lock.withLock { items } }
        }
        let streamLog = StreamLog()
        onDemand.fixtureChannelGuideFetch = { item in
            let streamID = item.xtreamStreamID ?? item.id
            streamLog.append(streamID)
            guard streamID == "1" else { return [] }
            let now = Date()
            return [EPGProgramme(channelID: streamID, title: "Journal à la demande",
                                 start: now.addingTimeInterval(-600), end: now.addingTimeInterval(1800),
                                 summary: "Édition en direct.")]
        }
        provider.hold("get_vod_streams")
        Task { await onDemand.selectSource(xtream.0.id) }
        try await until("the channels of the on-demand Xtream load") {
            onDemand.synchronization != nil && onDemand.listLoading.value[.live] == .received(2)
        }
        try require(onDemand.listLoading.value[.guide] == .onDemand, "Xtream without manual guide shows À la demande")
        provider.release("get_vod_streams")
        try await until("the end of the on-demand Xtream load") { onDemand.synchronization == nil && !onDemand.isLoading }
        try require(guide.reads == guideReadsBefore, "on-demand Xtream never downloads a whole XMLTV")
        try require(onDemand.guideStatus == .ready, "on-demand Xtream guide is ready once idle")
        let liveChannels = Array(onDemand.guideChannels.all.items)
        try require(liveChannels.count == 2, "expected 2 channels in on-demand Xtream fixture")
        onDemand.wantProgrammes(for: [liveChannels[0]])
        try await until("on-demand channel programme loaded") {
            onDemand.currentProgramme(for: liveChannels[0])?.title == "Journal à la demande"
        }
        try require(streamLog.snapshot() == ["1"], "only the wished channel was requested")
        try require(onDemand.currentProgramme(for: liveChannels[1]) == nil, "unwished channel stays empty")

        // « une fois par jour ou une fois tous les 3 jours ... ça doit fonctionner » (David,
        // 7/12) : two days went by while the application stayed open. The list on screen stays
        // usable, its provider is asked behind it, one request per section and never a panel.
        settings.set(Date(), forKey: CatalogStore.fetchedKey(first))
        let back = library([a, b], in: directory)
        await back.selectSource(first)
        try require(back.catalogCount(.live) == 2 && back.synchronization == nil && !back.isLoading, "the kept list is open on screen")
        let askedLists = provider.asked("get_live_streams"), movies = provider.asked("get_vod_streams")
        let fetchedBefore = back.listFetched
        var screenPanels = 0
        let screenWatch = back.$synchronization.sink { if $0 != nil { screenPanels += 1 } }
        settings.set(Date(timeIntervalSinceNow: -2 * 86400), forKey: CatalogStore.fetchedKey(first))
        back.listRefreshCheck()
        try await until("the list asked behind the screen") { provider.asked("get_live_streams") > askedLists && back.listFetched != fetchedBefore }
        screenWatch.cancel()
        try require(screenPanels == 0 && back.catalogCount(.live) == 2 && !back.isLoading && back.alertMessage == nil
                    && provider.asked("get_live_streams") == askedLists + 1 && provider.asked("get_vod_streams") == movies + 1,
                    "one request per section, behind the list on screen")
        // The kept list of the screen is the one its provider gave: a check right after asks nothing.
        try await Task.sleep(nanoseconds: 300_000_000)
        let settled = provider.asked("get_live_streams")
        back.listRefreshCheck()
        try await Task.sleep(nanoseconds: 200_000_000)
        try require(provider.asked("get_live_streams") == settled, "a list at its date asks nothing at its return to the front")

        // A video on screen is never interrupted: the check waits for its end (David, 7/12).
        settings.set(Date(timeIntervalSinceNow: -2 * 86400), forKey: CatalogStore.fetchedKey(first))
        let queuedLists = provider.asked("get_live_streams")
        back.listRefreshCheck(playing: true)
        try require(back.listRefreshQueued && provider.asked("get_live_streams") == queuedLists, "a video on screen queues the check")
        back.listRefreshCheck()
        try await until("the check queued behind the video") { provider.asked("get_live_streams") > queuedLists }
        try require(!back.listRefreshQueued && screenPanels == 0, "the check ran after the video, behind the list on screen")

        // « à chaque demarage ... ça doit fonctionner » (David, 7/12) : at a cold launch the kept
        // list opens at once, and its provider is asked after it, in the background.
        settings.set("launch", forKey: CatalogStore.refreshKey)
        let launched = library([a, b], in: directory)
        var launchPanels = 0
        let launchWatch = launched.$synchronization.sink { if $0 != nil { launchPanels += 1 } }
        let launchLists = provider.asked("get_live_streams"), launchMovies = provider.asked("get_vod_streams")
        await launched.selectSource(first)
        try require(launched.catalogCount(.live) == 2 && !launched.isLoading && launchPanels == 0, "the kept list opens at once at a launch")
        let launchFetched = launched.listFetched
        launchWatch.cancel()
        try await until("the provider asked after the launch") { provider.asked("get_live_streams") > launchLists && launched.listFetched != launchFetched }
        try require(launchPanels == 0 && launched.catalogCount(.live) == 2
                    && provider.asked("get_live_streams") == launchLists + 1 && provider.asked("get_vod_streams") == launchMovies + 1,
                    "one request per section after the launch, never a panel")
        settings.set("1", forKey: CatalogStore.refreshKey)
        settings.removeObject(forKey: CatalogStore.fetchedKey(first))
        settings.removeObject(forKey: CatalogStore.fetchedKey(b.0.id))
        settings.removeObject(forKey: CatalogStore.fetchedKey(xtream.0.id))
        print("PASS: load of a list: steps, guide always read, Annuler, two refreshes, guide that fails, other source, form, kept list, build before, due behind the screen, video that queues, launch, on-demand Xtream")
    }
}

/// Work that no cancellation stops, until it is told to end.
@MainActor private final class HeldReading {
    private var held: CheckedContinuation<Void, Never>?
    var waits: Bool { held != nil }
    func wait() async { await withCheckedContinuation { held = $0 } }
    func end() { held?.resume(); held = nil }
}

/// The guide of the fixture: held, failing, or one programme.
private final class GuideFixture: @unchecked Sendable {
    private let lock = NSLock()
    private var held = false, failing = false, readCount = 0, cancelCount = 0
    private func locked<T>(_ body: () -> T) -> T { lock.lock(); defer { lock.unlock() }; return body() }
    var reads: Int { locked { readCount } }
    var cancelled: Int { locked { cancelCount } }
    var fails: Bool { get { locked { failing } } set { locked { failing = newValue } } }
    func hold(_ on: Bool) { locked { held = on } }
    func read() async throws -> EPGIndex {
        locked { readCount += 1 }
        while locked({ held }) {
            do { try await Task.sleep(nanoseconds: 5_000_000) } catch { locked { cancelCount += 1 }; throw error }
        }
        if fails { throw IPTVError.invalidResponse }
        return try XMLTVGuide.parse(Data("""
            <tv><programme channel="a" start="202612020900 +0000" stop="202612021000 +0000"><title>Un</title></programme></tv>
            """.utf8))
    }
}

/// A provider that answers from here: two channels, one film and no series.
private final class LoadingProvider: URLProtocol {
    final class State: @unchecked Sendable {
        private let lock = NSLock()
        private var held = Set<String>(), broken = Set<String>(), counts: [String: Int] = [:], refusing = false, telling = false, renaming = false
        private func locked<T>(_ body: () -> T) -> T { lock.lock(); defer { lock.unlock() }; return body() }
        func hold(_ action: String) { locked { _ = held.insert(action) } }
        func release(_ action: String) { locked { _ = held.remove(action) } }
        func isHeld(_ action: String) -> Bool { locked { held.contains(action) } }
        /// Answered with a page of error in place of its list.
        func breaks(_ action: String, _ on: Bool) { locked { if on { broken.insert(action) } else { broken.remove(action) } } }
        func isBroken(_ action: String) -> Bool { locked { broken.contains(action) } }
        func note(_ action: String) { locked { counts[action, default: 0] += 1 } }
        func asked(_ action: String) -> Int { locked { counts[action] ?? 0 } }
        var refuses: Bool { get { locked { refusing } } set { locked { refusing = newValue } } }
        /// Its film has a picture, and it has a series.
        var tells: Bool { get { locked { telling } } set { locked { telling = newValue } } }
        /// The number of its film is given to another one.
        var renames: Bool { get { locked { renaming } } set { locked { renaming = newValue } } }
    }
    static let state = State()
    private let stopped = NSLock()
    private var isStopped = false

    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "list-loading.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let items = URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems ?? []
        let action = request.url!.path.hasPrefix("/cover") ? "cover" : items.first(where: { $0.name == "action" })?.value ?? ""
        Self.state.note(action)
        DispatchQueue.global().async { [self] in
            while Self.state.isHeld(action) {
                usleep(5_000)
                if ended { return }
            }
            var answer: String, picture: Data?
            switch Self.state.isBroken(action) ? "broken" : action {
            case "broken": answer = "<html>502</html>"
            case "cover": answer = ""; picture = Self.picture
            case "get_series" where Self.state.tells: answer = #"[{"name":"Série","series_id":9,"plot":"Une île"}]"#
            case "get_series_info" where Self.state.tells && Self.state.isBroken("episodes"): answer = #"{"info":{"name":"Série","plot":"Une île"}}"#
            case "get_series_info" where Self.state.tells && Self.state.isBroken("plot"):
                answer = #"{"info":{"name":"Série","genre":"Drame"},"episodes":{"1":[{"id":"91","episode_num":1,"title":"Un","container_extension":"mkv","season":1}]}}"#
            case "get_vod_info" where Self.state.isBroken("plot"): answer = #"{"info":{"genre":"Drame"}}"#
            case "get_series_info" where Self.state.tells:
                answer = #"{"info":{"name":"Série","plot":"Une île"},"episodes":{"1":[{"id":"91","episode_num":1,"title":"Un","container_extension":"mkv","season":1},{"id":"92","episode_num":2,"title":"Deux","container_extension":"mkv","season":1}]}}"#
            case "get_vod_streams" where Self.state.tells:
                answer = #"[{"name":"\#(Self.state.renames ? "Un autre film" : "Film")","stream_id":3,"container_extension":"mkv","stream_icon":"http://list-loading.invalid/cover-3.png"}]"#
            case "": answer = Self.state.refuses ? #"{"user_info":{"auth":0}}"# : #"{"user_info":{"auth":1}}"#
            case "get_live_streams": answer = #"[{"name":"Une","stream_id":1},{"name":"Deux","stream_id":2}]"#
            case "get_vod_info": answer = #"{"info":{"plot":"Synopsis du film 3"}}"#
            case "get_vod_streams": answer = #"[{"name":"Film","stream_id":3,"container_extension":"mkv"}]"#
            default: answer = "[]"
            }
            guard !ended, let url = request.url,
                  let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: nil) else { return }
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: picture ?? Data(answer.utf8))
            client?.urlProtocolDidFinishLoading(self)
        }
    }
    private static let picture: Data = {
        let context = CGContext(data: nil, width: 40, height: 60, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.setFillColor(CGColor(red: 0.2, green: 0.5, blue: 0.7, alpha: 1)); context.fill(CGRect(x: 0, y: 0, width: 40, height: 60))
        let data = NSMutableData(), destination = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil)!
        CGImageDestinationAddImage(destination, context.makeImage()!, nil); CGImageDestinationFinalize(destination)
        return data as Data
    }()
    override func stopLoading() { stopped.lock(); isStopped = true; stopped.unlock() }
    private var ended: Bool { stopped.lock(); defer { stopped.unlock() }; return isStopped }
}
