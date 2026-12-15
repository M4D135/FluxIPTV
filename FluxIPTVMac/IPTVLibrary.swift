import Foundation
import Combine

/// A list being asked of its provider, which the loading panel shows.
struct ListSynchronization: Equatable {
    let id: UUID
    let sourceID: UUID
    /// A list stands behind it, on screen or kept on the device: Annuler gives it back.
    var hasList: Bool
    /// The form of a new source shows the panel itself.
    var inForm = false
}

/// What the loading panel says, apart from the library: a status that
/// changes redraws the panel, and no screen of the library with it.
@MainActor
final class ListLoadingState: ObservableObject {
    enum Control { case cancel }
    @Published private(set) var value = ListLoading()
    /// The control that the keys of a Mac are on.
    @Published var selected = Control.cancel
    /// The panel came, or went, under a key that may still be held: it does
    /// nothing more before it is pressed again.
    var dropsRepeats = false
    func update(_ change: (inout ListLoading) -> Void) {
        var next = value
        change(&next)
        if next != value { value = next }
    }
    func restart(_ loading: ListLoading) { if loading != value { value = loading } }
}

/// Where the programmes stand. Apart from the library, as its loading is: a
/// provider answers channel by channel, and each answer drew the whole screen
/// again for one line of text.
@MainActor
final class GuideProgress: ObservableObject {
    @Published fileprivate(set) var status: EPGGuideStatus = .unavailable
    /// Incremented whenever cached programmes change (on-demand channel arrival,
    /// whole XMLTV load, or reset), so equatable views know to re-read programmes.
    @Published fileprivate(set) var revision = 0
}

@MainActor
final class IPTVLibrary: ObservableObject {
    @Published private(set) var sources: [IPTVSource] = []
    let guideProgress = GuideProgress()
    private(set) var guideStatus: EPGGuideStatus {
        get { guideProgress.status }
        set { if guideProgress.status != newValue { guideProgress.status = newValue } }
    }
    private(set) var guideRevision: Int {
        get { guideProgress.revision }
        set { if guideProgress.revision != newValue { guideProgress.revision = newValue } }
    }
    var guideChannels: CatalogResults { catalogIndex.unfiltered(.live) }
    private var guideStore = ProgrammeGuideStore()
    private enum GuideMode: Equatable { case none, onDemand, xmltv(URL) }
    private var guideModeForSelected: GuideMode = .none
    private var _channelGuide: OnDemandChannelGuide?
    private var guideRevisionPause: Task<Void, Never>?
    private var guideRevisionWaiting = false
    private var wantedGuideChannels: [IPTVItem] = []
    private var programmesAsked = 0
    private var guideLanguageWatcher: AnyCancellable?
    /// The list of each source, kept on the device between two updates.
    private var catalogStore = CatalogStore()
    private var catalogWrites: [UUID: Task<Void, Never>] = [:]
    /// What each source says of its titles, kept on the device with its list
    /// (« mettre en cache permanent qui se met à jour quand on met à jour la
    /// liste », David 14/12).
    private(set) var titleReserve = TitleReserve(directory: FluxKept.folder("FluxCatalogues"))
    /// What is kept ahead of the screen, while nothing else is asked.
    let preparation = LibraryPreparation()
    /// When the list on screen was read at its provider; nil for a file, which has no provider.
    @Published private(set) var listFetched: Date?
    // The guide has no setting any more (David, 7/12 : « la case a cocher au
    // chargement de la liste des programe et la desactivation de celui ci c
    // inutile »). It is always read: per channel on demand for Xtream without a
    // manual XMLTV, whole otherwise. The retired key is dropped by
    // `FluxRetiredPreferences` at the launch.
    private var guideIndex = EPGIndex.empty
    private var guideEndpoints: [UUID: URL] = [:]
    private var guideRequestedFor: UUID?
    private var guideLanguage: String?
    private var guideFetched: Date?
    /// A guide that did not come is not asked for at each screen that opens.
    private var guideRest = Date.distantPast
    private var guideToken = UUID()
    private var guideTask: Task<Void, Never>?
    private var guideWrites: [UUID: Task<Void, Never>] = [:]
    private var guideWaiters = Set<UUID>()
    #if FLUX_CATALOG_UI_TESTING
    private var fixtureGuideSource: UUID?
    private var fixtureOnDemandSource: UUID?
    /// Answers for the provider of a whole-XMLTV guide in the checks of a load.
    var fixtureGuideFetch: (@Sendable (URL) async throws -> EPGIndex)?
    /// Answers per channel for an on-demand Xtream guide in the bench fixtures.
    var fixtureChannelGuideFetch: (@Sendable (IPTVItem) async throws -> [EPGProgramme])?
    /// What the reading of a source being added does that nothing can stop.
    var fixtureAfterRead: (() async -> Void)?
    /// A load asked for by a flow of the bench stays where it starts.
    var fixtureHoldsLoading = false
    /// The secrets of its sources stay in memory (`init(providerFixture:)`).
    private var fixtureSecrets = false
    /// Or fails after a moment, with this to say.
    var fixtureLoadMessage: String?
    #endif

