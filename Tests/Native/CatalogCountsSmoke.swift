import Foundation

/// Runs against an isolated catalogue and preferences suite, without network or accounts.
enum CatalogCountsSmoke {
    @MainActor static func run() async throws {
        let suite = "flux.catalog-counts.test." + UUID().uuidString
        let defaults = UserDefaults(suiteName: suite)!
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
        print("PASS: TV totals, multi-country lists, unvisited movie favorites, source migration, partial response and relaunch")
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

    @MainActor static func run() async throws {
        URLProtocol.registerClass(LoadingProvider.self)
        defer { URLProtocol.unregisterClass(LoadingProvider.self) }
        let settings = UserDefaults.standard
        defer {
            settings.removeObject(forKey: IPTVLibrary.guideEnabledKey)
            settings.removeObject(forKey: CatalogStore.refreshKey)
        }
        settings.set(true, forKey: IPTVLibrary.guideEnabledKey)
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
        // The box takes its step away and gives it back, and nothing is read again.
        shown.toggleGuideSetting()
        try require(panel.value[.guide] == .off && shown.guideStatus == .disabled && panel.value[.movie] == .loading, "unticked: no guide step")
        shown.toggleGuideSetting()
        try require(panel.value[.guide] == .waiting && shown.synchronization != nil, "ticked: the guide step is back")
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

        // Unticked while the guide loads: the transfer stops and the panel goes at once.
        guide.hold(true)
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the guide of the refresh") { shown.synchronization != nil && panel.value[.guide] == .loading && guide.reads == 2 }
        shown.toggleGuideSetting()
        try require(idle() && shown.guideStatus == .disabled && channels() == 2, "unticked during the guide: the load is over")
        try await until("the transfer to be given up") { guide.cancelled == 1 }
        guide.hold(false)

        // Without its guide a list ends with its three sections, and asks nothing more.
        await shown.selectSource(first, refresh: true)
        try require(idle() && guide.reads == 2 && panel.value[.guide] == .off && shown.guideStatus == .disabled, "no guide was asked for")
        // Ticked during the sections: the guide is added, and read once.
        provider.hold("get_live_streams")
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the films of the refresh") { shown.synchronization != nil && panel.value[.movie] == .received(1) }
        shown.toggleGuideSetting()
        provider.release("get_live_streams")
        try await until("the end of the refresh with its guide") { idle() && shown.guideStatus == .ready && guide.reads > 2 }
        try require(guide.reads == 3, "ticked: the guide was read \(guide.reads - 2) times")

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
        try require(idle() && shown.listFetched == fetched && store.keptDate(first) == kept && guide.reads == 3, "nothing arrives after Annuler")

        // Annuler during the guide alone: the new list stays, with the guide that was there.
        guide.hold(true)
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the guide to cancel") { shown.synchronization != nil && panel.value[.guide] == .loading && guide.reads == 4 }
        shown.cancelLoading()
        try require(idle() && channels() == 2 && shown.guideStatus == .ready && shown.alertMessage == nil, "a cancelled guide leaves the list")
        guide.hold(false)

        // Unticked, then ticked again, the box let the guide go: a load that
        // is given up, or that fails, gives it back to who was reading it.
        provider.hold("get_live_streams")
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the refresh of which the guide is let go") { shown.synchronization != nil && panel.value[.movie] == .received(1) }
        shown.toggleGuideSetting()
        shown.toggleGuideSetting()
        shown.cancelLoading()
        try require(idle() && channels() == 2, "the refresh is given up")
        try await until("the guide after Annuler") { shown.guideStatus == .ready }
        try require(guide.reads == 4, "the guide kept on the device is enough, \(guide.reads - 4) more were asked for")
        provider.release("get_live_streams")
        provider.refuses = true
        shown.toggleGuideSetting()
        let refusal = Task { await shown.selectSource(first, refresh: true) }
        shown.toggleGuideSetting()
        await refusal.value
        try await until("the guide after a refusal") { idle() && shown.guideStatus == .ready }
        try require(channels() == 2 && guide.reads == 4, "a refused refresh keeps its list and its guide")
        provider.refuses = false
        // Left without its box it stays off.
        provider.hold("get_live_streams")
        Task { await shown.selectSource(first, refresh: true) }
        try await until("the refresh without its guide") { shown.synchronization != nil && panel.value[.movie] == .received(1) }
        shown.toggleGuideSetting()
        shown.cancelLoading()
        provider.release("get_live_streams")
        try await Task.sleep(nanoseconds: 100_000_000)
        try require(shown.guideStatus == .disabled && guide.reads == 4, "without its box the guide is not read")
        shown.toggleGuideSetting()
        try await until("the guide that the setting gives back") { shown.guideStatus == .ready && guide.reads == 5 }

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

        // A list kept on the device opens without its provider, its panel or its guide.
        let reads = guide.reads, lists = provider.asked("get_live_streams")
        let opened = library([a, b], in: directory)
        var panels = 0
        let watch = opened.$synchronization.sink { if $0 != nil { panels += 1 } }
        await opened.selectSource(first)
        try require(opened.catalogCount(.live) == 2 && !opened.isLoading && panels == 0, "the kept list opens by itself")
        try require(guide.reads == reads && provider.asked("get_live_streams") == lists, "a kept list asks its provider nothing")
        watch.cancel()

        // Kept by another build, it is not opened at all: its provider is asked
        // from the first picture on, and nothing stands behind a first load.
        let updated = library([a, b], in: directory, build: "later")
        provider.hold("get_live_streams")
        Task { await updated.selectSource(first) }
        for _ in 0..<3 { await Task.yield() }
        try require(updated.synchronization?.hasList == false && updated.isLoading, "a new build asks its provider at once")
        try await until("the films of the new build") { updated.listLoading.value[.movie] == .received(1) }
        updated.cancelLoading()
        try require(updated.synchronization == nil && !updated.isLoading && updated.catalogCount(.live) == nil, "nothing is opened again after Annuler")
        provider.release("get_live_streams")

        // Due, its provider is asked behind the panel; Annuler opens what was kept.
        let path = directory.appendingPathComponent("lists/\(first.uuidString).fixture.flux").path
        try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSinceNow: -2 * 86400)], ofItemAtPath: path)
        let due = library([a, b], in: directory)
        provider.hold("get_live_streams")
        Task { await due.selectSource(first) }
        try await until("the list that is due") { due.synchronization != nil && due.listLoading.value[.movie] == .received(1) }
        try require(due.synchronization?.hasList == true && due.catalogCount(.live) == nil, "what is kept stands behind the panel")
        due.cancelLoading()
        try await until("the kept list") { due.synchronization == nil && !due.isLoading && due.catalogCount(.live) == 2 }
        try require(due.alertMessage == nil && due.listFetched != nil, "the kept list is back with its date")
        // Its provider does not answer: the kept list opens and the message says it, once the panel has gone.
        provider.release("get_live_streams")
        provider.refuses = true
        let refused = library([a, b], in: directory)
        await refused.selectSource(first)
        try require(refused.synchronization == nil && refused.catalogCount(.live) == 2 && refused.alertMessage != nil, "a refused update keeps the kept list")
        provider.refuses = false

        // A first load given up: no list, no message, and nothing on its way.
        let bare = library([a], in: directory.appendingPathComponent("bare"))
        provider.hold("get_live_streams")
        Task { await bare.selectSource(first) }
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
        let liveChannels = Array(onDemand.guideChannels.items)
        try require(liveChannels.count == 2, "expected 2 channels in on-demand Xtream fixture")
        onDemand.wantProgrammes(for: [liveChannels[0]])
        try await until("on-demand channel programme loaded") {
            onDemand.currentProgramme(for: liveChannels[0])?.title == "Journal à la demande"
        }
        try require(streamLog.snapshot() == ["1"], "only the wished channel was requested")
        try require(onDemand.currentProgramme(for: liveChannels[1]) == nil, "unwished channel stays empty")
        onDemand.toggleGuideSetting()
        try require(onDemand.guideStatus == .disabled && onDemand.currentProgramme(for: liveChannels[0]) == nil,
                    "turning off the guide clears cached programmes")
        onDemand.toggleGuideSetting()
        print("PASS: load of a list: steps, guide ticked and unticked, Annuler, two refreshes, guide that fails, other source, form, kept list, on-demand Xtream")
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
        private var held = Set<String>(), counts: [String: Int] = [:], refusing = false
        private func locked<T>(_ body: () -> T) -> T { lock.lock(); defer { lock.unlock() }; return body() }
        func hold(_ action: String) { locked { _ = held.insert(action) } }
        func release(_ action: String) { locked { _ = held.remove(action) } }
        func isHeld(_ action: String) -> Bool { locked { held.contains(action) } }
        func note(_ action: String) { locked { counts[action, default: 0] += 1 } }
        func asked(_ action: String) -> Int { locked { counts[action] ?? 0 } }
        var refuses: Bool { get { locked { refusing } } set { locked { refusing = newValue } } }
    }
    static let state = State()
    private let stopped = NSLock()
    private var isStopped = false

    override class func canInit(with request: URLRequest) -> Bool { request.url?.host == "list-loading.invalid" }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let items = URLComponents(url: request.url!, resolvingAgainstBaseURL: false)?.queryItems ?? []
        let action = items.first(where: { $0.name == "action" })?.value ?? ""
        Self.state.note(action)
        DispatchQueue.global().async { [self] in
            while Self.state.isHeld(action) {
                usleep(5_000)
                if ended { return }
            }
            let answer: String
            switch action {
            case "": answer = Self.state.refuses ? #"{"user_info":{"auth":0}}"# : #"{"user_info":{"auth":1}}"#
            case "get_live_streams": answer = #"[{"name":"Une","stream_id":1},{"name":"Deux","stream_id":2}]"#
            case "get_vod_streams": answer = #"[{"name":"Film","stream_id":3,"container_extension":"mkv"}]"#
            default: answer = "[]"
            }
            guard !ended, let url = request.url,
                  let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: nil) else { return }
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: Data(answer.utf8))
            client?.urlProtocolDidFinishLoading(self)
        }
    }
    override func stopLoading() { stopped.lock(); isStopped = true; stopped.unlock() }
    private var ended: Bool { stopped.lock(); defer { stopped.unlock() }; return isStopped }
}