    @Published private(set) var catalogResults = CatalogResults(kind: .live)
    @Published private(set) var isFiltering = false
    private var catalogIndex = CatalogIndex() { didSet { cachedVisibleDock = nil } }
    private var filterTask: Task<Void, Never>?
    private var filterToken = UUID()
    /// The titles of a kind already sorted in a chosen order (lot C, mission
    /// 0.9.64): the first titles in an order are sorted away from the main
    /// thread, and the result is kept for the next time, until a new list is
    /// installed. What the kept result holds are the places of its titles,
    /// not copies of them (lot C2): a sorted list of 120 000 titles cost a
    /// copy of 47 MB beside the index, it keeps a table of places now.
    private var orderCache: [IPTVMediaKind: [CatalogOrder: CatalogResults]] = [:] {
        didSet {
            // Emptied when another list is installed: what was gathered from
            // the one before goes with it, and the titles it held.
            if orderCache.isEmpty { languageCache.removeAll(); groupingTables.removeAll(); groupedResults.removeAll(); groupedScope = nil }
        }
    }
    /// What each kind showed last in the languages chosen: come back to, it is
    /// there, and is not looked for again among all its titles.
    private var languageCache: [IPTVMediaKind: (order: CatalogOrder, codes: Set<String>, results: CatalogResults)] = [:]
    /// How the column gathers the films and the series when it does not name
    /// the categories of the provider (Réglages › Bibliothèque, David, 15/12):
    /// the facts of a kind are read once for a list, away from the screen,
    /// and kept for the last three ways of gathering it (two bytes a title).
    private var groupingTables: [IPTVMediaKind: [CatalogGroupingTable]] = [:]
    private func groupingTable(_ grouping: CatalogGrouping, kind: IPTVMediaKind) -> CatalogGroupingTable? {
        groupingTables[kind]?.last { $0.grouping == grouping }
    }
    private func keepGroupingTable(_ table: CatalogGroupingTable, kind: IPTVMediaKind) {
        var tables = groupingTables[kind, default: []]
        tables.removeAll { $0.grouping == table.grouping }
        tables.append(table)
        if tables.count > 3 { tables.removeFirst(tables.count - 3) }
        groupingTables[kind] = tables
    }
    /// What was shown gathered that way without a search nor a list, a few
    /// of each kind: come back to, it is there.
    private var groupedResults: [IPTVMediaKind: [GroupedResults]] = [:]
    private struct GroupedResults {
        let grouping: CatalogGrouping
        let order: CatalogOrder
        let codes: Set<String>
        /// The titles of the kind it was gathered from (`CatalogResults.revision`).
        let source: UUID
        let results: CatalogResults
    }
    /// What the column counts in each group when it gathers by a fact: the
    /// titles of the kind in the languages kept, whatever the search or the list.
    private var groupedScope: (kind: IPTVMediaKind, grouping: CatalogGrouping, codes: Set<String>, results: CatalogResults)?
    /// How the column gathers the titles it names (`scopeGroups`).
    private(set) var scopeGrouping = CatalogGrouping.provider
    private var scopeKind: IPTVMediaKind?
    private var scopeGroupOrder = CatalogGroupOrder.defaultValue
    private var detailCache: [String: IPTVTitleInfo] = [:]
    private var detailOrder: [String] = []
    /// Those of which the device kept the details since before the list came.
    private var olderDetails = Set<String>()
    /// When the provider answered that it has nothing to say of a title: the
    /// selection that passes on it again does not ask at once.
    private var silentTitles: [String: Date] = [:]
    private struct DetailRequest: Hashable {
        let id: String
        let episodes: Bool
    }
    private struct PendingDetail {
        let task: Task<IPTVTitleInfo, Never>
        var readers: Set<UUID>
    }
    private var pendingDetails: [DetailRequest: PendingDetail] = [:]
    private var detailWrites: [TitleReserve.Key: Task<Void, Never>] = [:]
    private static let silentRest: TimeInterval = 600
    /// The details of the neighbours of the selection, asked in the background
    /// once the selection rests (« Plus de tampon pour la fluidité », chantier 3).
    private var infoWarmTask: Task<Void, Never>?
    /// When the remote last served a browse change (lot P3, mission 0.9.64):
    /// the background list refresh of a modest machine waits for its rest.
    private var lastRemoteServed = Date()
    /// How long the remote has last served, in seconds (lot P3): what waits for
    /// a rest reads it — the background list refresh above, and the hidden
    /// preheat of a modest machine (lot P8-fin), which waits a second and a half.
    var remoteRested: TimeInterval { max(0, Date().timeIntervalSince(lastRemoteServed)) }
    /// The warming of the guide of the channels a screen will likely ask for.
    private var guideWarmTask: Task<Void, Never>?
    @Published private(set) var selectedSourceID: UUID? { didSet { cachedVisibleDock = nil } }
    @Published var selectedItemID: String?
    @Published var search = "" {
        didSet {
            guard oldValue != search, !restoringBrowsing else { return }
            // What is typed is a search, on its own screen: the section
            // where it was typed keeps what it showed.
            if !searchScreen, Self.searchHasAScreen, !search.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                enterSearchScreen()
                return
            }
            browsingFilterChanged(); updateResults(debounce: true); updateSearchCounts()
        }
    }
    /// The screen of the search, with its own column and its own pictures:
    /// "recherche n'a pas son menu dédié", and the series showed the
    /// pictures of the search (David, 27/11). Its query runs over the whole
    /// catalogue of a kind, whatever the filters of that section, which
    /// keeps them; no section keeps a query.
    @Published private(set) var searchScreen = false
    /// How many titles of each kind the query finds, on the screen of the search.
    @Published private(set) var searchCounts: [IPTVMediaKind: Int] = [:]
    /// The last queries sent, the latest first.
    @Published private(set) var recentSearches: [String] = []
    static let recentSearchesKey = "fluxiptv.search.recent.v1"
    #if os(macOS) || os(tvOS)
    static let searchHasAScreen = true
    #else
    static let searchHasAScreen = false
    #endif
    private var countTask: Task<Void, Never>?
    @Published var contentKind: IPTVMediaKind = .live {
        didSet { if oldValue != contentKind && !restoringBrowsing { changeBrowsingKind() } }
    }
    @Published var group: String? {
        didSet {
            guard oldValue != group, !restoringBrowsing else { return }
            groupGathering = scopeKind == contentKind ? scopeGrouping : keptGrouping(for: contentKind)
            browsingFilterChanged()
        }
    }
    /// How the column gathered the titles when `group` was chosen in it: a
    /// group of another way of gathering is left, whatever its name.
    private var groupGathering = CatalogGrouping.provider
    @Published var groupSearch = "" {
        didSet { if oldValue != groupSearch { rememberBrowsingChange() } }
    }
    @Published var continueOnly = false {
        didSet {
            guard oldValue != continueOnly && !restoringBrowsing else { return }
            if continueOnly && selectedPresetID != nil {
                restoringBrowsing = true
                selectedPresetIDs.removeValue(forKey: contentKind)
                restoringBrowsing = false
                updateResults(clear: true)
            } else if !countryCodes.isEmpty {
                // « À reprendre » leaves the languages aside, and the catalogue takes them back.
                updateResults(clear: true)
            }
            browsingFilterChanged()
        }
    }
    @Published var countryCodes: Set<String> = [] {
        didSet {
            guard oldValue != countryCodes && !restoringBrowsing else { return }
            restoringBrowsing = true
            // A group gathered by a fact is judged when the column has counted it again.
            if let group, !countryCodes.isEmpty, keptGrouping(for: contentKind) == .provider,
               catalogIndex.facetCount(contentKind, group: group, codes: countryCodes) == 0 {
                self.group = nil
            }
            restoringBrowsing = false
            browsingFilterChanged()
            updateResults(clear: true)
            // The last titles that came are those of the languages kept: the
            // list is looked through again once the choice is over.
            autoNewestDelay?.cancel()
            autoNewestDelay = Task { [weak self] in
                do { try await Task.sleep(nanoseconds: 1_500_000_000) } catch { return }
                self?.rebuildAutoLists()
            }
        }
    }

    var countryCode: String? {
        get { countryCodes.sorted().first }
        set { countryCodes = newValue.map { [$0] } ?? [] }
    }

    func toggleCountry(_ code: String?) {
        guard let code else { countryCodes = []; return }
        if countryCodes.contains(code) { countryCodes.remove(code) }
        else { countryCodes.insert(code) }
    }
    @Published var catalogPage = 0 {
        didSet { if oldValue != catalogPage { rememberBrowsingChange() } }
    }
    /// The title the remote rests on, kept for the next visit. Not
    /// published: no view draws it, and it changes with every press of the
    /// remote, which rebuilt every view of the library.
    var browseItemID: String? {
        didSet { if oldValue != browseItemID { rememberBrowsingChange() } }
    }
    @Published private(set) var browsingRevision = UUID()
    private var favoriteCounts: [String: Int] = [:]
    private(set) var favoriteRevision = 0
    private var dockFavoriteIDs: Set<String>?
    @Published private(set) var presets = FavoritePresets() {
        didSet {
            favoriteRevision &+= 1
            favoriteCounts.removeAll()
            if selectedPresetID != nil && !restoringBrowsing { updateResults() }
        }
    }
    @Published private(set) var selectedPresetIDs: [IPTVMediaKind: String] = [:] {
        didSet {
            if oldValue[contentKind] != selectedPresetIDs[contentKind] && !restoringBrowsing {
                if selectedPresetIDs[contentKind] != nil {
                    restoringBrowsing = true
                    continueOnly = false
                    restoringBrowsing = false
                }
                browsingFilterChanged(); updateResults(clear: true)
            }
        }
    }
    /// What the user keeps in the dock: shortcuts in named sections, lists
    /// shown as folders, and what was watched last. Identifiers and names
    /// only, as for the favourites: never an address.
    @Published private(set) var dockShelf = DockShelf() {
        didSet {
            favoriteRevision &+= 1
            favoriteCounts.removeAll(); cachedVisibleDock = nil; dockFavoriteIDs = nil
        }
    }
    /// The section or the folder of the dock that the favourites show in
    /// the place of a list: what the bar keeps is found among them too.
    @Published var favoriteDockSectionID: String? {
        didSet { if oldValue != favoriteDockSectionID && !restoringBrowsing { updateResults() } }
    }
    @Published private(set) var isLoading = false
    /// The list being asked of its provider, guide included; nil while the
    /// list kept on the device opens, which asks nothing and shows no panel.
    @Published private(set) var synchronization: ListSynchronization?
    let listLoading = ListLoadingState()
    private var loadTask: Task<Void, Never>?
    /// Gives up the reading of a source being added, which is not the one on
    /// screen. Not its task, which would keep the whole list it came back with.
    private var stopAdding: (token: UUID, stop: () -> Void)?
    /// What was on screen when another source was chosen, for Annuler.
    private var listBefore: (sourceID: UUID, index: CatalogIndex, kinds: Set<IPTVMediaKind>, fetched: Date?)?
    private var issueBefore: String?
    /// What a load has to say, once its panel has gone.
    private var loadMessage: String?
    @Published var alertMessage: String?
    @Published private(set) var credentialIssue: String?

    private let sourcesKey = "fluxiptv.savedSources.v1"
    private let favoritesKey = "fluxiptv.favorites.v1"
    private let presetsKey = "fluxiptv.favoritePresets.v2"
    private var browsingPreferences = CatalogBrowsingPreferences()
    private var sourceDefaults: UserDefaults?
    private var sourceReadError: Error?
    private var browsingDefaults: UserDefaults? = .standard
    private var browsingContext: (sourceID: UUID, kind: IPTVMediaKind)?
    private var loadedCatalogSourceID: UUID?
    private var loadedKinds: Set<IPTVMediaKind> = []
    private var scopeGroupRevision: UUID?
    private var scopeGroupCodes: Set<String> = []
    private(set) var scopeGroups: [String] = []
    private var restoringBrowsing = false
    private var browsingSaveTask: Task<Void, Never>?
    private var browsingDirty = false
    private var seriesCache: [String: [IPTVSeason]] = [:]
    /// Until when they are believed. After that their provider is asked again, and
    /// they still serve if it does not answer.
    private var seriesUntil: [String: Date] = [:]
    /// The series whose seasons kept at hand are those known before an answer that told nothing.
    private var unheardSeasons = Set<String>()
    /// When the provider of each series was last heard, in turns: an answer that comes meanwhile
    /// goes before those known.
    private var heardSeasons: [String: UInt64] = [:]
    private var hearingTurn: UInt64 = 0
    /// Before a provider that did not give the episodes of a series is asked again.
    private static let seasonsRetry: TimeInterval = 2 * 60
    /// The episodes that came with the details of the series selected last: OK follows closely.
    private var seasonsAhead: (id: String, seasons: [IPTVSeason], asked: Date)?
    /// The series whose seasons are kept, oldest first. Each holds all its
    /// episodes: an evening through series kept every one of them.
    private var seriesOrder: [String] = []
    private var loadID = UUID()
    // Keep successful reads in RAM only. Never prompt while changing media.
    private var sessionCredentials = SessionCredentialCache<IPTVSecret>()

    @Published private(set) var personalDocument = PersonalLibraryDocument() { didSet { cachedVisibleDock = nil } }
    @Published private(set) var personalSession = UUID()
    @Published private(set) var personalRevision = UUID()
    @Published private(set) var personalStoreError: String?
    struct PersonalDestination: Identifiable {
        let id = UUID()
        let session: UUID
        var item: IPTVItem?
        var kind: IPTVMediaKind
        var query = CatalogQuery()
        var languages = Set<String>()
        var order = CatalogOrder.provider
    }
    @Published private(set) var personalPanelCount = 0
    func personalPanelOpened() { personalPanelCount += 1 }
    func personalPanelClosed() { personalPanelCount = max(0, personalPanelCount - 1) }
    @Published var personalDestination: PersonalDestination?
    @Published private(set) var advancedLanguages = Set<String>()
    func presentPersonalItem(_ item: IPTVItem) {
        guard mayOpen(item) else { return }
        personalDestination = PersonalDestination(session: personalSession, item: item, kind: item.kind)
    }
    func presentSearch(kind: IPTVMediaKind, query: CatalogQuery, languages: Set<String>, order: CatalogOrder) {
        guard query.isValid else { return }
        personalDestination = PersonalDestination(session: personalSession, kind: kind, query: query, languages: languages, order: order)
    }
    private var advancedOrder: CatalogOrder?
    func applyAdvanced(_ query: CatalogQuery, languages: Set<String>, order: CatalogOrder? = nil) {
        // Apply all fields before starting a single filter and count.
        restoringBrowsing = true
        advancedOrder = order; advancedLanguages = languages; advancedQuery = query; search = query.text
        restoringBrowsing = false
        if !searchScreen, !search.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { enterSearchScreen(); return }
        browsingFilterChanged()
        updateResults(clear: true)
        updateSearchCounts()
    }
    private var advancedQuery = CatalogQuery()
    @Published private(set) var ruleLists: [FavoritePreset] = [] { didSet { favoriteCounts.removeAll() } }
    private var ruleOrder: [String: [String]] = [:]
    /// The libraries that fill themselves with what was watched last, what
    /// was left unfinished and what has just come (`AutoShelf`), each in its
    /// order. One that holds nothing is not shown.
    @Published private(set) var autoLists: [FavoritePreset] = [] { didSet { favoriteCounts.removeAll() } }
    private var autoOrder: [String: [String]] = [:]
    /// Moves with every change of those libraries, that of an order too.
    private(set) var autoRevision = 0
    @Published private(set) var autoShelves = AutoShelves()
    /// What has come last, of each kind, for the state of the list it was picked from.
    private var autoNewest: [IPTVMediaKind: (source: HomeSource, ids: [String])] = [:]
    private var autoNewestTasks: [IPTVMediaKind: (source: HomeSource, task: Task<Void, Never>)] = [:]
    private var autoNewestDelay: Task<Void, Never>?
    private var rulesTask: Task<Void, Never>?
    @Published private(set) var catalogueChanges: PersonalCatalogueChanges?
    private var followRefresh: Task<Void, Never>?
    private var changesTask: Task<Void, Never>?
    private let observations = CatalogObservationStore()
    var allDisplayLists: [FavoritePreset] { presets.lists + autoLists + ruleLists }
    func displayList(id: String) -> FavoritePreset? {
        presets.list(id: id) ?? autoLists.first { $0.id == id } ?? ruleLists.first { $0.id == id }
    }
    /// The titles of a list that keeps them in an order of its own.
    func listOrder(_ id: String) -> [String]? { autoOrder[id] ?? ruleOrder[id] }
    /// The order that the list shown in the grid asks for, before that of
    /// the catalogue: a rule may leave it to the catalogue.
    private func gridOrder(_ id: String) -> [String]? {
        guard id.hasPrefix("smart:") else { return listOrder(id) }
        let rule = personalProfile.smartShelves.first { "smart:" + $0.id == id }
        return rule.map { $0.order == .provider } ?? true ? nil : listOrder(id)
    }
    /// Whether the titles on screen stand in the order that the user chose for the catalogue: a
    /// list may have one of its own, and so may a search.
    var followsChosenOrder: Bool {
        searchScreen ? advancedOrder == nil : dockMembership != nil || selectedPreset == nil || selectedPresetID.flatMap(gridOrder) == nil
    }
    private var cachedVisibleDock: DockShelf?
    var visibleDockShelf: DockShelf {
        if let cachedVisibleDock { return cachedVisibleDock }
        let profile = personalProfile
        guard profile.isChild || !profile.hiddenIDs.isEmpty || !profile.hiddenGroups.isEmpty ||
                !profile.overrides.isEmpty || profile.preferences.hideSpoilers else { return dockShelf }
        let visible = dockShelf.presenting { shortcut in
            guard !profile.hiddenIDs.contains(shortcut.id), !profile.hiddenIDs.contains(shortcut.itemID) else { return nil }
            let raw = providerIndex?.versions.rawItem(id: shortcut.itemID)
            let current = raw?.sourceID == shortcut.sourceID && selectedSourceID == shortcut.sourceID ? raw : nil
            if let current {
                guard mayOpen(current) else { return nil }
            } else if profile.isChild || profile.hiddenGroups.contains(where: { $0.sourceID == shortcut.sourceID.uuidString }) {
                return nil
            }
            var shown = shortcut
            if let current, let correction = profile.overrides.first(where: { $0.id == current.id }), let title = correction.title {
                shown.name = title
                if shown.target != .season && shown.target != .episode { shown.title = title }
            }
            if shown.target == .episode, profile.preferences.hideSpoilers, !revealedSeries.contains(shown.itemID),
               shown.episodeID.flatMap({ sessionHistory.entries[$0] })?.completed != true {
                shown.title = shown.name + " · " + (shown.badge ?? personalText("Épisode", "Episode"))
            }
            return shown
        }
        cachedVisibleDock = visible
        return visible
    }
    var displayDockShelf: DockShelf {
        var shelf = visibleDockShelf
        for list in autoLists where AutoShelf(listID: list.id).map(autoShelves.place(of:)) == .dock { shelf.setStack(list.id, shown: true) }
        for list in ruleLists { shelf.setStack(list.id, shown: true) }
        return shelf
    }
    func ruleEnabled(_ rule: SmartShelfRule) -> Bool { rule.enabled != false }
    func setRuleEnabled(_ rule: SmartShelfRule, _ enabled: Bool) {
        do { try editProfile { profile in
            guard let i = profile.smartShelves.firstIndex(where: { $0.id == rule.id }) else { return }
            profile.smartShelves[i].enabled = enabled
        } } catch { alertMessage = error.localizedDescription }
    }
    private func rebuildRuleLists() {
        rulesTask?.cancel()
        rulesTask = nil
        let profile = personalProfile, index = catalogIndex, history = sessionHistory, anchors = historyAnchors
        let source = selectedSourceID
        guard !profile.smartShelves.isEmpty || !profile.collections.isEmpty else {
            ruleOrder = [:]; ruleLists = []
            reconcileRuleSelection()
            return
        }
        let worker = Task.detached(priority: .utility) { () throws -> ([FavoritePreset], [String: [String]]) in
            var lists: [FavoritePreset] = [], order: [String: [String]] = [:]
            for rule in profile.smartShelves where rule.enabled != false && (rule.sourceID == nil || rule.sourceID == source) {
                try Task.checkCancellation()
                let result = try index.matching(kind: rule.kind, search: rule.query.text, countryCodes: Set(rule.languageCodes ?? []), order: rule.order,
                                                query: rule.query, history: history, historyAnchors: anchors)
                let ids = result.all.items.map(\.id)
                let listID = "smart:" + rule.id
                lists.append(FavoritePreset(id: listID, kind: rule.kind, name: rule.name, itemIDs: Set(ids), isDefault: false))
                order[listID] = ids
            }
            for collection in profile.collections {
                for kind in [IPTVMediaKind.movie, .series] {
                    let ids = collection.itemIDs.filter { index.item(id: $0)?.kind == kind }
                    guard !ids.isEmpty else { continue }
                    let listID = "collection:" + kind.rawValue + ":" + collection.id
                    lists.append(FavoritePreset(id: listID, kind: kind, name: collection.name, itemIDs: Set(ids), isDefault: false))
                    order[listID] = ids
                }
            }
            return (lists, order)
        }
        rulesTask = Task {
            let result = await withTaskCancellationHandler(operation: { try? await worker.value }, onCancel: { worker.cancel() })
            guard !Task.isCancelled else { return }
            rulesTask = nil
            guard let result, result.1 != ruleOrder || result.0 != ruleLists else {
                reconcileRuleSelection()
                return
            }
            ruleOrder = result.1
            ruleLists = result.0
            personalRevision = UUID()
            reconcileRuleSelection()
            if selectedPresetID != nil { updateResults() }
        }
    }

    private func reconcileRuleSelection() {
        for (kind, id) in selectedPresetIDs where loadedKinds.contains(kind) && (id.hasPrefix("smart:") || id.hasPrefix("collection:")) {
            if !ruleLists.contains(where: { $0.id == id && $0.kind == kind }) { selectedPresetIDs[kind] = nil }
        }
    }

    private func buildingList(_ id: String, kind: IPTVMediaKind) -> Bool {
        if let shelf = AutoShelf(listID: id) {
            return shelf.kind == kind && shelf.content == .newest && autoShelves.place(of: shelf) != .off && autoNewestTasks[kind] != nil
        }
        return rulesTask != nil && (id.hasPrefix("smart:") || id.hasPrefix("collection:"))
    }

    // MARK: The libraries that fill themselves

    /// Those of the profile, as its dock and its lists are.
    private static func storedAutoShelves(_ defaults: UserDefaults) -> AutoShelves {
        defaults.string(forKey: AutoShelves.storageKey).flatMap(AutoShelves.init(rawValue:)) ?? AutoShelves()
    }
    /// Whether the list on screen says when its titles came. Without it the
    /// libraries of what is new stay empty.
    func tellsArrivals(_ kind: IPTVMediaKind) -> Bool { !browsingCatalogReady || !loadedKinds.contains(kind) || catalogIndex.isDated(kind) }
    func setAutoShelves(_ next: AutoShelves) {
        guard next != autoShelves else { return }
        guard savePreference(next.rawValue, key: AutoShelves.storageKey) else { return }
        autoShelves = next
        // One that is on screen and is hidden now leaves it.
        for (kind, id) in selectedPresetIDs where AutoShelf(listID: id).map(next.place(of:)) == .off { selectedPresetIDs.removeValue(forKey: kind) }
        rebuildAutoLists()
    }
    /// Makes these libraries again. Nothing is published while they hold the
    /// same titles: the viewing history moves while a film plays.
    func rebuildAutoLists() {
        guard browsingCatalogReady, personalStoreError == nil else { return }
        let limit = autoShelves.count, shown = AutoShelf.allCases.filter { autoShelves.place(of: $0) != .off && loadedKinds.contains($0.kind) }
        pickNewest(for: Set(shown.filter { $0.content == .newest }.map(\.kind)))
        let unfinished = shown.contains { $0.content == .unfinished } ? unfinishedTitles(history: sessionHistory) : []
        var lists: [FavoritePreset] = [], order: [String: [String]] = [:]
        for shelf in shown {
            let ids: [String] = switch shelf.content {
            case .watched: watchedTitles(shelf.kind, history: sessionHistory, limit: limit).compactMap { $0.item?.id }
            case .unfinished: unfinished.compactMap(\.item).filter { $0.kind == shelf.kind }.prefix(limit).map(\.id)
            case .newest: (autoNewest[shelf.kind]?.ids ?? []).lazy.compactMap { self.catalogItem(id: $0)?.id }.prefix(limit).map { $0 }
            }
            // The one on screen stays, emptied, until it is left.
            guard !ids.isEmpty || selectedPresetIDs[shelf.kind] == shelf.listID else { continue }
            lists.append(FavoritePreset(id: shelf.listID, kind: shelf.kind, name: InterfaceLanguage.text(shelf.title), itemIDs: Set(ids), isDefault: false))
            order[shelf.listID] = ids
        }
        guard order != autoOrder || lists != autoLists else { return }
        let inFront = selectedPresetID.flatMap { id in AutoShelf(listID: id).map { _ in id } }
        let moved = inFront.map { autoOrder[$0] != order[$0] } ?? false
        autoOrder = order
        autoRevision &+= 1
        autoLists = lists
        if moved, !restoringBrowsing { updateResults() }
    }
    /// The last titles that came, for those kinds: the whole list is looked
    /// through apart from the screen, once for each state of it.
    private func pickNewest(for kinds: Set<IPTVMediaKind>) {
        for kind in [IPTVMediaKind.movie, .series] {
            var wanted = kinds.contains(kind) && catalogIndex.isDated(kind) ? homeSource(kind, language: Self.currentGuideLanguage()) : nil
            wanted?.minutes = 0
            guard let source = wanted else {
                autoNewestTasks[kind]?.task.cancel(); autoNewestTasks[kind] = nil; autoNewest[kind] = nil
                continue
            }
            guard autoNewest[kind]?.source != source, autoNewestTasks[kind]?.source != source else { continue }
            autoNewestTasks[kind]?.task.cancel()
            autoNewestTasks[kind] = (source, Task { [weak self] in
                guard let found = await self?.homeTitles(kind, from: source), !Task.isCancelled, let self else { return }
                self.autoNewest[kind] = (source, found.newest ? found.items.map(\.id) : [])
                self.autoNewestTasks[kind] = nil
                self.rebuildAutoLists()
            })
        }
    }
    private func clearAutoLists() {
        autoNewestDelay?.cancel()
        for (_, pending) in autoNewestTasks { pending.task.cancel() }
        autoNewestTasks = [:]; autoNewest = [:]; homePicks = []
        autoOrder = [:]; autoRevision &+= 1
        if !autoLists.isEmpty { autoLists = [] }
    }

    func channel(forReplay item: IPTVItem) -> IPTVItem? {
        guard let permit = replayPermits[item.id], permit.item == item, mayOpen(permit.channel) else { return nil }
        return permit.channel
    }
    func acknowledgeChanges() {
        guard let source = selectedSourceID, !personalProfile.isChild else { return }
        let observation = catalogueChanges?.observedAt
        catalogueChanges = nil
        Task { try? await observations.acknowledge(source, observedAt: observation) }
    }
    private func observeComplete(_ index: CatalogIndex, source: UUID) {
        guard browsingDefaults != nil, !index.items.isEmpty else { return }
        let date = Date()
        followRefresh?.cancel()
        let session = personalSession
        let followed = personalProfile.followedSeries.filter { $0.sourceID == source.uuidString }
        if !followed.isEmpty {
            followRefresh = Task(priority: .utility) {
                var found: [String: [String]] = [:]
                for follow in followed {
                    guard !Task.isCancelled, personalSession == session, selectedSourceID == source else { break }
                    // Those known, shown when its provider gave none, are not what it says now.
                    if let item = index.item(id: follow.id), mayOpen(item), (try? await askSeasons(for: item, force: true, observing: false, renewed: nil))?.heard == true,
                       let seasons = seriesCache[item.id], !seasons.isEmpty { found[item.id] = seasons.flatMap { $0.episodes.map(\.id) } }
                    await Task.yield()
                }
                // Told once for all of them: the profile is written, and what
                // shows it is drawn again, at each.
                if !Task.isCancelled, personalSession == session, selectedSourceID == source { observeEpisodes(found) }
            }
        }
        Task {
            do {
                let changes = try await observations.record(index: index, source: source, at: date)
                if selectedSourceID == source, !personalProfile.isChild { catalogueChanges = changes }
            } catch { if selectedSourceID == source { alertMessage = "Impossible d’enregistrer le bilan du catalogue." } }
        }
    }
    private(set) var projectionPending = false
    private var providerIndex: CatalogIndex? { didSet { hiddenWorks = nil } }
    private var projectionTask: Task<Void, Never>?
    private var rememberedKeys: [String: String] = [:] { didSet { hiddenWorks = nil } }
    /// See `PersonalLibraryStore.WorkReferences.names`.
    private var allowedNames: [String: String] = [:]
    private var allowedFacts: [String: PersonalLibraryStore.TitleFacts] = [:]
    /// The works that the profile hides, and the titles they were read from:
    /// each title that shows is looked up there.
    private var hiddenWorks: (ids: Set<String>, keys: Set<String>)?
    private var historyAnchors: [String: String] = [:]
    private var versionChoices = CatalogVersionPreferences()
    private var replayPermits: [String: (item: IPTVItem, channel: IPTVItem)] = [:]
    @Published private(set) var spoilerRevision = UUID() { didSet { cachedVisibleDock = nil } }
    private var revealedSeries = Set<String>()
    private var episodeParents: [String: String] = [:]
    @Published private(set) var personalHistoryRevision = UUID()
    private(set) var sessionHistory = ViewingHistory()
    private var profileDefaults: (String) -> UserDefaults = PersonalProfileStorage.defaults(for:)
    private var profileStore = PersonalLibraryStore.application
    var personalProfile: PersonalProfile { personalDocument.activeProfile ?? PersonalProfile(id: "locked", name: "Profil", isChild: true) }

    deinit {
        // A paused preparation can otherwise keep its catalogue and wake indefinitely.
        let preparation = self.preparation
        Task { @MainActor in preparation.begin(nil) }
    }

    init() {
        do {
            sourceDefaults = .standard
            try profileStore.captureLegacy(.standard, keys: [favoritesKey, presetsKey, DockShelf.storageKey, CatalogBrowsingPreferences.storageKey,
                Self.recentSearchesKey, "fluxiptv.history.v1", TrackMemory.storageKey, "fluxiptv.playback.settings.v1", "fluxiptv.resumeEnabled", "fluxiptv.nextEpisode"])
            personalDocument = try profileStore.load()
            let domain = try profileDomain(personalDocument.activeProfileID)
            PersonalProfileStorage.activate(personalDocument.activeProfileID)
            openProfile(domain)
        } catch {
            // The cause stands under the sentence: on a television nothing
            // else would tell it (0.9.66 on an Apple TV, David, 13/12).
            personalStoreError = "La bibliothèque personnelle ne peut pas être ouverte.\n" + error.localizedDescription
            PersonalProfileStorage.activate("locked")
            browsingDefaults = nil
            return
        }
        do {
            sources = try IPTVSource.saved(in: .standard, key: sourcesKey)
        } catch {
            // An unreadable collection is not an empty first launch.
            sourceReadError = error
            alertMessage = error.localizedDescription
            return
        }
        browsingPreferences.retainSources(Set(sources.map(\.id)))
        Task.detached(priority: .background) { [titleReserve] in
            FluxKept.forgetFormerFiches()
            // The screen that opens has the device to itself.
            try? await Task.sleep(for: .seconds(45))
            ViewingHistory.forgetWritten()
            await titleReserve.forget(.programmes, before: Date().addingTimeInterval(-86_400))
        }
        if let first = sources.first(where: { $0.id == browsingPreferences.lastSourceID }) ?? sources.first {
            // Known before the first picture: a window that showed its bar
            // would take it back at once for the loading panel.
            if asksProvider(for: first, refresh: false) {
                isLoading = true
                beginSynchronization(of: first.id, id: loadID, guideOnDemand: usesOnDemandGuide(for: first))
            }
            scheduleSelection(first.id)
        }
    }

    /// What a profile keeps among the preferences, read once: what makes sure
    /// that it can be opened hands it to what opens it.
    private struct ProfileDomain {
        var presets: FavoritePresets?, dock: DockShelf?, history: ViewingHistory?, references: PersonalLibraryStore.WorkReferences?
    }
    private func profileDomain(_ id: String) throws -> ProfileDomain {
        let defaults = profileDefaults(id)
        func read<T>(_ key: String, _ decode: (Data) -> T?) throws -> T? {
            guard defaults.object(forKey: key) != nil else { return nil }
            guard let value = defaults.data(forKey: key).flatMap(decode) else {
                throw PersonalLibraryError.invalid("Les données existantes de ce profil sont illisibles.")
            }
            return value
        }
        return ProfileDomain(presets: try read(presetsKey) { try? JSONDecoder().decode(FavoritePresets.self, from: $0) },
                             dock: try read(DockShelf.storageKey) { try? JSONDecoder().decode(DockShelf.self, from: $0) },
                             history: try read("fluxiptv.history.v1", ViewingHistory.written(as:)),
                             references: try profileStore.workReferences(for: id))
    }

    private func openProfile(_ domain: ProfileDomain) {
        let defaults = profileDefaults(personalDocument.activeProfileID)
        browsingDefaults = defaults
        browsingPreferences = CatalogBrowsingPreferences.decoded(Self.savedChoice(CatalogBrowsingPreferences.storageKey, in: defaults))
        if let saved = domain.presets { presets = saved } else {
            presets = FavoritePresets(legacyIDs: Set(defaults.stringArray(forKey: favoritesKey) ?? []))
            if defaults.data(forKey: presetsKey) == nil { persistPresets() }
        }
        dockShelf = domain.dock ?? DockShelf()
        recentSearches = defaults.stringArray(forKey: Self.recentSearchesKey) ?? []
        versionChoices = CatalogVersionPreferences.decoded(Self.savedChoice(CatalogVersionPreferences.storageKey, in: defaults))
        let references = domain.references ?? Self.formerReferences(in: defaults)
        rememberedKeys = references.keys; historyAnchors = references.anchors; allowedNames = references.names; allowedFacts = references.facts
        sessionHistory = domain.history ?? ViewingHistory()
        autoShelves = Self.storedAutoShelves(defaults)
    }

    /// What an older version kept of them among the preferences.
    private static func formerReferences(in defaults: UserDefaults) -> PersonalLibraryStore.WorkReferences {
        .init(keys: defaults.dictionary(forKey: "dockiptv.work.aliases") as? [String: String] ?? [:],
              anchors: defaults.dictionary(forKey: "dockiptv.work.anchors") as? [String: String] ?? [:])
    }

    /// Only the adult import preview reads the exact supplier IDs, including hidden titles.
    /// The browsing index can map an old ID to another version of the same work.
    func itemForBackup(_ id: String) -> IPTVItem? {
        guard !personalProfile.isChild else { return nil }
        if let item = (providerIndex ?? catalogIndex).item(id: id) { return item }
        guard let parent = episodeParents[id], let seasons = seriesCache[parent] else { return nil }
        return seasons.lazy.flatMap(\.episodes).first { $0.id == id }
    }

    func itemsForBackup(_ ids: Set<String>) async -> [String: IPTVItem] {
        let session = personalSession
        guard !personalProfile.isChild else { return [:] }
        let grouped = Dictionary(grouping: ids) { $0.split(separator: ":", maxSplits: 1).first.flatMap { UUID(uuidString: String($0)) } }
        var result: [String: IPTVItem] = [:]
        for (source, requested) in grouped {
            guard !Task.isCancelled, personalSession == session, !personalProfile.isChild else { return [:] }
            guard let source, sources.contains(where: { $0.id == source }) else { continue }
            if source != loadedCatalogSourceID, let pending = catalogWrites[source] {
                await pending.value
                guard !Task.isCancelled, personalSession == session else { return [:] }
            }
            if source == loadedCatalogSourceID {
                for id in requested { result[id] = itemForBackup(id) }
            } else if catalogStore.holds(source), let seal = seal(try? unlockSource(source)),
                      let cache = await catalogStore.read(source, secret: seal) {
                let targets = Set(requested)
                let matching = await Task.detached(priority: .utility) {
                    cache.items.filter { targets.contains($0.id) && $0.sourceID == source }
                }.value
                for item in matching { result[item.id] = item }
            }
        }
        return personalSession == session && !personalProfile.isChild ? result : [:]
    }

    /// The title at `id` as the catalogue shows it now, whichever version it is.
    func shownItem(id: String) -> IPTVItem? { catalogIndex.item(id: id) }
    func providerTitle(id: String) -> String? {
        guard !personalProfile.isChild else { return nil }
        return providerIndex?.item(id: id)?.name
    }
    func queryLanguages(for kind: IPTVMediaKind) -> [String] {
        kind == .live ? liveCountries.map(\.code) : catalogIndex.languages(for: kind).map(\.code)
    }
    func searchPersonal(kind: IPTVMediaKind, query: CatalogQuery, languages: Set<String>, order: CatalogOrder) async -> CatalogSlice {
        guard query.isValid else { return CatalogSlice() }
        let index = catalogIndex, history = sessionHistory, anchors = historyAnchors
        let worker = Task.detached(priority: .userInitiated) { try index.matching(kind: kind, search: query.text,
            countryCodes: languages, order: order, query: query, history: history, historyAnchors: anchors).all }
        return await withTaskCancellationHandler(operation: { (try? await worker.value) ?? CatalogSlice() }, onCancel: { worker.cancel() })
    }
    func changedItems(_ changes: PersonalCatalogueChanges) async -> [IPTVItem] {
        guard !personalProfile.isChild else { return [] }
        let index = catalogIndex, ids = Set(changes.addedIDs)
        let worker = Task.detached(priority: .utility) { () -> [IPTVItem] in
            var found: [IPTVItem] = []
            for item in index.items {
                if Task.isCancelled { break }
                let id = index.versions.key(for: item.id).map { "work:" + StableID.hash($0) } ?? item.id
                if ids.contains(id), index.versions.representativeID(for: item.id) == item.id { found.append(item) }
            }
            return found
        }
        // Left before it is read, the page no longer goes through the list.
        return await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
    }
    func setFavorite(_ items: [IPTVItem], enabled: Bool, restore: [String: Bool]? = nil) {
        var referencesChanged = false
        // Told once, not title after title.
        var draft = presets
        for item in items where mayOpen(item) {
            let list = FavoritePresets.defaultID(for: item.kind)
            let desired = restore?[item.id] ?? enabled
            let representative = catalogIndex.versions.representative(for: item.id) ?? item
            if (draft.list(id: list)?.itemIDs.contains(representative.id) == true) != desired {
                _ = draft.toggle(representative, in: list)
                if rememberWorkReferences(of: item) { referencesChanged = true }
            }
        }
        presets = draft
        if referencesChanged { persistIdentities() }
        persistPresets()
    }

    var hasParentLock: Bool { profileStore.hasParentLock }
    func configureParentLock(_ pin: String) throws {
        guard personalStoreError == nil, !personalProfile.isChild else { throw PersonalLibraryError.invalid("Accès protégé.") }
        try profileStore.createParentLock(pin: pin)
    }

    func modifyProfiles(_ body: (inout PersonalLibraryDocument) throws -> Void) throws {
        guard personalStoreError == nil, !personalProfile.isChild else { throw PersonalLibraryError.invalid("Accès protégé.") }
        var draft = personalDocument
        try body(&draft)
        guard draft.activeProfileID == personalDocument.activeProfileID,
              draft.activeProfile?.isChild == false else { throw PersonalLibraryError.invalid("Changement de profil invalide.") }
        let removed = Set(personalDocument.profiles.map(\.id)).subtracting(draft.profiles.map(\.id))
        var changes: [(id: String, previous: PersonalLibraryStore.WorkReferences?, next: PersonalLibraryStore.WorkReferences)] = []
        for child in draft.profiles where child.isChild {
            // What was known of a title allowed again is not what it is now:
            // it is the one that its parent sees at this moment.
            let before = personalDocument.profiles.first { $0.id == child.id }?.allowedIDs ?? []
            let decided = before.symmetricDifference(child.allowedIDs)
            guard !decided.isEmpty else { continue }
            let previous = try profileStore.workReferences(for: child.id)
            let known = previous ?? Self.formerReferences(in: profileDefaults(child.id))
            var now = known
            for id in decided {
                now.keys[id] = nil; now.names[id] = nil; now.facts[id] = nil
                if child.allowedIDs.contains(id), let versions = providerIndex?.versions { _ = now.learn(id, from: versions) }
            }
            if now != known { changes.append((child.id, previous, now)) }
        }
        // A failed edit must not detach a child's allowed IDs from the titles they meant.
        var written = 0
        do {
            for change in changes {
                try profileStore.saveWorkReferences(change.next, for: change.id)
                written += 1
            }
            try profileStore.save(draft)
        } catch {
            for change in changes.prefix(written).reversed() {
                do {
                    if let previous = change.previous { try profileStore.saveWorkReferences(previous, for: change.id) }
                    else { try profileStore.removeWorkReferences(for: change.id) }
                } catch { alertMessage = personalText("Impossible d’enregistrer les références des versions.", "Version references could not be saved.") }
            }
            throw error
        }
        for id in removed where id != "principal" {
            PersonalProfileStorage.removeDomain(for: id)
            do { try profileStore.removeWorkReferences(for: id) } catch { alertMessage = "Le nettoyage des références du profil a échoué." }
        }
        let previous = personalProfile
        personalDocument = draft
        personalRevision = UUID()
        if previous.preferences.hideSpoilers != personalProfile.preferences.hideSpoilers { revealedSeries.removeAll(); spoilerRevision = UUID() }
        if let raw = providerIndex, previous.hiddenIDs != personalProfile.hiddenIDs || previous.overrides != personalProfile.overrides ||
            previous.hiddenGroups != personalProfile.hiddenGroups { installCatalog(raw, unavailable: providerUnavailable) }
        else {
            if previous.smartShelves != personalProfile.smartShelves || previous.collections != personalProfile.collections { rebuildRuleLists() }
            rebuildAutoLists()
        }
    }

    func editProfile(_ body: (inout PersonalProfile) throws -> Void) throws {
        try modifyProfiles { doc in
            guard let index = doc.profiles.firstIndex(where: { $0.id == doc.activeProfileID }) else { throw PersonalLibraryError.invalid("Profil absent.") }
            try body(&doc.profiles[index])
        }
    }

    func selectProfile(_ id: String, pin: String, beforeChange: () -> Void) throws {
        guard personalStoreError == nil, let next = personalDocument.profiles.first(where: { $0.id == id }), next.id != personalDocument.activeProfileID else { return }
        guard !next.isChild || hasParentLock else { throw PersonalLibraryError.invalid("Configurez le verrou parental sur cet appareil.") }
        if personalProfile.isChild { try profileStore.verify(pin: pin) }
        let domain = try profileDomain(id)
        flushBrowsingPreferences()
        var draft = personalDocument
        draft.activeProfileID = id
        try profileStore.save(draft)
        beforeChange()
        followRefresh?.cancel(); wantProgrammes(for: []); _channelGuide?.clear()
        projectionTask?.cancel(); filterTask?.cancel(); countTask?.cancel(); infoWarmTask?.cancel()
        // Its provider was being asked behind the list, or was to be: the same list opens for this profile.
        let owed = listRefresh?.token == loadID || listRefreshOwed == loadID
        cancelSourceWork()
        loadID = UUID(); listBefore = nil
        synchronization = nil; isLoading = false; ruleLists = []; ruleOrder = [:]; rulesTask?.cancel(); changesTask?.cancel(); catalogueChanges = nil
        clearAutoLists()
        restoringBrowsing = true
        browsingSaveTask?.cancel(); browsingSaveTask = nil; browsingDirty = false
        browsingContext = nil; selectedItemID = nil; browseItemID = nil; favoriteDockSectionID = nil; selectedPresetIDs = [:]
        forgetSeasons(); episodeParents.removeAll(); replayPermits.removeAll(); revealedSeries.removeAll()
        forgetDetails()
        search = ""; advancedOrder = nil; advancedLanguages = []; advancedQuery = CatalogQuery(); personalDestination = nil; searchScreen = false
        searchCounts = [:]
        // A projection may take several frames. Nothing of the former profile belongs there.
        loadedCatalogSourceID = nil
        loadedKinds = []
        catalogIndex = CatalogIndex()
        orderCache.removeAll()
        scopeGroups = []; scopeKind = nil
        isFiltering = false
        personalDocument = draft
        PersonalProfileStorage.activate(id)
        openProfile(domain)
        if sourceReadError == nil { browsingPreferences.retainSources(Set(sources.map(\.id))) }
        if let source = selectedSourceID, let kind = browsingPreferences.preferredKind(for: source) { contentKind = kind }
        applyBrowsingState(CatalogBrowsingState())
        catalogResults = CatalogResults(kind: contentKind)
        restoringBrowsing = false
        personalSession = UUID()
        if let raw = providerIndex {
            installCatalog(raw, unavailable: providerUnavailable)
            if owed { listRefreshOwed = loadID }
            listRefreshCheck(playing: videoOnScreen)
        }
        else if let source = selectedSourceID ?? sources.first?.id { scheduleSelection(source) }
        else { updateResults(clear: true) }
    }

    /// The series of an episode whose seasons were read since the opening.
    func seriesID(ofEpisode id: String) -> String? { episodeParents[id] }
    func cachedEpisode(_ id: String) -> IPTVItem? {
        guard let parent = episodeParents[id], let seasons = seriesCache[parent],
              let episode = seasons.lazy.flatMap(\.episodes).first(where: { $0.id == id }) else { return nil }
        let secret = personalProfile.preferences.hideSpoilers && !revealedSeries.contains(parent) && sessionHistory.entries[id]?.completed != true
        return secret ? maskedEpisode(episode) : episode
    }
    func mayOpen(_ item: IPTVItem, seriesID: String? = nil) -> Bool {
        guard personalStoreError == nil, selectedSourceID == item.sourceID else { return false }
        let profile = personalProfile
        if let permit = replayPermits[item.id], permit.item == item {
            return profile.allows(permit.channel) && catalogIndex.item(id: permit.channel.id) == permit.channel
        }
        if profile.isChild {
            if let parent = episodeParents[item.id], (seriesID == nil || seriesID == parent),
               let collection = catalogIndex.item(id: parent), profile.allows(collection),
               seriesCache[parent]?.contains(where: { season in season.episodes.contains { $0 == item || maskedEpisode($0) == item } }) == true {
                return profile.allows(item, seriesID: parent)
            }
            guard catalogIndex.item(id: item.id) == item else { return false }
        }
        if !profile.hiddenIDs.isEmpty, let key = providerIndex?.versions.key(for: item.id), hides(key, profile.hiddenIDs) { return false }
        return profile.allows(item, seriesID: episodeParents[item.id])
    }
    private func hides(_ work: String, _ ids: Set<String>) -> Bool {
        if hiddenWorks?.ids != ids { hiddenWorks = (ids, Set(ids.compactMap { rememberedKeys[$0] ?? providerIndex?.versions.key(for: $0) })) }
        return hiddenWorks?.keys.contains(work) == true
    }
    func authorizeReplay(_ item: IPTVItem, from channel: IPTVItem) -> IPTVItem? {
        guard item.sourceID == channel.sourceID, mayOpen(channel), catalogIndex.item(id: channel.id) == channel else { return nil }
        if replayPermits.count >= 64 { replayPermits.removeAll() }
        replayPermits[item.id] = (item, channel)
        return item
    }
    func variants(for item: IPTVItem) -> [IPTVItem] { catalogIndex.versions.variants(for: item.id).filter { mayOpen($0) } }
    func preferredVersion(for item: IPTVItem) -> IPTVItem {
        guard catalogIndex.versions.key(for: item.id) != nil else { return item }
        let preferred = catalogIndex.versions.choice(for: item, preferences: versionChoices, languages: countryCodes)
        return mayOpen(preferred) ? preferred : item
    }
    /// The titles of `slice` left unfinished: a category may list another
    /// version of a work than the one the history names.
    func begun(_ ids: Set<String>, in slice: CatalogSlice) -> CatalogSlice {
        slice.retaining(ids: catalogIndex.versions.expanding(ids))
    }
    func selectedVersionID(for item: IPTVItem) -> String? { catalogIndex.versions.key(for: item.id).flatMap { versionChoices.choices[$0] } }
    func chooseVersion(_ id: String?, for item: IPTVItem) {
        // A single invalid ID makes the core reject every saved choice at launch.
        if let id, id.isEmpty || id.count > 500 {
            alertMessage = "Écriture du profil impossible."
            return
        }
        var choices = versionChoices
        guard id == nil || variants(for: item).contains(where: { $0.id == id }),
              choices.choose(id, for: item, in: catalogIndex.versions), saveVersions(choices) else { return }
        objectWillChange.send()
    }

    private func saveVersions(_ choices: CatalogVersionPreferences) -> Bool {
        // The core discards the entire record above its decoding limit.
        guard let data = try? JSONEncoder().encode(choices), data.count <= 2_000_000 else {
            alertMessage = "Écriture du profil impossible."
            return false
        }
        guard savePreference(data, key: CatalogVersionPreferences.storageKey, compressible: true) else { return false }
        versionChoices = choices
        return true
    }
    func historyID(for item: IPTVItem) -> String {
        guard let key = catalogIndex.versions.key(for: item.id) else {
            guard rememberedKeys[item.id] != nil else { return item.id }
            return item.sourceID.uuidString + ":unverified:" + StableID.hash(item.id + "|" + item.name + "|" + item.group)
        }
        return historyAnchors[key] ?? stableAnchor(for: key, item: item)
    }
    private func stableAnchor(for key: String, item: IPTVItem) -> String {
        if let known = historyAnchors[key] { return known }
        let options = catalogIndex.versions.variants(for: item.id).map(\.id).filter { rememberedKeys[$0] == nil || rememberedKeys[$0] == key }
        if let previous = options.compactMap({ sessionHistory.entries[$0] }).max(by: { $0.updated < $1.updated }) { return previous.id }
        return options.min() ?? item.sourceID.uuidString + ":work:" + StableID.hash(key)
    }
    func rememberIdentity(of item: IPTVItem) {
        if rememberWorkReferences(of: item) { persistIdentities() }
    }
    private func rememberWorkReferences(of item: IPTVItem) -> Bool {
        guard let key = catalogIndex.versions.key(for: item.id) else { return false }
        var changed = false
        if historyAnchors[key] == nil {
            let anchor = stableAnchor(for: key, item: item)
            historyAnchors[key] = anchor; rememberedKeys[anchor] = key; changed = true
        }
        for variant in catalogIndex.versions.variants(for: item.id) where rememberedKeys[variant.id] == nil {
            rememberedKeys[variant.id] = key; changed = true
        }
        return changed
    }
    private func persistIdentities() {
        guard browsingDefaults != nil else { return }
        do {
            try profileStore.saveWorkReferences(.init(keys: rememberedKeys, anchors: historyAnchors, names: allowedNames, facts: allowedFacts),
                                                for: personalDocument.activeProfileID)
            for key in ["dockiptv.work.aliases", "dockiptv.work.anchors"] where browsingDefaults?.object(forKey: key) != nil {
                browsingDefaults?.removeObject(forKey: key)
            }
        } catch { alertMessage = personalText("Impossible d’enregistrer les références des versions.", "Version references could not be saved.") }
    }
    /// The works that the list names otherwise now keep what was kept of them.
    private func followRenamedWorks(_ versions: CatalogVersions) {
        guard let source = selectedSourceID else { return }
        var references = PersonalLibraryStore.WorkReferences(keys: rememberedKeys, anchors: historyAnchors, names: allowedNames,
                                                             facts: allowedFacts)
        let followed = references.follow(versions, source: source, certain: personalProfile.isChild)
        guard followed.changed else { return }
        // For a child, what the former key of a version in no list said of it is kept with it.
        rememberedKeys = references.keys; historyAnchors = references.anchors; allowedFacts = references.facts
        persistIdentities()
        var choices = versionChoices
        if choices.follow(followed.renamed, in: versions) { _ = saveVersions(choices) }
    }
    /// A child is allowed a title, not a number: one that the provider gives
    /// to another title later opens nothing until it is allowed again.
    private func rememberAllowedTitles(_ versions: CatalogVersions) {
        guard personalProfile.isChild else { return }
        var references = PersonalLibraryStore.WorkReferences(keys: rememberedKeys, names: allowedNames, facts: allowedFacts), changed = false
        for id in personalProfile.allowedIDs where references.learn(id, from: versions) { changed = true }
        if references.confirm(versions) { changed = true }
        guard changed else { return }
        rememberedKeys = references.keys; allowedNames = references.names; allowedFacts = references.facts
        persistIdentities()
    }
    private func restoreWorkReferences() {
        var ids = Set(sessionHistory.entries.keys)
        for list in presets.lists { ids.formUnion(list.itemIDs) }
        for section in dockShelf.sections { ids.formUnion(section.shortcuts.map(\.itemID)) }
        var aliases: [String: String] = [:], changed = false
        for id in ids {
            guard let key = rememberedKeys[id] ?? catalogIndex.versions.key(for: id),
                  let representative = catalogIndex.versions.representativeID(forKey: key),
                  let item = catalogIndex.item(id: representative) else { continue }
            if rememberedKeys[id] == nil { rememberedKeys[id] = key; changed = true }
            if historyAnchors[key] == nil { historyAnchors[key] = stableAnchor(for: key, item: item); changed = true }
            if id != representative { aliases[id] = representative }
            // From the title that stands for it now: the former number is in
            // no list any more, and a second change lost the favourite.
            for variant in catalogIndex.versions.variants(for: representative) where rememberedKeys[variant.id] == nil {
                rememberedKeys[variant.id] = key; changed = true
            }
        }
        if changed { persistIdentities() }
        if presets.remapKnownWorks(aliases) { persistPresets() }
        var groups: [String: [ViewingHistory.Entry]] = [:]
        for entry in sessionHistory.entries.values {
            guard let key = rememberedKeys[entry.id] ?? catalogIndex.versions.key(for: entry.id),
                  catalogIndex.versions.representativeID(forKey: key) != nil, let anchor = historyAnchors[key] else { continue }
            groups[anchor, default: []].append(entry)
        }
        var reconciled = sessionHistory
        for (id, entries) in groups where entries.count > 1 || entries.first?.id != id {
            reconciled.reconcile(entries, into: id)
        }
        if reconciled.entries != sessionHistory.entries, let data = try? JSONEncoder().encode(reconciled),
           savePreference(data, key: "fluxiptv.history.v1") {
            sessionHistory = reconciled
            personalHistoryRevision = UUID()
        }
    }
    func updatePersonalHistory(_ history: ViewingHistory) {
        let watching = personalProfile.preferences.hideSpoilers
        let changed = watching && history.entries.contains { entry in
            episodeParents[entry.key] != nil && entry.value.completed != (sessionHistory.entries[entry.key]?.completed ?? false)
        }
        sessionHistory = history
        if changed { spoilerRevision = UUID() }
        if advancedQuery.watched != .any { updateResults(); updateSearchCounts() }
        if personalProfile.smartShelves.contains(where: { $0.query.watched != .any }) { rebuildRuleLists() }
        rebuildAutoLists()
    }

    #if FLUX_CATALOG_UI_TESTING
    /// The smoke runner can exercise restarts and real PIN verification in its own directory and suites.
    func usePersonalFixture(_ store: PersonalLibraryStore, defaults: @escaping (String) -> UserDefaults) throws {
        profileStore = store; profileDefaults = defaults
        personalDocument = try store.load()
        PersonalProfileStorage.activate(personalDocument.activeProfileID)
        openProfile((try? profileDomain(personalDocument.activeProfileID)) ?? ProfileDomain())
        if let source = selectedSourceID {
            let index = providerIndex ?? catalogIndex
            loadedCatalogSourceID = source; installCatalog(index)
        }
    }

    /// Empty first-run state without reading or modifying real saved sources.
    init(emptyCatalogFixture kind: IPTVMediaKind) {
        browsingDefaults = nil
        contentKind = kind
    }

    /// Settled failed-source screen after its alert was dismissed. No account
    /// is read and no refresh is started; the production view must still let
    /// native remote focus and its visible highlight follow each other.
    init(unavailableCatalogFixture source: IPTVSource, kind: IPTVMediaKind) {
        precondition(source.kind == .xtream)
        browsingDefaults = nil
        sources = [source]
        selectedSourceID = source.id
        contentKind = kind
        credentialIssue = "La source de démonstration doit être reconnectée."
    }

    /// Isolated local catalogue for the native UI capture harness. This path
    /// neither loads saved accounts nor starts a source refresh.
    init(catalogFixture source: IPTVSource, items: [IPTVItem], kind: IPTVMediaKind,
         browsingDefaults: UserDefaults? = nil) {
        precondition(source.kind == .m3uFile)
        precondition(items.allSatisfy {
            $0.sourceID == source.id && ($0.directURL == nil || $0.directURL?.isFileURL == true)
                // A film of a fixture may say when it came; a channel never has an address to open.
                && ($0.xtreamStreamID == nil || $0.kind != .live)
                && ($0.logoURL == nil || $0.logoURL?.isFileURL == true)
                && ($0.backdropURL == nil || $0.backdropURL?.isFileURL == true)
                && Self.fixtureTrailerIsLocal($0.details.trailerURL)
        })
        profileStore = PersonalLibraryStore(directory: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString))
        self.browsingDefaults = browsingDefaults
        self.sourceDefaults = browsingDefaults
        browsingPreferences = CatalogBrowsingPreferences.decoded(
            Self.savedChoice(CatalogBrowsingPreferences.storageKey, in: browsingDefaults))
        if let data = browsingDefaults?.data(forKey: presetsKey),
           let saved = try? JSONDecoder().decode(FavoritePresets.self, from: data) {
            presets = saved
        }
        if let data = browsingDefaults?.data(forKey: DockShelf.storageKey),
           let saved = try? JSONDecoder().decode(DockShelf.self, from: data) {
            dockShelf = saved
        }
        recentSearches = browsingDefaults?.stringArray(forKey: Self.recentSearchesKey) ?? []
        sources = [source]
        selectedSourceID = source.id
        catalogIndex = CatalogIndex(items)
        providerIndex = catalogIndex
        loadedKinds = Set(IPTVMediaKind.allCases)
        sources[0].recordCounts(catalogIndex.totals())
        loadedCatalogSourceID = source.id
        contentKind = kind
        autoShelves = Self.storedAutoShelves(browsingDefaults ?? .standard)
        rebuildAutoLists()
        restoreBrowsingContext()
        updateResults(clear: true)
    }

    /// Isolated local Xtream-like catalogue for the native UI capture harness
    /// and on-demand per-channel guide checks. Never reads accounts or contacts
    /// any remote server.
    init(xtreamGuideFixture source: IPTVSource, items: [IPTVItem], kind: IPTVMediaKind = .live,
         browsingDefaults: UserDefaults? = nil) {
        precondition(source.kind == .xtream && source.hasManualGuide != true)
        precondition(items.allSatisfy {
            $0.sourceID == source.id && ($0.directURL == nil || $0.directURL?.isFileURL == true)
                && ($0.kind != .live || $0.xtreamStreamID?.isEmpty == false)
                && ($0.logoURL == nil || $0.logoURL?.isFileURL == true)
                && ($0.backdropURL == nil || $0.backdropURL?.isFileURL == true)
                && Self.fixtureTrailerIsLocal($0.details.trailerURL)
        })
        profileStore = PersonalLibraryStore(directory: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString))
        self.browsingDefaults = browsingDefaults
        self.sourceDefaults = browsingDefaults
        browsingPreferences = CatalogBrowsingPreferences.decoded(
            Self.savedChoice(CatalogBrowsingPreferences.storageKey, in: browsingDefaults))
        if let data = browsingDefaults?.data(forKey: presetsKey),
           let saved = try? JSONDecoder().decode(FavoritePresets.self, from: data) {
            presets = saved
        }
        if let data = browsingDefaults?.data(forKey: DockShelf.storageKey),
           let saved = try? JSONDecoder().decode(DockShelf.self, from: data) {
            dockShelf = saved
        }
        recentSearches = browsingDefaults?.stringArray(forKey: Self.recentSearchesKey) ?? []
        sources = [source]
        selectedSourceID = source.id
        catalogIndex = CatalogIndex(items)
        loadedKinds = Set(IPTVMediaKind.allCases)
        sources[0].recordCounts(catalogIndex.totals())
        loadedCatalogSourceID = source.id
        contentKind = kind
        guideModeForSelected = .onDemand
        guideStatus = .ready
        restoreBrowsingContext()
        updateResults(clear: true)
    }

    /// A source answered by the URL protocol of a check, its lists and its
    /// guides kept in a folder of that check. Nothing saved is read: the
    /// secret is one of the fixture, and stays in memory.
    init(providerFixture sources: [(IPTVSource, IPTVSecret)], directory: URL, build: String = "fixture") {
        browsingDefaults = nil
        catalogStore = CatalogStore(directory: directory.appendingPathComponent("lists"), build: build)
        guideStore = ProgrammeGuideStore(directory: directory.appendingPathComponent("guides"))
        titleReserve = TitleReserve(directory: directory.appendingPathComponent("fiches"))
        profileStore = PersonalLibraryStore(directory: directory.appendingPathComponent("profils"))
        self.sources = sources.map(\.0)
        fixtureSecrets = true
        for (source, secret) in sources { sessionCredentials.store(secret, for: source.id) }
    }

    /// The loading panel as a synchronisation would show it, with nothing behind it.
    func showLoadingFixture(_ loading: ListLoading, hasList: Bool = true) {
        guard let id = selectedSourceID else { return }
        isLoading = true
        synchronization = ListSynchronization(id: loadID, sourceID: id, hasList: hasList)
        listLoading.restart(loading)
    }

    /// Its end, with what it has to say.
    func endLoadingFixture(message: String? = nil) {
        loadMessage = message
        finishLoading(loadID)
    }

    /// What a load holds of the list before it, and of the source being added.
    var fixtureLoadHolds: (listBefore: Bool, adding: Bool) { (listBefore != nil, stopAdding != nil) }

    /// Nothing is asked of anybody: the load stays where it starts until it is given up.
    private func holdFixtureLoad() async throws {
        listLoading.update { $0.begin(.live) }
        let token = loadID
        try await Task.sleep(nanoseconds: fixtureLoadMessage == nil ? 120_000_000_000 : 5_000_000_000)
        if let fixtureLoadMessage, loadID == token { endLoadingFixture(message: fixtureLoadMessage) }
        throw CancellationError()
    }

    func rememberFixtureSearches(_ queries: [String]) { recentSearches = queries }

    private static func fixtureTrailerIsLocal(_ url: URL?) -> Bool {
        #if os(tvOS)
        // This known watch page is metadata only: a television has no player
        // for it, and never opens this address.
        if url?.absoluteString == "https://youtu.be/abcdefghijk" { return true }
        #endif
        return url == nil || url?.isFileURL == true
    }

    /// Reload the same isolated source through the production installation and
    /// preference reconciliation path, without network requests or accounts.
    func reloadCatalogFixture(_ items: [IPTVItem]) {
        precondition(items.allSatisfy { $0.sourceID == selectedSourceID && $0.directURL == nil && $0.xtreamStreamID == nil })
        installCatalog(CatalogIndex(items))
    }

    /// The seasons of a series of the fixture, as its source would give
    /// them: asked for, they come from here and nothing is downloaded.
    func cacheFixtureSeasons(_ seasons: [IPTVSeason], for series: IPTVItem) {
        precondition(series.sourceID == selectedSourceID && series.isSeriesCollection
                     && seasons.allSatisfy { $0.episodes.allSatisfy { $0.directURL == nil && $0.xtreamStreamID == nil } })
        keepSeasons(seasons, for: series.id, until: Date().addingTimeInterval(TitleReserve.seasonsFreshness))
    }
    /// Fixture metadata never makes a network request, including its portraits.
    func cacheFixtureInfo(_ info: IPTVTitleInfo, for item: IPTVItem) {
        let people = info.credits.cast + info.credits.directors + info.credits.producers
        precondition(item.sourceID == selectedSourceID
                     && (info.backdropURL == nil || info.backdropURL?.isFileURL == true)
                     && Self.fixtureTrailerIsLocal(info.details.trailerURL)
                     && people.allSatisfy { $0.portraitURL == nil || $0.portraitURL?.isFileURL == true })
        if detailCache[item.id] == nil { detailOrder.append(item.id) }
        detailCache[item.id] = info
    }
    #endif

    var selectedItem: IPTVItem? {
        catalogIndex.item(id: selectedItemID)
    }

    var selectedSource: IPTVSource? {
        sources.first(where: { $0.id == selectedSourceID })
    }

    /// The lists of the column: « À reprendre » stands in that of the films
    /// already, and the library of the same titles is not named twice there.
    var currentPresets: [FavoritePreset] {
        allDisplayLists.filter { $0.kind == contentKind && ($0.id != AutoShelf.resumeFilms.listID || $0.id == selectedPresetID) }
    }
    var liveCountries: [LiveCountry] { catalogIndex.liveCountries }
    /// Languages of the films or of the series; empty for the channels.
    var mediaLanguages: [MediaLanguage] { catalogIndex.languages(for: contentKind) }
    var browsingCatalogReady: Bool { selectedSourceID != nil && loadedCatalogSourceID == selectedSourceID }

    var selectedPresetID: String? {
        get { selectedPresetIDs[contentKind] }
        set {
            if let newValue, displayList(id: newValue)?.kind == contentKind {
                selectedPresetIDs[contentKind] = newValue
            } else {
                selectedPresetIDs.removeValue(forKey: contentKind)
            }
        }
    }

    /// The list that the star of a title fills: the one on screen, if it can
    /// be filled by hand.
    var activeFavoriteID: String {
        selectedPresetID.flatMap { presets.list(id: $0)?.id } ?? FavoritePresets.defaultID(for: contentKind)
    }
    var activeFavoriteName: String { presets.list(id: activeFavoriteID)?.name ?? InterfaceLanguage.text("Favoris") }
    var selectedPreset: FavoritePreset? { selectedPresetID.flatMap { displayList(id: $0) } }

    func catalogItem(id: String?) -> IPTVItem? {
        guard let id else { return nil }
        let candidate: IPTVItem?
        if let key = rememberedKeys[id] {
            candidate = catalogIndex.versions.representativeID(forKey: key).flatMap { catalogIndex.item(id: $0) }
        } else { candidate = catalogIndex.item(id: id) }
        return candidate.flatMap { mayOpen($0) ? $0 : nil }
    }

    // MARK: The home screen

    /// What the home screen picks the titles of a kind from: a list, and the
    /// languages or the countries that the user keeps of it.
    struct HomeSource: Equatable { let revision: UUID; let codes: Set<String>; let chosen: Bool; var minutes = 0 }
    func homeSource(_ kind: IPTVMediaKind, language: String) -> HomeSource? {
        guard let sourceID = selectedSourceID, loadedCatalogSourceID == sourceID, loadedKinds.contains(kind) else { return nil }
        let own = kind == contentKind ? countryCodes : browsingPreferences.state(for: sourceID, kind: kind).countryCodes
        let revision = catalogIndex.unfiltered(kind).revision
        if !own.isEmpty { return HomeSource(revision: revision, codes: own, chosen: true, minutes: personalProfile.preferences.availableMinutes) }
        // Nothing was chosen: the language of the interface, where the list has it.
        if kind == .live {
            let region = Locale.autoupdatingCurrent.region?.identifier
            let known = region.map { code in catalogIndex.liveCountries.contains { $0.code == code } } ?? false
            return HomeSource(revision: revision, codes: known ? [region ?? ""] : [], chosen: false, minutes: personalProfile.preferences.availableMinutes)
        }
        let known = Set(catalogIndex.languages(for: kind).map(\.code))
        let code = String(language.prefix(2))
        return HomeSource(revision: revision, codes: known.contains(code) ? known.intersection([code, MediaLanguage.multipleCode]) : [], chosen: false, minutes: personalProfile.preferences.availableMinutes)
    }
    /// The films or the series that the home screen offers, read apart from
    /// the screen: the whole list is looked through.
    ///
    /// The libraries of new titles ask for the same: the list is looked
    /// through once for both. The last ones that came are as many as such a
    /// library may hold; the home screen shows the first of them.
    func homeTitles(_ kind: IPTVMediaKind, from source: HomeSource) async -> (items: [IPTVItem], newest: Bool) {
        if let kept = homePicks.first(where: { $0.kind == kind && $0.source == source }) { return await kept.task.value }
        let index = catalogIndex
        let day = Int(Date().timeIntervalSince1970 / 86_400)
        let task = Task.detached(priority: .userInitiated) { () -> (items: [IPTVItem], newest: Bool) in
            let all = index.unfiltered(kind).all.items
            if source.minutes > 0 {
                let fitting = all.filter { item in
                    guard let minutes = CatalogQuery.minutes(item.details.duration) else { return false }
                    return minutes <= source.minutes && (source.codes.isEmpty || index.includes(item, codes: source.codes))
                }
                return HomePicks.titles(of: fitting, day: day, newest: AutoShelves.largest)
            }
            return HomePicks.titles(of: all, day: day, newest: AutoShelves.largest,
                                    accepts: source.codes.isEmpty ? nil : { index.includes($0, codes: source.codes) })
        }
        // One for the home screen, and one that no time available shortens.
        homePicks.removeAll { $0.kind == kind && ($0.source.minutes == 0) == (source.minutes == 0) }
        homePicks.append((kind, source, task))
        return await task.value
    }
    private var homePicks: [(kind: IPTVMediaKind, source: HomeSource, task: Task<(items: [IPTVItem], newest: Bool), Never>)] = []
    /// The channels of the category seen last, or of the first one of the
    /// country of the user; of several where they are small, and then without
    /// the name of any.
    func homeChannels(from source: HomeSource) -> (name: String?, items: [IPTVItem]) {
        guard let sourceID = selectedSourceID else { return (nil, []) }
        let results = catalogIndex.unfiltered(.live), limit = HomeShelf.channelLimit, enough = 8
        let seen = contentKind == .live ? group : browsingPreferences.state(for: sourceID, kind: .live).group
        var names: [String] = [], items: [IPTVItem] = []
        func add(_ name: String, _ channels: [IPTVItem]) {
            guard !channels.isEmpty else { return }
            names.append(name)
            items += channels.prefix(limit - items.count)
        }
        if let seen, !AdultCategory.matches(seen) { add(seen, HomePicks.channels(of: results.slice(group: seen).items)) }
        for name in results.groups.prefix(200) where name != seen && !AdultCategory.matches(name) {
            guard items.count < enough else { break }
            let slice = results.slice(group: name).items
            guard let first = slice.first, catalogIndex.includes(first, codes: source.codes) else { continue }
            add(name, HomePicks.channels(of: slice))
        }
        return (names.count == 1 ? names[0] : nil, items)
    }
    /// Size of one kind in the loaded source, whatever the current filters.
    func catalogCount(_ kind: IPTVMediaKind) -> Int? { selectedSource?.catalogTotals?[kind.rawValue] }

    func scopeCount(group: String? = nil) -> Int? {
        if group == nil, countryCodes.isEmpty { return catalogCount(contentKind) }
        guard loadedKinds.contains(contentKind) else { return nil }
        if scopeGrouping != .provider {
            // What the column gathered by a fact, once it is counted.
            guard let scope = groupedScope, scope.kind == contentKind, scope.grouping == scopeGrouping,
                  scope.codes == countryCodes else { return nil }
            return scope.results.slice(group: group).items.count
        }
        return catalogIndex.facetCount(contentKind, group: group, codes: countryCodes)
    }

    /// What the column says of a group: its name, as the provider or the year
    /// writes it, or for a month and for the unknown group, words of the
    /// language of the interface.
    func groupTitle(_ key: String) -> String {
        guard scopeGrouping != .provider, !scopeGrouping.isVerbatim(key) else { return key }
        if key == CatalogGrouping.unknownKey { return InterfaceLanguage.text(scopeGrouping.unknownTitle) }
        return CatalogMonthTitles.title(key)
    }

    /// The titles of a list that this source holds, whatever the languages or the countries
    /// kept of its kind: what was kept is shown whole. Until the 0.9.62 the count and the list
    /// followed that filter: three Spanish series kept, the series filtered on French, and
    /// every list said 0 while the home screen showed them ("gros souci favoris zero dans
    /// serie-favoris et dans menu favoris full", David, 10/12).
    func favoriteCount(_ preset: FavoritePreset) -> Int? {
        guard selectedSourceID != nil, loadedKinds.contains(preset.kind) else { return nil }
        if let cached = favoriteCounts[preset.id] { return cached }
        let count = favoriteContents(preset).reduce(into: 0) { count, id in
            if let item = catalogIndex.item(id: id), item.kind == preset.kind { count += 1 }
        }
        favoriteCounts[preset.id] = count
        return count
    }

    /// Totals were not saved by older versions. Read each inactive source once
    /// on the Sources screen, serially, without changing the user's selection.
    func backfillSourceCounts() async {
        guard !personalProfile.isChild, personalStoreError == nil else { return }
        let session = personalSession
        for source in sources where source.id != selectedSourceID && source.catalogTotals?.count != IPTVMediaKind.allCases.count {
            guard !Task.isCancelled, session == personalSession else { return }
            guard sources.contains(source) else { continue }
            do {
                let secret = source.kind == .m3uFile ? nil : try unlockSource(source.id)
                await catalogWrites[source.id]?.value
                guard !Task.isCancelled, session == personalSession else { return }
                let counts: [String: Int]
                if let seal = seal(secret), let kept = await catalogStore.read(source.id, secret: seal) {
                    // A more recent partial answer may already have counted some sections.
                    let sections = XtreamClient.CatalogResponse(items: kept.items, unavailable: [], guideURL: kept.guideURL)
                    counts = try await Self.countSections(sections).filter { source.catalogTotals?[$0.key] == nil }
                } else {
                    guard !Task.isCancelled, session == personalSession else { return }
                    guard selectedSourceID != source.id, sources.contains(source) else { continue }
                    let sections = try await Self.loadSections(source: source, secret: secret)
                    counts = try await Self.countSections(sections)
                }
                try Task.checkCancellation()
                guard session == personalSession else { return }
                guard selectedSourceID != source.id, let position = sources.firstIndex(of: source) else { continue }
                sources[position].recordCounts(counts)
                persistSources()
            } catch { continue }
        }
    }

    private func currentBrowsingState(kind: IPTVMediaKind) -> CatalogBrowsingState {
        // A query belongs to the screen of the search: no section keeps one.
        // Where the search has no screen of its own (iPhone, iPad), the
        // field is a part of the section and keeps its query, as before.
        CatalogBrowsingState(group: group, search: Self.searchHasAScreen ? "" : search,
                             groupSearch: groupSearch, presetID: selectedPresetIDs[kind],
                             continueOnly: continueOnly, catalogPage: catalogPage, browseItemID: browseItemID, countryCodes: countryCodes,
                             gathering: groupGathering)
    }

    /// Memory is updated immediately; writing UserDefaults is coalesced while
    /// the remote moves across channels. Lifecycle/source changes flush it.
    private func storeActiveBrowsingState() {
        // The screen of the search leaves the section as it found it.
        guard !restoringBrowsing, !searchScreen, let context = browsingContext,
              context.sourceID == selectedSourceID, loadedCatalogSourceID == context.sourceID else { return }
        let state = currentBrowsingState(kind: context.kind)
        guard browsingPreferences.lastSourceID != context.sourceID ||
                browsingPreferences.preferredKind(for: context.sourceID) != context.kind ||
                browsingPreferences.state(for: context.sourceID, kind: context.kind) != state else { return }
        browsingPreferences.remember(state, sourceID: context.sourceID, kind: context.kind)
        browsingDirty = true
    }

    /// `chosen`: a filter, a category, a list, rather than a place of the remote.
    private func rememberBrowsingChange(chosen: Bool = false) {
        guard !restoringBrowsing, browsingContext?.kind == contentKind else { return }
        // Lot P3 (mission 0.9.64): a browse change is the remote serving — the
        // background list refresh of a modest machine waits for its rest.
        lastRemoteServed = Date()
        storeActiveBrowsingState()
        scheduleBrowsingSave(chosen: chosen)
    }

    private func browsingFilterChanged() {
        guard !restoringBrowsing else { return }
        restoringBrowsing = true
        catalogPage = 0
        browseItemID = nil
        restoringBrowsing = false
        rememberBrowsingChange(chosen: true)
    }

    /// What was chosen is written at once, or nearly. The place of the remote
    /// is written every ten seconds at most, and when the screen, the section
    /// or the application is left. Written at each rest, it rewrote all the
    /// preferences as the next press came.
    private func scheduleBrowsingSave(chosen: Bool = false) {
        guard browsingDefaults != nil, browsingDirty else { return }
        if chosen { browsingSaveTask?.cancel(); browsingSaveTask = nil }
        guard browsingSaveTask == nil else { return }
        browsingSaveTask = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: chosen ? 350_000_000 : 10_000_000_000) }
            catch { return }
            guard !Task.isCancelled else { return }
            self?.writeBrowsingPreferences()
        }
    }

    // Only the two private JSON records can be packed. Backups read the other formats directly.
    private static let packedChoice = Data("LZFSE1".utf8)
    private static func savedChoice(_ key: String, in defaults: UserDefaults?) -> Data? {
        guard let data = defaults?.data(forKey: key) else { return nil }
        guard data.starts(with: packedChoice) else { return data }
        return try? (Data(data.dropFirst(packedChoice.count)) as NSData).decompressed(using: .lzfse) as Data
    }

    private func savePreference(_ value: Any, key: String, compressible: Bool = false) -> Bool {
        guard let defaults = browsingDefaults else { return true }
        let profile = personalDocument.activeProfileID
        if LibraryPreferences.store(value, key: key, in: defaults, profile: profile) { return true }
        if compressible, let data = value as? Data, let packed = try? (data as NSData).compressed(using: .lzfse) as Data,
           LibraryPreferences.store(Self.packedChoice + packed, key: key, in: defaults, profile: profile) { return true }
        alertMessage = "Écriture du profil impossible."
        return false
    }

    private func writeBrowsingPreferences() {
        browsingSaveTask?.cancel()
        browsingSaveTask = nil
        guard browsingDirty, browsingDefaults != nil,
              let data = try? JSONEncoder().encode(browsingPreferences) else { return }
        if savePreference(data, key: CatalogBrowsingPreferences.storageKey, compressible: true) { browsingDirty = false }
    }

    func flushBrowsingPreferences() {
        storeActiveBrowsingState()
        writeBrowsingPreferences()
    }

    private func changeBrowsingKind() {
        // The fields still belong to browsingContext.kind even though this
        // property observer already sees the new contentKind.
        storeActiveBrowsingState()
        if let sourceID = selectedSourceID {
            browsingPreferences.select(sourceID: sourceID, kind: contentKind)
            browsingDirty = true
        }
        restoreBrowsingContext()
        updateResults(clear: true)
        flushBrowsingPreferences()
    }

    /// `place`: the title that the remote rests on in the search, which keeps none of its own.
    private func applyBrowsingState(_ state: CatalogBrowsingState, place: String? = nil) {
        countryCodes = state.countryCodes
        group = state.group
        groupGathering = state.gathering
        // A section shows what it holds; the screen of the search keeps its
        // query from one kind to the next, from its first page.
        if !searchScreen { search = Self.searchHasAScreen ? "" : state.search }
        groupSearch = state.groupSearch
        continueOnly = state.continueOnly
        catalogPage = searchScreen ? 0 : state.catalogPage
        browseItemID = searchScreen ? place : state.browseItemID
        if let id = state.presetID { selectedPresetIDs[contentKind] = id }
        else { selectedPresetIDs.removeValue(forKey: contentKind) }
    }

    private func restoreBrowsingContext() {
        restoringBrowsing = true
        if let sourceID = selectedSourceID, loadedCatalogSourceID == sourceID {
            var stored = browsingPreferences.state(for: sourceID, kind: contentKind)
            // A query that 0.9.6 kept with a section is not shown again: the
            // title it remembers is judged on what the section will show.
            if Self.searchHasAScreen { stored.search = "" }
            let grouping = keptGrouping(for: contentKind)
            let table = groupingTable(grouping, kind: contentKind)
            var saved = loadedKinds.contains(contentKind)
                ? stored.validated(kind: contentKind, index: catalogIndex, presets: presets, lists: autoLists + ruleLists, grouping: grouping, table: table)
                : stored
            // These lists are still being built when the first catalogue is installed.
            if saved.presetID == nil, let id = stored.presetID, buildingList(id, kind: contentKind) {
                saved.presetID = id
                saved.continueOnly = false
            }
            // Lists include dock shortcuts and ignore the section's languages.
            // Let the actual filtered slice validate the cursor once it is ready.
            if saved.presetID != nil || saved.continueOnly, let id = stored.browseItemID,
               catalogIndex.item(id: id)?.kind == contentKind {
                saved.browseItemID = id
                saved.catalogPage = stored.catalogPage
            }
            // The same list come again, or a title of it that was hidden.
            let stays = browsingContext.map { $0 == (sourceID, contentKind) } ?? false
            applyBrowsingState(saved, place: stays ? browseItemID : nil)
            browsingContext = (sourceID, contentKind)
        } else {
            // Loading/error states must never validate against an empty index
            // or save these temporary defaults over the stored filters.
            browsingContext = nil
            applyBrowsingState(CatalogBrowsingState())
        }
        restoringBrowsing = false
        browsingRevision = UUID()
        rememberBrowsingChange()
    }

    private func prepareBrowsingSource(_ id: UUID) {
        resetGuide()
        guideRequestedFor = nil
        flushBrowsingPreferences()
        let kind = browsingPreferences.preferredKind(for: id) ?? .live
        restoringBrowsing = true
        browsingContext = nil
        selectedSourceID = id
        contentKind = kind
        selectedPresetIDs = [:]
        applyBrowsingState(CatalogBrowsingState())
        clearCatalog()
        restoringBrowsing = false
        browsingPreferences.select(sourceID: id, kind: kind)
        browsingDirty = true
        browsingRevision = UUID()
        scheduleBrowsingSave()
    }

    private func reconcileVisibleBrowsingSelection() {
        guard !restoringBrowsing, !isFiltering, loadedKinds.contains(contentKind),
              browsingContext?.sourceID == selectedSourceID,
              browsingContext?.kind == contentKind,
              loadedCatalogSourceID == selectedSourceID,
              let id = browseItemID,
              // The search shows the whole kind, whatever the group of the section.
              catalogResults.slice(group: searchScreen ? nil : group).item(id: id) == nil else { return }
        restoringBrowsing = true
        browseItemID = nil
        catalogPage = 0
        restoringBrowsing = false
        rememberBrowsingChange()
    }

    private func updateResults(debounce: Bool = false, clear: Bool = false) {
        filterTask?.cancel(); filterToken = UUID()
        let token = filterToken
        // What the favourites show: a list, or what a section of the dock
        // keeps. The search looks through the whole catalogue of the kind.
        let kind = contentKind, term = search
        if !searchScreen, loadedKinds.contains(kind), favoriteDockSectionID == nil, let id = selectedPresetID,
           selectedPreset == nil, buildingList(id, kind: kind) {
            catalogResults = CatalogResults(kind: kind)
            isFiltering = true
            return
        }
        let membership = searchScreen ? nil : dockMembership ?? selectedPreset.map(favoriteContents)
        // A list of favourites, a section of the dock and « À reprendre » show all they hold:
        // the languages kept of a kind sort its catalogue, not what the user kept (David, 10/12).
        let country = searchScreen ? advancedLanguages : (membership != nil || continueOnly ? [] : countryCodes)
        let sequence = membership == nil || dockMembership != nil ? nil : selectedPresetID.flatMap(gridOrder)
        let query = advancedQuery.hasFilters ? advancedQuery : nil, history = sessionHistory, anchors = historyAnchors
        let order = searchScreen ? (advancedOrder ?? keptOrder(for: kind)) : keptOrder(for: kind)
        let base = catalogIndex.unfiltered(kind)
        let grouping = keptGrouping(for: kind)
        // The screen of the search shows all the titles found, without the
        // column: nothing is gathered for it, and the column stays as it is.
        if grouping != .provider, !searchScreen {
            updateGroupedResults(grouping, kind: kind, term: term, membership: membership, country: country, sequence: sequence,
                                 query: query, history: history, anchors: anchors, order: order, base: base,
                                 debounce: debounce, clear: clear, token: token)
            return
        }
        if grouping == .provider { nameProviderCategories(kind: kind, base: base) }
        if term.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && membership == nil && country.isEmpty && query == nil {
            if order == .provider {
                catalogResults = catalogIndex.unfiltered(kind); isFiltering = false
                reconcileVisibleBrowsingSelection()
                return
            }
            if let kept = orderCache[kind]?[order] {
                catalogResults = kept; isFiltering = false
                reconcileVisibleBrowsingSelection()
                return
            }
            // The first titles in this order are sorted away from the main
            // thread, as a search is: the list in front keeps its order
            // until the new one is ready, and the sorted list is kept for
            // the next time (lot C). On a modest machine the sort owes the
            // remote its cores first, and a sort whose task was cancelled
            // stops between tranches and is never kept (lot C2).
            // Another section keeps nothing in front: what stands there are
            // titles of another kind.
            if clear || catalogResults.kind != kind { catalogResults = CatalogResults(kind: kind); isFiltering = true }
            let index = catalogIndex
            filterTask = Task { @MainActor [weak self] in
                guard !Task.isCancelled else { return }
                let worker = Task.detached(priority: BackgroundWork.priority(modest: FluxGraphics.device.modest)) {
                    try index.unfiltered(kind, order: order)
                }
                let result = await withTaskCancellationHandler(operation: { try? await worker.value }, onCancel: { worker.cancel() })
                guard let self, !Task.isCancelled, self.filterToken == token else { return }
                if let result {
                    self.orderCache[kind, default: [:]][order] = result
                    self.catalogResults = result
                }
                // A search emptied before it answered left « Recherche… »
                // behind it, and no title opened any more.
                self.isFiltering = false
                self.reconcileVisibleBrowsingSelection()
            }
            return
        }
        let onlyLanguages = term.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && membership == nil && query == nil
        if onlyLanguages, let kept = languageCache[kind], kept.order == order, kept.codes == Set(country) {
            catalogResults = kept.results; isFiltering = false
            reconcileVisibleBrowsingSelection()
            return
        }
        if clear || catalogResults.kind != kind { catalogResults = CatalogResults(kind:kind) }
        isFiltering = true
        let index = catalogIndex
        filterTask = Task { @MainActor [weak self] in
            if debounce { try? await Task.sleep(nanoseconds:150_000_000) }
            guard !Task.isCancelled else { return }
            // The search sorts what it keeps when an order is chosen (lot C):
            // on a modest machine the sort owes the remote its cores first
            // (lot C2, as P3), and a cancelled search stops between tranches.
            let worker = Task.detached(priority: BackgroundWork.priority(modest: FluxGraphics.device.modest)) { try index.matching(kind:kind,search:term,membership:membership,countryCodes:country,order:order,query:query,history:history,historyAnchors:anchors,sequence:sequence) }
            let result = await withTaskCancellationHandler(operation: { try? await worker.value }, onCancel: { worker.cancel() })
            guard let self, !Task.isCancelled, self.filterToken == token else { return }
            if let result {
                if onlyLanguages { self.languageCache[kind] = (order, Set(country), result) }
                self.catalogResults = result
            }
            self.isFiltering = false
            self.reconcileVisibleBrowsingSelection()
        }
    }

    /// The order kept for the catalogue in front (Réglages › Bibliothèque,
    /// lot C): «les plus récents» needs a provider that dates its titles and
    /// falls back to the list of the provider otherwise, as on the page.
    private func keptOrder(for kind: IPTVMediaKind) -> CatalogOrder {
        let kept = CatalogOrder(rawValue: UserDefaults.standard.string(forKey: CatalogOrder.storageKey) ?? "") ?? .provider
        return kept == .recent && !catalogIndex.isDated(kind) ? .provider : kept
    }

    /// The chosen order of the titles changed (Réglages › Bibliothèque): the
    /// list in front is rebuilt in it.
    func reorderCatalog() { updateResults() }

    /// How the column gathers the films and the series (Réglages ›
    /// Bibliothèque, David, 15/12): the channels keep their categories.
    func keptGrouping(for kind: IPTVMediaKind) -> CatalogGrouping {
        guard kind != .live else { return .provider }
        return CatalogGrouping(rawValue: UserDefaults.standard.string(forKey: CatalogGrouping.storageKey) ?? "") ?? .provider
    }
    /// The order of the categories of the provider in the column.
    private var keptGroupOrder: CatalogGroupOrder {
        CatalogGroupOrder(rawValue: UserDefaults.standard.string(forKey: CatalogGroupOrder.storageKey) ?? "") ?? .defaultValue
    }
    /// The column names the categories of the provider of `kind`, in the
    /// order chosen, those of the languages kept; nothing is done when it
    /// names them already.
    private func nameProviderCategories(kind: IPTVMediaKind, base: CatalogResults) {
        let groupOrder = keptGroupOrder
        guard scopeGrouping != .provider || scopeKind != kind || scopeGroupRevision != base.revision || scopeGroupCodes != countryCodes
                || scopeGroupOrder != groupOrder else { return }
        // A to Z, or as the list first gives them (Réglages › Bibliothèque, 15/12).
        var names = base.groups
        if groupOrder == .list {
            let present = Set(names)
            names = catalogIndex.listedGroups(kind).filter { present.contains($0) }
        }
        if !countryCodes.isEmpty { names = names.filter { catalogIndex.facetCount(kind, group: $0, codes: countryCodes) > 0 } }
        scopeGroups = names
        scopeGrouping = .provider
        scopeKind = kind
        groupedScope = nil
        scopeGroupRevision = base.revision
        scopeGroupCodes = countryCodes
        scopeGroupOrder = groupOrder
    }

    /// The way of gathering the films and the series changed: the column
    /// and the titles in front follow. A group of the former way is left
    /// for all the titles, and the remote stays on the one it rests on.
    /// The channels keep their categories: nothing changes for them.
    func regroupCatalog() {
        guard contentKind != .live else { return }
        let grouping = keptGrouping(for: contentKind)
        if group != nil, groupGathering != grouping {
            restoringBrowsing = true
            group = nil
            restoringBrowsing = false
            rememberBrowsingChange(chosen: true)
        }
        groupGathering = grouping
        updateResults()
    }

    /// The order of the categories of the provider changed: the column alone
    /// follows, the titles in front stay as they are.
    func reorderCategories() {
        guard scopeGrouping == .provider, scopeKind == contentKind, keptGrouping(for: contentKind) == .provider else { return }
        nameProviderCategories(kind: contentKind, base: catalogIndex.unfiltered(contentKind))
    }

    /// `updateResults` when the column gathers the titles by a fact of each:
    /// the facts of the kind are read once (`CatalogGroupingTable`), then each
    /// result is gathered in one pass, away from the screen. What was shown
    /// without a search nor a list is kept for the next time, and the column
    /// counts its groups in it.
    private func updateGroupedResults(_ grouping: CatalogGrouping, kind: IPTVMediaKind, term: String, membership: Set<String>?,
                                      country: Set<String>, sequence: [String]?, query: CatalogQuery?, history: ViewingHistory,
                                      anchors: [String: String], order: CatalogOrder, base: CatalogResults,
                                      debounce: Bool, clear: Bool, token: UUID) {
        let plain = term.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && membership == nil && query == nil && sequence == nil
        let codes = countryCodes
        func kept(_ order: CatalogOrder?, _ codes: Set<String>) -> CatalogResults? {
            groupedResults[kind]?.last { $0.grouping == grouping && $0.source == base.revision && $0.codes == codes && (order == nil || $0.order == order) }?.results
        }
        // The column: the groups of the languages kept, in any order.
        let scope = kept(nil, codes)
        if let scope {
            applyGroupedScope(scope, kind: kind, grouping: grouping, codes: codes)
        } else if scopeKind != kind {
            // Nothing of another kind stays in it. Another way of gathering
            // the same titles takes its place at once when it is counted: the
            // column does not stand empty meanwhile.
            scopeGroups = []; scopeGrouping = grouping; scopeKind = kind; groupedScope = nil; scopeGroupRevision = nil
        }
        let shown = plain ? kept(order, country) : nil
        if let shown {
            catalogResults = shown; isFiltering = false
            reconcileGroupedSelection()
            if scope != nil { return }
        }
        if shown == nil {
            // Without a group chosen, the titles stand as they do ungathered:
            // they are shown at once, and the remote waits for their groups.
            // Otherwise the list in front stays until the new one is gathered,
            // unless it is of another kind or the search asked for it to go.
            let ungathered = plain && group == nil
                ? (country.isEmpty ? (order == .provider ? base : orderCache[kind]?[order])
                                   : languageCache[kind].flatMap { $0.order == order && $0.codes == country ? $0.results : nil })
                : nil
            if let ungathered { catalogResults = ungathered }
            else if catalogResults.kind != kind || clear { catalogResults = CatalogResults(kind: kind) }
            isFiltering = true
        }
        let needsShown = shown == nil
        let needsScope = scope == nil && !(plain && country == codes)
        let index = catalogIndex
        let table = groupingTable(grouping, kind: kind)
        let sorted = plain && country.isEmpty ? orderCache[kind]?[order] : nil
        let languages = plain && !country.isEmpty ? languageCache[kind].flatMap { $0.order == order && $0.codes == country ? $0.results : nil } : nil
        filterTask = Task { @MainActor [weak self] in
            if debounce { try? await Task.sleep(nanoseconds: 150_000_000) }
            guard !Task.isCancelled else { return }
            // On a modest machine the work owes the remote its cores first,
            // and a cancelled one stops between tranches (lot C2, as P3).
            let worker = Task.detached(priority: BackgroundWork.priority(modest: FluxGraphics.device.modest)) {
                () throws -> (table: CatalogGroupingTable, base: CatalogResults?, shown: CatalogResults?, scope: CatalogResults?) in
                guard let table = try table ?? index.groupingTable(grouping, kind: kind) else { throw CancellationError() }
                var found: CatalogResults?
                if needsShown {
                    if plain && country.isEmpty {
                        found = try sorted ?? (order == .provider ? index.unfiltered(kind) : index.unfiltered(kind, order: order))
                    } else {
                        found = try languages ?? index.matching(kind: kind, search: term, membership: membership, countryCodes: country, order: order,
                                                                query: query, history: history, historyAnchors: anchors, sequence: sequence)
                    }
                }
                let shown = try found.map { try index.regrouped($0, by: table) }
                let scope = needsScope
                    ? try index.regrouped(codes.isEmpty ? index.unfiltered(kind) : index.matching(kind: kind, search: "", countryCodes: codes), by: table)
                    : nil
                return (table, found, shown, scope)
            }
            let result = await withTaskCancellationHandler(operation: { try? await worker.value }, onCancel: { worker.cancel() })
            guard let self, !Task.isCancelled, self.filterToken == token else { return }
            if let result {
                self.keepGroupingTable(result.table, kind: kind)
                if plain, let found = result.base {
                    if country.isEmpty { if order != .provider { self.orderCache[kind, default: [:]][order] = found } }
                    else { self.languageCache[kind] = (order, country, found) }
                }
                if let shown = result.shown {
                    if plain { self.keepGrouped(GroupedResults(grouping: grouping, order: order, codes: country, source: base.revision, results: shown), kind: kind) }
                    self.catalogResults = shown
                }
                if let scope = result.scope {
                    self.keepGrouped(GroupedResults(grouping: grouping, order: .provider, codes: codes, source: base.revision, results: scope), kind: kind)
                }
                if let counted = result.scope ?? (plain && country == codes ? result.shown : nil) {
                    self.applyGroupedScope(counted, kind: kind, grouping: grouping, codes: codes)
                }
            }
            self.isFiltering = false
            self.reconcileGroupedSelection()
        }
    }

    /// A few gathered results of each kind are kept: each holds the places of
    /// its titles, not copies of them.
    private func keepGrouped(_ entry: GroupedResults, kind: IPTVMediaKind) {
        var entries = groupedResults[kind, default: []]
        entries.removeAll { $0.grouping == entry.grouping && $0.order == entry.order && $0.codes == entry.codes }
        entries.append(entry)
        if entries.count > 3 { entries.removeFirst(entries.count - 3) }
        groupedResults[kind] = entries
    }

    private func applyGroupedScope(_ scope: CatalogResults, kind: IPTVMediaKind, grouping: CatalogGrouping, codes: Set<String>) {
        groupedScope = (kind, grouping, codes, scope)
        scopeGroups = scope.groups
        scopeGrouping = grouping
        scopeKind = kind
        // The categories of the provider are named again when they come back.
        scopeGroupRevision = nil
    }

    /// A group that the titles in front no longer hold is left for all of
    /// them, and the remote stays on the title it rests on: another way of
    /// gathering, or other languages, can empty it.
    private func reconcileGroupedSelection() {
        if let group, let scope = groupedScope, scope.kind == contentKind, scope.codes == countryCodes,
           scope.grouping == keptGrouping(for: contentKind), !scopeGroups.contains(group) || groupGathering != scope.grouping {
            restoringBrowsing = true
            self.group = nil
            restoringBrowsing = false
            rememberBrowsingChange(chosen: true)
        }
        reconcileVisibleBrowsingSelection()
    }

    private var providerUnavailable = Set<IPTVMediaKind>()
    private func installCatalog(_ index: CatalogIndex, unavailable: Set<IPTVMediaKind> = []) {
        // What is kept ahead holds the list that it reads: not two of them.
        preparation.begin(nil)
        providerIndex = index
        providerUnavailable = unavailable.subtracting(loadedKinds)
        projectionPending = false
        projectionTask?.cancel()
        // What a child was allowed is learnt before the keys follow the titles: those that 0.9.70
        // kept may say more of them than a list that tells less.
        rememberAllowedTitles(index.versions)
        followRenamedWorks(index.versions)
        rememberAllowedTitles(index.versions)
        let profile = personalProfile
        let mustProject = profile.isChild || !profile.hiddenIDs.isEmpty || !profile.hiddenGroups.isEmpty || !profile.overrides.isEmpty
        if mustProject {
            projectionPending = true
            // An adult who hides a title, or whose list comes again, keeps the
            // one on screen until the next is ready. A child sees nothing of
            // a list before it is sorted.
            if profile.isChild || loadedCatalogSourceID != selectedSourceID || catalogIndex.items.isEmpty {
                filterTask?.cancel(); countTask?.cancel(); infoWarmTask?.cancel()
                catalogIndex = CatalogIndex(); catalogResults = CatalogResults(kind: contentKind)
                orderCache.removeAll(); favoriteCounts.removeAll(); searchCounts = [:]; scopeGroups = []
            }
            let aliases = rememberedKeys, references = PersonalLibraryStore.WorkReferences(keys: aliases, names: allowedNames, facts: allowedFacts)
            let worker = Task.detached(priority: .userInitiated) { () throws -> CatalogIndex in
                let overrides = Dictionary(uniqueKeysWithValues: profile.overrides.map { ($0.id, $0) })
                let hiddenWorks = Set(profile.hiddenIDs.compactMap { aliases[$0] ?? index.versions.key(for: $0) })
                var overridesByWork: [String: PersonalMetadataOverride] = [:]
                for record in profile.overrides {
                    if let key = aliases[record.id] ?? index.versions.key(for: record.id) { overridesByWork[key] = record }
                }
                let hiddenGroups = Set(profile.hiddenGroups)
                var items: [IPTVItem] = []
                for (n, item) in index.items.enumerated() {
                    if n.isMultiple(of: 512) { try Task.checkCancellation() }
                    guard !profile.hiddenIDs.contains(item.id),
                          !hiddenGroups.contains(PersonalHiddenGroup(sourceID: item.sourceID.uuidString, name: item.group)),
                          !profile.isChild || profile.allowedIDs.contains(item.id) else { continue }
                    let key = index.versions.key(for: item.id)
                    if profile.isChild, !references.recognizes(item, in: index.versions) { continue }
                    if let key, hiddenWorks.contains(key) { continue }
                    let correction = key.flatMap { overridesByWork[$0] } ?? overrides[item.id]
                    items.append(correction?.applying(to: item) ?? item)
                }
                return CatalogIndex(items, sourceVersions: index.versions)
            }
            projectionTask = Task {
                let projected = await withTaskCancellationHandler(operation: { try? await worker.value }, onCancel: { worker.cancel() })
                guard !Task.isCancelled, let projected else { return }
                finishInstalling(projected, unavailable: unavailable)
            }
        } else { finishInstalling(index, unavailable: unavailable) }
    }

    private func finishInstalling(_ index: CatalogIndex, unavailable: Set<IPTVMediaKind>) {
        projectionPending = false
        favoriteCounts.removeAll()
        storeActiveBrowsingState()
        let isAnother = loadedCatalogSourceID != selectedSourceID || personalProfile.isChild
        if loadedCatalogSourceID != selectedSourceID { loadedKinds = [] }
        loadedKinds.formUnion(Set(IPTVMediaKind.allCases).subtracting(unavailable))
        if let position = sources.firstIndex(where: { $0.id == selectedSourceID }) {
            var updated = sources[position]
            updated.recordCounts((providerIndex ?? index).totals(excluding: unavailable))
            if updated != sources[position] { sources[position] = updated; persistSources() }
        }
        catalogIndex = index
        restoreWorkReferences()
        personalRevision = UUID()
        rebuildRuleLists()
        loadedCatalogSourceID = selectedSourceID
        rebuildAutoLists()
        if let source = selectedSourceID, !personalProfile.isChild {
            changesTask?.cancel()
            changesTask = Task {
                let saved = try? await observations.changes(for: source)
                guard !Task.isCancelled, selectedSourceID == source, !personalProfile.isChild else { return }
                if (catalogueChanges?.observedAt ?? .distantPast) <= (saved?.observedAt ?? .distantPast) { catalogueChanges = saved }
            }
        }
        forgetDetails(); orderCache.removeAll()
        restoringBrowsing = true
        reconcileCatalog(index.items)
        restoringBrowsing = false
        restoreBrowsingContext()
        // The same list come again: what it shows stays until it is sorted.
        updateResults(clear: isAnother)
        updateSearchCounts()
        renewWantedChannels()
        prepareReserve()
    }

    /// Opens the screen of the search over the section in front, which
    /// keeps what it shows for when it comes back.
    func enterSearchScreen() {
        guard !searchScreen else { return }
        storeActiveBrowsingState()
        searchScreen = true
        restoringBrowsing = true
        catalogPage = 0
        browseItemID = nil
        restoringBrowsing = false
        updateResults(clear: true)
        updateSearchCounts()
    }

    /// Leaves the screen of the search: its query goes, and the section
    /// shows again what it showed, under its own pictures.
    func leaveSearchScreen() {
        guard searchScreen else { return }
        countTask?.cancel()
        searchScreen = false
        advancedOrder = nil; advancedLanguages = []; advancedQuery = CatalogQuery()
        searchCounts = [:]
        restoringBrowsing = true
        search = ""
        restoringBrowsing = false
        restoreBrowsingContext()
        updateResults(clear: true)
    }

    /// Keeps the query among the last ones: when it is sent, and when a
    /// title it found is opened. Six at most, the latest first.
    func rememberSearch() {
        let term = search.trimmingCharacters(in: .whitespacesAndNewlines)
        guard searchScreen, !term.isEmpty else { return }
        var kept = recentSearches.filter { $0.compare(term, options: [.caseInsensitive, .diacriticInsensitive]) != .orderedSame }
        kept.insert(term, at: 0)
        let next = Array(kept.prefix(6))
        if recentSearches != next, savePreference(next, key: Self.recentSearchesKey) { recentSearches = next }
    }

    /// Counts what the query finds among the channels, the films and the
    /// series, once the typing pauses.
    private func updateSearchCounts() {
        countTask?.cancel()
        if !searchCounts.isEmpty { searchCounts = [:] }
        let term = search.trimmingCharacters(in: .whitespacesAndNewlines)
        guard searchScreen, !term.isEmpty else { return }
        let index = catalogIndex
        let query = advancedQuery.hasFilters ? advancedQuery : nil, languages = advancedLanguages
        let history = sessionHistory, anchors = historyAnchors
        countTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 300_000_000)
            guard !Task.isCancelled else { return }
            // Counted without gathering what is found: the three kinds were
            // filtered in full, their categories built, to be counted.
            let worker = Task.detached(priority: .utility) { () -> [IPTVMediaKind: Int]? in
                var counts: [IPTVMediaKind: Int] = [:]
                for kind in IPTVMediaKind.allCases {
                    guard !Task.isCancelled else { return nil }
                    do {
                        if query == nil && languages.isEmpty {
                            counts[kind] = try index.count(kind: kind, search: term)
                        } else {
                            counts[kind] = try index.matching(kind: kind, search: term, countryCodes: languages,
                                query: query, history: history, historyAnchors: anchors).all.items.count
                        }
                    } catch { return nil }
                }
                return counts
            }
            let counts = await withTaskCancellationHandler(operation: { await worker.value }, onCancel: { worker.cancel() })
            guard let self, let counts, !Task.isCancelled, self.searchScreen,
                  self.search.trimmingCharacters(in: .whitespacesAndNewlines) == term else { return }
            self.searchCounts = counts
        }
    }

    private func clearCatalog() {
        ruleLists = []; ruleOrder = [:]; rulesTask?.cancel(); rulesTask = nil; changesTask?.cancel(); catalogueChanges = nil
        clearAutoLists()
        preparation.begin(nil)
        projectionTask?.cancel(); projectionPending = false; providerIndex = nil; providerUnavailable = []
        replayPermits.removeAll(); episodeParents.removeAll()
        countTask?.cancel(); searchCounts = [:]
        infoWarmTask?.cancel(); followRefresh?.cancel()
        scopeGroups = []; scopeKind = nil
        favoriteCounts.removeAll()
        loadedCatalogSourceID = nil
        loadedKinds = []
        catalogIndex = CatalogIndex()
        forgetDetails()
        // Nor the list of the former source, nor the ones sorted from it.
        orderCache.removeAll(); catalogResults = CatalogResults(kind: contentKind)
        updateResults(clear: true)
    }

    private func unlockSource(_ id: UUID) throws -> IPTVSecret {
        guard let source = sources.first(where: { $0.id == id }) else { throw IPTVError.missingCredentials }
        return try sessionCredentials.load(for: id) {
            try IPTVSecretStore.read(source)
        }
    }

    private func unlockedSecret(for id: UUID) throws -> IPTVSecret {
        // Playback and episode navigation are never allowed to raise a Keychain prompt.
        guard let secret = sessionCredentials.cached(for: id) else {
            throw IPTVError.missingCredentials
        }
        return secret
    }

    func xtreamSecret(for source: IPTVSource, interactive: Bool = false) throws -> IPTVSecret {
        if !interactive { return try unlockSource(source.id) }
        let secret = try IPTVSecretStore.read(source, interactive: true)
        sessionCredentials.store(secret, for: source.id)
        return secret
    }

    func addXtream(name: String, server: String, username: String, password: String,
                   liveExtension: String, replacing existing: IPTVSource? = nil, allowKeychainPrompt: Bool = false, storage: CredentialStorageMode = .keychain, guideAddress: String? = nil, inForm: Bool = true) async throws {
        guard !personalProfile.isChild, personalStoreError == nil else { throw PersonalLibraryError.invalid("Accès protégé.") }
        let login = try XtreamLogin(server: server, username: username, password: password)
        let manual = try manualGuide(guideAddress, keeping: existing, interactive: allowKeychainPrompt)
        var record = IPTVSource(id: existing?.id ?? UUID(),
                                name: displayName(name, fallback: login.server.host ?? "Xtream"), kind: .xtream, credentialStorage: storage, hasManualGuide: manual != nil)
        let secret = IPTVSecret(endpoint: login.server.absoluteString, username: login.username,
                                password: login.password, liveExtension: liveExtension == "ts" ? "ts" : "m3u8", guideAddress: manual)
        // Validate first. Failed or cancelled attempts leave the original source and Keychain intact.
        let token = UUID()
        defer { if loadID != token { endSynchronization(token) } }
        // A source renamed, or given another password, is the same account: a
        // section that its provider does not give this time keeps its titles.
        let former = existing.flatMap { sessionCredentials.cached(for: $0.id) }
        let sameAccount = former.map { $0.endpoint == secret.endpoint && $0.username == secret.username } ?? false
        if sameAccount { record.catalogTotals = sources.first { $0.id == record.id }?.catalogTotals }
        let previous = sameAccount ? shownTitles(of: record.id) : []
        var loaded = try await readNewSource(record, secret: secret, token: token, inForm: inForm, previous: previous)
        var restored: Date?
        if sameAccount, !loaded.unavailable.isEmpty {
            if loadedCatalogSourceID == record.id, loaded.unavailable.isSubset(of: loadedKinds) {
                restored = listFetched
            } else if previous.isEmpty, let oldSeal = seal(former) {
                // An inactive source has no titles on screen. Its old seal still opens the full list.
                await catalogWrites[record.id]?.value
                guard !Task.isCancelled, synchronization?.id == token else { throw CancellationError() }
                if let kept = await catalogStore.read(record.id, secret: oldSeal) {
                    guard !Task.isCancelled, synchronization?.id == token else { throw CancellationError() }
                    loaded = await Self.completed(loaded, from: kept.items).0
                    restored = kept.fetched
                }
                guard !Task.isCancelled, synchronization?.id == token else { throw CancellationError() }
            }
        }
        if let existing, !sources.contains(where: { $0.id == existing.id && $0.kind == .xtream }) {
            throw IPTVError.missingCredentials
        }
        if restored != nil { record.recordCounts(loaded.index.totals()) }
        try checkSourceRoom(record, loaded: loaded)
        try saveSecret(secret, of: record, interactive: allowKeychainPrompt)
        sessionCredentials.store(secret, for: record.id)
        if let index = sources.firstIndex(where: { $0.id == record.id }) {
            sources[index] = record
        } else { sources.append(record) }
        persistSources()
        // Remove a stale local copy when explicitly switching back to Keychain.
        #if os(macOS)
        if existing?.credentialStorage == .localPrivate, storage == .keychain {
            try? IPTVSecretStore.local().remove(for: record.id)
        }
        #endif
        // What it said is sealed with what opened it before.
        let opening = Self.reserveSeal(secret)
        if existing != nil, former.map(Self.reserveSeal) != opening { Task { [titleReserve] in await titleReserve.remove(source: record.id, opening: opening) } }
        activate(record, loaded: loaded, secret: secret, token: token, sameAccount: sameAccount,
                 keptOpens: former.map { seal($0) == seal(secret) } ?? false, restored: restored)
    }

    private func saveSecret(_ secret: IPTVSecret, of source: IPTVSource, interactive: Bool) throws {
        #if FLUX_CATALOG_UI_TESTING
        // The checks never write to the Keychain of the machine they run on.
        if fixtureSecrets { return }
        #endif
        try IPTVSecretStore.save(secret, source: source, interactive: interactive)
    }

    func addM3UURL(name: String, address: String, replacing existing: IPTVSource? = nil, allowKeychainPrompt: Bool = false, storage: CredentialStorageMode = .keychain, guideAddress: String? = nil, inForm: Bool = true) async throws {
        guard !personalProfile.isChild, personalStoreError == nil else { throw PersonalLibraryError.invalid("Accès protégé.") }
        let url = try IPTVURL.validated(address)
        let manual = try manualGuide(guideAddress, keeping: existing, interactive: allowKeychainPrompt)
        let record = IPTVSource(id: existing?.id ?? UUID(), name: displayName(name, fallback: url.host ?? "Playlist M3U"), kind: .m3uURL, credentialStorage: storage, hasManualGuide: manual != nil)
        let secret = IPTVSecret(endpoint: url.absoluteString, username: "", password: "", liveExtension: "", guideAddress: manual)
        let former = existing.flatMap { sessionCredentials.cached(for: $0.id) }
        let token = UUID()
        defer { if loadID != token { endSynchronization(token) } }
        let loaded = try await readNewSource(record, secret: secret, token: token, inForm: inForm)
        if let existing, !sources.contains(where: { $0.id == existing.id && $0.kind == .m3uURL }) {
            throw IPTVError.missingCredentials
        }
        try checkSourceRoom(record, loaded: loaded)
        try saveSecret(secret, of: record, interactive: allowKeychainPrompt)
        sessionCredentials.store(secret, for: record.id)
        if let i = sources.firstIndex(where: { $0.id == record.id }) { sources[i] = record } else { sources.append(record) }
        persistSources()
        // Remove a stale local copy when explicitly switching back to Keychain.
        #if os(macOS)
        if existing?.credentialStorage == .localPrivate, storage == .keychain {
            try? IPTVSecretStore.local().remove(for: record.id)
        }
        #endif
        activate(record, loaded: loaded, secret: secret, token: token, sameAccount: former?.endpoint == secret.endpoint)
    }

    func addM3UFile(name: String, fileURL: URL, guideAddress: String? = nil, inForm: Bool = true) async throws {
        guard !personalProfile.isChild, personalStoreError == nil else { throw PersonalLibraryError.invalid("Accès protégé.") }
        let manual = try manualGuide(guideAddress)
        let secret = manual.map { IPTVSecret(endpoint: "", username: "", password: "", liveExtension: "", guideAddress: $0) }
        let record = IPTVSource(id: UUID(), name: displayName(name, fallback: fileURL.deletingPathExtension().lastPathComponent),
                                kind: .m3uFile, hasManualGuide: manual != nil)
        do {
            let token = UUID()
            defer { if loadID != token { endSynchronization(token) } }
            let loaded = try await readNewSource(record, secret: secret, token: token, inForm: inForm, importing: fileURL)
            try checkSourceRoom(record, loaded: loaded)
            if let secret {
                try IPTVSecretStore.save(secret, source: record, interactive: true)
                sessionCredentials.store(secret, for: record.id)
            }
            sources.append(record)
            persistSources()
            activate(record, loaded: loaded, secret: secret, token: token)
        } catch {
            LocalPlaylistFiles.remove(for: record.id)
            throw error
        }
    }

    /// Reads a source that is being added, behind the loading panel.
    private func readNewSource(_ source: IPTVSource, secret: IPTVSecret?, token: UUID, inForm: Bool,
                               previous: [IPTVItem] = [], importing file: URL? = nil) async throws -> IndexedLoad {
        if let sourceReadError { throw sourceReadError }
        try Task.checkCancellation()
        stopAdding?.stop()
        beginSynchronization(of: source.id, id: token, inForm: inForm, guideOnDemand: usesOnDemandGuide(for: source))
        let work = Task {
            #if FLUX_CATALOG_UI_TESTING
            if fixtureHoldsLoading { try await holdFixtureLoad() }
            #endif
            let loaded = try await Self.indexedLoad(source: source, secret: secret, previous: previous, importing: file, progress: listProgress(token))
            #if FLUX_CATALOG_UI_TESTING
            await fixtureAfterRead?()
            #endif
            return loaded
        }
        // Given up, the form comes back at once: a list that is already being
        // read ends alone, and nobody has it.
        let (answers, answer) = AsyncThrowingStream<IndexedLoad, Error>.makeStream()
        answer.onTermination = { _ in work.cancel() }
        Task {
            do { answer.yield(try await work.value); answer.finish() }
            catch { answer.finish(throwing: error) }
        }
        stopAdding = (token, { answer.finish(throwing: CancellationError()) })
        defer { if stopAdding?.token == token { stopAdding = nil } }
        for try await loaded in answers {
            guard !Task.isCancelled, synchronization?.id == token else { break }
            return loaded
        }
        throw CancellationError()
    }

    /// `sameAccount`: the source was changed, not its account, and the titles of a missing section are those it
    /// had. `keptOpens`: what is kept of it on the device is still opened by what opens it now.
    private func activate(_ source: IPTVSource, loaded: IndexedLoad, secret: IPTVSecret?, token: UUID,
                          sameAccount: Bool = false, keptOpens: Bool = false, restored: Date? = nil) {
        credentialIssue = nil
        cancelSourceWork()
        loadID = token
        let replacingAccount = selectedSourceID == source.id && !sameAccount
        let visible = replacingAccount ? wantedGuideChannels : []
        if selectedSourceID != source.id || replacingAccount { prepareBrowsingSource(source.id); listFetched = nil }
        listLoading.update { $0.install() }
        synchronization?.hasList = true
        // What Annuler would have shown again is not needed any more.
        listBefore = nil
        configureGuide(loaded.guideURL, for: source.id)
        // Renew these IDs against the new index, never with the old account's channels.
        if replacingAccount { wantedGuideChannels = visible }
        selectedItemID = nil
        forgetSeasons()
        if !sameAccount || loadedCatalogSourceID != source.id { loadedKinds = [] }
        loadMessage = loaded.warning
        installCatalog(loaded.index, unavailable: restored == nil ? loaded.unavailable : [])
        recordSubscription(loaded.subscription, for: source.id)
        flushBrowsingPreferences()
        let partial = !loaded.unavailable.isEmpty
        partialAnswer = partial ? (source.id, Date()) : nil
        if source.kind == .m3uFile { listFetched = nil }
        else if let restored { listFetched = restored }
        else if !partial || !sameAccount || listFetched == nil { listFetched = Date() }
        // What was kept of a source that was changed is sealed with what opened it before. The whole
        // list of the same source is worth more than the part that came.
        if loaded.unavailable.isEmpty { keep(loaded, of: source.id, secret: secret) }
        else if !keptOpens, restored != nil { writeCatalog(loaded, of: source.id, secret: secret) }
        else if !keptOpens { discardCatalog(source.id) }
        // The list is installed: the guide of the channels most opened is
        // warmed in the background (chantier 3, David 7/12).
        warmGuides()
        // Its form is done: the window shows the last step itself.
        synchronization?.inForm = false
        isLoading = listLoading.value.wantsGuide
        guard isLoading else { finishLoading(token); return }
        loadTask = Task { [weak self] in
            await self?.loadGuideStep(token, force: false)
            self?.finishLoading(token)
        }
    }

    private func reconcileCatalog(_ loaded: [IPTVItem]) {
        if presets.reconcileMigratedM3U(loaded) { persistPresets() }
        // Lot P3 (mission 0.9.64) : the kind presence is answered by the counts
        // the index built at installation, off the main thread — a scan of the
        // whole kept list here froze the screen for half a second on an Apple
        // TV HD (49 ms per installation on this Mac at Davids scale).
        let counts = catalogIndex.totals()
        if loadedKinds.contains(contentKind), counts[contentKind.rawValue, default: 0] == 0, selectedPresetID == nil,
           let availableKind = IPTVMediaKind.allCases.first(where: { counts[$0.rawValue, default: 0] > 0 }) {
            contentKind = availableKind
        }
    }

    // MARK: The list of a source

    /// The titles of this source as its provider gave them, what a profile
    /// hides included: those of a section that does not come this time.
    private func shownTitles(of id: UUID) -> [IPTVItem] {
        // Never the list on screen, where the profile hides and renames.
        if selectedSourceID == id, let providerIndex { return providerIndex.items }
        guard let listBefore, listBefore.sourceID == id else { return [] }
        return listBefore.index.items
    }

    /// Keeps on the device a list that its provider gave whole.
    private func keep(_ loaded: IndexedLoad, of id: UUID, secret: IPTVSecret?) {
        guard loaded.unavailable.isEmpty else { return }
        observeComplete(loaded.index, source: id)
        if !loaded.index.items.isEmpty {
            let index = loaded.index, reserve = titleReserve
            Task.detached(priority: .background) { await reserve.reconcile(source: id) { index.item(id: $0)?.name } }
        }
        writeCatalog(loaded, of: id, secret: secret)
    }

    // Resealing restored sections must not mark them as newly observed.
    private func writeCatalog(_ loaded: IndexedLoad, of id: UUID, secret: IPTVSecret?) {
        guard let seal = seal(secret) else { return }
        let items = loaded.index.items, guide = loaded.guideURL, store = catalogStore
        let fetched = listFetched ?? Date()
        catalogWrites[id]?.cancel()
        catalogWrites[id] = Task(priority: .utility) { [weak self] in
            await store.write(items, guideURL: guide, id: id, secret: seal, fetched: fetched)
            if !Task.isCancelled { self?.catalogWriteFinished(id) }
        }
    }

    private func discardCatalog(_ id: UUID) {
        catalogWrites[id]?.cancel()
        catalogWrites[id] = Task { [weak self, catalogStore] in
            await catalogStore.remove(id)
            if !Task.isCancelled { self?.catalogWriteFinished(id) }
        }
    }

    private func catalogWriteFinished(_ id: UUID) {
        catalogWrites[id] = nil
        if selectedSourceID == id { resumeQueuedCheck() }
    }

    private func cancelSourceWork() {
        cancelDetailRequests()
        stopAdding?.stop(); stopAdding = nil
        loadTask?.cancel(); loadTask = nil
        listRefresh?.task.cancel(); listRefresh = nil
        listRefreshOwed = nil; listRefreshQueued = false
        followRefresh?.cancel()
        cancelGuideWarmUp()
    }

    // A deferred reload or fallback must not undo a newer selection.
    private func scheduleSelection(_ id: UUID, refresh: Bool = false) {
        let token = loadID
        Task { [weak self] in
            guard let self, self.loadID == token, self.stopAdding == nil else { return }
            await self.selectSource(id, refresh: refresh)
        }
    }

    /// `refresh`: its user asks for the list of the provider, whatever is kept of it on the device.
    func selectSource(_ id: UUID, refresh: Bool = false) async {
        guard !Task.isCancelled, let source = sources.first(where: { $0.id == id }) else { return }
        cancelSourceWork()
        let token = UUID()
        loadID = token
        loadMessage = nil
        if selectedSourceID != id {
            if let shown = selectedSourceID, loadedCatalogSourceID == shown {
                listBefore = (shown, providerIndex ?? catalogIndex, loadedKinds, listFetched)
            }
            prepareBrowsingSource(id)
            selectedItemID = nil
            forgetSeasons()
            listFetched = nil
        } else { flushBrowsingPreferences() }
        isLoading = true
        issueBefore = credentialIssue
        credentialIssue = nil
        let secret: IPTVSecret?
        do {
            // At most one successful credential read per source per process session.
            secret = source.kind == .m3uFile && source.hasManualGuide != true ? nil : try unlockSource(id)
        } catch {
            synchronization = nil
            reportLoad(error)
            finishLoading(token)
            return
        }
        if asksProvider(for: source, refresh: refresh) { beginSynchronization(of: id, id: token, guideOnDemand: usesOnDemandGuide(for: source)) }
        else { synchronization = nil }
        let work = Task { await load(source, secret: secret, refresh: refresh, token: token) }
        loadTask = work
        await work.value
    }

    /// Whether opening this source waits for its provider: its user wants the
    /// list again, or nothing of it is kept on the device. One that is kept
    /// opens at once however old it is, and its provider is asked behind it.
    /// A file has no provider.
    private func asksProvider(for source: IPTVSource, refresh: Bool) -> Bool {
        refresh || source.kind != .m3uFile && catalogWrites[source.id] == nil && !catalogStore.holds(source.id)
    }

    private func beginSynchronization(of sourceID: UUID, id: UUID, inForm: Bool = false, guideOnDemand: Bool? = nil,
                                      cachedList: Bool? = nil) {
        let onDemand = guideOnDemand ?? isOnDemandSource(sourceID)
        let hasList = loadedCatalogSourceID != nil || listBefore != nil || (cachedList ?? catalogStore.holds(sourceID))
        listLoading.restart(ListLoading(guideOnDemand: onDemand))
        synchronization = ListSynchronization(id: id, sourceID: sourceID, hasList: hasList, inForm: inForm)
    }

    private func endSynchronization(_ token: UUID) {
        guard synchronization?.id == token else { return }
        synchronization = nil
        // A form can still be open when playback ends.
        if token != loadID { resumeQueuedCheck() }
        guard let id = selectedSourceID else { return }
        if isOnDemandSource(id) {
            updateOnDemandGuideStatus()
            if !wantedGuideChannels.isEmpty {
                channelGuide.want(wantedGuideChannels)
                updateOnDemandGuideStatus()
            }
            return
        }
        // A guide asked for meanwhile was left to the last step, which did not come.
        guard guideRequestedFor == id, guideStatus == .loading, guideTask == nil else { return }
        if guideEndpoints[id] != nil {
            Task { if self.selectedSourceID == id { await self.loadGuide() } }
        } else if !isLoading { guideStatus = .unavailable }
    }

    private func finishLoading(_ token: UUID) {
        guard loadID == token else { return }
        let installed = synchronization?.id == token && listLoading.value.listInstalled
        endSynchronization(token)
        listBefore = nil
        issueBefore = nil
        if isLoading { isLoading = false }
        if let id = selectedSourceID, !isOnDemandSource(id),
           guideRequestedFor == id, guideStatus == .loading, guideEndpoints[id] == nil {
            guideStatus = .unavailable
        }
        if let message = loadMessage {
            loadMessage = nil
            alertMessage = message
        }
        if installed { resumeQueuedCheck() }
    }

    private func listProgress(_ token: UUID) -> @Sendable (XtreamClient.CatalogProgress) async -> Void {
        { [weak self] step in await self?.noteProgress(step, token: token) }
    }
    private func noteProgress(_ step: XtreamClient.CatalogProgress, token: UUID) {
        guard synchronization?.id == token else { return }
        listLoading.update { list in
            switch step {
            case .started(let kind): list.begin(.init(kind))
            case .ended(let kind, let count): list.end(.init(kind), count: count)
            }
        }
    }

    private func seal(_ secret: IPTVSecret?) -> String? {
        // Whatever changes in what opens the source (its address, its identifiers, the format
        // of its channels, the address of its guide) closes the list kept with the old one.
        secret.map { [$0.endpoint, $0.username, $0.password, $0.liveExtension, $0.guideAddress ?? ""].joined(separator: "\n") }
    }

    private func load(_ source: IPTVSource, secret: IPTVSecret?, refresh: Bool, token: UUID) async {
        let id = source.id
        #if FLUX_CATALOG_UI_TESTING
        if fixtureHoldsLoading {
            try? await holdFixtureLoad()
            return
        }
        #endif
        do {
            let previous = shownTitles(of: id)
            var restored: Set<IPTVMediaKind> = []
            // "mise à jour playlist on doit pouvoir choisir fréquence, 1j 3j manuel" (David, 2/12):
            // the list kept on the device opens at once, and its provider is asked again when it
            // is older than its user chose. A provider that does not answer leaves it in place.
            // It is asked behind the list, never in front of it: a television that had waited a
            // day hid its home screen for 24 seconds, the list it could show being there.
            let seal = seal(secret)
            let asked = synchronization?.id == token
            var kept: CatalogStore.Kept?
            if !asked, let seal {
                await catalogWrites[id]?.value
                guard loadID == token else { return }
                kept = await catalogStore.read(id, secret: seal)
            }
            guard loadID == token else { return }
            let choice = UserDefaults.standard.string(forKey: CatalogStore.refreshKey)
            let old = kept.map { CatalogStore.isDue(catalogStore.keptDate(id) ?? $0.fetched, choice: choice) } ?? true
            // A file is read again where it is: it has no provider to wait for. What a child may
            // open is told by its name in the list: an old one would open, under that name, what
            // its provider gave the same number since.
            let due = asked || kept == nil || old && (source.kind == .m3uFile || personalProfile.isChild)
            let askedBehind = !due && old && source.kind != .m3uFile
            var read: IndexedLoad?
            var missed: Error?
            if due {
                // What is kept cannot be opened any more: its provider is asked after all.
                if !asked, source.kind != .m3uFile {
                    beginSynchronization(of: id, id: token, guideOnDemand: usesOnDemandGuide(for: source), cachedList: kept != nil)
                }
                do {
                    read = try await Self.indexedLoad(source: source, secret: secret, previous: previous, progress: listProgress(token))
                    // Cut off in the middle of its first load: what the
                    // provider did not give is still in the list kept here.
                    if let partial = read, !partial.unavailable.isEmpty, previous.isEmpty, loadID == token {
                        if kept == nil, let seal { kept = await catalogStore.read(id, secret: seal) }
                        if let kept { (read, restored) = await Self.completed(partial, from: kept.items) }
                    }
                } catch {
                    guard loadID == token else { return }
                    if asked, !refresh, let seal { kept = await catalogStore.read(id, secret: seal) }
                    guard kept != nil, loadID == token, !(error is CancellationError) else { throw error }
                    missed = error
                }
            }
            guard loadID == token else { return }
            let fromProvider = read != nil
            if read == nil, let kept { read = await Self.indexedKept(kept) }
            guard loadID == token, let loaded = read else { return }
            // A provider that did not give its list is not asked for its guide.
            if missed != nil { endSynchronization(token) }
            else if synchronization?.id == token {
                listLoading.update { $0.install() }
                synchronization?.hasList = true
                // What Annuler would have shown again is not needed any more.
                listBefore = nil
            }
            forgetSeasons()
            configureGuide(loaded.guideURL, for: id)
            installCatalog(loaded.index, unavailable: loaded.unavailable.subtracting(restored))
            if fromProvider { recordSubscription(loaded.subscription, for: id) }
            if source.kind == .m3uFile { listFetched = nil }
            else if !fromProvider { listFetched = kept?.fetched }
            else if loaded.unavailable.isEmpty { listFetched = Date() }
            else { listFetched = listFetched ?? kept?.fetched ?? Date() }
            if fromProvider { partialAnswer = loaded.unavailable.isEmpty ? nil : (id, Date()) }
            if let warning = loaded.warning { loadMessage = warning }
            else if let missed, let kept {
                loadMessage = InterfaceLanguage.format("La liste n’a pas pu être mise à jour : %@ Dock IPTV montre celle du %@.",
                                                       Self.safeSourceError(missed), Self.listDay(kept.fetched))
            }
            // A list of which a part failed is asked for again the next time.
            if fromProvider { keep(loaded, of: id, secret: secret) }
            if askedBehind { askProviderBehindList(source, secret: secret, id: id, token: token) }
            // Its provider would have it written anew, but may not be asked for days.
            else if !fromProvider, let kept, kept.isFormer, let seal {
                let store = catalogStore
                Task.detached(priority: .background) {
                    try? await Task.sleep(for: .seconds(20))
                    await store.renew(kept, id: id, secret: seal)
                }
            }
            if fromProvider, refresh, !loaded.unavailable.contains(.live) { renewProgrammes(of: id) }
            if synchronization?.id == token { await loadGuideStep(token, force: refresh) }
        } catch {
            guard loadID == token else { return }
            reportLoad(error)
        }
        finishLoading(token)
    }

    private func reportLoad(_ error: Error) {
        // Authentication/storage failures are recoverable inline, not blocking launch.
        if error is KeychainError || error is PrivateCredentialStoreError || error is DecodingError {
            credentialIssue = Self.safeSourceError(error)
        } else if let e = error as? IPTVError {
            switch e {
            case .missingCredentials, .authenticationFailed: credentialIssue = Self.safeSourceError(e)
            default: loadMessage = Self.safeSourceError(e)
            }
        } else { loadMessage = Self.safeSourceError(error) }
    }

    /// The last step of a load: the guide, which never holds the list back
    /// for more than itself and never ends in a message.
    private func loadGuideStep(_ token: UUID, force: Bool) async {
        guard listLoading.value.wantsGuide else { return }
        listLoading.update { $0.begin(.guide) }
        var force = force
        repeat {
            await loadGuide(force: force)
            force = false
            // Another reader asked for it again meanwhile: that answer is the one.
        } while !Task.isCancelled && synchronization?.id == token && listLoading.value.wantsGuide && guideStatus == .loading && guideTask != nil
        guard !Task.isCancelled, synchronization?.id == token else { return }
        let ready = guideStatus == .ready
        listLoading.update { $0.end(.guide, count: ready ? guideIndex.programmeCount : nil) }
        // Long enough to be read, a failure more than a number.
        try? await Task.sleep(nanoseconds: ready ? 400_000_000 : 1_200_000_000)
    }

    /// Annuler, on the loading panel: nothing more is asked of the provider.
    /// The list that was there comes back as it was, and a source being added
    /// goes back to its form.
    func cancelLoading() {
        guard let running = synchronization else { return }
        guard running.id == loadID else {
            stopAdding?.stop()
            endSynchronization(running.id)
            return
        }
        loadTask?.cancel()
        // Only the guide was still to come: the list stays.
        if listLoading.value.listInstalled {
            stopGuide()
            finishLoading(running.id)
            return
        }
        let token = UUID()
        loadID = token
        loadMessage = nil
        let issue = issueBefore
        endSynchronization(running.id)
        // A switch was cancelled. The destination's cache is not the previous screen.
        if let before = listBefore {
            showAgain(before)
            finishLoading(token)
            return
        }
        guard let id = selectedSourceID, loadedCatalogSourceID != id else {
            credentialIssue = issue
            finishLoading(token)
            return
        }
        guard running.hasList, catalogStore.holds(id), let seal = seal(try? unlockSource(id)) else {
            finishLoading(token)
            return
        }
        loadTask = Task { [weak self] in
            guard let self else { return }
            let kept = await catalogStore.read(id, secret: seal)
            guard loadID == token else { return }
            if let kept {
                let loaded = await Self.indexedKept(kept)
                guard loadID == token else { return }
                configureGuide(loaded.guideURL, for: id)
                installCatalog(loaded.index, unavailable: loaded.unavailable)
                listFetched = kept.fetched
            }
            finishLoading(token)
        }
    }

    private func showAgain(_ list: (sourceID: UUID, index: CatalogIndex, kinds: Set<IPTVMediaKind>, fetched: Date?)) {
        guard sources.contains(where: { $0.id == list.sourceID }) else { return }
        prepareBrowsingSource(list.sourceID)
        configureGuide(guideEndpoints[list.sourceID], for: list.sourceID)
        selectedItemID = nil
        forgetSeasons()
        installCatalog(list.index, unavailable: Set(IPTVMediaKind.allCases).subtracting(list.kinds))
        listFetched = list.fetched
    }

    // MARK: Behind the list on screen

    /// « la liste doit se lancer une fois par jour ou une fois tous les 3 jours ou à chaque
    /// démarrage, on doit pouvoir choisir ça et ça doit fonctionner » (David, 7/12) : the
    /// provider of the source on screen is asked again in the background when its kept list is
    /// due — when the application comes back to the front, and every hour while it is open. The
    /// list on screen stays usable; the new one replaces it when it is ready, without losing the
    /// selection, the focus, a video or a screen.
    private(set) var listRefreshQueued = false
    /// The provider asked again behind the list that `token` opened. Another
    /// list takes its place: a source chosen meanwhile waited behind the one
    /// that was left, and never had its turn.
    private var listRefresh: (id: UUID, token: UUID, task: Task<Void, Never>)?
    /// The list that a launch opened and whose provider was not asked yet: a
    /// video came first. "À chaque démarrage" has no date to find it again by.
    private var listRefreshOwed: UUID?
    private var videoOnScreen = false

    /// The list whose provider refused the account, told once.
    private var refusalTold: UUID?
    /// A list that came without one of its sections, when it did: it is not asked again every hour.
    private var partialAnswer: (source: UUID, date: Date)?
    private static let partialRest: TimeInterval = 6 * 3600

    /// Called when the application comes back to the front and every hour while it is open.
    /// `playing`: a video is on screen — it is never interrupted, the check waits for its end
    /// ("attendre la fin ou la mettre en file", David, 7/12).
    func listRefreshCheck(playing: Bool = false) {
        videoOnScreen = playing
        if let current = listRefresh, current.token == loadID {
            // A video that starts has the device for itself: the list is asked again at its end.
            guard playing else { return }
            current.task.cancel()
            listRefresh = nil
            listRefreshOwed = loadID
        }
        guard !playing, !isLoading, synchronization == nil,
              selectedSourceID.flatMap({ catalogWrites[$0] }) == nil else { listRefreshQueued = true; return }
        listRefreshQueued = false
        guard listRefreshOwed == loadID || listIsDue() else { return }
        guard let id = selectedSourceID, let source = sources.first(where: { $0.id == id }),
              let secret = try? unlockSource(id) else { return }
        askProviderBehindList(source, secret: secret, id: id, token: loadID)
    }

    private func resumeQueuedCheck() {
        guard listRefreshQueued, !videoOnScreen, !isLoading, synchronization == nil else { return }
        listRefreshCheck()
    }

    /// Whether the kept list of the source on screen is older than its user chose. "À chaque
    /// démarrage" is asked of a launch, not of a return to the front (David, 7/12).
    private func listIsDue() -> Bool {
        guard let id = selectedSourceID, loadedCatalogSourceID == id,
              let source = sources.first(where: { $0.id == id }), source.kind != .m3uFile,
              let kept = catalogStore.keptDate(id) ?? listFetched else { return false }
        if let partial = partialAnswer, partial.source == id, (0..<Self.partialRest).contains(Date().timeIntervalSince(partial.date)) { return false }
        return CatalogStore.isDueWhileOpen(kept, choice: UserDefaults.standard.string(forKey: CatalogStore.refreshKey))
    }

    /// Asks the provider of `source` behind the list on screen: its answer replaces it when it is
    /// ready, and never while the screen moved on or a load stands in its way. A section that does
    /// not come keeps the titles it had.
    private func askProviderBehindList(_ source: IPTVSource, secret: IPTVSecret?, id: UUID, token: UUID) {
        guard listRefresh?.token != token else { return }
        listRefresh?.task.cancel()
        listRefreshOwed = nil
        if videoOnScreen { listRefreshOwed = token; listRefreshQueued = true; return }
        let refresh = UUID()
        listRefresh = (refresh, token, Task { [weak self] in
            guard let self else { return }
            defer { if self.listRefresh?.id == refresh { self.listRefresh = nil } }
            // Lot P3 (mission 0.9.64): on a modest machine the remote is served
            // first — a background list refresh waits for a real rest, twenty
            // seconds without the remote serving, and never while it serves.
            if FluxGraphics.device.modest {
                while !Task.isCancelled {
                    guard self.loadID == token, self.selectedSourceID == id else { return }
                    let rested = Duration.seconds(self.remoteRested)
                    if BackgroundWork.refreshOwed(modest: true, remoteRested: rested) { break }
                    try? await Task.sleep(for: max(.seconds(1), BackgroundWork.refreshRest - rested))
                }
                guard !Task.isCancelled, self.loadID == token, self.selectedSourceID == id else { return }
            }
            let previous = self.shownTitles(of: id), loaded: IndexedLoad
            do {
                loaded = try await Self.indexedLoad(source: source, secret: secret, previous: previous,
                                                    priority: BackgroundWork.priority(modest: FluxGraphics.device.modest))
            } catch {
                // A provider that is silent leaves the list in place, with its date in Réglages.
                // One that refuses the account is told, once for this list: nothing plays any more.
                guard !Task.isCancelled, self.loadID == token, self.refusalTold != token, let refusal = error as? IPTVError,
                      let fetched = self.listFetched else { return }
                switch refusal {
                case .authenticationFailed, .subscriptionExpired, .subscriptionDisabled:
                    self.refusalTold = token
                    self.alertMessage = InterfaceLanguage.format("La liste n’a pas pu être mise à jour : %@ Dock IPTV montre celle du %@.",
                                                                 Self.safeSourceError(error), Self.listDay(fetched))
                default: break
                }
                return
            }
            guard !Task.isCancelled, self.loadID == token, self.selectedSourceID == id, !self.isLoading, self.synchronization == nil else { return }
            let isWhole = loaded.unavailable.isEmpty
            self.partialAnswer = isWhole ? nil : (id, Date())
            // A list may name another guide than the one it replaces.
            self.configureGuide(loaded.guideURL, for: id)
            self.forgetRenamed(in: loaded.index)
            self.installCatalog(loaded.index, unavailable: loaded.unavailable)
            self.recordSubscription(loaded.subscription, for: id)
            // As old as the oldest of its sections.
            if isWhole { self.listFetched = Date() }
            self.keep(loaded, of: id, secret: secret)
        })
    }

    private typealias IndexedLoad = (index: CatalogIndex, unavailable: Set<IPTVMediaKind>, warning: String?, guideURL: URL?,
                                     subscription: IPTVSubscription?)

    /// What the provider said of the subscription when its list was read:
    /// kept with the source and shown in Réglages › Sources. A list opened
    /// from the device says nothing of it and changes nothing.
    private func recordSubscription(_ subscription: IPTVSubscription?, for id: UUID) {
        guard let position = sources.firstIndex(where: { $0.id == id }), sources[position].kind == .xtream,
              sources[position].subscription != subscription else { return }
        sources[position].subscription = subscription
        persistSources()
    }

    /// The date of a kept list, as its user reads it.
    static func listDay(_ date: Date) -> String {
        let code = InterfaceLanguage.current
        return date.formatted(Date.FormatStyle(date: .abbreviated, time: .shortened).locale(Locale(identifier: code)))
    }

    nonisolated private static func indexedKept(_ kept: CatalogStore.Kept) async -> IndexedLoad {
        await Task.detached(priority: .userInitiated) { (CatalogIndex(kept.items), [], nil, kept.guideURL, nil) }.value
    }

    /// A list that came without some of its sections, with those of `items`.
    nonisolated private static func completed(_ loaded: IndexedLoad, from items: [IPTVItem]) async -> (IndexedLoad, Set<IPTVMediaKind>) {
        await Task.detached(priority: .userInitiated) {
            let missing = items.filter { loaded.unavailable.contains($0.kind) }
            guard !missing.isEmpty else { return (loaded, []) }
            var result = loaded
            result.index = CatalogIndex(loaded.index.items + missing)
            return (result, Set(missing.map(\.kind)))
        }.value
    }

    nonisolated private static func indexedLoad(source: IPTVSource, secret: IPTVSecret?, previous: [IPTVItem] = [],
                                                importing file: URL? = nil,
                                                priority: TaskPriority = .userInitiated,
                                                progress: (@Sendable (XtreamClient.CatalogProgress) async -> Void)? = nil) async throws -> IndexedLoad {
        let worker = Task.detached(priority: priority) { () throws -> IndexedLoad in
            var result = try await Self.loadSections(source: source, secret: secret, importing: file, progress: progress)
            try Task.checkCancellation()
            let unavailable = Set(result.unavailable)
            if !unavailable.isEmpty {
                result.items += previous.filter { unavailable.contains($0.kind) }
                let sections = result.unavailable.map(\.frenchTitle).joined(separator: ", ")
                return (CatalogIndex(result.items), unavailable, "Chargement incomplet (" + sections + "). Utilisez Actualiser pour réessayer.", result.guideURL,
                        result.subscription)
            }
            return (CatalogIndex(result.items), [], nil, result.guideURL, result.subscription)
        }
        return try await withTaskCancellationHandler(operation: { try await worker.value }, onCancel: { worker.cancel() })
    }

    nonisolated private static func loadSections(source: IPTVSource, secret: IPTVSecret?,
                                                importing file: URL? = nil,
                                                progress: (@Sendable (XtreamClient.CatalogProgress) async -> Void)? = nil) async throws -> XtreamClient.CatalogResponse {
        if source.kind == .xtream {
            guard let secret else { throw IPTVError.missingCredentials }
            let endpoint = try IPTVURL.validated(secret.endpoint)
            var result = try await XtreamClient().fetchCatalogSections(server: endpoint, username: secret.username,
                                                                       password: secret.password, sourceID: source.id,
                                                                       progress: progress)
            // Xtream uses per-channel on-demand EPG unless the user typed a manual XMLTV URL.
            result.guideURL = try secret.guideAddress.map(IPTVURL.validated)
            return result
        }
        return try await loadPlaylist(source: source, secret: secret, importing: file, progress: progress)
    }

    /// The inactive source needs three numbers, not an entire searchable index.
    nonisolated private static func countSections(_ sections: XtreamClient.CatalogResponse) async throws -> [String: Int] {
        var seen = Set<String>()
        var counts: [String: Int] = [:]
        for kind in IPTVMediaKind.allCases where !sections.unavailable.contains(kind) {
            counts[kind.rawValue] = 0
        }
        for (position, item) in sections.items.enumerated() {
            if position.isMultiple(of: 512) { try Task.checkCancellation() }
            if seen.insert(item.id).inserted { counts[item.kind.rawValue, default: 0] += 1 }
        }
        return counts
    }

    /// A playlist is one text: its three kinds arrive together, and are
    /// counted once it is read.
    nonisolated private static func loadPlaylist(source: IPTVSource, secret: IPTVSecret?, importing file: URL?,
                                                 progress: (@Sendable (XtreamClient.CatalogProgress) async -> Void)? = nil) async throws -> XtreamClient.CatalogResponse {
        for kind in IPTVMediaKind.allCases { await progress?(.started(kind)) }
        let items: [IPTVItem]
        let guide: URL?
        switch source.kind {
        case .xtream: throw IPTVError.missingCredentials
        case .m3uURL:
            guard let secret, let url = try? IPTVURL.validated(secret.endpoint) else {
                throw IPTVError.missingCredentials
            }
            let config = URLSessionConfiguration.ephemeral
            config.timeoutIntervalForRequest = 30
            config.timeoutIntervalForResource = 300
            // The bytes received are let go once read as text, before the
            // titles are built: some 26 MB for a list of 92 000 entries.
            let text: String
            var base = url
            do {
                let (bytes, response) = try await LibraryDownload.data(from: url, limit: LocalPlaylistFiles.maximumBytes, configuration: config)
                try Task.checkCancellation()
                base = response.url ?? url
                text = playlistText(bytes)
            }
            try Task.checkCancellation()
            items = M3UParser().parse(text, sourceID: source.id)
            guide = try secret.guideAddress.map(IPTVURL.validated) ?? M3UParser.guideURL(in: text, relativeTo: base)
        case .m3uFile:
            let text: String
            if let file {
                text = playlistText(try LocalPlaylistFiles.importFile(file, id: source.id))
            } else {
                text = playlistText(try LocalPlaylistFiles.read(LocalPlaylistFiles.destination(for: source.id)))
            }
            try Task.checkCancellation()
            items = M3UParser().parse(text, sourceID: source.id)
            guide = try secret?.guideAddress.map(IPTVURL.validated) ?? M3UParser.guideURL(in: text)
        }
        try Task.checkCancellation()
        guard !items.isEmpty else { throw IPTVError.invalidPlaylist }
        if let progress {
            var counts: [IPTVMediaKind: Int] = [:]
            for item in items { counts[item.kind, default: 0] += 1 }
            for kind in IPTVMediaKind.allCases { await progress(.ended(kind, count: counts[kind] ?? 0)) }
        }
        return XtreamClient.CatalogResponse(items: items, unavailable: [], guideURL: guide)
    }

    nonisolated private static func playlistText(_ bytes: Data) -> String {
        String(data: bytes, encoding: .utf8) ?? String(data: bytes, encoding: .isoLatin1) ?? ""
    }

    func playbackURLs(for item: IPTVItem) throws -> [URL] {
        guard mayOpen(item) else { throw PersonalLibraryError.invalid("Ce titre est indisponible pour ce profil.") }
        if item.xtreamStreamID == nil, let direct = item.directURL { return [direct] }
        let secret = try unlockedSecret(for: item.sourceID)
        let server = try IPTVURL.validated(secret.endpoint)
        let urls = PlaybackPlan.urls(server: server, username: secret.username, password: secret.password,
                                     item: item, liveExtension: secret.liveExtension, titleInfo: knownInfo(for: item),
                                     older: olderDetails.contains(item.id))
        guard !urls.isEmpty else { throw IPTVError.invalidURL }
        return urls
    }

    #if os(macOS)
    func accountDiagnostic(for item: IPTVItem) async -> String? {
        guard item.xtreamStreamID != nil, let secret = try? unlockedSecret(for: item.sourceID),
              let server = try? IPTVURL.validated(secret.endpoint) else { return nil }
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForResource = 6
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        return try? await XtreamClient(session: session).connectionUsage(server: server, username: secret.username, password: secret.password)
    }
    #endif

    func details(for item: IPTVItem) async -> IPTVDetails { await info(for: item).details }

    /// The details of a film or a series and its wide picture, asked of its
    /// source once and kept for the last 300 titles used, in memory and on
    /// the disk with the list (« Plus de tampon pour la fluidité », chantier 3,
    /// David 7/12) : the fiche, the banner of the selection and the picture
    /// behind it share them.
    static let maximumDetails = 300

    /// - Parameter episodes: whether those of a series, which come in the same answer, are kept
    ///   for OK. Not for its neighbours, which are only looked at ahead.
    func info(for item: IPTVItem, episodes: Bool = true) async -> IPTVTitleInfo {
        let empty = IPTVTitleInfo(details: IPTVDetails())
        guard !Task.isCancelled, mayOpen(item) else { return empty }
        if let cached = detailCache[item.id] {
            if let at = detailOrder.firstIndex(of: item.id) { detailOrder.remove(at: at) }
            detailOrder.append(item.id)
            return correctedInfo(cached, for: item)
        }
        guard item.kind == .movie || item.isSeriesCollection else { return await readInfo(for: item, episodes: false) }
        let request = DetailRequest(id: item.id, episodes: item.isSeriesCollection && episodes)
        let reader = UUID(), session = personalSession, token = loadID
        let task: Task<IPTVTitleInfo, Never>
        if let shared = pendingDetails[request]?.task {
            task = shared
            pendingDetails[request]?.readers.insert(reader)
        } else {
            task = Task { [weak self] in
                guard let self, !Task.isCancelled else { return empty }
                return await self.readInfo(for: item, episodes: episodes)
            }
            pendingDetails[request] = PendingDetail(task: task, readers: [reader])
        }
        let answer = await withTaskCancellationHandler(operation: { await task.value }, onCancel: { [weak self] in
            Task { @MainActor in self?.releaseDetail(request, reader: reader) }
        })
        let current = pendingDetails[request]?.readers.contains(reader) == true
        releaseDetail(request, reader: reader)
        guard current, !Task.isCancelled, session == personalSession, token == loadID, mayOpen(item) else { return empty }
        return answer
    }

    private func releaseDetail(_ request: DetailRequest, reader: UUID) {
        guard pendingDetails[request]?.readers.remove(reader) != nil,
              pendingDetails[request]?.readers.isEmpty == true else { return }
        pendingDetails.removeValue(forKey: request)?.task.cancel()
    }

    private func cancelDetailRequests() {
        for detail in pendingDetails.values { detail.task.cancel() }
        pendingDetails.removeAll()
    }

    private func readInfo(for item: IPTVItem, episodes: Bool) async -> IPTVTitleInfo {
        let token = loadID, session = personalSession
        // What a profile corrects of a title is put over what is kept of it, never in it: the
        // other profiles read the same.
        let title = providerItem(item), known = correctedInfo(IPTVTitleInfo(item: title), for: item)
        guard let source = sources.first(where: { $0.id == item.sourceID }), source.kind == .xtream else { return known }
        // An episode and a channel say all they know in the list.
        guard item.kind == .movie || item.isSeriesCollection else { keepDetail(IPTVTitleInfo(item: title), for: item); return known }
        guard let secret = try? unlockedSecret(for: item.sourceID), let server = try? IPTVURL.validated(secret.endpoint) else { return known }
        let key = TitleReserve.Key(title), seal = Self.reserveSeal(secret), reserve = titleReserve
        // What the device kept of this title opens from its disk, not from its provider.
        await detailWrites[key]?.value
        guard !Task.isCancelled, token == loadID, session == personalSession else { return known }
        let kept = await reserve.read(.info, as: IPTVTitleInfo.self, of: key, secret: seal)
        guard !Task.isCancelled, token == loadID, session == personalSession, isStill(title) else { return known }
        if let kept {
            keepDetail(kept.value, for: item, asked: kept.kept)
            if Date().timeIntervalSince(kept.kept) >= TitleReserve.freshness {
                // It has shown for two months: another is asked for the next time.
                let asked = Date()
                Task.detached(priority: .background) {
                    guard let later = try? await XtreamClient().fetchTitleInfo(server: server, username: secret.username, password: secret.password, item: title) else { return }
                    await reserve.write(later, .info, of: key, secret: seal, at: asked)
                }
            }
            return correctedInfo(kept.value, for: item)
        }
        let client = XtreamClient(), asked = Date()
        // Its provider has just said that it has nothing to say of it.
        if let told = silentTitles[item.id], (0..<Self.silentRest).contains(asked.timeIntervalSince(told)) { return known }
        let result: IPTVTitleInfo, seasons: [IPTVSeason]
        do {
            if item.isSeriesCollection, episodes {
                (result, seasons) = try await client.fetchSeries(server: server, username: secret.username, password: secret.password, series: title)
            } else {
                (result, seasons) = (try await client.fetchTitleInfo(server: server, username: secret.username, password: secret.password, item: title), [])
            }
        } catch {
            switch error as? IPTVError {
            case .invalidResponse, .serverError(404):
                if !Task.isCancelled, token == loadID, isStill(title) {
                    if silentTitles.count >= Self.maximumDetails, let old = silentTitles.keys.first { silentTitles[old] = nil }
                    silentTitles[item.id] = asked
                }
            default: break
            }
            return known
        }
        guard !Task.isCancelled, token == loadID, session == personalSession, mayOpen(item), isStill(title) else { return known }
        keepDetail(result, for: item)
        if !seasons.isEmpty { seasonsAhead = (item.id, seasons, asked) }
        // A profile edit can drop the memory cache before this write reaches the reserve.
        detailWrites[key]?.cancel()
        detailWrites[key] = Task(priority: .utility) { [weak self] in
            await reserve.write(result, .info, of: key, secret: seal, at: asked)
            if !Task.isCancelled { self?.detailWrites[key] = nil }
            if !seasons.isEmpty { await reserve.write(seasons, .seasons, of: key, secret: seal, at: asked) }
        }
        return correctedInfo(result, for: item)
    }

    // MARK: What the device keeps of the library

    /// What opens what is kept of a source: its account, whatever else
    /// changes in the way it is read.
    nonisolated static func reserveSeal(_ secret: IPTVSecret) -> String { [secret.endpoint, secret.username, secret.password].joined(separator: "\n") }
    /// A title as its provider gives it, without what a profile corrects of it.
    private func providerItem(_ item: IPTVItem) -> IPTVItem { providerIndex?.item(id: item.id) ?? item }
    /// Whether the number of `title`, as its provider gave it, is still its own: what was asked
    /// of it may come after a list that gives its number to another one.
    private func isStill(_ title: IPTVItem) -> Bool { providerIndex?.item(id: title.id).map { $0.name == title.name } ?? true }
    /// What the title shown as `item` is in the list of its provider at this moment; nil where its
    /// number shows another one: a sheet that stays open while the list comes again tells by it
    /// whether its number went to another title meanwhile.
    func titleMark(of item: IPTVItem) -> String? {
        guard let index = providerIndex, let given = index.item(id: item.id),
              given.name == item.name || catalogIndex.item(id: item.id)?.name == item.name else { return nil }
        return (index.versions.key(for: item.id) ?? "") + "\n" + given.name
    }
    /// The name is that of the provider: the one its user gave says nothing
    /// to the list when it comes again.
    private func reserveKey(_ item: IPTVItem) -> TitleReserve.Key { TitleReserve.Key(providerItem(item)) }

    /// The titles of the user, those they are likeliest to look at first.
    private func ownTitles() -> [String] {
        var ids: [String] = [], added = Set<String>()
        func add(_ some: [String]) { for id in some where added.insert(id).inserted { ids.append(id) } }
        // These are titles of the list already.
        for kind in IPTVMediaKind.allCases { add(watchedTitles(kind, history: sessionHistory, limit: AutoShelves.largest).compactMap { $0.item?.id }) }
        add(unfinishedTitles(history: sessionHistory).compactMap { $0.item?.id })
        // The dock may name one by the number of another version, or of a list before.
        for section in dockShelf.sections { add(section.shortcuts.compactMap { $0.sourceID == selectedSourceID ? catalogItem(id: $0.itemID)?.id : nil }) }
        // The lists were brought up to date with this one: a number that is no longer that of
        // the title it was chosen for is another's.
        let versions = catalogIndex.versions
        for list in presets.lists { add(list.itemIDs.filter { id in rememberedKeys[id].map { $0 == versions.key(for: id) } ?? true }.sorted()) }
        for list in autoLists { add(list.itemIDs.sorted()) }
        return ids
    }

    /// Keeps ahead what is missing of the library on screen.
    func prepareReserve() {
        let depth = UserDefaults.standard.string(forKey: ReserveDepth.storageKey).flatMap(ReserveDepth.init(rawValue:)) ?? .defaultValue
        guard depth != .seen, browsingCatalogReady, !projectionPending, let id = selectedSourceID, let source = sources.first(where: { $0.id == id }) else { preparation.begin(nil); return }
        var ask: (@Sendable (IPTVItem) async throws -> IPTVTitleInfo)?, keep: @Sendable (IPTVTitleInfo?, IPTVItem, Date) async -> Bool = { _, _, _ in true }
        if source.kind == .xtream, let secret = try? unlockedSecret(for: id), let server = try? IPTVURL.validated(secret.endpoint) {
            let client = XtreamClient(session: ArtworkLoader.quietSession), seal = Self.reserveSeal(secret), reserve = titleReserve, provider = providerIndex
            ask = { try await client.fetchTitleInfo(server: server, username: secret.username, password: secret.password, item: provider?.item(id: $0.id) ?? $0) }
            keep = { info, item, date in
                let key = TitleReserve.Key(provider?.item(id: item.id) ?? item)
                guard let info else { return await reserve.write([String](), .silence, of: key, secret: seal, at: date) }
                return await reserve.write(info, .info, of: key, secret: seal, at: date)
            }
        }
        var codes: [IPTVMediaKind: Set<String>] = [:]
        for kind in IPTVMediaKind.allCases { codes[kind] = homeSource(kind, language: Self.currentGuideLanguage())?.codes }
        preparation.begin(.init(index: catalogIndex, ids: ownTitles(), codes: codes, depth: depth, pictures: ArtworkLoader.reserve.isOpen,
                                reserve: titleReserve, ask: ask, keep: keep, source: id, provider: providerIndex))
    }
    /// Nothing is kept any more; what is looked at fills it again.
    func emptyReserve() async {
        preparation.begin(nil)
        await titleReserve.removeAll()
        await Task.detached(priority: .userInitiated) { ArtworkLoader.reserve.removeAll(); ArtworkLoader.misses.forget(); FilmCastDirectory.memory.forget() }.value
        await preparation.measure(titleReserve)
    }
    /// What the profile corrects of a title, on it or on another version of the same work: as
    /// the list that it sees.
    private func correction(of item: IPTVItem) -> PersonalMetadataOverride? {
        let overrides = personalProfile.overrides
        guard !overrides.isEmpty else { return nil }
        let versions = providerIndex?.versions
        if let key = versions?.key(for: item.id),
           let shared = overrides.last(where: { (rememberedKeys[$0.id] ?? versions?.key(for: $0.id)) == key }) { return shared }
        return overrides.first { $0.id == item.id }
    }
    private func correctedInfo(_ info: IPTVTitleInfo, for item: IPTVItem) -> IPTVTitleInfo {
        guard let local = correction(of: item) else { return info }
        var shown = info
        if let synopsis = local.synopsis { shown.details.synopsis = synopsis }
        if let tmdb = local.tmdbID { shown.details.tmdbID = tmdb }
        return shown
    }

    /// - Parameter asked: when, for those that the device kept.
    private func keepDetail(_ info: IPTVTitleInfo, for item: IPTVItem, asked: Date? = nil) {
        if let at = detailOrder.firstIndex(of: item.id) { detailOrder.remove(at: at) }
        detailOrder.append(item.id)
        detailCache[item.id] = info
        if let asked, asked < listFetched ?? .distantFuture { olderDetails.insert(item.id) } else { olderDetails.remove(item.id) }
        while detailOrder.count > Self.maximumDetails {
            let first = detailOrder.removeFirst()
            detailCache.removeValue(forKey: first); olderDetails.remove(first)
        }
    }
    private func forgetDetails() {
        cancelDetailRequests()
        detailCache.removeAll(); detailOrder.removeAll(); olderDetails.removeAll(); silentTitles.removeAll()
    }

    /// What has already been asked of a title's source, without asking it.
    func knownInfo(for item: IPTVItem) -> IPTVTitleInfo? { detailCache[item.id].map { correctedInfo($0, for: item) } }
    /// What is known of a title without asking its provider: in memory, else
    /// on the disk.
    func keptInfo(for item: IPTVItem) async -> IPTVTitleInfo? {
        if let known = knownInfo(for: item) { return known }
        guard item.kind == .movie || item.isSeriesCollection, mayOpen(item), let secret = try? unlockedSecret(for: item.sourceID) else { return nil }
        let token = loadID, session = personalSession, title = providerItem(item)
        let key = TitleReserve.Key(title)
        await detailWrites[key]?.value
        guard !Task.isCancelled, token == loadID, session == personalSession,
              let kept = await titleReserve.read(.info, as: IPTVTitleInfo.self, of: key, secret: Self.reserveSeal(secret)),
              !Task.isCancelled, token == loadID, session == personalSession, isStill(title) else { return nil }
        // An old one shows, and is asked for again by the fiche that opens.
        if Date().timeIntervalSince(kept.kept) < TitleReserve.freshness { keepDetail(kept.value, for: item, asked: kept.kept) }
        return correctedInfo(kept.value, for: item)
    }

    /// « Plus de tampon pour la fluidité » (chantier 3, David 7/12) : once the
    /// selection rests, the details its neighbours in the list on screen would
    /// ask are asked in the background — the fiche of a title then opens from
    /// the cache instead of from the provider. ±3 in the order the list shows,
    /// never a channel, never what is already known. Lot P3 (mission 0.9.64) :
    /// on a modest machine ±1, after a longer rest, and never while the
    /// selection moves on — a run through a list stops the warming.
    func warmInfoNeighbors(of item: IPTVItem) {
        infoWarmTask?.cancel()
        guard item.kind != .live else { return }
        let modest = FluxGraphics.device.modest
        let radius = BackgroundWork.warmRadius(modest: modest)
        let slice = catalogResults.slice(group: searchScreen ? nil : group)
        guard let index = slice.index(of: item.id) else { return }
        var wanted: [IPTVItem] = []
        for position in max(0, index - radius)..<min(slice.items.count, index + radius + 1) where position != index {
            let candidate = slice.items[position]
            guard candidate.kind != .live, detailCache[candidate.id] == nil else { continue }
            wanted.append(candidate)
        }
        guard !wanted.isEmpty else { return }
        infoWarmTask = Task(priority: .utility) { [weak self] in
            guard let self else { return }
            let extra = BackgroundWork.warmRest(modest: modest)
            if extra > .zero { try? await Task.sleep(for: extra) }
            guard !Task.isCancelled else { return }
            for candidate in wanted {
                guard !Task.isCancelled, self.browseItemID == item.id else { return }
                _ = await self.info(for: candidate, episodes: false)
            }
        }
    }

    func revealEpisodeDetails(for seriesID: String) {
        revealedSeries.insert(seriesID)
        spoilerRevision = UUID()
    }
    private func maskedEpisode(_ episode: IPTVItem) -> IPTVItem {
        let label = personalText("Épisode ", "Episode ") + (episode.episodeNumber.map(String.init) ?? "—")
        return IPTVItem(id: episode.id, sourceID: episode.sourceID, name: label, group: episode.group, logoURL: nil,
                        kind: episode.kind, directURL: episode.directURL, xtreamStreamID: episode.xtreamStreamID,
                        fileExtension: episode.fileExtension, details: IPTVDetails(duration: episode.details.duration),
                        seasonNumber: episode.seasonNumber, episodeNumber: episode.episodeNumber)
    }
    func presentedSeasons(_ seasons: [IPTVSeason], of series: IPTVItem) -> [IPTVSeason] {
        let profile = personalProfile
        guard profile.preferences.hideSpoilers || profile.isChild || !profile.hiddenIDs.isEmpty else { return seasons }
        return seasons.map { season in
            let episodes = season.episodes.compactMap { episode -> IPTVItem? in
                guard profile.allows(episode, seriesID: series.id) else { return nil }
                if profile.preferences.hideSpoilers, !revealedSeries.contains(series.id), sessionHistory.entries[episode.id]?.completed != true {
                    return maskedEpisode(episode)
                }
                return episode
            }
            let mask = profile.preferences.hideSpoilers && !revealedSeries.contains(series.id)
                && episodes.contains { sessionHistory.entries[$0.id]?.completed != true }
            return IPTVSeason(number: season.number, episodes: episodes, name: mask ? nil : season.name, overview: mask ? nil : season.overview,
                              coverURL: mask ? nil : season.coverURL, technical: season.technical)
        }
    }

    /// - Parameter observing: whether a series that is followed is told of its episodes.
    /// - Parameter renewed: the episodes that the device kept are shown at once, whatever their
    ///   age, and their provider is asked behind: told when it gives others.
    func seasons(for series: IPTVItem, force: Bool = false, observing: Bool = true,
                 renewed: (@MainActor ([IPTVSeason]) -> Void)? = nil) async throws -> [IPTVSeason] {
        try await askSeasons(for: series, force: force, observing: observing, renewed: renewed).seasons
    }
    /// `heard`: whether they are what its provider says, and not those known, kept for want of an answer.
    private func askSeasons(for series: IPTVItem, force: Bool, observing: Bool,
                            renewed: (@MainActor ([IPTVSeason]) -> Void)?) async throws -> (seasons: [IPTVSeason], heard: Bool) {
        guard mayOpen(series), series.isSeriesCollection else { throw IPTVError.invalidResponse }
        let heardBefore = heardSeasons[series.id]
        let cached = force ? nil : seriesCache[series.id]
        if let cached, let until = seriesUntil[series.id], (0...TitleReserve.seasonsFreshness).contains(until.timeIntervalSinceNow) {
            // Those known, kept for want of an answer a moment ago, are not what its provider says.
            let heard = !unheardSeasons.contains(series.id)
            if heard, let followed = personalProfile.followedSeries.first(where: { $0.id == series.id }), !followed.initialized { keepSeasons(cached, for: series.id, until: until) }
            return (presentedSeasons(cached, of: series), heard)
        }
        let secret = try unlockedSecret(for: series.sourceID)
        let server = try IPTVURL.validated(secret.endpoint)
        let token = loadID
        // They came with its details while it was selected.
        if !force, let ahead = seasonsAhead, ahead.id == series.id, Date().timeIntervalSince(ahead.asked) < TitleReserve.seasonsFreshness {
            seasonsAhead = nil
            keepSeasons(ahead.seasons, for: series.id, until: ahead.asked.addingTimeInterval(TitleReserve.seasonsFreshness), observing: observing)
            return (presentedSeasons(ahead.seasons, of: series), true)
        }
        let title = providerItem(series), key = TitleReserve.Key(title), seal = Self.reserveSeal(secret), reserve = titleReserve
        // Opened again the same evening, a series shows its episodes at once;
        // the next day its provider is asked for those that came.
        let kept = force ? nil : await reserve.read(.seasons, as: [IPTVSeason].self, of: key, secret: seal)
        try Task.checkCancellation()
        guard token == loadID else { throw CancellationError() }
        // The list came again meanwhile, and gives its number to another one.
        guard isStill(title) else { throw IPTVError.invalidResponse }
        let asked = Date(), later = asked.addingTimeInterval(TitleReserve.seasonsFreshness)
        // Until something better comes, they are asked again before long.
        var seasons: [IPTVSeason], until = asked.addingTimeInterval(Self.seasonsRetry), observed = observing, heard = true
        if let kept, (0..<TitleReserve.seasonsFreshness).contains(asked.timeIntervalSince(kept.kept)) {
            seasons = kept.value
            until = kept.kept.addingTimeInterval(TitleReserve.seasonsFreshness)
        } else if let known = kept?.value ?? cached, let renewed, !seenToItsEnd(known) {
            seasons = known
            // Only what the provider says now tells which episodes are new.
            observed = false; heard = false
            Task { [weak self] in
                guard let given = try? await XtreamClient().fetchSeasons(server: server, username: secret.username, password: secret.password, series: title),
                      !given.isEmpty, let self, token == self.loadID, self.isStill(title) else { return }
                Task.detached(priority: .utility) { await reserve.write(given, .seasons, of: key, secret: seal, at: asked) }
                guard self.mayOpen(series) else { return }
                self.keepSeasons(given, for: series.id, until: later, observing: observing)
                if given != known { renewed(self.presentedSeasons(given, of: series)) }
            }
        } else {
            do {
                let given = try await XtreamClient().fetchSeasons(server: server, username: secret.username,
                                                                  password: secret.password, series: title)
                try Task.checkCancellation()
                guard token == loadID else { throw CancellationError() }
                var known = kept?.value ?? seriesCache[series.id]
                // Asked anew, it did not read what the device kept: nothing given does not go before it.
                if given.isEmpty, known == nil, force { known = await reserve.read(.seasons, as: [IPTVSeason].self, of: key, secret: seal)?.value }
                if given.isEmpty, let known, !known.isEmpty {
                    // No episode at all where there were some is no answer.
                    seasons = known; observed = false; heard = false
                } else {
                    seasons = given; until = later
                    if !given.isEmpty, isStill(title) { Task.detached(priority: .utility) { await reserve.write(given, .seasons, of: key, secret: seal, at: asked) } }
                }
            } catch {
                try Task.checkCancellation()
                // A provider that does not answer leaves the episodes known.
                guard let known = kept?.value ?? cached else { throw error }
                seasons = known; observed = false; heard = false
            }
        }
        try Task.checkCancellation()
        guard token == loadID else { throw CancellationError() }
        guard isStill(title) else { throw IPTVError.invalidResponse }
        if !heard, heardSeasons[series.id] != heardBefore {
            // Its provider answered another request meanwhile: what it said stays, not those known before…
            if let current = seriesCache[series.id], !unheardSeasons.contains(series.id) { return (presentedSeasons(current, of: series), true) }
            // …and they went since, for others: those known are shown, and not kept.
            return (presentedSeasons(seasons, of: series), false)
        }
        keepSeasons(seasons, for: series.id, until: until, observing: observed, heard: heard)
        return (presentedSeasons(seasons, of: series), heard)
    }
    /// The seasons of a series as they are known, without asking anything.
    func knownSeasons(of series: IPTVItem) -> [IPTVSeason] { seriesCache[series.id].map { presentedSeasons($0, of: series) } ?? [] }
    /// Whoever saw the last episode comes back for the next one: its provider knows it, the
    /// device does not.
    private func seenToItsEnd(_ seasons: [IPTVSeason]) -> Bool {
        guard let last = seasons.last(where: { $0.number != 0 && !$0.episodes.isEmpty })?.episodes.last ?? seasons.last?.episodes.last else { return true }
        return sessionHistory.entries[last.id]?.completed == true
    }

    /// The seasons of the last 24 series opened stay at hand.
    /// `heard`: whether they are what its provider said, and not those known, kept for want of an answer.
    private func keepSeasons(_ seasons: [IPTVSeason], for id: String, until: Date, observing: Bool = true, heard: Bool = true) {
        if heard { unheardSeasons.remove(id); hearingTurn &+= 1; heardSeasons[id] = hearingTurn } else { unheardSeasons.insert(id) }
        seriesUntil[id] = until
        if let old = seriesCache[id] { for season in old { for episode in season.episodes { episodeParents.removeValue(forKey: episode.id) } } }
        for season in seasons { for episode in season.episodes { episodeParents[episode.id] = id } }
        if observing, !seasons.isEmpty { observeEpisodes([id: seasons.flatMap { $0.episodes.map(\.id) }]) }
        if seriesCache[id] == nil { seriesOrder.append(id) }
        seriesCache[id] = seasons
        if seriesOrder.count > 24 { dropSeasons(of: seriesOrder[0]) }
    }
    private func dropSeasons(of id: String) {
        seriesOrder.removeAll { $0 == id }
        // When its provider was heard stays: a request still on its way may come back after.
        seriesUntil.removeValue(forKey: id); unheardSeasons.remove(id)
        guard let seasons = seriesCache.removeValue(forKey: id) else { return }
        for season in seasons { for episode in season.episodes { episodeParents.removeValue(forKey: episode.id) } }
    }
    /// A provider gives the number of a series to another one: the episodes of the former go
    /// with it. Those of the others stay at hand.
    private func forgetRenamed(in index: CatalogIndex) {
        guard let before = providerIndex else { return }
        func renamed(_ id: String) -> Bool { before.item(id: id)?.name != index.item(id: id)?.name }
        for id in seriesOrder where renamed(id) { dropSeasons(of: id) }
        if let ahead = seasonsAhead, renamed(ahead.id) { seasonsAhead = nil }
        // The guide knows the channels by the names that show: one that its user renamed shows the
        // same for another channel. What it had is read again from the device.
        if personalProfile.overrides.contains(where: { renamed($0.id) }) { _channelGuide?.clear() }
    }

    /// Tells the series that are followed which episodes they have. The same
    /// ones as last time: nothing is written, nor drawn again.
    private func observeEpisodes(_ found: [String: [String]]) {
        let news = found.filter { id, episodes in personalProfile.followedSeries.contains { $0.id == id && $0.differs(from: episodes) } }
        guard !news.isEmpty else { return }
        try? editProfile { profile in
            for place in profile.followedSeries.indices {
                if let episodes = news[profile.followedSeries[place].id] { profile.followedSeries[place].observe(episodes, successful: true) }
            }
        }
    }

    private func forgetSeasons() {
        seasonsAhead = nil
        episodeParents.removeAll()
        seriesCache.removeAll(); unheardSeasons.removeAll(); heardSeasons.removeAll()
        seriesUntil.removeAll()
        seriesOrder.removeAll()
    }

    func isFavorite(_ item: IPTVItem, in id: String? = nil) -> Bool {
        // A star describes the title everywhere, not only in the list
        // currently selected in the sidebar. An explicit list still asks
        // about that one membership, for controls that edit just it.
        if let id { return presets.list(id: id)?.itemIDs.contains(catalogIndex.versions.representativeID(for: item.id)) == true }
        let title = catalogIndex.versions.representative(for: item.id) ?? item
        if presets.lists.contains(where: { $0.kind == title.kind && $0.itemIDs.contains(title.id) }) { return true }
        if dockFavoriteIDs == nil {
            var ids = Set<String>()
            for section in dockShelf.sections { ids.formUnion(section.shortcuts.lazy.map(\.id)) }
            dockFavoriteIDs = ids
        }
        return dockFavoriteIDs?.contains(title.id) == true
    }

    func favoriteContents(_ preset: FavoritePreset) -> Set<String> {
        guard preset.isDefault else { return preset.itemIDs }
        var titles = preset.itemIDs
        for section in dockShelf.sections {
            for shortcut in section.shortcuts where shortcut.sourceID == selectedSourceID && shortcut.kind == preset.kind {
                titles.insert(shortcut.itemID)
            }
        }
        return titles
    }

    func favoriteMembership(of item: IPTVItem) -> FavoriteMembership {
        FavoriteMembership(item: catalogIndex.versions.representative(for: item.id) ?? item, presets: presets, dock: dockShelf)
    }

    func toggleFavorite(_ item: IPTVItem, in id: String? = nil) {
        rememberIdentity(of: item)
        if presets.toggle(catalogIndex.versions.representative(for: item.id) ?? item, in: id ?? activeFavoriteID) { persistPresets() }
    }

    func assignFavorites(_ item: IPTVItem, to selectedIDs: Set<String>, creating name: String? = nil) -> Bool {
        rememberIdentity(of: item)
        guard presets.assign(catalogIndex.versions.representative(for: item.id) ?? item, to: selectedIDs, creating: name) else { return false }
        return persistPresets()
    }

    func createPreset(name: String, kind: IPTVMediaKind, initialItem: IPTVItem? = nil) -> Bool {
        guard let id = presets.create(name: name, kind: kind) else { return false }
        if let initialItem { _ = presets.toggle(initialItem, in: id) }
        guard persistPresets() else { return false }
        selectedPresetIDs[kind] = id
        return true
    }

    func renamePreset(_ preset: FavoritePreset, name: String) -> Bool {
        guard presets.rename(id: preset.id, name: name) else { return false }
        return persistPresets()
    }

    func deletePreset(_ preset: FavoritePreset) {
        guard presets.delete(id: preset.id) else { return }
        guard persistPresets() else { return }
        if selectedPresetIDs[preset.kind] == preset.id { selectedPresetIDs.removeValue(forKey: preset.kind) }
        // Its folder leaves the dock with it.
        if dockShelf.retainStacks(Set(presets.lists.map(\.id))) { persistDock() }
    }

    // MARK: Dock

    /// The sections of the dock that keep this shortcut, and a new one to
    /// create for it: the whole choice, or nothing.
    func assignDock(_ shortcut: DockShortcut, to sectionIDs: Set<String>, creating name: String? = nil,
                    folded: Bool = false, in parentID: String? = nil) -> Bool {
        guard dockShelf.assign(shortcut, to: sectionIDs, creating: name, folded: folded, in: parentID) else { return false }
        if let item = catalogIndex.item(id: shortcut.itemID) { rememberIdentity(of: item) }
        return persistDock()
    }

    /// An empty section of the bar, or with `folded` a folder: in the bar,
    /// or in another folder.
    @discardableResult func createDockSection(name: String, folded: Bool, in parentID: String? = nil) -> String? {
        guard let id = dockShelf.createSection(name: name, folded: folded, in: parentID) else { return nil }
        return persistDock() ? id : nil
    }

    /// One folder of the bar, or its shortcuts in the bar again.
    @discardableResult func setDockFolded(_ id: String, _ folded: Bool) -> Bool {
        guard dockShelf.setFolded(id, folded) else { return false }
        return persistDock()
    }

    /// A folder into another, or back into the bar.
    @discardableResult func moveDockSection(_ id: String, into parentID: String?) -> Bool {
        guard dockShelf.moveSection(id, into: parentID) else { return false }
        return persistDock()
    }

    /// The icon of a folder; nil shows the pictures of what it holds.
    func setDockSymbol(_ id: String, _ symbol: String?) {
        if dockShelf.setSymbol(id, symbol) { persistDock() }
    }

    func removeDockShortcut(_ id: String) {
        guard dockShelf.contains(id) else { return }
        dockShelf.remove(shortcutID: id)
        persistDock()
    }

    func moveDockShortcut(_ id: String, in sectionID: String, to index: Int) {
        if dockShelf.move(shortcutID: id, in: sectionID, to: index) { persistDock() }
    }

    func renameDockSection(_ id: String, name: String) -> Bool {
        guard dockShelf.renameSection(id: id, name: name) else { return false }
        return persistDock()
    }

    func deleteDockSection(_ id: String) {
        if dockShelf.deleteSection(id: id) { persistDock() }
    }

    /// Shows or hides a list of favourites as a folder of the dock.
    func setDockStack(_ listID: String, shown: Bool) {
        if let shelf = AutoShelf(listID: listID) {
            var next = autoShelves
            next.put(shelf, shown ? .dock : .lists)
            setAutoShelves(next)
            return
        }
        guard dockShelf.showsStack(listID) != shown, !shown || presets.list(id: listID) != nil else { return }
        dockShelf.setStack(listID, shown: shown)
        persistDock()
    }

    /// What has just been opened comes first among the recents.
    func visitDock(_ shortcut: DockShortcut) {
        guard dockShelf.recents.first != shortcut else { return }
        dockShelf.visit(shortcut)
        persistDock()
        rebuildAutoLists()
    }

    func removeDockShortcut(_ id: String, from sectionID: String) {
        if dockShelf.remove(shortcutID: id, from: sectionID) { persistDock() }
    }

    func forgetDockRecent(_ id: String) {
        guard dockShelf.recents.contains(where: { $0.id == id }) else { return }
        dockShelf.forget(recentID: id)
        persistDock()
        rebuildAutoLists()
    }

    @discardableResult private func persistDock() -> Bool {
        guard let bytes = try? JSONEncoder().encode(dockShelf), savePreference(bytes, key: DockShelf.storageKey) else {
            dockShelf = browsingDefaults?.data(forKey: DockShelf.storageKey).flatMap { try? JSONDecoder().decode(DockShelf.self, from: $0) } ?? DockShelf()
            return false
        }
        // The favourites may be showing what a section keeps.
        if let shown = favoriteDockSectionID {
            if dockShelf.section(id: shown) == nil { favoriteDockSectionID = nil } else { updateResults() }
        } else if selectedPreset?.isDefault == true { updateResults() }
        return true
    }

    /// Titles of the catalogue that the section of the dock shown among the
    /// favourites keeps, at any depth and of every kind, for the source in
    /// use: a season and an episode stand for their series. The kind on
    /// screen narrows what is shown, never what the folder keeps (David, 6/12).
    private var dockMembership: Set<String>? {
        guard let id = favoriteDockSectionID, dockShelf.section(id: id) != nil else { return nil }
        return Set(dockShelf.titles(under: id, sourceID: selectedSourceID).map(\.itemID))
    }

    @discardableResult private func persistPresets() -> Bool {
        guard let bytes = try? JSONEncoder().encode(presets), savePreference(bytes, key: presetsKey) else {
            presets = browsingDefaults?.data(forKey: presetsKey).flatMap { try? JSONDecoder().decode(FavoritePresets.self, from: $0) }
                ?? FavoritePresets(legacyIDs: Set(browsingDefaults?.stringArray(forKey: favoritesKey) ?? []))
            return false
        }
        return true
    }

    func removeSource(_ source: IPTVSource) {
        guard !personalProfile.isChild, personalStoreError == nil else { return }
        guideEndpoints.removeValue(forKey: source.id)
        if guideRequestedFor == source.id { guideRequestedFor = nil }
        if selectedSourceID == source.id { resetGuide() }
        guideWrites.removeValue(forKey: source.id)?.cancel()
        Task { [guideStore] in await guideStore.remove(source.id) }
        discardCatalog(source.id)
        Task { [titleReserve] in await titleReserve.remove(source: source.id) }
        storeActiveBrowsingState()
        browsingPreferences.removeSource(source.id)
        browsingDirty = true
        if selectedSourceID == source.id { browsingContext = nil }
        if listBefore?.sourceID == source.id { listBefore = nil }
        if synchronization?.sourceID == source.id, synchronization?.id == stopAdding?.token { cancelLoading() }
        if selectedSourceID == source.id { // invalidate this source’s in-flight refresh
            loadID = UUID()
            cancelSourceWork()
            loadMessage = nil
            synchronization = nil
        }
        sessionCredentials.remove(for: source.id)
        IPTVSecretStore.delete(source)
        if source.kind == .m3uFile { LocalPlaylistFiles.remove(for: source.id) }
        sources.removeAll(where: { $0.id == source.id })
        var choices = versionChoices
        choices.removeSource(source.id)
        if choices != versionChoices { _ = saveVersions(choices) }
        presets.removeSource(source.id)
        persistPresets()
        if dockShelf.removeSource(source.id) { persistDock() }
        persistSources()
        if selectedSourceID == source.id {
            forgetSeasons()
            restoringBrowsing = true
            selectedSourceID = nil
            selectedPresetIDs = [:]
            applyBrowsingState(CatalogBrowsingState())
            credentialIssue = nil
            selectedItemID = nil
            clearCatalog()
            listFetched = nil
            restoringBrowsing = false
            browsingRevision = UUID()
            isLoading = false
            if let first = sources.first { scheduleSelection(first.id) }
        }
        writeBrowsingPreferences()
    }

    /// Asked for by the user: the pictures that its list lacked may have come.
    func reloadSelected() {
        Task.detached(priority: .utility) { ArtworkLoader.misses.forget() }
        if let id = selectedSourceID { scheduleSelection(id, refresh: true) }
    }

    static func safeSourceError(_ error: Error) -> String {
        if let error = error as? IPTVError { return error.localizedDescription }
        if let error = error as? KeychainError { return error.localizedDescription }
        if let error = error as? PrivateCredentialStoreError { return error.localizedDescription }
        if let network = error as? URLError {
            switch network.code {
            case .timedOut: return "Le serveur ne répond pas. Vérifiez l’adresse, le port et votre connexion."
            case .cannotFindHost, .cannotConnectToHost, .dnsLookupFailed: return "Serveur inaccessible. Vérifiez l’adresse et le port."
            case .notConnectedToInternet, .networkConnectionLost: return "Connexion réseau indisponible. Réessayez."
            case .secureConnectionFailed, .serverCertificateUntrusted, .serverCertificateHasBadDate, .serverCertificateHasUnknownRoot:
                return "Connexion HTTPS impossible. Vérifiez le certificat et le protocole indiqué par le fournisseur."
            default: return "Erreur réseau. Vérifiez le serveur et réessayez."
            }
        }
        return "Impossible de charger la source. Vérifiez les informations saisies et réessayez."
    }

    // Check the final record before changing credentials, including the counts added at installation.
    private func checkSourceRoom(_ source: IPTVSource, loaded: IndexedLoad? = nil) throws {
        #if os(tvOS)
        guard let defaults = sourceDefaults else { return }
        var record = source
        if let loaded {
            record.recordCounts(loaded.index.totals(excluding: loaded.unavailable))
            record.subscription = loaded.subscription
        }
        var draft = sources.filter { $0.id != source.id }
        draft.append(record)
        guard LibraryPreferences.fits(try JSONEncoder().encode(draft), key: sourcesKey, in: defaults) else {
            throw PersonalLibraryError.invalid("Écriture du profil impossible.")
        }
        #endif
    }

    private func persistSources() {
        guard sourceReadError == nil, let defaults = sourceDefaults else { return }
        guard let bytes = try? JSONEncoder().encode(sources), LibraryPreferences.store(bytes, key: sourcesKey, in: defaults) else {
            alertMessage = "Écriture du profil impossible."
            return
        }
    }

    private func displayName(_ suggested: String, fallback: String) -> String {
        let trimmed = suggested.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? fallback : trimmed
    }
}

extension IPTVLibrary {
    /// Whether this source fetches programmes channel-by-channel on demand
    /// (Xtream without a user-supplied XMLTV URL) instead of a whole XMLTV file.
    func usesOnDemandGuide(for source: IPTVSource) -> Bool {
        source.kind == .xtream && source.hasManualGuide != true
    }

    private func isOnDemandSource(_ id: UUID) -> Bool {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureGuideSource == id { return false }
        if fixtureOnDemandSource == id { return true }
        #endif
        guard let source = sources.first(where: { $0.id == id }) else { return false }
        return usesOnDemandGuide(for: source)
    }

    /// True when the active source uses per-channel on-demand programme fetching.
    var isGuideOnDemand: Bool {
        selectedSourceID.map(isOnDemandSource) ?? false
    }

    private var channelGuide: OnDemandChannelGuide {
        if let existing = _channelGuide { return existing }
        let created = makeChannelGuide()
        _channelGuide = created
        return created
    }

    private static func currentGuideLanguage() -> String {
        InterfaceLanguage.current
    }

    private func makeChannelGuide() -> OnDemandChannelGuide {
        let guide = OnDemandChannelGuide(policy: Self.channelGuidePolicy, kept: { [weak self] item in
            await self?.keptProgrammes(of: item)
        }) { [weak self] item in
            guard let self else { throw CancellationError() }
            return try await self.fetchProgrammes(of: item)
        }
        guide.onChange = { [weak self] scheduleChanged, isLoading in
            guard let self else { return }
            if scheduleChanged { self.publishChannelProgrammes() }
            if let id = self.selectedSourceID, self.isOnDemandSource(id) {
                let status: EPGGuideStatus = isLoading ? .loading : .ready
                if self.guideStatus != status { self.guideStatus = status }
            }
        }
        guide.setEnabled(true)
        let language = Self.currentGuideLanguage()
        guide.setLanguage(language)
        if guideLanguage == nil { guideLanguage = language }
        watchGuideLanguage()
        return guide
    }

    private func watchGuideLanguage() {
        guard guideLanguageWatcher == nil else { return }
        guideLanguageWatcher = NotificationCenter.default.publisher(for: InterfaceLanguage.changed)
            .receive(on: DispatchQueue.main)
            .sink { [weak self] _ in
                guard let self, let id = self.selectedSourceID else { return }
                if self.isOnDemandSource(id) {
                    self.syncGuideLanguageIfNeeded()
                } else if self.guideRequestedFor == id, let language = self.guideLanguage, language != Self.currentGuideLanguage() {
                    Task { [weak self] in
                        guard let self, self.selectedSourceID == id, self.guideRequestedFor == id else { return }
                        await self.loadGuide()
                    }
                }
            }
    }

    private static let channelGuidePolicy = OnDemandChannelGuide.Policy()

    /// The programmes of a channel as the device kept them: each launch asked
    /// again for those of every channel that it shows.
    private func keptProgrammes(of item: IPTVItem) async -> OnDemandChannelGuide.Kept? {
        #if FLUX_CATALOG_UI_TESTING
        if fixtureChannelGuideFetch != nil { return nil }
        #endif
        guard item.kind == .live, let streamID = item.xtreamStreamID, !streamID.isEmpty, let secret = try? unlockedSecret(for: item.sourceID),
              let kept = await titleReserve.read(.programmes, as: KeptProgrammes.self, of: reserveKey(item), secret: Self.reserveSeal(secret)),
              kept.value.channel == item.epgChannelID ?? streamID, kept.value.timeZone == item.catchup?.timeZoneID else { return nil }
        return .init(kept.value.programmes, asked: kept.kept)
    }
    private func fetchProgrammes(of item: IPTVItem) async throws -> [EPGProgramme] {
        guard item.kind == .live else { return [] }
        #if FLUX_CATALOG_UI_TESTING
        if let fixtureFetch = fixtureChannelGuideFetch { return try await fixtureFetch(item) }
        #endif
        guard let streamID = item.xtreamStreamID, !streamID.isEmpty else { return [] }
        let secret = try unlockedSecret(for: item.sourceID)
        let channelID = item.epgChannelID ?? streamID, timeZoneID = item.catchup?.timeZoneID
        let key = reserveKey(item), seal = Self.reserveSeal(secret), reserve = titleReserve, asked = Date()
        let programmes = try await XtreamClient().fetchChannelProgrammes(
            server: IPTVURL.validated(secret.endpoint), username: secret.username, password: secret.password,
            streamID: streamID, channelID: channelID, timeZoneID: timeZoneID
        )
        let kept = KeptProgrammes(channel: channelID, timeZone: timeZoneID, programmes: programmes)
        Task.detached(priority: .background) { await reserve.write(kept, .programmes, of: key, secret: seal, at: asked) }
        return programmes
    }
    /// Their hours were read in the time zone that the source gave: they are
    /// wrong once it gives another one.
    private struct KeptProgrammes: Codable, Sendable { let channel: String; let timeZone: String?; let programmes: [EPGProgramme] }

    /// « Actualiser »: what the device had of the programmes answers no more.
    private func renewProgrammes(of id: UUID) {
        guard isOnDemandSource(id) else { return }
        let reserve = titleReserve
        Task { [weak self] in
            await reserve.forget(.programmes, of: id)
            guard let self, self.selectedSourceID == id, let guide = self._channelGuide else { return }
            guide.clear()
            if !self.wantedGuideChannels.isEmpty { guide.want(self.wantedGuideChannels) }
            self.updateOnDemandGuideStatus()
        }
    }

    /// Channels answer one by one, often close together: the first shows at
    /// once, those of the next tenth of a second show together.
    private func publishChannelProgrammes() {
        guard guideRevisionPause == nil else { guideRevisionWaiting = true; return }
        guideRevision &+= 1
        guideRevisionPause = Task { @MainActor [weak self] in
            do { try await Task.sleep(nanoseconds: 100_000_000) } catch { return }
            guard !Task.isCancelled, let self else { return }
            self.guideRevisionPause = nil
            guard self.guideRevisionWaiting else { return }
            self.guideRevisionWaiting = false
            self.publishChannelProgrammes()
        }
    }

    private func updateOnDemandGuideStatus() {
        guard let id = selectedSourceID, isOnDemandSource(id) else { return }
        let status: EPGGuideStatus = (_channelGuide?.hasInFlight == true) ? .loading : .ready
        if guideStatus != status { guideStatus = status }
    }

    private func syncGuideLanguageIfNeeded() {
        guard let id = selectedSourceID, isOnDemandSource(id) else { return }
        let language = Self.currentGuideLanguage()
        guard guideLanguage != language else { return }
        let hadPrevious = guideLanguage != nil
        guideLanguage = language
        guard hadPrevious else { return }
        _channelGuide?.setLanguage(language)
        if !wantedGuideChannels.isEmpty {
            channelGuide.want(wantedGuideChannels)
            updateOnDemandGuideStatus()
        }
    }

    /// Declares the live channels currently visible (or focused / playing) on
    /// screen. For on-demand sources, fetches only missing or stale channels
    /// (at most 3 at once, newest wish first, cancelling wishes that left the
    /// screen). Whole-XMLTV sources ignore this call.
    /// - Returns: what `endProgrammes` takes when the screen that asks goes.
    @discardableResult func wantProgrammes(for channels: [IPTVItem]) -> Int {
        programmesAsked &+= 1
        askProgrammes(for: channels)
        return programmesAsked
    }
    /// The screen that asked for them is gone, and no other one asked since.
    func endProgrammes(_ asked: Int) { if asked == programmesAsked { wantProgrammes(for: []) } }
    /// The channels on screen as the list that came names them: one that has
    /// another name, another guide or other hours was still asked for as it was.
    private func renewWantedChannels() {
        guard !wantedGuideChannels.isEmpty else { return }
        askProgrammes(for: wantedGuideChannels.compactMap { catalogIndex.item(id: $0.id) })
    }
    private func askProgrammes(for channels: [IPTVItem]) {
        guard let id = selectedSourceID else { return }
        var filtered: [IPTVItem] = []
        let limit = _channelGuide?.policy.maxWishedChannels ?? 64
        var seen = Set<String>()
        for item in channels {
            if filtered.count == limit { break }
            guard item.kind == .live, item.sourceID == id,
                  seen.insert(item.id).inserted else { continue }
            filtered.append(item)
        }
        wantedGuideChannels = filtered
        syncGuideLanguageIfNeeded()
        guard isOnDemandSource(id) else { return }
        channelGuide.setEnabled(true)
        if synchronization?.sourceID == id, !listLoading.value.listInstalled {
            return
        }
        channelGuide.want(filtered)
        updateOnDemandGuideStatus()
    }

    /// « Plus de tampon pour la fluidité » (chantier 3, David 7/12) : après
    /// l'installation d'une liste, le guide des chaînes les plus ouvertes est
    /// redemandé en tâche basse priorité — les Favoris, ce que l'accueil
    /// propose de reprendre, et les 2 premières rangées de la télévision. Au
    /// plus ~200 chaînes, au plus 4 requêtes à la fois (politique du guide),
    /// et il s'arrête dès qu'une vidéo démarre. La liste à l'écran n'attend
    /// jamais rien d'eux.
    private func warmGuides() {
        #if FLUX_CATALOG_UI_TESTING
        // Le banc compte ce que ses fixtures demandent : le réchauffement du
        // guide, couvert par les tests du cœur, reste hors de lui (chantier 3).
        return
        #else
        guard let id = selectedSourceID, isOnDemandSource(id), let guide = _channelGuide else { return }
        var wanted: [IPTVItem] = []
        var seen = Set<String>()
        func add(_ item: IPTVItem?) {
            guard let item, item.kind == .live, item.sourceID == id, seen.insert(item.id).inserted else { return }
            wanted.append(item)
        }
        // Les Favoris de chaînes…
        favorites: for preset in presets.lists where preset.kind == .live {
            for key in preset.itemIDs {
                if wanted.count == 200 { break favorites }
                add(catalogIndex.item(id: key))
            }
        }
        // …ce que l'accueil propose de reprendre : les dernières chaînes vues…
        if wanted.count < 200 {
            for entry in sessionHistory.entries.values.sorted(by: { $0.updated > $1.updated }).prefix(64) {
                if wanted.count == 200 { break }
                add(catalogIndex.item(id: entry.id))
            }
        }
        // …et les 2 premières rangées de la télévision, dans l'ordre où la
        // liste les montre (une rangée tient une dizaine de vignettes).
        for item in catalogIndex.unfiltered(.live).all.items.prefix(24) {
            if wanted.count == 200 { break }
            add(item)
        }
        guard !wanted.isEmpty else { return }
        guideWarmTask?.cancel()
        guideWarmTask = Task(priority: .utility) { [guide] in
            // Les demandes partent de cette tâche et héritent de sa priorité
            // basse ; une demande de l'écran passe toujours devant (guide).
            guard !Task.isCancelled else { return }
            guide.warm(wanted)
        }
        #endif
    }

    /// « arrêt si l'utilisateur lance une lecture » (chantier 3, David 7/12) :
    /// une vidéo qui démarre lâche le réchauffement du guide et celui des
    /// fiches voisines.
    func cancelGuideWarmUp() {
        guideWarmTask?.cancel()
        guideWarmTask = nil
        infoWarmTask?.cancel()
        infoWarmTask = nil
        _channelGuide?.cancelWarm()
    }

    /// True while programmes for `item` are currently queued or being fetched.
    func isLoadingProgrammes(for item: IPTVItem) -> Bool {
        guard let id = selectedSourceID, item.sourceID == id else { return false }
        if isOnDemandSource(id) { return _channelGuide?.isLoading(item) ?? false }
        return guideStatus == .loading
    }
    /// What stands for the programmes of a channel that has none to show: the
    /// provider gives none, or its answer did not come.
    func programmesMissing(for item: IPTVItem) -> String {
        if isLoadingProgrammes(for: item), isGuideOnDemand { return "Chargement…" }
        guard item.sourceID == selectedSourceID, _channelGuide?.failed(item) == true else { return "Programme non communiqué" }
        return "Guide indisponible pour cette chaîne."
    }

    func programmes(for item: IPTVItem, from date: Date = Date(), before end: Date? = nil, limit: Int = 24) -> [EPGProgramme] {
        guard let id = selectedSourceID, mayOpen(item) else { return [] }
        if isOnDemandSource(id) {
            return _channelGuide?.programmes(for: item, from: date, before: end, limit: limit) ?? []
        }
        // XMLTV falls back to the provider's channel name when no ID was supplied.
        return guideIndex.programmes(for: providerItem(item), from: date, before: end, limit: limit)
    }

    func currentProgramme(for item: IPTVItem, at date: Date = Date()) -> EPGProgramme? {
        guard let id = selectedSourceID, mayOpen(item) else { return nil }
        if isOnDemandSource(id) {
            return _channelGuide?.currentProgramme(for: item, at: date)
        }
        return guideIndex.currentProgramme(for: providerItem(item), at: date)
    }

    private func manualGuide(_ raw: String?, keeping source: IPTVSource? = nil, interactive: Bool = false) throws -> String? {
        if raw == nil, let source, source.hasManualGuide == true {
            return try xtreamSecret(for: source, interactive: interactive).guideAddress
        }
        let address = raw?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return address.isEmpty ? nil : try IPTVURL.validated(address).absoluteString
    }

    func updateFileGuide(_ source: IPTVSource, name: String, guideAddress: String?) async throws {
        guard !personalProfile.isChild, personalStoreError == nil else { throw PersonalLibraryError.invalid("Accès protégé.") }
        guard source.kind == .m3uFile else { throw IPTVError.invalidPlaylist }
        let session = personalSession
        let manual = try manualGuide(guideAddress)
        let endpoint: URL?
        if let manual { endpoint = try IPTVURL.validated(manual) }
        else {
            endpoint = try await Task.detached {
                let reader = try FileHandle(forReadingFrom: LocalPlaylistFiles.destination(for: source.id))
                defer { try? reader.close() }
                return M3UParser.guideURL(in: Self.playlistText(try reader.read(upToCount: 65536) ?? Data()))
            }.value
        }
        try Task.checkCancellation()
        guard personalSession == session, !personalProfile.isChild, personalStoreError == nil else { throw CancellationError() }
        guard let i = sources.firstIndex(where: { $0.id == source.id && $0.kind == .m3uFile }) else {
            throw IPTVError.missingCredentials
        }
        let previous = sources[i]
        var updated = previous
        updated.name = displayName(name, fallback: previous.name)
        updated.hasManualGuide = manual != nil
        try checkSourceRoom(updated)
        if manual != nil || previous.hasManualGuide == true {
            let secret = IPTVSecret(endpoint: "", username: "", password: "", liveExtension: "", guideAddress: manual)
            try IPTVSecretStore.save(secret, source: previous, interactive: true)
            if manual != nil { sessionCredentials.store(secret, for: source.id) }
            else { sessionCredentials.remove(for: source.id); IPTVSecretStore.delete(previous) }
        }
        sources[i] = updated
        persistSources()
        configureGuide(endpoint, for: source.id)
        if selectedSourceID == source.id, isLoading { await selectSource(source.id) }
    }

    private func resetGuide(keepWishes: Bool = false) {
        guideToken = UUID()
        guideTask?.cancel()
        guideTask = nil
        guideWaiters.removeAll()
        guideFetched = nil
        guideRest = .distantPast
        guideLanguage = nil
        guideIndex = .empty
        _channelGuide?.clear()
        if !keepWishes {
            wantedGuideChannels.removeAll()
            guideModeForSelected = .none
        }
        guideRevisionPause?.cancel()
        guideRevisionPause = nil
        guideRevisionWaiting = false
        guideStatus = .unavailable
        guideRevision &+= 1
        #if FLUX_CATALOG_UI_TESTING
        if !keepWishes {
            fixtureGuideSource = nil
            fixtureOnDemandSource = nil
        }
        #endif
    }

    private func configureGuide(_ endpoint: URL?, for id: UUID) {
        let onDemand = isOnDemandSource(id)
        let effectiveEndpoint = onDemand ? nil : endpoint
        let changed = guideEndpoints[id] != effectiveEndpoint
        guideEndpoints[id] = effectiveEndpoint
        guard id == selectedSourceID else { return }
        let targetMode: GuideMode = onDemand ? .onDemand : (effectiveEndpoint.map { .xmltv($0) } ?? .none)
        if changed || guideModeForSelected != targetMode {
            // Switching sources already clears the wishes. A different guide can serve the same screen.
            resetGuide(keepWishes: true)
            guideModeForSelected = targetMode
        }
        if onDemand {
            channelGuide.setEnabled(true)
            syncGuideLanguageIfNeeded()
            updateOnDemandGuideStatus()
            if !wantedGuideChannels.isEmpty && (synchronization?.sourceID != id || listLoading.value.listInstalled) {
                channelGuide.want(wantedGuideChannels)
                updateOnDemandGuideStatus()
            }
            return
        }
        guard guideRequestedFor == id else { return }
        if synchronization?.sourceID == id, listLoading.value.wantsGuide {
            // The last step of the load is about to read it.
            if guideFetched == nil { guideStatus = .loading }
        } else if effectiveEndpoint != nil, guideFetched == nil, guideTask == nil {
            Task { if self.selectedSourceID == id { await self.loadGuide() } }
        } else if effectiveEndpoint == nil { guideStatus = .unavailable }
    }

    func loadGuide(force: Bool = false) async {
        guard !Task.isCancelled, let id = selectedSourceID else { return }
        watchGuideLanguage()
        guideRequestedFor = id
        #if FLUX_CATALOG_UI_TESTING
        if fixtureGuideSource == id { return }
        #endif
        if isOnDemandSource(id) {
            channelGuide.setEnabled(true)
            syncGuideLanguageIfNeeded()
            if force { renewProgrammes(of: id) }
            else if !wantedGuideChannels.isEmpty && (synchronization?.sourceID != id || listLoading.value.listInstalled) {
                channelGuide.want(wantedGuideChannels)
            }
            updateOnDemandGuideStatus()
            return
        }
        let synchronizing = synchronization?.sourceID == id
        // The list comes first; its guide is the last step of the load.
        if synchronizing, !listLoading.value.listInstalled {
            if guideFetched == nil { guideStatus = .loading }
            return
        }
        guard let url = guideEndpoints[id] else {
            guideStatus = isLoading && !synchronizing ? .loading : .unavailable
            return
        }
        let language = Self.currentGuideLanguage()
        // Read for another language, not for another source: what it is stays, or the list that
        // comes again would have the same guide asked for twice.
        if guideLanguage != language { resetGuide(keepWishes: true); guideLanguage = language }
        if let task = guideTask, !force { await waitForGuide(task, token: guideToken); return }
        let age = guideFetched.map { Date().timeIntervalSince($0) }
        // Too old to be shown, whatever its provider answers.
        if let age, !(0...ProgrammeGuideStore.maximumAge).contains(age) {
            guideFetched = nil
            guideIndex = .empty
            guideRevision &+= 1
        }
        if !force, guideStatus == .failed, Date() < guideRest { return }
        if !force, guideStatus == .ready, let age, (0..<ProgrammeGuideStore.freshness).contains(age) { return }
        guideTask?.cancel()
        guideWaiters.removeAll()
        let token = UUID()
        guideToken = token
        guideStatus = .loading
        let store = guideStore
        let task = Task { [weak self] in
            guard let self else { return }
            defer { if guideToken == token { guideTask = nil } }
            // The one in memory is that of the device, or a later one.
            if guideFetched == nil, let pending = guideWrites[id] {
                await pending.value
                guard validGuideRequest(id, token) else { return }
            }
            if guideFetched == nil, let cached = await store.read(id, url: url, language: language), validGuideRequest(id, token) {
                guideIndex = cached.index
                guideFetched = cached.fetched
                guideRevision &+= 1
                if !force && cached.fresh { guideStatus = .ready; return }
            }
            guard validGuideRequest(id, token) else { return }
            do {
                let index = try await fetchGuide(url, preferredLanguages: [language] + Locale.preferredLanguages)
                guard validGuideRequest(id, token) else { return }
                let fetched = Date()
                guideIndex = index
                guideFetched = fetched
                guideStatus = .ready
                guideRevision &+= 1
                // The loading panel needs the programmes, not the encoded file.
                guideWrites[id]?.cancel()
                guideWrites[id] = Task(priority: .utility) { [weak self] in
                    await store.write(index, id: id, url: url, language: language, fetched: fetched)
                    if !Task.isCancelled { self?.guideWrites[id] = nil }
                }
            } catch {
                guard validGuideRequest(id, token) else { return }
                // One that is too heavy will be tomorrow as well.
                guideRest = Date().addingTimeInterval(error as? EPGError == .limitExceeded ? 86_400 : 14 * 60)
                guideStatus = .failed
            }
        }
        guideTask = task
        await waitForGuide(task, token: token)
    }

    private func fetchGuide(_ url: URL, preferredLanguages: [String]) async throws -> EPGIndex {
        #if FLUX_CATALOG_UI_TESTING
        if let fixtureGuideFetch { return try await fixtureGuideFetch(url) }
        #endif
        return try await ProgrammeGuideStore.fetch(url, preferredLanguages: preferredLanguages)
    }

    /// Gives up the guide being read, and keeps the one that was there.
    private func stopGuide() {
        guard guideTask != nil || guideStatus == .loading else { return }
        guideToken = UUID()
        guideTask?.cancel()
        guideTask = nil
        guideWaiters.removeAll()
        guideStatus = guideFetched == nil ? .unavailable : .ready
    }

    /// The player and guide may be visible together. Stop the transfer only once its last caller leaves.
    private func waitForGuide(_ task: Task<Void, Never>, token: UUID) async {
        let waiter = UUID()
        guideWaiters.insert(waiter)
        defer { guideWaiters.remove(waiter) }
        await withTaskCancellationHandler {
            await task.value
        } onCancel: { [weak self] in
            Task { @MainActor in
                guard let self, self.guideToken == token, self.guideWaiters.remove(waiter) != nil,
                      self.guideWaiters.isEmpty, self.guideTask != nil else { return }
                self.stopGuide()
            }
        }
    }

    /// ContinuousClock includes time spent asleep, so an overdue guide reloads on wake.
    func monitorGuide() async {
        guard let id = selectedSourceID else { return }
        while !Task.isCancelled, selectedSourceID == id {
            if isOnDemandSource(id) {
                syncGuideLanguageIfNeeded()
                if !wantedGuideChannels.isEmpty && (synchronization?.sourceID != id || listLoading.value.listInstalled) {
                    channelGuide.want(wantedGuideChannels)
                }
                updateOnDemandGuideStatus()
                #if FLUX_CATALOG_UI_TESTING
                if fixtureOnDemandSource == id { return }
                #endif
                do { try await ContinuousClock().sleep(for: .seconds(5 * 60)) } catch { return }
                continue
            }
            await loadGuide()
            guard !Task.isCancelled, selectedSourceID == id else { return }
            #if FLUX_CATALOG_UI_TESTING
            if fixtureGuideSource == id { return }
            #endif
            let interval: TimeInterval
            if guideStatus == .ready, let guideFetched {
                interval = max(1, guideFetched.addingTimeInterval(ProgrammeGuideStore.freshness).timeIntervalSinceNow)
            } else {
                interval = 15 * 60
            }
            do { try await ContinuousClock().sleep(for: .seconds(interval)) } catch { return }
        }
    }

    private func validGuideRequest(_ id: UUID, _ token: UUID) -> Bool {
        !Task.isCancelled && guideToken == token && selectedSourceID == id
    }

    #if FLUX_CATALOG_UI_TESTING
    func installGuideFixture(_ xml: Data, sourceID: UUID) async throws {
        guard sourceID == selectedSourceID else { return }
        resetGuide()
        let token = guideToken
        let index = try await Task.detached { try XMLTVGuide.parse(xml) }.value
        guard validGuideRequest(sourceID, token) else { return }
        fixtureGuideSource = sourceID
        fixtureOnDemandSource = nil
        fixtureChannelGuideFetch = nil
        guideIndex = index
        guideFetched = Date()
        guideStatus = .ready
        guideRevision &+= 1
    }

    /// Installs an on-demand per-channel fixture fetcher for `sourceID` so
    /// benches can exercise the exact Xtream on-demand path without network.
    func installOnDemandGuideFixture(sourceID: UUID, fetch: @escaping @Sendable (IPTVItem) async throws -> [EPGProgramme]) {
        guard sourceID == selectedSourceID else { return }
        resetGuide()
        fixtureGuideSource = nil
        fixtureOnDemandSource = sourceID
        fixtureChannelGuideFetch = fetch
        guideModeForSelected = .onDemand
        channelGuide.setEnabled(true)
        updateOnDemandGuideStatus()
        guideRevision &+= 1
    }
    #endif
}
